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

//! A verb's frames and forms, as every importer that emits verb entries renders them.
//!
//! A [`FrameKind`] is one categorial shape a verb takes: it gives the predicate's type
//! ([`FrameKind::arrow`]) and the category of each inflected form ([`FrameKind::cat`]).
//! [`paradigm`] lays a lemma's [`Inflections`] out over a frame, one [`VerbForm`] per lexical entry.
//! The WordNet importer ([`crate::convert`]) emits them for a verb synset; the verb-sense layer
//! (`eigenius-lexicon-align`, D97 slice 5) for a verb WordNet lacks.

use eigenius_kernel::dcg::category::{prep_constructor, preposition_of_slug};

use crate::convert::ENTITY_TOP;
use crate::inflect::{gerunds, past_participles, third_singular, ExtendedStems};

/// The emittable categorial shapes a verb frame maps to. Higher-order shapes
/// (predicative-complement, clausal, control / raising) are not emittable at
/// stage-1 and are deferred (§8.7.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrameKind {
    Intransitive,
    Transitive,
    Ditransitive,
    /// Verb + a **single PP complement** the verb subcategorizes for ("contributes **to** cancers",
    /// "depends **on** X", "----s PP"): category `(S\NP)/cat_pp_arg`, an argument-PP whose ⟦·⟧ = Entity
    /// (D63 verb+PP frames). Same `Entity → Entity → Prop` axiom as a transitive verb — only the
    /// category differs, so the argument-marker preposition is forced and a plain transitive verb still
    /// rejects a stray `to X`. Replaces the old coarse "PP-oblique → transitive/intransitive" mapping.
    ///
    /// The preposition, when a source names it: WordNet's frames 12 and 27 (`to`) and 13 (`on`), or
    /// SPECIALIST's (D97 slice 2, [`crate::verb_governance`]). `None` is WordNet's any-preposition
    /// frame (4, 22), `cat_pp_arg(prep_any)`. One relation per preposition (D97 decision 6):
    /// `v{offset}_p_{slug}` beside the any frame's `v{offset}_p`.
    PpOblique(Option<&'static str>),
    /// Clause-taking (report) verb — frame 26, "Somebody ----s that CLAUSE" (D63 §8.11
    /// 6-cl): an opaque `Prop → Entity → Prop` axiom, category `(S\NP)/cat_cp`.
    Clausal,
    /// Linking (copular) verb — WordNet frames 6/7 ("Something ----s Adjective/Noun", "Somebody
    /// ----s Adjective"): `remain`/`become`/`seem`/`appear` + a predicative adjective. An opaque
    /// `(Entity → Prop) → Entity → Prop` axiom (the verb relates the subject to the property),
    /// category `(S[dcl,fin]\NP)/(S[dcl,adj]\NP)`. Mirrors the copula `be`'s adjective complement but
    /// keeps the verb's OWN opaque relation — faithful for both veridical (`remain` ⊨ the adjective)
    /// and evidential (`seem` ⊭ it) senses without a veridicality list, exactly as the Clausal report
    /// verb keeps `Prop` opaque rather than asserting it (the copula likewise defers tense; D61). Frame
    /// 5 ("----s something Adjective", object-predicate `consider X important`) is a distinct category,
    /// still deferred.
    LinkingAdj,
    /// Subject-control infinitival verb — WordNet frame 28 ("Somebody ----s to INFINITIVE"):
    /// `want`/`try`/`fail`/`tend`/`appear`/`seem` + a `to`-infinitive VP (`S[dcl,inf]\NP`).
    /// An opaque `(Entity → Prop) → Entity → Prop` axiom, category `(S[dcl,fin]\NP)/(S[dcl,inf]\NP)`.
    SubjectControl,
    /// Essive / object-predicative — the `identify / regard / describe / classify X AS Y` construction
    /// (D63 §5.3). WordNet's frame inventory does NOT capture the `as`-complement (frame 14 is the
    /// double-object "give" frame), so this kind is not assigned by [`crate::convert::classify`]; it is added per-lemma
    /// for a curated essive-verb set ([`crate::convert`]). Category
    /// `((S\NP)/cat_pp_arg(prep_as))/NP` — object first, then the `as`-marked predicative complement
    /// (⟦cat_pp_arg⟧ = Entity); an opaque 3-place axiom `Entity → Entity → Entity → Prop`
    /// (`identify(obj, as_obj, subj)`), the essive analogue of the ditransitive shape.
    Essive,
}

impl FrameKind {
    /// The frame's tag in an atom's name, after the sense: `v00254150_t`.
    pub fn tag(self) -> String {
        match self {
            FrameKind::Intransitive => "i".into(),
            FrameKind::Transitive => "t".into(),
            FrameKind::Ditransitive => "d".into(),
            FrameKind::PpOblique(None) => "p".into(),
            FrameKind::PpOblique(Some(prep)) => format!("p_{}", prep_slug(prep)),
            FrameKind::Clausal => "c".into(),
            FrameKind::LinkingAdj => "j".into(),
            FrameKind::SubjectControl => "sc".into(),
            FrameKind::Essive => "as".into(),
        }
    }

    /// The axiom / `sem_type` arrow — every slot generic at the noun root
    /// (stage-1; §8.7.4), so the verb composes with any noun by subsumption. The
    /// clausal report verb leads with the propositional complement (`Prop`).
    pub fn arrow(self) -> String {
        match self {
            FrameKind::Intransitive => format!("{ENTITY_TOP} -> Prop"),
            // Same relation shape as transitive — the PP's object is the second entity argument.
            FrameKind::Transitive | FrameKind::PpOblique(_) => {
                format!("{ENTITY_TOP} -> {ENTITY_TOP} -> Prop")
            }
            FrameKind::Ditransitive | FrameKind::Essive => {
                format!("{ENTITY_TOP} -> {ENTITY_TOP} -> {ENTITY_TOP} -> Prop")
            }
            FrameKind::Clausal => format!("Prop -> {ENTITY_TOP} -> Prop"),
            // Linking or subject-control verb: takes the complement VP's denotation (`Entity → Prop`)
            // then the subject — an opaque relation between the subject and the property.
            FrameKind::LinkingAdj | FrameKind::SubjectControl => {
                format!("({ENTITY_TOP} -> Prop) -> {ENTITY_TOP} -> Prop")
            }
        }
    }

    /// The `lexicon:Cat` term (object-first; `⟦cat⟧` equals [`Self::arrow`]) for a given
    /// `Fin` form. NP slots are number-underspecified (`num_any`); the result sentence is
    /// declarative with the supplied finiteness — `fin` for the lemma entry, `ger` / `pss`
    /// for the participle entries (D63 §5.1, §8.9 6-aux). Finiteness is erased by `⟦·⟧`,
    /// so [`Self::arrow`] (the `sem_type`) is unchanged across forms.
    pub fn cat(self, fin: &str, subj_num: &str) -> String {
        // Subject slot carries the agreement number (D63 §8.10 6-agr: `sg` for the
        // 3sg `fin`, `pl` for the plural-finite, `num_any` for `bse`/`ger`/`pss` where
        // the auxiliary supplies agreement); object slots stay `num_any`.
        let subj = format!("lexicon:cat_np({ENTITY_TOP}, lexicon:{subj_num})");
        let obj = format!("lexicon:cat_np({ENTITY_TOP}, lexicon:num_any)");
        let s = format!("lexicon:cat_s(lexicon:dcl, lexicon:{fin})");
        match self {
            FrameKind::Intransitive => format!("lexicon:bwd(lexicon:m_all, {s}, {subj})"),
            FrameKind::Transitive => format!("lexicon:fwd(lexicon:m_all, lexicon:bwd(lexicon:m_all, {s}, {subj}), {obj})"),
            FrameKind::Ditransitive => {
                format!("lexicon:fwd(lexicon:m_all, lexicon:fwd(lexicon:m_all, lexicon:bwd(lexicon:m_all, {s}, {subj}), {obj}), {obj})")
            }
            // Essive `((S\NP)/cat_pp_arg(prep_as))/NP` — the object NP binds first (adjacent to the
            // verb), then the `as`-marked predicative complement `cat_pp_arg(prep_as)` (⟦·⟧ = Entity).
            // Same 3-place `Entity → Entity → Entity → Prop` axiom as the ditransitive; the distinct
            // `prep_as` marker forces the `as`, so a plain transitive verb still rejects a stray `as Y`.
            FrameKind::Essive => format!(
                "lexicon:fwd(lexicon:m_all, lexicon:fwd(lexicon:m_all, lexicon:bwd(lexicon:m_all, {s}, {subj}), lexicon:cat_pp_arg(lexicon:prep_as)), {obj})"
            ),
            // Argument-PP verb: `(S\NP)/cat_pp_arg(prep_P)` — the object arrives through a transparent
            // argument-marker preposition. Distinct from a bare NP so the preposition is forced;
            // `⟦cat_pp_arg⟧ = Entity`, so the sem_type equals the transitive one above. A named
            // preposition takes only its own marker; WordNet's any-preposition frames (4, 22) record
            // none, so they take the `prep_any` wildcard, which accepts any marker.
            FrameKind::PpOblique(prep) => {
                let marker = prep.map_or_else(|| "lexicon:prep_any".to_string(), prep_ctor);
                format!(
                    "lexicon:fwd(lexicon:m_all, lexicon:bwd(lexicon:m_all, {s}, {subj}), lexicon:cat_pp_arg({marker}))"
                )
            }
            // Clause-taking: `(S\NP)/cat_cp` — the complement is an embedded clause.
            FrameKind::Clausal => format!("lexicon:fwd(lexicon:m_all, lexicon:bwd(lexicon:m_all, {s}, {subj}), lexicon:cat_cp)"),
            // Linking (copular) verb: `(S[dcl,fin]\NP)/(S[dcl,adj]\NP)` — consumes a predicative-
            // adjective VP and yields a finite VP, like the copula `be`'s `adj` complement.
            FrameKind::LinkingAdj => format!(
                "lexicon:fwd(lexicon:m_all, lexicon:bwd(lexicon:m_all, {s}, {subj}), lexicon:bwd(lexicon:m_all, lexicon:cat_s(lexicon:dcl, lexicon:adj), {obj}))"
            ),
            // Subject-control verb: `(S[dcl,fin]\NP)/(S[dcl,inf]\NP)` — consumes a `to`-infinitive
            // VP (`to report genes`) and yields a finite VP.
            FrameKind::SubjectControl => format!(
                "lexicon:fwd(lexicon:m_all, lexicon:bwd(lexicon:m_all, {s}, {subj}), lexicon:bwd(lexicon:m_all, lexicon:cat_s(lexicon:dcl, lexicon:inf), {obj}))"
            ),
        }
    }
}

/// The `lexicon:Prep` constructor for a governed preposition, from the kernel's single list
/// (`dcg::category::GOVERNED_PREPOSITIONS`). Every caller passes a preposition the list
/// names — [`crate::governance::Governance`] keeps only those, and the stative frames name only those — so a miss is a
/// bug, not a `prep_any`.
pub(crate) fn prep_ctor(prep: &str) -> String {
    format!("lexicon:prep_{}", prep_slug(prep))
}

/// The kernel's spelling of a governed preposition, `'static` so a [`FrameKind`] can carry it.
pub fn governed(prep: &str) -> &'static str {
    preposition_of_slug(prep_slug(prep)).expect("a constructor's slug names its preposition")
}

/// A governed preposition as it appears in an atom or entry name: its constructor without `prep_`,
/// so a multiword preposition is one name segment (`out of` → `out_of`, `deg_{loc}_rel_out_of`).
pub(crate) fn prep_slug(prep: &str) -> &'static str {
    let ctor = prep_constructor(prep)
        .unwrap_or_else(|| panic!("`{prep}` names no lexicon:Prep constructor"));
    &ctor["prep_".len()..]
}

/// The inflected surfaces of one verb lemma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inflections {
    /// `affects`.
    pub third_singular: String,
    /// `affecting`; several where spelling and `verb.exc` differ (`labeling`, `labelling`).
    pub gerunds: Vec<String>,
    /// `affected`; several where a verb has several (`burnt`, `burned`).
    pub past_participles: Vec<String>,
    /// The finite simple past, `affected`.
    pub pasts: Vec<String>,
}

impl Inflections {
    /// The inflections of `lemma` by rule, [`crate::inflect`]'s table of irregulars, and the stems
    /// `verb.exc` attests ([`ExtendedStems`]). The simple past reuses the participle surfaces: right
    /// for regular verbs and for the irregulars whose past equals their participle (`found`, `led`);
    /// the `went`/`gone` class is a known edge.
    pub fn of(lemma: &str, stems: &ExtendedStems) -> Inflections {
        let participles = head_pps(lemma, stems);
        Inflections {
            third_singular: inflect_head(lemma, third_singular),
            gerunds: inflect_head_all(lemma, |head| gerunds(head, stems)),
            past_participles: participles.clone(),
            pasts: participles,
        }
    }
}

/// One form of a verb in one frame: what a lexical entry says beside its sense.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerbForm {
    /// The suffix of the entry's name: `_b`, none for the 3sg, `_fp`, `_g`, `_p0`, `_fpast0`.
    pub suffix: String,
    pub surface: String,
    /// The `lexicon:Cat` term.
    pub cat: String,
    /// A present or past participle.
    pub participle: bool,
}

/// The entries of `lemma` in frame `kind`, all over the frame's one predicate (finiteness is erased
/// by `⟦·⟧`):
/// - the base form (`bse`), selected by do-support and modals;
/// - the finite 3sg (`affects`), with a singular subject, and the finite plural (`affect`), with a
///   plural one (D63 §8.10 6-agr);
/// - the present participle (`ger`, progressive) and the past participles (`pss`, perfect and
///   passive);
/// - the finite simple past, whose subject is `num_any`: English past tense has no number agreement.
pub fn paradigm(lemma: &str, kind: FrameKind, forms: &Inflections) -> Vec<VerbForm> {
    let form = |suffix: String, surface: &str, fin: &str, num: &str, participle: bool| VerbForm {
        suffix,
        surface: surface.to_string(),
        cat: kind.cat(fin, num),
        participle,
    };
    let mut out = vec![
        form("_b".into(), lemma, "bse", "num_any", false),
        form(String::new(), &forms.third_singular, "fin", "sg", false),
        form("_fp".into(), lemma, "fin", "pl", false),
    ];
    // The first gerund keeps the unnumbered name it had when a verb had one.
    for (k, g) in forms.gerunds.iter().enumerate() {
        let suffix = if k == 0 {
            "_g".into()
        } else {
            format!("_g{k}")
        };
        out.push(form(suffix, g, "ger", "num_any", true));
    }
    for (k, pp) in forms.past_participles.iter().enumerate() {
        out.push(form(format!("_p{k}"), pp, "pss", "num_any", true));
    }
    for (k, past) in forms.pasts.iter().enumerate() {
        out.push(form(format!("_fpast{k}"), past, "fin", "num_any", false));
    }
    out
}

/// Apply a single-word inflector to the **head** word of a (possibly multiword) verb
/// lemma, keeping the remainder (particle / light-verb tail): "depend on" → "depending
/// on", "take a breath" → "taken a breath".
fn inflect_head(lemma: &str, f: impl Fn(&str) -> String) -> String {
    match lemma.split_once(' ') {
        Some((head, rest)) => format!("{} {rest}", f(head)),
        None => f(lemma),
    }
}

/// Apply a single-word inflector with several results to the **head** word of a (possibly
/// multiword) verb lemma, keeping the remainder on each ("transfer to" → "transfering to",
/// "transferring to").
fn inflect_head_all(lemma: &str, f: impl Fn(&str) -> Vec<String>) -> Vec<String> {
    match lemma.split_once(' ') {
        Some((head, rest)) => f(head)
            .into_iter()
            .map(|form| format!("{form} {rest}"))
            .collect(),
        None => f(lemma),
    }
}

/// The past-participle surface(s) of a (possibly multiword) verb lemma — [`past_participles`]
/// on the head, remainder kept ("depend on" → "depended on").
pub(crate) fn head_pps(lemma: &str, stems: &ExtendedStems) -> Vec<String> {
    inflect_head_all(lemma, |head| past_participles(head, stems))
}
