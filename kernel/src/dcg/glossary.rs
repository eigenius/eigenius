// Copyright 2026 The Eigenius Authors
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! **Document glossary emission** (D63 Phase 1 — `docs/notes/d63-document-preprocessing-scope.md`).
//! The abbreviation-definition preprocessor (Stage A) extracts `ABBR → grounded concept` bindings from
//! a document (`microsatellite instability (MSI)` → `MSI`, grounded to `umlscui:C0920269`). This module
//! turns each binding into the **one** `lexicon:LexicalEntry` a chained, document-scoped lexicon layer
//! needs: the abbreviation is an **alias** of its grounded concept and carries that concept's own
//! lexical category (the *abbreviation/alias model*, `crates/eigenius-umls/src/convert.rs`).
//!
//! Keyed on the grounded concept's ontological kind (D62 named-individual typing):
//!
//! 1. a **class / phenomenon** (a UMLS CUI, `microsatellite instability`) → a **common noun**
//!    `cat_n(concept, Num)` whose `sem` IS the class. A bare argument comes from the general
//!    bare-plural/bare-mass shift; a prenominal classifier (`MSI cell lines`) from `compound_kind`.
//!    The number class is inherited from the long form's **head noun**: a *mass* head (`microsatellite
//!    instability` → `instability`, uncountable in the WordNet countability lexicon) licenses the
//!    bare-singular-mass subject; otherwise `num_any` (a count noun that needs a determiner). This is
//!    the intended home the UMLS importer defers bare-argument abbreviations to.
//! 2. a **named individual** (an HGNC gene symbol like `WRN`, imported as an instance) → a proper-noun
//!    `cat_np(sty, sg)` alias naming the SAME instance (no new individual is minted).
//!
//! There is no parser/grammar change — the `mass`/`num_any` shifts and `compound_kind` already exist
//! (`lexicon:Num::mass`, `bare_mass_nps`, D62 CNL). It is the "add, not shadow" form.
//!
//! Unlike the WordNet/UMLS importers (which render ESL *text* that is compiled at load), these are
//! built **directly as in-memory [`Resource`]s** — the load path takes CBOR/Eigon-JSON resources, so
//! there is no reason to round-trip through ESL. The category term is encoded with
//! [`encode_type`](crate::program::eigentt_type_mirror::encode_type), the same D47 encoding ESL emits.

use super::abbrev::{
    extract_abbreviations_with, AbbrDef, AbbreviationProposer, NoAbbreviationProposer,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::augment::{LexicalBinding, LexiconAugmentation, Provenance, ResolutionMethod};
use super::category::{denote_cat, inductive_iri, is_adjective_cat, is_ctor};
use super::lexicon::LexicalLookup;
use super::named_entity::extract_named_entities_with;
use crate::layer::{
    normalize_value, resolve_active_value_indexes, Layer, LayerBuilder, LayerStorage,
};
use crate::nbe::term::Exp;
use crate::ontology::resource::{Resource, Value};
use crate::ontology::well_known as wk;
use crate::ontology::Iri;
use crate::program::eigentt_type_mirror::{decode_type, encode_type};

// ── Stage A: abbreviation-definition extraction (Schwartz & Hearst 2003) ─────────
//
// Deterministic, high-precision extraction of `Long Form (SHORT)` definitions — the parenthetical
// pattern our biomedical corpus introduces its abbreviations with (`microsatellite instability
// (MSI)`). This is the deterministic-first half of Stage A; the LLM fallback (for non-parenthetical
// definitions) is a later orchestration step. Reference: A. S. Schwartz & M. A. Hearst, "A Simple
// Algorithm for Identifying Abbreviation Definitions in Biomedical Text," Pacific Symposium on
// Biocomputing 2003 (verify the exact identifier before citing as a load-bearing `.bib` anchor).

// ── Stage A: LLM fallback (non-parenthetical definitions) ────────────────────────
//
// Schwartz-Hearst only catches `Long Form (SHORT)` parentheticals. Definitions introduced without a
// paren ("MSI stands for microsatellite instability"; "we refer to … as MSI") need a proposer. Like
// the sense reranker (`sense_ranker.rs`), the proposer is **untrusted**: it suggests `(short, long)`
// pairs which are validated ([`extract_abbreviations_with`] — the short form must actually occur in
// the text, rejecting hallucinations) and then flow through the SAME ground → emit → kernel-gate path
// as the deterministic ones, so a plausible-but-wrong proposal is caught downstream. Algorithm-in-Rust
// first (behind `use-llm`); the orchestrator refactor comes after the algorithm is validated.

// ── Stage A: grounding (long form → an existing concept, retrieve-first) ─────────

/// Every `lexicon:LexicalEntry` whose surface `form` matches (deduped by resource IRI, in index
/// order). Index-driven (a value-index probe) on the served chain; an eager resource scan only for
/// small in-memory layers with no active index (mirrors `Parser::build`'s fallback, so it never
/// scans the 7.6M-resource served lexicon).
fn entries_for_form(layer: &Arc<Layer>, form: &str) -> Vec<Arc<Resource>> {
    let (Ok(form_prop), Ok(entry_class)) = (
        Iri::parse("urn:eigenius:lexicon:form"),
        Iri::parse("urn:eigenius:lexicon:LexicalEntry"),
    ) else {
        return Vec::new();
    };
    let mut out: Vec<Arc<Resource>> = Vec::new();
    let mut seen: BTreeSet<Iri> = BTreeSet::new();

    if let Some(active) = resolve_active_value_indexes(layer)
        .into_iter()
        .find(|a| a.target_property == form_prop)
    {
        let key = normalize_value(&active.normalizer, form);
        for hit in layer.storage().value_index.lookup(&active.iri, &key) {
            let Ok((subject, _defining)) = hit else {
                continue;
            };
            let Some(r) = layer.resolve(&subject) else {
                continue;
            };
            // Shadow safety: a LexicalEntry whose form still normalizes to the queried key.
            if !r.is_instance_of(&entry_class) {
                continue;
            }
            let Some(Value::String(f)) = r.get(&form_prop) else {
                continue;
            };
            if normalize_value(&active.normalizer, f) != key {
                continue;
            }
            if seen.insert(subject.clone()) {
                out.push(r);
            }
        }
    } else {
        let key = form.trim().to_lowercase();
        for (id, r) in layer.iter_all_resources() {
            if !r.is_instance_of(&entry_class) {
                continue;
            }
            if let Some(Value::String(f)) = r.get(&form_prop) {
                if f.trim().to_lowercase() == key && seen.insert(id.clone()) {
                    out.push(r);
                }
            }
        }
    }
    out
}

/// Every concept a surface `form` denotes in the chain — the `sem` of each matching
/// `lexicon:LexicalEntry` (deduped, in index order; a `cat_n` common-noun entry's `sem` IS the
/// concept class).
fn concepts_for_form(layer: &Arc<Layer>, form: &str) -> Vec<Iri> {
    let Ok(sem_prop) = Iri::parse("urn:eigenius:lexicon:sem") else {
        return Vec::new();
    };
    let read_sem = |r: &Resource| match r.get(&sem_prop) {
        Some(Value::String(s)) => Iri::parse(s).ok(),
        _ => None,
    };
    let mut out: Vec<Iri> = Vec::new();
    let mut seen: BTreeSet<Iri> = BTreeSet::new();
    for r in entries_for_form(layer, form) {
        if let Some(iri) = read_sem(&r) {
            if seen.insert(iri.clone()) {
                out.push(iri);
            }
        }
    }
    out
}

/// Ground a single long form to a concept (retrieve-first): the first concept the phrase denotes.
/// Prefer [`ground_abbreviation`] when a short form is available (it disambiguates and widens).
pub fn ground_long_form(layer: &Arc<Layer>, long_form: &str) -> Option<Iri> {
    concepts_for_form(layer, long_form).into_iter().next()
}

/// Ground an abbreviation to a concept, **ranked** (the grounding-precision + recall fixes):
///
/// - **Recall (point 2a):** try the minimal `long` form, then progressively fuller variants drawn from
///   `context` (the window before the paren) — so `MMR`'s minimal `mismatch repair` still grounds via
///   the lexicon's `DNA mismatch repair`.
/// - **Precision (point 1):** among the concepts the matched long form denotes, prefer the one that
///   ALSO carries the SHORT form as a surface string — the abbreviation cross-check. This picks
///   `microsatellite instability` = `C0920269` (which also has the atom `MSI`) over `C0796369`
///   (…Stability Assessment, which does not).
///
/// `None` on a genuine miss (no long-form variant matches any lexeme).
pub fn ground_abbreviation(
    layer: &Arc<Layer>,
    short: &str,
    long: &str,
    context: &str,
) -> Option<Iri> {
    // Long-form candidates: the minimal form first, then growing left toward the full context window.
    let ctx_words: Vec<&str> = context.split_whitespace().collect();
    let long_wc = long.split_whitespace().count().max(1);
    let mut candidates = vec![long.to_string()];
    for wc in (long_wc + 1)..=ctx_words.len() {
        candidates.push(ctx_words[ctx_words.len() - wc..].join(" "));
    }
    let long_concepts = candidates
        .iter()
        .map(|c| concepts_for_form(layer, c))
        .find(|cs| !cs.is_empty())?;

    // Abbreviation cross-check: prefer a concept that also carries the short form; else the first.
    let short_concepts: BTreeSet<Iri> = concepts_for_form(layer, short).into_iter().collect();
    long_concepts
        .iter()
        .find(|c| short_concepts.contains(*c))
        .cloned()
        .or_else(|| long_concepts.into_iter().next())
}

/// One abbreviation binding from Stage-A extraction: the surface `abbr`, the `long_form` it was
/// defined as (its head noun's countability sets the emitted number class), the `concept_iri` it is
/// grounded to (already resolvable in the chain — a UMLS CUI class or named individual, or a fresh
/// document-local class on a grounding miss), and the `doc_ns` IRI stem the emitted resource is minted
/// under (e.g. `"urn:eigenius:doc:<docid>"`, per-document so distinct documents don't collide).
pub struct AbbreviationBinding<'a> {
    pub abbr: &'a str,
    pub long_form: &'a str,
    pub concept_iri: &'a str,
    pub doc_ns: &'a str,
}

/// IRI-local-safe form of a surface abbreviation (lower-cased, non-alphanumerics → `_`).
fn slug(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// Is the single-word `lemma` a mass/uncountable noun in `layer` — i.e. does it carry a
/// `cat_n(_, mass)` lexical entry (the general countability lexicon's shape, or the demo's
/// `e_instability`)? An abbreviation inherits its long form's head-noun countability, so a `mass`
/// head (`microsatellite instability` → `instability`) licenses the bare-singular-mass subject.
fn form_is_mass(layer: &Arc<Layer>, lemma: &str) -> bool {
    let sense_prop = Iri::parse("urn:eigenius:lexicon:sense").ok();
    let rank_prop = Iri::parse("urn:eigenius:lexicon:sense_rank").ok();
    let nom_entries: Vec<(bool, i64, Exp)> = entries_for_form(layer, lemma)
        .iter()
        .filter_map(|r| {
            let cat = entry_cat(layer, r)?;
            if !matches!(&cat, Exp::InductiveCtor(_, name, args) if name == "cat_n" && args.len() == 2) {
                return None;
            }
            let is_umls = sense_prop
                .as_ref()
                .and_then(|p| r.get(p))
                .and_then(Value::as_str)
                .is_some_and(|s| s.starts_with("umls:"));
            let rank = rank_prop
                .as_ref()
                .and_then(|p| r.get(p))
                .and_then(Value::as_integer)
                .unwrap_or(0);
            Some((is_umls, rank, cat))
        })
        .collect();
    if nom_entries.is_empty() {
        return false;
    }
    let has_non_umls = nom_entries.iter().any(|(is_umls, _, _)| !*is_umls);
    let min_rank = nom_entries
        .iter()
        .filter(|(is_umls, _, _)| !has_non_umls || !*is_umls)
        .map(|(_, r, _)| *r)
        .min()
        .unwrap_or(0);
    nom_entries
        .iter()
        .filter(|(is_umls, r, _)| (!has_non_umls || !*is_umls) && *r == min_rank)
        .all(|(_, _, cat)| cat_is_mass(cat))
}

/// Decode a `lexicon:LexicalEntry`'s `cat` property back to a category `Exp` (the D47 type mirror).
fn entry_cat(layer: &Arc<Layer>, entry: &Resource) -> Option<Exp> {
    let cat_prop = Iri::parse("urn:eigenius:lexicon:cat").ok()?;
    decode_type(entry.get(&cat_prop)?, layer).ok()
}

/// True iff `cat` is `cat_n(_, mass)` — a mass/uncountable common noun.
fn cat_is_mass(cat: &Exp) -> bool {
    matches!(cat, Exp::InductiveCtor(_, name, args)
        if name == "cat_n" && args.len() == 2
            && matches!(&args[1], Exp::InductiveCtor(_, num, _) if num == "mass"))
}

/// The class(es) a resource is a *direct instance of* — its `is_a` targets excluding `core:Class`
/// itself. For a UMLS named individual (`resource umlscui:C : umlssty:T`) this is its semantic-type
/// class(es); for a class node (`is_a = [core:Class]`) it is empty.
///
/// A reference target is an IRI string, read through an accessor as [`Resource::is_instance_of`]
/// does. This was once two shapes, and matching only the in-memory one silently dropped a
/// persisted named individual's type, misclassifying it as a bare class (→ a common-noun alias
/// instead of the proper-noun one). That is the bug the accessor discipline prevents.
fn instance_type_classes(r: &Resource) -> Vec<Iri> {
    let (Ok(is_a), Ok(class)) = (Iri::parse(wk::IS_A), Iri::parse(wk::CLASS)) else {
        return Vec::new();
    };
    match r.get(&is_a) {
        Some(Value::Array(vs)) => vs
            .iter()
            .filter_map(|v| match v {
                Value::String(s) => Iri::parse(s).ok(),
                _ => None,
            })
            .filter(|iri| *iri != class)
            .collect(),
        _ => Vec::new(),
    }
}

/// Build the document-scoped lexical entry for one abbreviation binding — the abbreviation as an
/// **alias** of its grounded concept, carrying that concept's own lexical category (the alias model).
/// Returns the single entry to `add_resource` into a chained doc layer, or `None` if the
/// `lexicon:Cat`/`Num` decls or the concept IRI don't resolve against `layer`.
///
/// Keyed on the concept's ontological kind (D62): a **class/phenomenon** → a common noun
/// `cat_n(concept, mass|num_any)`, `sem` = the class (bare argument via the bare-plural/-mass shift;
/// prenominal classifier via `compound_kind`); a **named individual** → a proper noun
/// `cat_np(sty, sg)`, `sem` = the SAME instance (no new individual is minted). The `mass` vs `num_any`
/// choice is inherited from the long form's head-noun countability. The entry passes the felicity gate
/// at commit (fail-closed on a bad grounding).
pub fn abbreviation_resources(
    layer: &Arc<Layer>,
    binding: &AbbreviationBinding,
) -> Option<Vec<Resource>> {
    let cat_decl = inductive_iri(layer, "urn:eigenius:lexicon:Cat")?;
    let num_decl = inductive_iri(layer, "urn:eigenius:lexicon:Num")?;
    let concept = Iri::parse(binding.concept_iri).ok()?;
    let class_iri = Iri::parse(wk::CLASS).ok()?;

    // Ontological kind of the grounded concept: a named individual (an instance of some domain class)
    // vs a class/phenomenon (`is_a core:Class`). A bare/unresolved concept IRI defaults to class — the
    // grounding-miss shape (a fresh `doc:class_*` rooted at Entity, minted by `glossary_resources`).
    let concept_res = layer.resolve(&concept);
    let type_classes = concept_res
        .as_ref()
        .map(|r| instance_type_classes(r))
        .unwrap_or_default();
    let is_individual = concept_res
        .as_ref()
        .map(|r| !r.is_instance_of(&class_iri) && !type_classes.is_empty())
        .unwrap_or(false);

    // Build the (cat, sem) for the abbreviation as an alias of the concept. `sem_type = ⟦cat⟧`
    // (`denote_cat`) so the felicity gate's `type_eq(denote_cat(cat), sem_type)` holds by construction.
    let (cat, sem) = if is_individual {
        // Proper-noun alias naming the SAME instance; cat_np's type is the concept's semantic-type class.
        let sty = Exp::EigonClass(type_classes[0].clone());
        let sg = Exp::InductiveCtor(num_decl, "sg".into(), Vec::new());
        let cat = Exp::InductiveCtor(cat_decl, "cat_np".into(), vec![sty, sg]);
        (cat, Value::iri(&concept.clone()))
    } else {
        // Common-noun alias whose sem IS the class. A plural abbreviation (`sgRNAs`) is plural;
        // otherwise the number class comes from the long form's head noun.
        let head = binding
            .long_form
            .split_whitespace()
            .last()
            .unwrap_or(binding.long_form);
        let num_name = if plural_abbreviation_stem(binding.abbr).is_some() {
            "pl"
        } else if form_is_mass(layer, head) {
            "mass"
        } else {
            "num_any"
        };
        let num = Exp::InductiveCtor(num_decl, num_name.into(), Vec::new());
        let concept_ty = Exp::EigonClass(concept.clone());
        let cat = Exp::InductiveCtor(cat_decl, "cat_n".into(), vec![concept_ty, num]);
        (cat, Value::iri(&concept.clone()))
    };
    let codec = crate::program::eigentt_type_mirror::CodecNames::from_layer(layer);
    let cat_val = encode_type(&cat, &codec).ok()?;
    let sem_type_val = encode_type(&denote_cat(&cat).ok()?, &codec).ok()?;

    let key = slug(binding.abbr);
    let e_iri = Iri::parse(&format!("{}:e_{key}", binding.doc_ns)).ok()?;
    let p = |s: &str| Iri::parse(s).expect("valid well-known iri");

    let mut e = Resource::new(e_iri);
    e.set(
        p(wk::IS_A),
        Value::Array(vec![Value::String(
            p("urn:eigenius:lexicon:LexicalEntry").as_str().to_string(),
        )]),
    );
    e.set(
        p("urn:eigenius:lexicon:form"),
        Value::String(binding.abbr.to_string()),
    );
    e.set(p("urn:eigenius:lexicon:cat"), cat_val);
    e.set(p("urn:eigenius:lexicon:sem"), sem);
    e.set(p("urn:eigenius:lexicon:sem_type"), sem_type_val);
    e.set(
        p("urn:eigenius:lexicon:sense"),
        Value::String(format!("doc:{key}")),
    );
    if !binding.long_form.trim().is_empty()
        && !binding
            .long_form
            .trim()
            .eq_ignore_ascii_case(binding.abbr.trim())
    {
        e.set(
            p(wk::DESCRIPTION),
            Value::String(format!(
                "{} (abbreviation defined in this document)",
                binding.long_form.trim()
            )),
        );
    }

    Some(with_token_form(e, binding.abbr, binding.doc_ns, &key))
}

/// `entry`, and — when the parser tokenizes `form` differently from how it is written — a copy
/// keyed by the tokenized surface (`e_<key>_tok`, sense `doc:<key>_tok`), since the parser matches a
/// multiword entry by joining its own tokens.
fn with_token_form(entry: Resource, form: &str, doc_ns: &str, key: &str) -> Vec<Resource> {
    let p = |s: &str| Iri::parse(s).expect("valid well-known iri");
    let mut out = vec![entry.clone()];
    let tok_surface = super::preprocess::join_surfaces(&super::preprocess::tokenize(
        form,
        &super::quantity::ProseUnits::none(),
    ));
    let tok_trimmed = tok_surface.trim();
    if !tok_trimmed.is_empty() && !tok_trimmed.eq_ignore_ascii_case(form.trim()) {
        if let Ok(tok_iri) = Iri::parse(&format!("{doc_ns}:e_{key}_tok")) {
            let mut e_tok = entry;
            e_tok.set_id(Some(tok_iri));
            e_tok.set(
                p("urn:eigenius:lexicon:form"),
                Value::String(tok_trimmed.to_string()),
            );
            e_tok.set(
                p("urn:eigenius:lexicon:sense"),
                Value::String(format!("doc:{key}_tok")),
            );
            out.push(e_tok);
        }
    }
    out
}

/// The singular of a PLURAL abbreviation — an acronym with the plural `-s` in lower case (`sgRNAs`,
/// `DSBs`, `shRNAs`) — or `None`. The stem ends in a capital or a digit and has a capital, so the
/// lower-case `s` is no letter of the acronym.
pub fn plural_abbreviation_stem(short: &str) -> Option<&str> {
    let stem = short.trim().strip_suffix('s')?;
    let last = stem.chars().last()?;
    ((last.is_uppercase() || last.is_ascii_digit()) && stem.chars().any(char::is_uppercase))
        .then_some(stem)
}

/// `phrase` with its last word singular (`single guide RNAs` → `single guide RNA`), or `None` when
/// that word is no regular plural ([`super::regular_plural_stem`]).
fn singular_head(phrase: &str) -> Option<String> {
    let phrase = phrase.trim();
    let (rest, last) = match phrase.rsplit_once(' ') {
        Some((rest, last)) => (Some(rest), last),
        None => (None, phrase),
    };
    let stem = super::regular_plural_stem(last)?;
    // The stem is lower-cased; keep the word's own spelling where the stem is a prefix of it.
    let head = if last.to_lowercase().starts_with(&stem) {
        last[..stem.len()].to_string()
    } else {
        stem
    };
    Some(match rest {
        Some(rest) => format!("{rest} {head}"),
        None => head,
    })
}

/// The fresh document-local class for an abbreviation no concept grounds (§7-3), rooted at Entity.
fn fresh_class(short_form: &str, long_form: &str) -> Option<(Iri, Resource)> {
    let local = format!("class_{}", slug(short_form));
    let ci = Iri::parse(&format!("urn:eigenius:doc:{local}")).ok()?;
    let p = |s: &str| Iri::parse(s).expect("valid well-known iri");
    let mut cls = Resource::new(ci.clone());
    cls.set(p(wk::IS_A), Value::Array(vec![Value::iri(&p(wk::CLASS))]));
    cls.set(p(wk::SHORT_NAME), Value::String(local));
    cls.set(
        p(wk::PARENT_CLASSES),
        Value::Array(vec![Value::String(
            p("urn:eigenius:lexicon:Entity").as_str().to_string(),
        )]),
    );
    cls.set(
        p(wk::DESCRIPTION),
        Value::String(format!(
            "Fresh document-local class for the ungrounded abbreviation {short_form} \
             ({long_form:?}). Minted by the abbreviation-definition preprocessor — no matching \
             concept found (§7-3)."
        )),
    );
    Some((ci, cls))
}

/// One extracted definition, grounded ([`ground_definitions`]).
pub struct GroundedDefinition {
    /// The concept the abbreviation names.
    pub concept: Iri,
    /// Whether the concept is the lexicon's; `false` for the fresh document-local class minted on a
    /// grounding miss.
    pub grounded: bool,
    /// What to commit: the abbreviation's alias entries ([`abbreviation_resources`]), and the fresh
    /// class where one was minted. Empty where the entry could not be built.
    pub resources: Vec<Resource>,
}

/// Ground every definition one document makes, each paired with its result, in `defs` order (a
/// definition neither grounded nor minted is left out): **ground** the abbreviation
/// ([`ground_abbreviation`]) and **emit** its alias `lexicon:LexicalEntry`
/// ([`abbreviation_resources`]); on a grounding **miss**, mint a fresh document-local class
/// `doc:class_<abbr> : lexicon:Entity` and bind to it (§7-3) — so the abbreviation still parses
/// (ungrounded but Entity-typed) rather than being dropped.
///
/// A PLURAL definition (`single guide RNAs (sgRNAs)`, [`plural_abbreviation_stem`]) names the concept
/// its singular names: the singular definition's in the same document (`single guide RNA (sgRNA)`),
/// or else the concept its singular long form grounds to, or else a fresh class minted for the
/// singular. Grounded on its own, the plural long form missed the lexicon and minted
/// `doc:class_sgrnas` beside the singular's UMLS concept — two kinds for one. Singular definitions
/// are therefore grounded first.
pub fn ground_definitions<'d>(
    layer: &Arc<Layer>,
    defs: &'d [AbbrDef],
) -> Vec<(&'d AbbrDef, GroundedDefinition)> {
    let plural = |d: &AbbrDef| plural_abbreviation_stem(&d.short_form).is_some();
    let order = (0..defs.len())
        .filter(|&i| !plural(&defs[i]))
        .chain((0..defs.len()).filter(|&i| plural(&defs[i])));
    // Each singular short form's concept, and whether the lexicon grounds it.
    let mut named: BTreeMap<String, (Iri, bool)> = BTreeMap::new();
    let mut out: Vec<Option<GroundedDefinition>> = (0..defs.len()).map(|_| None).collect();
    for i in order {
        let d = &defs[i];
        let (short, long, context) = match plural_abbreviation_stem(&d.short_form) {
            Some(stem) => (
                stem.to_string(),
                singular_head(&d.long_form).unwrap_or_else(|| d.long_form.clone()),
                singular_head(&d.context).unwrap_or_else(|| d.context.clone()),
            ),
            None => (
                d.short_form.trim().to_string(),
                d.long_form.clone(),
                d.context.clone(),
            ),
        };
        let mut extra = Vec::new();
        let (concept, grounded) = match named
            .get(&short)
            .cloned()
            .or_else(|| ground_abbreviation(layer, &short, &long, &context).map(|c| (c, true)))
        {
            Some(found) => found,
            None => {
                let Some((ci, cls)) = fresh_class(&short, &long) else {
                    continue;
                };
                extra.push(cls);
                (ci, false)
            }
        };
        let binding = AbbreviationBinding {
            abbr: &d.short_form,
            long_form: &d.long_form,
            concept_iri: concept.as_str(),
            doc_ns: "urn:eigenius:doc",
        };
        let resources = match abbreviation_resources(layer, &binding) {
            Some(rs) => {
                named
                    .entry(short)
                    .or_insert_with(|| (concept.clone(), grounded));
                extra.into_iter().chain(rs).collect()
            }
            None => Vec::new(),
        };
        out[i] = Some(GroundedDefinition {
            concept,
            grounded,
            resources,
        });
    }
    defs.iter()
        .zip(out)
        .filter_map(|(d, g)| g.map(|g| (d, g)))
        .collect()
}

/// The full document glossary for a set of extracted definitions ([`ground_definitions`]): every
/// resource to commit into the document's chained glossary layer.
pub fn glossary_resources(layer: &Arc<Layer>, defs: &[AbbrDef]) -> Vec<Resource> {
    ground_definitions(layer, defs)
        .into_iter()
        .flat_map(|(_, g)| g.resources)
        .collect()
}

// ── Stage A: named-entity source (D63 `d63-named-entity-glossary-source.md`) ──────
//
// Apposition (`super::named_entity`) finds `<kind> <Name>` pairs; [`name_proposals`] decides what each
// pair may PROPOSE; the contextual sense ranker decides, per sentence, whether a proposal is the name's
// reading there. A proposal is one more sense of the NAME — a doc-local individual of the kind, with a
// `cat_np` entry for the name as written — packaged as [`LexicalBinding`]s for the in-memory augment
// overlay, NOT a persistent doc layer (§3d).
//
// The miner used to decide alone: it typed the name with the kind word's most frequent sense, with no
// context, and minted the whole surface as one individual. On the WRN text that made 26 of 30
// individuals wrong — eleven cell lines typed "a formation of people or things one beside another"
// (`line`), two RNAs typed as persons (`guide`, `messenger`), and "Alexa Fluor" typed as the plant
// Alexa.

/// Does `form` have a **common-noun** (`cat_n`) lexical entry in the chain?
pub fn is_common_noun(layer: &Arc<Layer>, form: &str) -> bool {
    entries_for_form(layer, form)
        .iter()
        .filter_map(|r| entry_cat(layer, r))
        .any(|c| matches!(&c, Exp::InductiveCtor(_, n, _) if n == "cat_n"))
}

/// Does `form` have an **adjective** (`S[adj]\NP`) lexical entry in the chain?
pub fn is_adjective(layer: &Arc<Layer>, form: &str) -> bool {
    entries_for_form(layer, form)
        .iter()
        .filter_map(|r| entry_cat(layer, r))
        .any(|c| is_adjective_cat(&c))
}

/// The apposition **kind admissibility** test: a noun that is NOT (also) an adjective. Just "is a
/// common noun" does not discriminate — in the served lexicon nearly every surface has *some* noun
/// sense — so the load-bearing filter is rejecting attributive adjectives ("somatic MMR", "other
/// DNA"). Verb heads ("identified WRN") are rejected by the recognizer's recurrence requirement and by
/// [`bears_names`], not here (the noun/verb homonym "project" must stay admissible).
pub fn is_kind_noun(lex: &dyn LexicalLookup, form: &str) -> bool {
    let entries = lex.entries_for(&form.to_lowercase());
    entries
        .iter()
        .any(|e| is_ctor(e.item.cat(), "cat_n").is_some())
        && !entries.iter().any(|e| is_adjective_cat(e.item.cat()))
}

/// The concept the first **common-noun** (`cat_n`) entry for `form` denotes — used to TYPE a class
/// or individual minted under it (§3b head-typing). `None` if `form` has no common-noun entry with a
/// resolvable `sem`.
fn common_noun_concept(layer: &Arc<Layer>, form: &str) -> Option<Iri> {
    let sem_prop = Iri::parse("urn:eigenius:lexicon:sem").ok()?;
    let sense_prop = Iri::parse("urn:eigenius:lexicon:sense").ok();
    let rank_prop = Iri::parse("urn:eigenius:lexicon:sense_rank").ok();
    let mut cands: Vec<(bool, i64, Iri)> = Vec::new();
    for r in entries_for_form(layer, form) {
        let is_cat_n = entry_cat(layer, &r)
            .is_some_and(|c| matches!(&c, Exp::InductiveCtor(_, n, _) if n == "cat_n"));
        if !is_cat_n {
            continue;
        }
        let Some(Value::String(s)) = r.get(&sem_prop) else {
            continue;
        };
        let Ok(iri) = Iri::parse(s) else {
            continue;
        };
        let is_umls = sense_prop
            .as_ref()
            .and_then(|p| r.get(p))
            .and_then(Value::as_str)
            .is_some_and(|sv| sv.starts_with("umls:"));
        let rank = rank_prop
            .as_ref()
            .and_then(|p| r.get(p))
            .and_then(Value::as_integer)
            .unwrap_or(0);
        cands.push((is_umls, rank, iri));
    }
    let has_non_umls = cands.iter().any(|(is_umls, _, _)| !*is_umls);
    cands
        .into_iter()
        .filter(|(is_umls, _, _)| !has_non_umls || !*is_umls)
        .min_by_key(|(_, rank, _)| *rank)
        .map(|(_, _, iri)| iri)
}

/// How the lexicon has a word **as written** — the name test's three outcomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// A proper-noun (`cat_np`) entry: a WordNet instance ("Achilles") or a nomenclature symbol
    /// ("ES2", an HGNC gene).
    Name,
    /// Entries, none of them a proper noun: an ordinary word or acronym ("RNA", "fluor"), or a
    /// concept the lexicon names with a common noun (UMLS's "KM12", an adenocarcinoma cell line).
    Ordinary,
    /// No entry.
    Unknown,
}

/// The [`Standing`] of `written`, matched with its case: an ALL-CAPS word matches only an entry
/// spelled the same ("DRIVE" is not the verb "drive"; "RNA" is the acronym "RNA"), any other word
/// matches case-insensitively ("Fluor" is "fluor").
pub fn standing(lex: &dyn LexicalLookup, written: &str) -> Standing {
    let caps = written.chars().filter(|c| c.is_alphabetic()).count() >= 2
        && super::parse::all_caps_symbol(written);
    let entries = lex.entries_for(&written.to_lowercase());
    let spelled: Vec<_> = entries
        .iter()
        .filter(|e| {
            if caps {
                e.form.trim() == written
            } else {
                e.form.trim().to_lowercase() == written.to_lowercase()
            }
        })
        .collect();
    if spelled.is_empty() {
        Standing::Unknown
    } else if spelled
        .iter()
        .any(|e| is_ctor(e.item.cat(), "cat_np").is_some())
    {
        Standing::Name
    } else {
        Standing::Ordinary
    }
}

/// The common word `name` is, or is built from — `None` when it may be a name (rule 1).
///
/// A word the lexicon has only with common-noun (or other non-name) entries is not proposed as a
/// name, or it would gain a name sense everywhere it occurs: "RNA" in "guide RNA", "Fluor" in
/// "Alexa Fluor". Where such an entry already denotes the named thing — UMLS's "KM12" is an
/// adenocarcinoma cell line — a proposal would be a second denotation of it. A name the lexicon
/// already has as a name ("Achilles", the hero) stays eligible — the ranker chooses between the
/// hero and the project per sentence.
///
/// A name the lexicon does not have is checked part by part, so a name joined to a common word
/// ("V-positive", "PNA-FISH") is not one — unless a part carries a digit. Then it is an identifier
/// ("CCLF-CORE-0001-T", "Apple-53BP1"), and its letter parts are code segments, not words:
/// `CORE` in the organoid's sample code is not WordNet's Congress of Racial Equality.
pub fn ordinary_word_in(lex: &dyn LexicalLookup, name: &str) -> Option<String> {
    match standing(lex, name) {
        Standing::Name => return None,
        Standing::Ordinary => return Some(name.to_string()),
        Standing::Unknown => {}
    }
    let parts: Vec<&str> = name
        .split(|c: char| c.is_whitespace() || matches!(c, '-' | '_' | '/'))
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() > 1 && parts.iter().any(|p| p.chars().any(|c| c.is_ascii_digit())) {
        return None;
    }
    parts
        .into_iter()
        .filter(|part| part.chars().filter(|c| c.is_alphabetic()).count() >= 2)
        .filter(|part| part != &name)
        .find(|part| standing(lex, part) == Standing::Ordinary)
        .map(str::to_string)
}

/// WordNet `person` (n00007846). A person sits under `organism`, a kind that carries names; nothing in
/// the reference texts writes a person as `<kind> <Name>` ("The HCT116 derivatives were provided by
/// Richard Boland, Ajay Goel and Minoru Koi"), and the two readings the old miner made persons — "guide
/// RNA", "messenger RNA" — were both wrong. A person needs a full-name recognizer, not apposition.
const PERSON: &str = "urn:eigenius:wn:n00007846";

/// The kinds whose members carry proper names in the life-science literature: organisms and strains,
/// cells and cell lines, tissues, genes, proteins, nucleic acids and sequences, chemicals and drugs,
/// constructs, software and databases, projects, organizations, devices. Each is a WordNet synset or
/// a UMLS semantic type, so membership is a subsumption test over two closed hierarchies
/// ([`bears_names`]). Activities, functions, qualities, spatial concepts, body parts and groupings
/// are absent: "compared WRN", "between MSI", "telomere FISH" and "line KM12" read as one of those.
const NAME_BEARING_KINDS: &[&str] = &[
    // WordNet
    "urn:eigenius:wn:n00004475", // organism, being
    "urn:eigenius:wn:n00006484", // cell
    "urn:eigenius:wn:n05267345", // tissue
    "urn:eigenius:wn:n05436752", // gene, cistron, factor
    "urn:eigenius:wn:n14728724", // protein
    "urn:eigenius:wn:n14964129", // nucleic acid
    "urn:eigenius:wn:n14818238", // compound, chemical compound
    "urn:eigenius:wn:n03247620", // drug
    "urn:eigenius:wn:n09395266", // plasmid
    "urn:eigenius:wn:n01372038", // vector (genetics)
    "urn:eigenius:wn:n06566077", // software, software package, package
    "urn:eigenius:wn:n06637824", // database
    "urn:eigenius:wn:n00795720", // undertaking, project, task
    "urn:eigenius:wn:n05910453", // project, a planned undertaking
    "urn:eigenius:wn:n08008335", // organization
    // UMLS semantic types
    "urn:eigenius:umlssty:T001", // Organism
    "urn:eigenius:umlssty:T002", // Plant
    "urn:eigenius:umlssty:T004", // Fungus
    "urn:eigenius:umlssty:T005", // Virus
    "urn:eigenius:umlssty:T007", // Bacterium
    "urn:eigenius:umlssty:T008", // Animal
    "urn:eigenius:umlssty:T010", // Vertebrate
    "urn:eigenius:umlssty:T011", // Amphibian
    "urn:eigenius:umlssty:T012", // Bird
    "urn:eigenius:umlssty:T013", // Fish
    "urn:eigenius:umlssty:T014", // Reptile
    "urn:eigenius:umlssty:T015", // Mammal
    "urn:eigenius:umlssty:T194", // Archaeon
    "urn:eigenius:umlssty:T204", // Eukaryote
    "urn:eigenius:umlssty:T024", // Tissue
    "urn:eigenius:umlssty:T025", // Cell
    "urn:eigenius:umlssty:T028", // Gene or Genome
    "urn:eigenius:umlssty:T085", // Molecular Sequence
    "urn:eigenius:umlssty:T086", // Nucleotide Sequence
    "urn:eigenius:umlssty:T087", // Amino Acid Sequence
    "urn:eigenius:umlssty:T114", // Nucleic Acid, Nucleoside, or Nucleotide
    "urn:eigenius:umlssty:T116", // Amino Acid, Peptide, or Protein
    "urn:eigenius:umlssty:T125", // Hormone
    "urn:eigenius:umlssty:T126", // Enzyme
    "urn:eigenius:umlssty:T129", // Immunologic Factor
    "urn:eigenius:umlssty:T192", // Receptor
    "urn:eigenius:umlssty:T103", // Chemical
    "urn:eigenius:umlssty:T104", // Chemical Viewed Structurally
    "urn:eigenius:umlssty:T109", // Organic Chemical
    "urn:eigenius:umlssty:T120", // Chemical Viewed Functionally
    "urn:eigenius:umlssty:T121", // Pharmacologic Substance
    "urn:eigenius:umlssty:T123", // Biologically Active Substance
    "urn:eigenius:umlssty:T130", // Indicator, Reagent, or Diagnostic Aid
    "urn:eigenius:umlssty:T196", // Element, Ion, or Isotope
    "urn:eigenius:umlssty:T197", // Inorganic Chemical
    "urn:eigenius:umlssty:T200", // Clinical Drug
    "urn:eigenius:umlssty:T062", // Research Activity
    "urn:eigenius:umlssty:T170", // Intellectual Product
    "urn:eigenius:umlssty:T073", // Manufactured Object
    "urn:eigenius:umlssty:T074", // Medical Device
    "urn:eigenius:umlssty:T092", // Organization
    "urn:eigenius:umlssty:T093", // Health Care Related Organization
    "urn:eigenius:umlssty:T094", // Professional Society
    "urn:eigenius:umlssty:T095", // Self-help or Relief Organization
];

/// Is `concept` a kind whose members carry proper names ([`NAME_BEARING_KINDS`]), and not a person?
pub fn bears_names(layer: &Layer, concept: &Iri) -> bool {
    let under = |k: &str| Iri::parse(k).is_ok_and(|k| layer.is_subclass_of(concept, &k));
    !under(PERSON) && NAME_BEARING_KINDS.iter().any(|k| under(k))
}

/// The senses of `kind` (its `cat_n` entries' classes, in lexicon order) that carry names. An
/// acronym and a word reach only each other's spelling: a sense spelled as an all-caps symbol is not
/// reachable from a kind written otherwise (`line` is not the `LINE` retrotransposon), the filter the
/// seeder applies; and a kind written as an acronym reaches only the senses stored with that exact
/// spelling, as [`standing`] reads a name (`CAT` in "a CAT PAM" is not the felid or khat `cat`).
fn name_bearing_senses(layer: &Layer, lex: &dyn LexicalLookup, kind: &str) -> Vec<Iri> {
    let kind_caps = kind.chars().filter(|c| c.is_alphabetic()).count() >= 2
        && super::parse::all_caps_symbol(kind);
    let mut out: Vec<Iri> = Vec::new();
    for e in lex.entries_for(&kind.to_lowercase()).iter() {
        let form = e.form.trim();
        let spelled = if kind_caps {
            form == kind
        } else {
            !super::parse::all_caps_symbol(form)
        };
        if !spelled {
            continue;
        }
        if let Some([Exp::EigonClass(c), _]) = is_ctor(e.item.cat(), "cat_n") {
            if !out.contains(c) && bears_names(layer, c) {
                out.push(c.clone());
            }
        }
    }
    out
}

/// What the miner may propose for one apposition ([`name_proposals`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameVerdict {
    /// The name is, or is built from, this word the lexicon has with no proper-noun entry
    /// ([`ordinary_word_in`]).
    NotAName(String),
    /// No sense of the kind carries names ([`bears_names`]).
    NoNameBearingSense,
    /// The name, as an individual of each of these kinds.
    Proposed(Vec<Iri>),
}

/// One apposition and what it proposes.
#[derive(Debug, Clone)]
pub struct NameDecision {
    pub entity: super::named_entity::NamedEntity,
    pub verdict: NameVerdict,
}

/// Every recurring `<kind> <Name>` apposition in `document`, and what each may propose: the name
/// as an individual of every sense of the kind that carries names — unless the name is an ordinary
/// word. Nothing is chosen here; each proposal is one more sense of the name, and the contextual sense
/// ranker keeps or rejects it per sentence.
///
/// `lex` is the lexicon as the earlier glossary stages extend it, so a word the document defines is
/// no name ([`ordinary_word_in`]) and a kind it defines is a kind.
pub fn name_proposals(
    layer: &Arc<Layer>,
    lex: &dyn LexicalLookup,
    document: &SegmentedDocument,
) -> Vec<NameDecision> {
    // The parser's tokens, per unit — the minted entry is matched against the parser's own tokens.
    let prose = super::quantity::ProseUnits::load(layer);
    let units: Vec<(&str, Vec<super::preprocess::Token>)> = document
        .units()
        .iter()
        .map(|u| (u.as_str(), super::preprocess::tokenize(u, &prose)))
        .collect();
    // The author's markup rejects a kind quoted as a literal: `` the `CAT` PAM `` is not `CAT`
    // typing `PAM`. Same `code_spans` the code-span source reads, so one markup rule serves both.
    //
    // Per OCCURRENCE: the byte ranges are computed inside each unit, and a token is code-marked iff
    // its own span falls in one. Asking whether the SURFACE appears in any span would reject `gene`,
    // `protein`, `variant`, `region`, `codon` and 60 more common nouns document-wide, because each
    // also sits inside a quoted URL on this page.
    let code_ranges: Vec<Vec<std::ops::Range<usize>>> = document
        .units()
        .iter()
        .map(|u| code_span_ranges(u))
        .collect();
    extract_named_entities_with(
        &units,
        |w| is_kind_noun(lex, w),
        |u, t| {
            let s = t.span();
            code_ranges[u]
                .iter()
                .any(|r| r.start <= s.start && s.end <= r.end)
        },
    )
    .into_iter()
    .map(|entity| {
        let verdict = match ordinary_word_in(lex, &entity.name) {
            Some(word) => NameVerdict::NotAName(word),
            None => {
                let kinds = name_bearing_senses(layer, lex, &entity.kind);
                if kinds.is_empty() {
                    NameVerdict::NoNameBearingSense
                } else {
                    NameVerdict::Proposed(kinds)
                }
            }
        };
        NameDecision { entity, verdict }
    })
    .collect()
}

/// **Named-entity augmentation** — every [`name_proposals`] proposal as a sense of the name: a
/// doc-local individual `urn:eigenius:doc:ni_<name>_<kind>` of the kind, and a `cat_np(kind, sg)`
/// entry for the name as written whose gloss says which apposition proposed it. One name proposed
/// under two kinds ("gene ES2", "cell line ES2") gets two senses. Returns a [`LexiconAugmentation`]
/// (entries in `added`, individuals in `supporting`) to MERGE into the document's augmentation.
pub fn named_entity_augmentation(
    layer: &Arc<Layer>,
    lex: &dyn LexicalLookup,
    document: &SegmentedDocument,
) -> LexiconAugmentation {
    let mut added = Vec::new();
    let mut supporting = Vec::new();
    let mut seen: BTreeSet<(String, Iri)> = BTreeSet::new();
    for decision in name_proposals(layer, lex, document) {
        let NameVerdict::Proposed(kinds) = decision.verdict else {
            continue;
        };
        let ne = decision.entity;
        for kind in kinds {
            if !seen.insert((ne.name.clone(), kind.clone())) {
                continue;
            }
            let Some((individual, entries)) = name_proposal_resources(layer, &ne, &kind) else {
                continue;
            };
            supporting.push(individual);
            for proposed in entries {
                added.push(LexicalBinding {
                    proposed,
                    provenance: Provenance {
                        surface: ne.name.clone(),
                        long_form: None,
                        context: ne.surface.clone(),
                        method: ResolutionMethod::NameRecognized,
                        grounded_to: None,
                        confidence: None,
                    },
                });
            }
        }
    }
    LexiconAugmentation {
        added,
        supporting,
        missing_oov: Vec::new(),
    }
}

/// The individual one proposal mints and the entries that name it: `ne.name` as a member of `kind`.
fn name_proposal_resources(
    layer: &Arc<Layer>,
    ne: &super::named_entity::NamedEntity,
    kind: &Iri,
) -> Option<(Resource, Vec<Resource>)> {
    let cat_decl = inductive_iri(layer, "urn:eigenius:lexicon:Cat")?;
    let num_decl = inductive_iri(layer, "urn:eigenius:lexicon:Num")?;
    let kind_local = kind.as_str().rsplit(':').next().unwrap_or(kind.as_str());
    let key = format!("ni_{}_{}", slug(&ne.name), slug(kind_local));
    let ni_iri = Iri::parse(&format!("urn:eigenius:doc:{key}")).ok()?;
    let p = |s: &str| Iri::parse(s).expect("valid well-known iri");

    let kind_gloss = layer
        .resolve(kind)
        .and_then(|r| {
            r.get(&p(wk::DESCRIPTION))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_else(|| kind.as_str().to_string());
    let gloss = format!(
        "{name}, the {kind} named so in this document (\"{surface}\"). {kind}: {kind_gloss}",
        name = ne.name,
        kind = ne.kind.to_lowercase(),
        surface = ne.surface,
    );

    let mut ni = Resource::new(ni_iri.clone());
    ni.set(p(wk::IS_A), Value::Array(vec![Value::iri(kind)]));
    ni.set(p(wk::DESCRIPTION), Value::String(gloss.clone()));

    let sg = Exp::InductiveCtor(num_decl, "sg".into(), Vec::new());
    let cat = Exp::InductiveCtor(
        cat_decl,
        "cat_np".into(),
        vec![Exp::EigonClass(kind.clone()), sg],
    );
    let codec = crate::program::eigentt_type_mirror::CodecNames::from_layer(layer);
    let cat_val = encode_type(&cat, &codec).ok()?;
    let sem_type_val = encode_type(&denote_cat(&cat).ok()?, &codec).ok()?;

    let mut e = Resource::new(Iri::parse(&format!("urn:eigenius:doc:e_{key}")).ok()?);
    e.set(
        p(wk::IS_A),
        Value::Array(vec![Value::String(
            "urn:eigenius:lexicon:LexicalEntry".to_string(),
        )]),
    );
    e.set(
        p("urn:eigenius:lexicon:form"),
        Value::String(ne.name.clone()),
    );
    e.set(p("urn:eigenius:lexicon:cat"), cat_val);
    e.set(p("urn:eigenius:lexicon:sem"), Value::iri(&ni_iri));
    e.set(p("urn:eigenius:lexicon:sem_type"), sem_type_val);
    e.set(
        p("urn:eigenius:lexicon:sense"),
        Value::String(format!("doc:{key}")),
    );
    e.set(p(wk::DESCRIPTION), Value::String(gloss));
    Some((ni, with_token_form(e, &ne.name, "urn:eigenius:doc", &key)))
}

/// **Stage A → the document glossary** — the Stage-A→B seam of the D63 preprocessing pipeline
/// (`docs/notes/d63-document-preprocessing-scope.md`). Extract every abbreviation definition from a whole
/// `document` (deterministic Schwartz-Hearst ∪ the untrusted LLM `proposer`, fail-closed), ground each
/// against `base`, and emit the alias `lexicon:LexicalEntry` resources (+ any fresh doc-local classes)
/// for a chained, document-scoped lexicon layer.
///
/// The caller **commits** the returned resources onto `base` — with the storage of its choice
/// (`LayerStorage::with_persistent` on the served/persisted path so the value index populates lazily and
/// the parse resolves lazily, §7-2; `in_memory` for a small demo) — and builds a `Parser` over the
/// result to parse the document's body sentences (Stage B). Every emitted binding still passes the
/// felicity gate at commit, so a mis-extracted abbreviation is rejected, not silently used.
pub fn document_glossary_resources_with(
    base: &Arc<Layer>,
    document: &str,
    proposer: &dyn AbbreviationProposer,
) -> Vec<Resource> {
    glossary_resources(base, &extract_abbreviations_with(document, proposer))
}

/// [`document_glossary_resources_with`] using only the deterministic Schwartz-Hearst extractor (no LLM).
pub fn document_glossary_resources(base: &Arc<Layer>, document: &str) -> Vec<Resource> {
    document_glossary_resources_with(base, document, &NoAbbreviationProposer)
}

// ───────────────────── live Anthropic abbreviation proposer (use-llm feature) ─────────────────────

#[cfg(feature = "use-llm")]
mod anthropic {
    use super::{AbbrDef, AbbreviationProposer};
    use schemars::JsonSchema;
    use serde::Deserialize;

    /// The model's structured reply: the abbreviation definitions it found in the text.
    #[derive(Deserialize, JsonSchema)]
    struct AbbrevReply {
        /// One entry per abbreviation/acronym definition present in the text.
        definitions: Vec<AbbrevPair>,
    }
    #[derive(Deserialize, JsonSchema)]
    struct AbbrevPair {
        /// The abbreviation / short form EXACTLY as it appears in the text (e.g. "MSI").
        short_form: String,
        /// The full form it is defined as standing for (e.g. "microsatellite instability").
        long_form: String,
    }

    /// An [`AbbreviationProposer`] backed by Anthropic Claude via the direct tool-use client
    /// ([`crate::dcg::anthropic_client`]). It proposes definitions the Schwartz-Hearst parenthetical
    /// extractor misses (non-parenthetical introductions). On any error it proposes nothing, so the
    /// deterministic extraction stands alone.
    pub struct AnthropicAbbreviationProposer {
        api_key: String,
        model: crate::dcg::anthropic_client::ModelConfig,
    }

    impl AnthropicAbbreviationProposer {
        pub fn new(api_key: impl Into<String>, model: impl Into<String>) -> Self {
            Self::with_config(
                api_key,
                crate::dcg::anthropic_client::ModelConfig::with_model(model),
            )
        }

        /// Build with an explicit [`ModelConfig`] — how a formalization run selects the model it
        /// wants, and what a recorded draw names as the answerer (D71 §7.1 / §9).
        pub fn with_config(
            api_key: impl Into<String>,
            model: crate::dcg::anthropic_client::ModelConfig,
        ) -> Self {
            Self {
                api_key: api_key.into(),
                model,
            }
        }

        /// From `$ANTHROPIC_API_KEY`, defaulting to a fast model. `None` if the key is unset.
        pub fn from_env() -> Option<Self> {
            Self::from_env_with(Default::default())
        }

        /// From `$ANTHROPIC_API_KEY` with an explicit [`ModelConfig`]. The formalization service
        /// threads one config to every proposer in a run, so a draw's recorded model is the run's,
        /// not a per-seam default (D71 §7.1 / §9).
        pub fn from_env_with(cfg: crate::dcg::anthropic_client::ModelConfig) -> Option<Self> {
            std::env::var("ANTHROPIC_API_KEY")
                .ok()
                .filter(|k| !k.is_empty())
                .map(|k| Self::with_config(k, cfg.clone()))
        }

        fn ask(&self, instructions: &str) -> Option<AbbrevReply> {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .ok()?;
            match rt.block_on(crate::dcg::anthropic_client::anthropic_structured::<
                AbbrevReply,
            >(&self.api_key, &self.model, instructions))
            {
                Ok(r) => Some(r),
                Err(e) => {
                    eprintln!("anthropic abbreviation-proposer error: {e}");
                    None
                }
            }
        }
    }

    impl AbbreviationProposer for AnthropicAbbreviationProposer {
        fn propose(&self, text: &str) -> Vec<AbbrDef> {
            let prompt = format!(
                "Find every abbreviation/acronym DEFINITION in the text below — each place a short \
                 form is introduced as standing for a longer form, INCLUDING non-parenthetical \
                 introductions (e.g. \"X stands for …\", \"we refer to … as X\", \"…, abbreviated X\"). \
                 Return `definitions`: for each, the `short_form` exactly as written and the \
                 `long_form` it stands for. Do NOT invent abbreviations that are not defined in the \
                 text; return an empty list if there are none.\n\nText:\n{text}"
            );
            let Some(reply) = self.ask(&prompt) else {
                return Vec::new();
            };
            reply
                .definitions
                .into_iter()
                .map(|p| AbbrDef {
                    short_form: p.short_form.trim().to_string(),
                    // The proposer returns the full long form directly, so the grounding context IS
                    // the long form (no widening needed, unlike the Schwartz-Hearst minimal form).
                    context: p.long_form.trim().to_string(),
                    long_form: p.long_form.trim().to_string(),
                })
                .collect()
        }
    }
}

#[cfg(feature = "use-llm")]
pub use anthropic::AnthropicAbbreviationProposer;

/// Is `surface` a gap the PIPELINE could not resolve?
///
/// This replaced `entries_for_form(base, s).is_empty()` in every source, and the difference is not
/// cosmetic. A raw surface lookup does not see what the pipeline resolves by LEMMATISATION, so it
/// reports `nucleotides`, `cells`, `patients` and `males` as absent while `nucleotide`, `cell`,
/// `patient` and `male` are all in the lexicon. The fallback, being total, then minted opaque
/// individuals for 243 ordinary English words — common nouns, bare numerals and numeric ranges.
///
/// `oov` is the PARSER's answer — [`Parser::unknown_words`](super::parse::Parser::unknown_words)
/// over the document's units, which is the one definition of the missing-lexeme signal and the one
/// the encoder reads. Re-deriving it was the same mistake as re-deriving the tokenizer: the
/// pipeline knows, and a second opinion drifts. `augment_lexicon_backed`'s own `missing_oov` is a
/// pre-pass residual, not that answer — it never flagged `Asn373`, `Cas9`, `Glu378`, `I380T`,
/// `CHRPOS` or `Gaudelli` though all are in the XIAP page (D102 decision 7).
fn is_pipeline_gap(oov: &BTreeSet<String>, surface: &str) -> bool {
    oov.contains(surface) || oov.contains(&surface.to_lowercase())
}

// ── Stage E: notation recognition — the FIFTH extraction source (D101 §step 2) ────
//
// `Ile380Thr` blocked 20 units of the XIAP report and recurs 29 times, and the apposition source
// never offered it: an interior capital is not Title-case, `p.Ile380Thr` does not begin uppercase,
// and the document never puts a noun head in front of either (`an`, `for`, `of`, `than`, a table
// pipe, or a verb). Recurrence was never consulted — candidacy failed first — so no threshold
// change could have reached it. Loosening the shape to admit it would also admit `mRNA` and
// `HeLa`, which that rule exists to reject.
//
// A notation is a different kind of evidence. `eigenius_notation::recognize` reads published
// grammars, so there is nothing to tune and nothing to guard.
//
// WHAT A RECOGNISED TOKEN BECOMES, in two tiers, because `variant:Allele` is identified by its
// reference ACCESSION ("one change on two references is two alleles, related by congruence, not
// identity" — variant.esl):
//
//   1. The accession is IN the token (`NM_001167.4:c.1141C>T`) → a `variant:Allele` with complete,
//      true identity, carrying start/end/ref_state/alt/hgvs as typed fields.
//   2. The accession is absent (`Ile380Thr`, 25 of this document's 29 distinct changes) → a
//      doc-local `lexicon:Entity` individual that closes the gap LEXICALLY, with the parse recorded
//      on it. No allele is minted, because the accession would have to be invented, and the
//      document names FIVE protein references (P98170 plus four orthologues). Binding one is a
//      judgement with a warrant — `justification:Declared` — and that belongs to the encoding
//      step, which has the document's context. A glossary closes gaps; it does not make claims.
//
// Either way the parse is on the resource, never in the name: `ni_ile380thr` as an opaque string
// would put the meaning back where the ad-hoc-predicate failure puts it.

/// Is the `variant` layer on this chain? It is NOT in `BOOTSTRAP_CHAIN` — it loads above the tip,
/// after `lexicon` (its classes subclass `lexicon:Entity`) — so the glossary must detect it and
/// degrade to tier 2 for everything rather than emit classes the chain cannot resolve.
fn variant_layer_present(base: &Arc<Layer>) -> bool {
    Iri::parse("urn:eigenius:variant:Allele")
        .ok()
        .and_then(|i| base.resolve(&i))
        .is_some()
}

/// The tokens of `document` **as the parser will tokenize it** —
/// [`preprocess::tokenize`](super::preprocess::tokenize) over
/// [`ProseUnits::load`](super::quantity::ProseUnits::load), **per unit**, which is the construction
/// `Parser::tokenize` runs under `Parser::unknown_words`.
///
/// This replaced three hand-written tokenizers, and the reason is the whole point of the seam: a
/// glossary source must mint an entry under the surface the parser will LATER ASK THE LEXICON FOR.
/// Guessing at that failed four times in one sitting — a recognised `Thr369–Asn373` left `Asn373`
/// OOV, a recognised `chrX:123,900,532` left `chrX:123` OOV, and a code-marked
/// `fields=dbnsfp.gerp` left `dbnsfp.gerp` OOV twice over. Each time the patch was one more
/// punctuation class, which is a Band-Aid on a defect whose fix is to stop having a second
/// tokenizer.
///
/// The parser's lexer already decides the two cases I had reimplemented, and three I had not: an
/// en-dash JOINS a range conditionally (`joins_range`), a comma inside `123,900,532` groups digits
/// rather than separating (`groups_digits`), and brackets and appositives are resolved before
/// tokens are formed.
///
/// That last one is why the GRANULARITY is the unit and not the joined page: bracket resolution
/// runs over whatever string it is handed, so joining changes which parentheticals are balanced.
/// [`SegmentedDocument`] has the measurement.
fn parser_tokens(base: &Arc<Layer>, document: &SegmentedDocument) -> Vec<String> {
    let prose = super::quantity::ProseUnits::load(base);
    document
        .units()
        .iter()
        .flat_map(|unit| super::preprocess::tokenize(unit, &prose))
        .map(|t| t.surface().to_string())
        .filter(|s| !s.trim().is_empty())
        .collect()
}

/// The document a glossary source reads: the **units the parser will parse**, and the text they
/// were segmented from.
///
/// Both, because a source needs both and the two must not be derived independently. A source has to
/// mint its entry under the surface the parser later asks the lexicon for, and the parser tokenizes
/// ONE UNIT at a time ([`Parser::tokenize`](super::parse::Parser::tokenize), under
/// [`Parser::unknown_words`](super::parse::Parser::unknown_words)).
///
/// Tokenizing the joined page instead is not a near-miss. The lexer resolves parentheticals before
/// tokens are formed, so a parenthetical that OPENS in one unit and CLOSES in a later one is
/// balanced only in the join: joining strips a span no unit strips, and every surface inside it
/// vanishes from the stream. And the pairing shifts both ways: joining also leaves a unit-internal
/// parenthetical unstripped, manufacturing surfaces no unit forms.
///
/// Measured on the XIAP certification log — one unit per line, with parentheses that cross line
/// breaks — tokenizing the join forms 1548 distinct surfaces against the 325 units' 2148: the join
/// DELETES 613 and MANUFACTURES 13. `unknown_words` per unit reported 526 missing surfaces where a
/// page-level sweep reported 375, and the 151 the page-level stream never formed included every
/// surface the parse then returned as `missing-lexeme`: `Asn373`, `Thr369`, `Val376Ala`, `Cas9`.
/// A source enumerating the page-level stream cannot close a gap it never sees, and `SpCas9` — one
/// of the manufactured 13 — got an entry under a surface the parser never asks about.
///
/// The text is kept as given, not rejoined from the units: a rejoin has to pick a separator, and
/// the predicates that read running text — a sentence-initial capital ([`capital_is_positional`]),
/// a possessive, a markup span ([`code_spans`]) — would then be reading a document the author did
/// not write.
pub struct SegmentedDocument<'a> {
    text: &'a str,
    units: Vec<String>,
}

impl<'a> SegmentedDocument<'a> {
    /// `text` as the author wrote it, `units` as the document model segmented it (D102 decision 1:
    /// the document model segments, the pipeline does not re-segment).
    pub fn new(text: &'a str, units: Vec<String>) -> Self {
        Self { text, units }
    }

    /// For a document that arrives unsegmented — segment it with the kernel's own
    /// [`segment_sentences`](super::segment::segment_sentences), the same one the parser's document
    /// context uses.
    pub fn from_sentences(text: &'a str) -> Self {
        Self::new(text, super::segment::segment_sentences(text))
    }

    /// The running text, for the predicates that read position, repetition or markup.
    pub fn text(&self) -> &'a str {
        self.text
    }

    /// The units, for everything that tokenizes.
    pub fn units(&self) -> &[String] {
        &self.units
    }
}

/// **Notation augmentation** — recognize published notations in `document`
/// ([`eigenius_notation::recognize`]) and emit each as a doc-local individual with a `cat_np`
/// proper-noun alias, so a unit carrying `Ile380Thr` reaches the grammar instead of returning
/// `missing-lexeme` before it is parsed.
///
/// Tiered as the module comment above describes: a token carrying its reference accession becomes a
/// `variant:Allele`; everything else closes the gap lexically with its parse recorded. Falls back to
/// tier 2 for all tokens when the `variant` layer is absent from `base`.
pub fn notation_augmentation(
    base: &Arc<Layer>,
    document: &SegmentedDocument,
    oov: &BTreeSet<String>,
) -> LexiconAugmentation {
    use eigenius_notation::{recognize, Notation};

    let Ok(entry_class) = Iri::parse("urn:eigenius:lexicon:LexicalEntry") else {
        return LexiconAugmentation::default();
    };
    let Some(entity) = Iri::parse("urn:eigenius:lexicon:Entity").ok() else {
        return LexiconAugmentation::default();
    };
    let has_variant = variant_layer_present(base);
    let p = |s: &str| Iri::parse(s).expect("valid well-known iri");

    let mut added = Vec::new();
    let mut supporting = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();

    for tok in parser_tokens(base, document) {
        let tok = tok.as_str();
        let Some(n) = recognize(tok) else { continue };
        let key = slug(tok);
        if key.is_empty() || !seen.insert(key.clone()) {
            continue;
        }
        // OOV ONLY, and this guard is what makes that claim true rather than asserted. The
        // published UniProt accession pattern also admits gene symbols shaped `P2RY12`, and the
        // mitigation for that is precisely this: a surface the committed lexicon already supplies
        // is left alone, so a known gene symbol never reaches the recognizer's verdict. It is also
        // the "add, not shadow" rule the other sources follow — a second entry for a form the
        // lexicon has is a duplicate, not a closure.
        if !is_pipeline_gap(oov, tok) {
            continue;
        }
        let Ok(ni_iri) = Iri::parse(&format!("urn:eigenius:doc:ni_{key}")) else {
            continue;
        };

        // Tier 1 needs the accession the notation itself states. `recognize` returns the parse, not
        // the qualifier, so the token is re-read for one: `<accession>:<c|g|p|n|m>.<change>`.
        let qualified = tok
            .split_once(':')
            .filter(|(acc, rest)| {
                !acc.is_empty()
                    && rest.len() > 2
                    && rest.as_bytes()[1] == b'.'
                    && matches!(rest.as_bytes()[0], b'c' | b'g' | b'p' | b'n' | b'm')
            })
            .map(|(acc, _)| acc.to_string());

        let mut ni = Resource::new(ni_iri.clone());
        let (class, note) = match (&n, has_variant, &qualified) {
            (Notation::ProteinChange(c), true, Some(acc)) => {
                ni.set(
                    p("urn:eigenius:variant:reference"),
                    Value::String(acc.clone()),
                );
                ni.set(
                    p("urn:eigenius:variant:start"),
                    Value::Integer(c.start as i64),
                );
                ni.set(p("urn:eigenius:variant:end"), Value::Integer(c.end as i64));
                ni.set(p("urn:eigenius:variant:alt"), Value::String(c.alt.clone()));
                if let Some(r) = &c.ref_state {
                    ni.set(
                        p("urn:eigenius:variant:ref_state"),
                        Value::String(r.clone()),
                    );
                }
                ni.set(
                    p("urn:eigenius:variant:hgvs"),
                    Value::String(tok.to_string()),
                );
                (
                    "urn:eigenius:variant:ProteinAllele",
                    "a protein allele, reference stated by the notation",
                )
            }
            (Notation::CodingChange(c), true, Some(acc)) => {
                ni.set(
                    p("urn:eigenius:variant:reference"),
                    Value::String(acc.clone()),
                );
                ni.set(
                    p("urn:eigenius:variant:start"),
                    Value::Integer(c.start as i64),
                );
                ni.set(p("urn:eigenius:variant:end"), Value::Integer(c.end as i64));
                ni.set(p("urn:eigenius:variant:alt"), Value::String(c.alt.clone()));
                if let Some(r) = &c.ref_state {
                    ni.set(
                        p("urn:eigenius:variant:ref_state"),
                        Value::String(r.clone()),
                    );
                }
                ni.set(
                    p("urn:eigenius:variant:hgvs"),
                    Value::String(tok.to_string()),
                );
                (
                    "urn:eigenius:variant:NucleotideAllele",
                    "a nucleotide allele, reference stated by the notation",
                )
            }
            (Notation::ResiduePosition { residue, position }, true, Some(acc)) => {
                ni.set(
                    p("urn:eigenius:variant:reference"),
                    Value::String(acc.clone()),
                );
                ni.set(
                    p("urn:eigenius:variant:start"),
                    Value::Integer(*position as i64),
                );
                ni.set(
                    p("urn:eigenius:variant:end"),
                    Value::Integer(*position as i64),
                );
                ni.set(
                    p("urn:eigenius:variant:ref_state"),
                    Value::String(residue.clone()),
                );
                (
                    "urn:eigenius:variant:Location",
                    "a location, reference stated by the notation",
                )
            }
            (
                Notation::ResidueRange {
                    start_residue,
                    start,
                    end,
                    ..
                },
                true,
                Some(acc),
            ) => {
                ni.set(
                    p("urn:eigenius:variant:reference"),
                    Value::String(acc.clone()),
                );
                ni.set(
                    p("urn:eigenius:variant:start"),
                    Value::Integer(*start as i64),
                );
                ni.set(p("urn:eigenius:variant:end"), Value::Integer(*end as i64));
                ni.set(
                    p("urn:eigenius:variant:ref_state"),
                    Value::String(start_residue.clone()),
                );
                (
                    "urn:eigenius:variant:Location",
                    "an interval, reference stated by the notation",
                )
            }
            // Tier 2: the parse is certain, the accession is not. Recorded, not typed as an allele.
            _ => (entity.as_str(), describe(&n)),
        };
        let Ok(class_iri) = Iri::parse(class) else {
            continue;
        };
        ni.set(p(wk::IS_A), Value::Array(vec![Value::iri(&class_iri)]));
        ni.set(
            p(wk::DESCRIPTION),
            Value::String(format!(
                "Doc-local individual, notation recognized (D101): {tok:?} — {note}."
            )),
        );

        let mut b = LayerBuilder::new("notation-emit", Some(Arc::clone(base)));
        if b.add_resource(ni.clone()).is_err() {
            continue;
        }
        let tmp = Arc::new(b.build(LayerStorage::in_memory()));
        let binding = AbbreviationBinding {
            abbr: tok,
            long_form: tok,
            concept_iri: ni_iri.as_str(),
            doc_ns: "urn:eigenius:doc",
        };
        let Some(rs) = abbreviation_resources(&tmp, &binding) else {
            continue;
        };
        let (entries, extra): (Vec<Resource>, Vec<Resource>) =
            rs.into_iter().partition(|r| r.is_instance_of(&entry_class));
        if entries.is_empty() {
            continue;
        }
        supporting.push(ni);
        supporting.extend(extra);
        for proposed in entries {
            added.push(LexicalBinding {
                proposed,
                provenance: Provenance {
                    surface: tok.to_string(),
                    long_form: None,
                    context: tok.to_string(),
                    method: ResolutionMethod::NotationRecognized,
                    grounded_to: None,
                    confidence: None,
                },
            });
        }
    }

    LexiconAugmentation {
        added,
        supporting,
        missing_oov: Vec::new(),
    }
}

/// What the recognised notation is, for the individual's description — the parse in words, so the
/// resource says what it is without the IRI having to carry it.
fn describe(n: &eigenius_notation::Notation) -> &'static str {
    use eigenius_notation::Notation as N;
    match n {
        N::ProteinChange(_) => "a protein change; its reference accession is not in the notation",
        N::CodingChange(_) => "a coding change; its reference accession is not in the notation",
        N::ResiduePosition { .. } => {
            "a residue and position; its reference accession is not in the notation"
        }
        N::CodingPosition { .. } => {
            "a coding position; its reference accession is not in the notation"
        }
        N::ResidueRange { .. } => {
            "an interval between two residue positions; its reference accession is not in the \
             notation"
        }
        N::UniProt(_) => "a UniProt accession",
        N::PdbEntry(_) => "a Protein Data Bank entry",
        N::DbSnp(_) => "a dbSNP reference SNP",
        N::ClinVar(_) => "a ClinVar variation record",
        N::SequenceRecord(_) => "an Ensembl or RefSeq sequence record",
        N::GenomicCoordinate(_) => "a genomic coordinate",
        N::IsoDate(_) => "an ISO 8601 date",
        N::CitationLocus(_) => "a journal citation's year and volume",
        N::WebLocator(_) => "a web address or a component of one",
        N::PrefixedId(_) => "a curated-database identifier",
        N::Version(_) => "a software version",
    }
}

// ── Stage F: recurrent OOV names — the SIXTH extraction source ───────────────────
//
// After notation, the units still blocked are blocked by PRODUCT NAMES: `gnomAD` 22 units, `ABE9`
// 11, `SIFT4G` 6, `AlphaFold` / `AlphaMissense` / `ClinPred` / `ABE8e` 5 each. None is a notation —
// there is no grammar to read — and none reaches apposition, which needs a common-noun head in
// front and a Title-case shape neither `gnomAD` nor `ABE9` has.
//
// The signal is orthography plus repetition, which apposition explicitly rejects as too weak:
// "in a 7.6M-entry lexicon almost every surface has *some* noun sense, so `is a common noun` does
// not discriminate". That objection does not reach HERE, because this source only ever sees
// surfaces the lexicon has NO sense for. The OOV gate is what makes the weak signal admissible,
// and it is why this is a separate source with its own provenance rather than a loosened
// apposition rule.

/// Is `t`'s capital POSITIONAL rather than nominal — a sentence-initial word the document also
/// writes in lower case?
///
/// `Your` was minted as a named individual: it carries a capital and recurs, because the report
/// addresses its reader ("Your message of 12 September…"). The closed-class guard did not catch
/// it — the kernel's `DETERMINERS` holds quantifiers only, with no possessives or articles — and
/// widening that set would be treating the symptom. The signal that does catch it is that the
/// DOCUMENT ITSELF writes `your` in lower case ten times, so the capital came from a sentence
/// boundary.
///
/// Restricted to STRICTLY Title-case surfaces, which is what makes it safe: `gnomAD` and
/// `AlphaFold` carry interior capitals and `UBA` is all caps, so none is reached; `Tse` is
/// Title-case but never appears lowercase, so it survives.
fn capital_is_positional(t: &str, document: &str) -> bool {
    let mut cs = t.chars();
    let Some(first) = cs.next() else { return false };
    if !first.is_uppercase() || cs.any(|c| c.is_uppercase()) {
        return false;
    }
    let lower = first.to_lowercase().collect::<String>() + &t[first.len_utf8()..];
    document
        .split_whitespace()
        .any(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '\'') == lower)
}

/// Does `t` look like a NAME the document keeps using — a capital somewhere, letters and digits
/// only, and nothing that belongs to another source?
fn is_oov_name(t: &str) -> bool {
    let core = t.trim_end_matches("'s").trim_end_matches("\u{2019}s");
    // A function word in capitals is still a function word. `AND` was minted as a named
    // individual: repetition and a capital are not enough, and the closed-class layer already
    // owns the answer (case-insensitive, whole-surface).
    if super::closed_class::is_closed_class_surface(core) {
        return false;
    }
    core.len() >= 2
        && core.starts_with(|c: char| c.is_ascii_alphabetic())
        && core.chars().any(|c| c.is_ascii_uppercase())
        && core
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-'))
        // A notation is the notation source's to claim, not this one's.
        && eigenius_notation::recognize(core).is_none()
}

/// **Recurrent-OOV-name augmentation** — the sixth source. A surface the lexicon cannot supply,
/// carrying a capital and occurring at least `MIN_OCCURRENCES` times, becomes a doc-local named
/// individual with a `cat_np` alias. A possessive (`gnomAD's`) is emitted as a second alias of the
/// SAME individual, not as an entity of its own.
pub fn oov_name_augmentation(
    base: &Arc<Layer>,
    document: &SegmentedDocument,
    oov: &BTreeSet<String>,
) -> LexiconAugmentation {
    /// Repetition is the whole precision guard, so one mention is not a name here.
    const MIN_OCCURRENCES: usize = 2;

    let Ok(entry_class) = Iri::parse("urn:eigenius:lexicon:LexicalEntry") else {
        return LexiconAugmentation::default();
    };
    let Some(entity) = Iri::parse("urn:eigenius:lexicon:Entity").ok() else {
        return LexiconAugmentation::default();
    };

    let owned = parser_tokens(base, document);
    let toks: Vec<&str> = owned.iter().map(String::as_str).collect();
    let mut freq: std::collections::BTreeMap<&str, usize> = Default::default();
    for t in &toks {
        *freq.entry(*t).or_default() += 1;
    }

    let mut added = Vec::new();
    let mut supporting = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();

    for t in &toks {
        let t = *t;
        if !is_oov_name(t) || freq.get(t).copied().unwrap_or(0) < MIN_OCCURRENCES {
            continue;
        }
        // A capital from a sentence boundary is not a name.
        if capital_is_positional(t, document.text()) {
            continue;
        }
        let core = t.trim_end_matches("'s").trim_end_matches("\u{2019}s");
        let key = slug(core);
        if key.is_empty() || !seen.insert(key.clone()) {
            continue;
        }
        if !is_pipeline_gap(oov, core) {
            continue;
        }
        let Ok(ni_iri) = Iri::parse(&format!("urn:eigenius:doc:ni_{key}")) else {
            continue;
        };
        let p = |s: &str| Iri::parse(s).expect("valid well-known iri");
        let mut ni = Resource::new(ni_iri.clone());
        ni.set(p(wk::IS_A), Value::Array(vec![Value::iri(&entity)]));
        ni.set(
            p(wk::DESCRIPTION),
            Value::String(format!(
                "Doc-local named individual (recurrent OOV name): {core:?}, used {} times and \
                 absent from the lexicon.",
                freq.get(t).copied().unwrap_or(0)
            )),
        );
        let mut b = LayerBuilder::new("oov-name-emit", Some(Arc::clone(base)));
        if b.add_resource(ni.clone()).is_err() {
            continue;
        }
        let tmp = Arc::new(b.build(LayerStorage::in_memory()));

        // The bare name, and the possessive when the document writes one — two aliases, ONE
        // individual: `gnomAD's` is a form of gnomAD, not a second database.
        let mut surfaces = vec![core.to_string()];
        for suffix in ["'s", "\u{2019}s"] {
            let poss = format!("{core}{suffix}");
            if document.text().contains(&poss) {
                surfaces.push(poss);
            }
        }
        let mut minted = false;
        for surface in surfaces {
            let binding = AbbreviationBinding {
                abbr: &surface,
                long_form: &surface,
                concept_iri: ni_iri.as_str(),
                doc_ns: "urn:eigenius:doc",
            };
            let Some(rs) = abbreviation_resources(&tmp, &binding) else {
                continue;
            };
            let (entries, extra): (Vec<Resource>, Vec<Resource>) =
                rs.into_iter().partition(|r| r.is_instance_of(&entry_class));
            if entries.is_empty() {
                continue;
            }
            minted = true;
            supporting.extend(extra);
            for proposed in entries {
                added.push(LexicalBinding {
                    proposed,
                    provenance: Provenance {
                        surface: surface.clone(),
                        long_form: None,
                        context: core.to_string(),
                        method: ResolutionMethod::RecurrentOovName,
                        grounded_to: None,
                        confidence: None,
                    },
                });
            }
        }
        if minted {
            supporting.push(ni);
        }
    }

    LexiconAugmentation {
        added,
        supporting,
        missing_oov: Vec::new(),
    }
}

// ── The gap stream (D62 §9) ──────────────────────────────────────────────────
//
// `enc:LexicalGap` has been declared since D62 and had NO WRITER: the class, its three
// dispositions and all four properties existed, and the only mention of it in the Rust was a
// bootstrap comment listing the class names. So a run's lexical closure left no record — the
// artifact could not say that `gnomAD` was a doc-local individual injected by the recurrent-name
// source rather than a lexicon concept, which is exactly the provenance a reviewer needs before
// trusting a claim built on it. D62 §9 calls the gap stream "a first-class coverage signal"; it
// was a signal nothing emitted.
//
// `ResolutionMethod` cannot ride along machine-readably: it lives on the PROPOSAL by design
// ("carried on the proposal, not on the committed entry"), and the encoding ontology has no
// property for it. It goes in `core:description` here, and a queryable property is the one
// ontology addition this would want — deliberately not taken, because it costs a reseed.

/// **The gap stream** — one `enc:LexicalGap` per surface an augmentation touched, with how it was
/// disposed: `gap_bound` where an existing concept was found, `gap_injected` where an entry was
/// minted, `gap_unresolvable` for what survived every source.
///
/// `enc:gap_unit` is left unset: an augmentation is built per DOCUMENT, so the unit a gap blocked
/// is not known at this seam. It is `recommends`, not `requires`, and inventing one would be worse
/// than omitting it.
///
/// NOT STANDALONE: `enc:bound_entry` points at the minted `lexicon:LexicalEntry`, so these records
/// must be committed alongside the augmentation's own entries and supporting individuals. On their
/// own they fail validation with `UnresolvedClassReference`, which is the reference working.
pub fn lexical_gap_resources(aug: &LexiconAugmentation, doc_ns: &str) -> Vec<Resource> {
    let p = |s: &str| Iri::parse(s).expect("valid well-known iri");
    let mut out = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();

    let mut emit = |surface: &str, disposition: &str, entry: Option<&Iri>, note: String| {
        let key = slug(surface);
        if key.is_empty() || !seen.insert(format!("{disposition}:{key}")) {
            return;
        }
        let Ok(iri) = Iri::parse(&format!("{doc_ns}:gap_{key}")) else {
            return;
        };
        let Ok(disp) = Iri::parse(disposition) else {
            return;
        };
        let mut r = Resource::new(iri);
        r.set(
            p(wk::IS_A),
            Value::Array(vec![Value::iri(&p("urn:eigenius:encoding:LexicalGap"))]),
        );
        r.set(
            p("urn:eigenius:encoding:gap_token"),
            Value::String(surface.to_string()),
        );
        r.set(
            p("urn:eigenius:encoding:gap_disposition"),
            Value::iri(&disp),
        );
        if let Some(e) = entry {
            r.set(p("urn:eigenius:encoding:bound_entry"), Value::iri(e));
        }
        r.set(p(wk::DESCRIPTION), Value::String(note));
        out.push(r);
    };

    for b in &aug.added {
        // Grounded to a concept the chain already had, or an entry minted for this document? That
        // is the bound/injected distinction, and it is the one a reader needs.
        let bound = b.provenance.grounded_to.is_some();
        let entry = b.proposed.id().cloned();
        emit(
            &b.provenance.surface,
            if bound {
                "urn:eigenius:encoding:gap_bound"
            } else {
                "urn:eigenius:encoding:gap_injected"
            },
            entry.as_ref(),
            format!(
                "Resolved by {:?}{}.",
                b.provenance.method,
                b.provenance
                    .grounded_to
                    .as_ref()
                    .map(|g| format!(", grounded to {g}"))
                    .unwrap_or_default()
            ),
        );
    }
    for g in &aug.missing_oov {
        emit(
            &g.surface,
            "urn:eigenius:encoding:gap_unresolvable",
            None,
            format!(
                "No target found by {} method(s): {:?}.",
                g.tried.len(),
                g.tried
            ),
        );
    }
    out
}

// ── Stage G: inline code spans — the SEVENTH extraction source ───────────────
//
// The tail after notation and names looked like six unrelated pattern-matching jobs: IUPAC
// sequences, RFC 1123 hostnames, dotted API field paths, URLs with query strings, peptide
// sequences with interpuncts, construct names like `XIAP^ΔUBA`. Measured instead: 48 of the 113
// unresolvable tokens occur INSIDE AN INLINE CODE SPAN. The author already marked them, for the
// one reason they have in common — each is a literal string being mentioned, not a word being
// used.
//
// So this follows D96's rule ("a reference span is a reference because the markup says so; no rule
// has to guess") rather than six orthographic heuristics, and it covers the heterogeneous set
// uniformly because the AUTHOR's distinction is the right one.
//
// D101 recorded "0 code blocks" for this document and deferred a code kind on that basis. That
// measured FENCED blocks, of which there are indeed none — and missed 198 inline spans, a
// different element. The conclusion was drawn from the wrong measurement.

/// The contents of each inline code span (`` `…` ``) in `document`, in order.
fn code_spans(document: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = document;
    while let Some(open) = rest.find('`') {
        rest = &rest[open + 1..];
        match rest.find('`') {
            Some(close) => {
                let span = &rest[..close];
                if !span.trim().is_empty() {
                    out.push(span);
                }
                rest = &rest[close + 1..];
            }
            None => break,
        }
    }
    out
}

/// The byte range of each inline code span's CONTENT in `text` — [`code_spans`] with offsets, so a
/// token's own span can be tested for containment instead of its surface being matched anywhere.
pub(crate) fn code_span_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while let Some(open) = bytes[i..].iter().position(|b| *b == b'`') {
        let start = i + open + 1;
        match bytes[start..].iter().position(|b| *b == b'`') {
            Some(close) => {
                let end = start + close;
                if text[start..end].trim() != "" {
                    out.push(start..end);
                }
                i = end + 1;
            }
            None => break,
        }
        if i >= bytes.len() {
            break;
        }
    }
    out
}

/// Does `haystack` contain `tok` at token boundaries — not flanked by an identifier character?
///
/// A plain `contains` would let a span holding `gene_symbol` claim `gene`, and one holding `ENSE7`
/// claim `E7`. `_` counts as a flanker because a code span is where identifiers live: without it,
/// `gene_symbol` claims `gene` on the underscore.
fn contains_token(haystack: &str, tok: &str) -> bool {
    let flanker = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let mut from = 0usize;
    while let Some(off) = haystack[from..].find(tok) {
        let at = from + off;
        let before = haystack[..at].chars().next_back();
        let after = haystack[at + tok.len()..].chars().next();
        if !flanker(before) && !flanker(after) {
            return true;
        }
        from = at + tok.len().max(1);
        if from >= haystack.len() {
            break;
        }
    }
    false
}

/// **Code-span augmentation** — the seventh source. Every token the document marks as code gets a
/// doc-local literal individual and a `cat_np` alias, so a unit quoting `` `dbnsfp.aa.pos` ``
/// parses instead of returning `missing-lexeme`.
///
/// Markup, not pattern: the only judgement is the author's. A token already supplied by the
/// lexicon is left alone, and one a published notation claims is left to the notation source,
/// which records the parse rather than an opaque string.
///
/// **The markup is the gate; the surface is the parser's.** This enumerates
/// [`parser_tokens`] and claims a token when a code span contains it, rather than splitting the
/// span itself. Splitting it was a third re-derivation of the tokenizer — `split_whitespace` plus a
/// fixed trim set — and it minted the wrong strings: `gene(gene_symbol:` for a span the parser
/// tokenizes as `gene`, `gene_symbol`; `[CHRPOS]` for `CHRPOS`; and the whole of
/// `lookup/symbol/homo_sapiens/XIAP?expand=1` for `homo_sapiens`. Seven surfaces carried the
/// author's markup and still fell through to the unevidenced fallback.
pub fn code_span_augmentation(
    base: &Arc<Layer>,
    document: &SegmentedDocument,
    oov: &BTreeSet<String>,
) -> LexiconAugmentation {
    let Ok(entry_class) = Iri::parse("urn:eigenius:lexicon:LexicalEntry") else {
        return LexiconAugmentation::default();
    };
    let Some(entity) = Iri::parse("urn:eigenius:lexicon:Entity").ok() else {
        return LexiconAugmentation::default();
    };
    let p = |s: &str| Iri::parse(s).expect("valid well-known iri");

    let mut added = Vec::new();
    let mut supporting = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();

    let spans = code_spans(document.text());
    for owned in parser_tokens(base, document) {
        let tok = owned.as_str();
        if tok.chars().count() < 2 {
            continue;
        }
        // The author's markup, and nothing else: some code span holds this token, bounded so a
        // span containing `gene_symbol` does not also claim `gene`. The span that holds it is
        // the provenance context.
        let Some(span) = spans.iter().copied().find(|sp| contains_token(sp, tok)) else {
            continue;
        };
        // A notation carries STRUCTURE; an opaque literal does not. Leave it to the source
        // that can record the parse.
        if eigenius_notation::recognize(tok).is_some() {
            continue;
        }
        let key = slug(tok);
        if key.is_empty() || !seen.insert(key.clone()) {
            continue;
        }
        if !is_pipeline_gap(oov, tok) && span.trim() != tok {
            continue;
        }
        let Ok(ni_iri) = Iri::parse(&format!("urn:eigenius:doc:lit_{key}")) else {
            continue;
        };
        let mut ni = Resource::new(ni_iri.clone());
        ni.set(p(wk::IS_A), Value::Array(vec![Value::iri(&entity)]));
        ni.set(
            p(wk::DESCRIPTION),
            Value::String(format!(
                "Doc-local literal: the document marks {tok:?} as code, so it is a string \
                 mentioned rather than a word used."
            )),
        );
        let mut b = LayerBuilder::new("code-span-emit", Some(Arc::clone(base)));
        if b.add_resource(ni.clone()).is_err() {
            continue;
        }
        let tmp = Arc::new(b.build(LayerStorage::in_memory()));
        let binding = AbbreviationBinding {
            abbr: tok,
            long_form: tok,
            concept_iri: ni_iri.as_str(),
            doc_ns: "urn:eigenius:doc",
        };
        let Some(rs) = abbreviation_resources(&tmp, &binding) else {
            continue;
        };
        let (entries, extra): (Vec<Resource>, Vec<Resource>) =
            rs.into_iter().partition(|r| r.is_instance_of(&entry_class));
        if entries.is_empty() {
            continue;
        }
        supporting.push(ni);
        supporting.extend(extra);
        for proposed in entries {
            added.push(LexicalBinding {
                proposed,
                provenance: Provenance {
                    surface: tok.to_string(),
                    long_form: None,
                    context: span.to_string(),
                    method: ResolutionMethod::MarkedAsCode,
                    grounded_to: None,
                    confidence: None,
                },
            });
        }
    }

    LexiconAugmentation {
        added,
        supporting,
        missing_oov: Vec::new(),
    }
}

// ── Stage H: derivation from an attested base — the EIGHTH source ────────────
//
// The words the lexicon simply lacks (`disanalogy`, `overread`, `pulldown`, `dimerisation`) are
// what `ResolutionMethod::LlmSynthesized` was declared for — and that arm has exactly one
// reference in the codebase, its own enum variant. Nothing produces it.
//
// Some of them need no LLM. A productive affix over an ATTESTED base is deterministic, and it is
// more trustworthy than a synthesis because the base is in the lexicon and the affix's
// contribution is stated rather than guessed. Verified against WordNet before building this:
// analogy ✓, read ✓, pull ✓, dimer ✓. What has no base — `paywalled`, `phred` — is left for the
// LLM arm, honestly unresolved rather than invented here.
//
// This does NOT give the derived word its base's meaning. It grounds the surface to the base
// CONCEPT so the parse proceeds, and records the affix in the description. `disanalogy` is not
// `analogy`; claiming so would be the error the whole pipeline exists to avoid. A later step that
// needs the negation can read the affix off the record.

/// The productive affixes worth trying, longest first so `-isation` beats `-ation`. Each is a
/// (affix, is_prefix) pair with the gloss recorded on the minted entry.
/// SUFFIXES ONLY, and that is the finding rather than a simplification.
///
/// The first version carried prefixes too, and on this document they produced `disanalogy` and
/// `overread` correctly — then `resources` as `re` + `sources`, which is the PLURAL of `resource`
/// and not a derivation at all. Probing the prefix set against WordNet showed the problem is
/// general, not a slip: `discuss` → `cuss`, `research` → `search`, `remove` → `move`,
/// `report` → `port` and `nonsense` → `sense` all have attested stems under a stripped prefix.
/// None fired here only because those words are themselves in the lexicon, so the OOV gate skipped
/// them — the rule was safe by luck, and one document with any of them OOV would mis-ground it.
///
/// Nothing deterministic separates `dis` + `analogy` from `dis` + `cuss`: both have a free stem,
/// and only meaning tells them apart. So prefixes are not a deterministic rule, and the two they
/// got right belong to the `LlmSynthesized` arm at lowest trust — honestly uncertain rather than
/// quietly wrong. A suffix over an attested base is different: a word ending `-isation` whose stem
/// is attested IS that derivation, and a particle verb is a closed construction.
const AFFIXES: &[(&str, bool, &str)] = &[
    (
        "isation",
        false,
        "the process named by the base, British spelling",
    ),
    ("ization", false, "the process named by the base"),
    ("down", false, "a particle verb built on the base"),
    ("up", false, "a particle verb built on the base"),
];

/// Is `token` merely an INFLECTION of `stem` — plural, past or progressive — rather than a
/// derivation? `resources` is `resource` + plural, and reading it as `re` + `sources` is the
/// defect that exposed the prefix problem.
fn is_mere_inflection(token: &str, stem: &str) -> bool {
    ["s", "es", "ed", "ing"]
        .iter()
        .any(|sfx| token.strip_suffix(sfx).is_some_and(|t| t == stem))
}

/// One affix over an ATTESTED base, as `(stem, affix, gloss)` — or `None` when no affix applies or
/// the stem is not attested.
///
/// `base_known` is INJECTED, following [`extract_named_entities_with`]: "the logic is
/// unit-testable with a closure", and the layer-backed predicate lives in its caller. That matters
/// here because the bootstrap chain carries no lexical FORMS at all — they arrive with the
/// WordNet/UMLS import — so the rule is untestable against a layer without a served snapshot.
///
/// Only one affix is stripped, and only when the stem is attested: no chains, no invented bases.
pub fn derive_with(
    token: &str,
    base_known: impl Fn(&str) -> bool,
) -> Option<(String, &'static str, &'static str)> {
    if token.len() < 5 || !token.chars().all(|c| c.is_ascii_lowercase()) {
        return None;
    }
    AFFIXES.iter().find_map(|(affix, prefix, gloss)| {
        let stem = if *prefix {
            token.strip_prefix(affix)?
        } else {
            token.strip_suffix(affix)?
        };
        (stem.len() >= 3 && !is_mere_inflection(token, stem) && base_known(stem))
            .then(|| (stem.to_string(), *affix, *gloss))
    })
}

/// **Derivational augmentation** — the eighth source. An OOV surface that is a productive affix
/// over a base the lexicon DOES supply is grounded to that base's concept, with the affix recorded.
///
/// Only one affix is stripped, and the base must be attested: no chains, no invented bases.
pub fn derivation_augmentation(
    base: &Arc<Layer>,
    document: &SegmentedDocument,
    oov: &BTreeSet<String>,
) -> LexiconAugmentation {
    let Ok(entry_class) = Iri::parse("urn:eigenius:lexicon:LexicalEntry") else {
        return LexiconAugmentation::default();
    };
    let mut added = Vec::new();
    let mut supporting = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();

    for tok in parser_tokens(base, document) {
        let tok = tok.as_str();
        // Lowercase words only (enforced in `derive_with`): a capitalised OOV surface is a NAME,
        // which the sixth source owns.
        if !seen.insert(tok.to_string()) {
            continue;
        }
        if !is_pipeline_gap(oov, tok) {
            continue;
        }
        let Some((stem, affix, gloss)) =
            derive_with(tok, |stem| !entries_for_form(base, stem).is_empty())
        else {
            continue;
        };
        // Ground to the base's concept — the surface parses; it does NOT inherit the base's sense.
        let Some(concept) = common_noun_concept(base, &stem)
            .or_else(|| Iri::parse("urn:eigenius:lexicon:Entity").ok())
        else {
            continue;
        };
        let binding = AbbreviationBinding {
            abbr: tok,
            long_form: tok,
            concept_iri: concept.as_str(),
            doc_ns: "urn:eigenius:doc",
        };
        let Some(rs) = abbreviation_resources(base, &binding) else {
            continue;
        };
        let (entries, extra): (Vec<Resource>, Vec<Resource>) =
            rs.into_iter().partition(|r| r.is_instance_of(&entry_class));
        if entries.is_empty() {
            continue;
        }
        supporting.extend(extra);
        for proposed in entries {
            added.push(LexicalBinding {
                proposed,
                provenance: Provenance {
                    surface: tok.to_string(),
                    long_form: Some(format!("{stem} + {affix}: {gloss}")),
                    context: stem.clone(),
                    method: ResolutionMethod::DerivedFromBase,
                    grounded_to: Some(concept.clone()),
                    confidence: None,
                },
            });
        }
    }

    LexiconAugmentation {
        added,
        supporting,
        missing_oov: Vec::new(),
    }
}

// ── Stage I: hyphenated compounds of known parts — the NINTH source ──────────
//
// The parser's lexer deliberately does NOT treat an ASCII hyphen as a separator (`is_separator`
// covers em-dash, en-dash, figure dash and slash), because `wild-type` and `PolyPhen-2` are single
// lexical items. So `missense-bystander` arrives whole and unknown while both parts are attested.
//
// Splitting hyphens in the tokenizer would close these and break the items the rule exists to
// protect. Minting an entry for the whole compound closes them without touching that decision, and
// the parts being attested is what makes it deterministic rather than a guess.
//
// This does NOT compose the parts' meanings. It grounds the surface on the HEAD part — the last,
// in English — and records the whole. `missense-bystander` is a kind of bystander; claiming it
// means exactly `bystander` would be wrong, and the record says which part carried the grounding.

/// **Compound augmentation** — the ninth source. A hyphenated OOV surface whose parts are all
/// supplied by the lexicon is grounded on its head part, with the full form recorded.
pub fn compound_augmentation(
    base: &Arc<Layer>,
    document: &SegmentedDocument,
    oov: &BTreeSet<String>,
) -> LexiconAugmentation {
    let Ok(entry_class) = Iri::parse("urn:eigenius:lexicon:LexicalEntry") else {
        return LexiconAugmentation::default();
    };
    let mut added = Vec::new();
    let mut supporting = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();

    for tok in parser_tokens(base, document) {
        let tok = tok.as_str();
        if !tok.contains('-') || !tok.is_ascii() || !seen.insert(tok.to_string()) {
            continue;
        }
        if !is_pipeline_gap(oov, tok) {
            continue;
        }
        let parts: Vec<&str> = tok.split('-').filter(|p| !p.is_empty()).collect();
        if parts.len() < 2 {
            continue;
        }
        // EVERY part attested, or this is not a compound of known parts — it is an unknown with a
        // hyphen in it, which a later source may claim on weaker evidence.
        let grounded: Vec<Vec<Arc<Resource>>> =
            parts.iter().map(|p| entries_for_form(base, p)).collect();
        if grounded.iter().any(|g| g.is_empty()) {
            continue;
        }
        // The HEAD is the last part, in English. `missense-bystander` is a kind of bystander.
        let head_part = parts.last().copied().unwrap_or(tok);
        let Some(head) = common_noun_concept(base, head_part)
            .or_else(|| Iri::parse("urn:eigenius:lexicon:Entity").ok())
        else {
            continue;
        };
        let binding = AbbreviationBinding {
            abbr: tok,
            long_form: parts.last().copied().unwrap_or(tok),
            concept_iri: head.as_str(),
            doc_ns: "urn:eigenius:doc",
        };
        let Some(rs) = abbreviation_resources(base, &binding) else {
            continue;
        };
        let (entries, extra): (Vec<Resource>, Vec<Resource>) =
            rs.into_iter().partition(|r| r.is_instance_of(&entry_class));
        if entries.is_empty() {
            continue;
        }
        supporting.extend(extra);
        let p_desc = Iri::parse(wk::DESCRIPTION).expect("valid well-known iri");
        let p_rank =
            Iri::parse("urn:eigenius:lexicon:sense_rank").expect("valid lexicon sense_rank iri");
        for mut proposed in entries {
            proposed.set(
                p_desc.clone(),
                Value::String(format!(
                    "Compound of known parts ({} parts, head {:?})",
                    parts.len(),
                    head_part
                )),
            );
            proposed.set(p_rank.clone(), Value::Integer(4));
            added.push(LexicalBinding {
                proposed,
                provenance: Provenance {
                    surface: tok.to_string(),
                    long_form: Some(format!(
                        "{} parts, head {}",
                        parts.len(),
                        parts[parts.len() - 1]
                    )),
                    context: tok.to_string(),
                    method: ResolutionMethod::CompoundOfKnownParts,
                    grounded_to: Some(head.clone()),
                    confidence: None,
                },
            });
        }
    }

    LexiconAugmentation {
        added,
        supporting,
        missing_oov: Vec::new(),
    }
}

// ── Stage J: the fallback — the TENTH and LAST source ────────────────────────
//
// `baseline.json`'s coverage gate is "grammar_gap == 0 and missing_lexeme == 0 — every sentence
// parses. NON-NEGOTIABLE." A unit that never clears the lexicon is never scored on grammar at all,
// so a residue of unknown surfaces caps coverage no matter how good the grammar gets.
//
// The nine sources above each ASSERT something: a published grammar parsed this, the document
// marked it, it recurs as a name, its parts are attested, its base is attested. What is left after
// them — a surname cited once, a token the author did not mark, a word no lexicon has — supports
// no such claim. This source mints an entry anyway, and says exactly that.
//
// WHY THIS IS NOT LAUNDERING, and the two things that make the difference:
//
//   1. It runs LAST, so every surface it touches has already been declined by every source with
//      real evidence. It cannot pre-empt a better answer.
//   2. It is COUNTED SEPARATELY everywhere it is reported, and each entry carries
//      `ResolutionMethod::UnevidencedFallback` into the gap stream. A coverage figure that hides
//      how much of itself rests on no evidence is worse than a lower figure that does not.
//
// So `missing-lexeme 0` becomes readable as "N closed on evidence, M closed on none" rather than
// as a single number that cannot be interrogated.

/// **Fallback augmentation** — the tenth and last source. Any surface still absent from the
/// lexicon becomes a doc-local opaque individual, so the unit reaches the grammar.
///
/// `already` is the set of surfaces the earlier sources supplied; this skips them rather than
/// re-minting, and `entries_for_form` covers the committed lexicon.
pub fn fallback_augmentation(
    base: &Arc<Layer>,
    document: &SegmentedDocument,
    oov: &BTreeSet<String>,
    already: &BTreeSet<String>,
) -> LexiconAugmentation {
    let Ok(entry_class) = Iri::parse("urn:eigenius:lexicon:LexicalEntry") else {
        return LexiconAugmentation::default();
    };
    let Some(entity) = Iri::parse("urn:eigenius:lexicon:Entity").ok() else {
        return LexiconAugmentation::default();
    };
    let p = |s: &str| Iri::parse(s).expect("valid well-known iri");

    let mut added = Vec::new();
    let mut supporting = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();

    for tok in parser_tokens(base, document) {
        let tok = tok.as_str();
        // A single character, or anything with no letter or digit, is punctuation the grammar owns.
        if tok.chars().count() < 2 || !tok.chars().any(|c| c.is_alphanumeric()) {
            continue;
        }
        if already.contains(tok) || !seen.insert(tok.to_string()) {
            continue;
        }
        if super::closed_class::is_closed_class_surface(tok) {
            continue;
        }
        if !is_pipeline_gap(oov, tok) {
            continue;
        }
        let key = slug(tok);
        if key.is_empty() {
            continue;
        }
        let Ok(ni_iri) = Iri::parse(&format!("urn:eigenius:doc:unk_{key}")) else {
            continue;
        };
        let mut ni = Resource::new(ni_iri.clone());
        ni.set(p(wk::IS_A), Value::Array(vec![Value::iri(&entity)]));
        ni.set(
            p(wk::DESCRIPTION),
            Value::String(format!(
                "Doc-local opaque individual for {tok:?}. NO EVIDENCE beyond its occurrence: every \
                 source with a claim to make — notation, markup, recurrence, attested parts, \
                 attested base — declined it. Minted so the unit reaches the grammar."
            )),
        );
        let mut b = LayerBuilder::new("fallback-emit", Some(Arc::clone(base)));
        if b.add_resource(ni.clone()).is_err() {
            continue;
        }
        let tmp = Arc::new(b.build(LayerStorage::in_memory()));
        let binding = AbbreviationBinding {
            abbr: tok,
            long_form: tok,
            concept_iri: ni_iri.as_str(),
            doc_ns: "urn:eigenius:doc",
        };
        let Some(rs) = abbreviation_resources(&tmp, &binding) else {
            continue;
        };
        let (entries, extra): (Vec<Resource>, Vec<Resource>) =
            rs.into_iter().partition(|r| r.is_instance_of(&entry_class));
        if entries.is_empty() {
            continue;
        }
        supporting.push(ni);
        supporting.extend(extra);
        for proposed in entries {
            added.push(LexicalBinding {
                proposed,
                provenance: Provenance {
                    surface: tok.to_string(),
                    long_form: None,
                    context: tok.to_string(),
                    method: ResolutionMethod::UnevidencedFallback,
                    grounded_to: None,
                    confidence: None,
                },
            });
        }
    }

    LexiconAugmentation {
        added,
        supporting,
        missing_oov: Vec::new(),
    }
}
