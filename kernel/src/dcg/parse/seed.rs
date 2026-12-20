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
//! **Seeding** — surface tokens to the chart's leaf cells (bridge stage 2).
//!
//! For every token span (bounded by the longest multiword form) the surface is reduced to candidate
//! lemmas via the [`Lemmatizer`], looked up in the lexical index, filtered by the parse scope, capped by
//! the adaptive-supertagging sense cap (optionally reordered by the contextual reranker), and turned
//! into parse [`Item`]s. A multiword entry (`cell line`, `act on`) seeds its whole span *alongside* the
//! single-token items for its parts — the MWE-vs-compositional ambiguity is carried as competing chart
//! edges, not resolved here.
//!
//! Also here: the productive MORPHOLOGY that has no lexical entry of its own (`-ly` adverbs, denominal
//! and prefixed adjectives, degree-modified adverbs), and the leaf UNARY shifts (the bare-plural/mass
//! kind shift, type-raising) — the same shifts the CKY re-applies to composed cells, so a compound noun
//! shifts exactly like a leaf one.
//!
//! Shared by BOTH chart paths: [`Parser::seed_leaves`] is the single entry point the packed forest
//! and the flat beamed chart both build their leaf cells from.

use super::super::category::{
    approximator_quantifier_cats, governs_named_preposition, inductive_iri, is_adjective_cat,
    is_binary_relation_cat, is_ctor, is_quantifier_det, is_vp_adjunct_prep, kind_of, slash_parts,
    MODE_ALL,
};
use super::super::chart::{beam_cell, cell_histogram, Chart};
use super::super::derivation::Derivation;
use super::super::lexicon::{FormEntries, LexEntry};
use super::super::rules::constructions::coordinate_np;
use super::*;

/// A token span as the sentence writes it.
#[derive(Clone, Copy)]
struct SpanSurface<'a> {
    surface: &'a str,
    /// `surface`, trimmed and lowercased.
    s_lc: &'a str,
    /// Whether the span opens the sentence.
    sentence_initial: bool,
}

/// How a rung of the parse chooses a word's senses: the lexicons in scope, the sense cap, and the
/// sentence's contextual ranking. The default chooses nothing away — every sense a word has — which
/// is what a test of what a word CAN be asks for.
#[derive(Clone, Copy, Default)]
pub(super) struct SenseChoice<'a> {
    pub(super) scope: Option<&'a [Iri]>,
    pub(super) cap: Option<usize>,
    pub(super) ranks: Option<&'a BTreeMap<String, u32>>,
}

impl Parser {
    /// Whether the contextual ranker kept a sense, among those `of_kind`, of any of a word's
    /// `candidates` forms. A word it was not asked about (one sense), or kept nothing for, has no
    /// ranking to apply.
    fn ranker_kept_a_sense(
        &self,
        candidates: &BTreeMap<String, LemmaSource>,
        scope: Option<&[Iri]>,
        of_kind: impl Fn(&LexEntry) -> bool,
        ranks: &BTreeMap<String, u32>,
    ) -> bool {
        candidates.iter().any(|(c, source)| {
            self.scoped(self.entries_through(c, source), scope)
                .iter()
                .any(|e| of_kind(e) && is_ranked(e, ranks))
        })
    }

    /// The entries of the form `c`, reached through `source`, that the ranker did not eliminate.
    /// What a rule restores after the sense cap crowded it out comes from here, so that no rule
    /// undoes an elimination or restores a part of speech the surface is no form of.
    fn entries_not_eliminated(
        &self,
        c: &str,
        source: &LemmaSource,
        scope: Option<&[Iri]>,
        ranked: Option<&BTreeMap<String, u32>>,
    ) -> Vec<LexEntry> {
        let mut entries = self.scoped(self.entries_through(c, source), scope);
        if let Some(r) = ranked {
            entries.retain(|e| !is_eliminated(e, r));
        }
        entries
    }

    /// The entries a half of a hyphenated token can contribute, before any ranking: the lexicon's
    /// entries for the half as written, in scope, without the all-capitals symbols its spelling
    /// rules out — what [`Self::lookup_span`] admits for a whole word. The contextual ranker is
    /// asked about exactly these, and [`Self::recovery_ranks`] reads the same set.
    pub(super) fn half_candidates(&self, half: &str, scope: Option<&[Iri]>) -> Vec<LexEntry> {
        let symbol = spelled_as_symbol(half);
        self.scoped(self.lex.entries_for(&half.trim().to_lowercase()), scope)
            .into_iter()
            .filter(|e| symbol || !super::all_caps_symbol(&e.form))
            .collect()
    }

    /// A hyphen half's entries as the seed uses them: [`Self::half_candidates`] under the rule any
    /// word's senses are chosen by — the ranker's eliminations and the sense cap
    /// ([`apply_sense_cap`]) — ordered best first by the cap's key, so a path that takes one
    /// sense takes the ranker's first choice, or the most frequent sense where it gave none.
    ///
    /// Before, every hyphen path read the lexicon directly. Nothing the ranker eliminated was
    /// removed and no cap applied: in «MMR-restored» the half `MMR` seeded the UMLS gene the
    /// ranker had rejected for the same letters standing alone, and «Cas9-expressing» seeded every
    /// sense of `express`, which the ranker was never asked about.
    fn half_entries(&self, half: &str, choice: SenseChoice<'_>) -> Vec<LexEntry> {
        let mut entries = self.half_candidates(half, choice.scope);
        // The ranking says something about this half only if it kept one of its senses.
        let ranked = choice
            .ranks
            .filter(|r| entries.iter().any(|e| is_ranked(e, r)));
        if let Some(cap) = choice.cap {
            apply_sense_cap(&mut entries, ranked, cap);
        }
        entries.sort_by_key(|e| sense_cap_key(e, ranked));
        entries
    }

    /// The lexical items for one token span's surface: the raw surface plus every
    /// lemma the [`Lemmatizer`] yields across all parts of speech (so an inflected
    /// or collocated form resolves to its base entries). Candidate strings are
    /// de-duplicated before lookup. `scope` filters + ranks by lexicon (§4). `ranks`, when
    /// present, is the per-sentence contextual sense ranking (`sense → rank`) that overrides the
    /// static `sense_rank` ordering when the cap drops senses. `sentence_initial`: the span opens the
    /// sentence, where a capital is spelling and says nothing about the word.
    pub(super) fn lookup_span(
        &self,
        surface: &str,
        sentence_initial: bool,
        lemmatizer: &dyn Lemmatizer,
        scope: Option<&[Iri]>,
        cap: Option<usize>,
        ranks: Option<&BTreeMap<String, u32>>,
    ) -> Vec<Item> {
        let s_lc = surface.trim().to_lowercase();
        let candidates = self.candidate_lemmas(surface, lemmatizer);
        // Cross-POS prune (GH#28): a surface that is a known function word is a lexicon artifact when
        // read as a noun; drop the open-class NOMINAL readings of all its candidate lemmas (the
        // compound-rule noise), keeping closed-class + open-class verb/adj/etc. A surface counts as a
        // function word if (a) it ITSELF carries a closed-class grammatical reading, OR (b) it is a
        // MULTI-TOKEN surface every token of which does — i.e. a multi-word UMLS entry spanning only
        // function words (e.g. the concept "Do not" = `cat_n(C3840725)` over the tokens "do"+"not").
        // Case (b) is the whole-sentence noun-pile BRIDGE (GH#28 dump 2026-06-30): per-token prune
        // kills each function word's noun reading, but a bilexical stop-word concept bypassed the
        // single-surface check, so every clause with such a span folded into one giant compound noun.
        // The LLM reranker cannot remove it (a sole reading is never cap-truncated), so the prune must.
        let has_closed = |surf: &str| self.lex.entries_for(surf).iter().any(is_closed_class_entry);
        let surface_is_function = self.config.pos_prune
            && (has_closed(&s_lc) || {
                let toks: Vec<&str> = s_lc.split_whitespace().collect();
                toks.len() > 1 && toks.iter().all(|t| has_closed(t))
            });
        // Cross-POS ADJECTIVE prune (ALWAYS ON — a correctness fix, not the `pos_prune` experiment):
        // a surface that carries a closed-class DETERMINER reading (a quantifier — its category is
        // `cat_forall(num, λT. …)`) must not ALSO be read as an open-class gradable ADJECTIVE. WordNet
        // ships `several`/`many`/`few`/`most`/`both` as descriptive adjectives; prenominally the
        // attributive rule (`refine_attrib`) turns that `S[adj]\NP` into a spurious `gt(deg_a, std_a)`
        // modifier ("more-several-than-standard cancers") that duplicates the determiner reading —
        // over-generation, `experiments/parsing/near-encoded-bucket-analysis.md`. Keyed on the
        // DETERMINER category, so a plain adjective (no closed-class determiner reading on the surface)
        // is untouched. A rare PREDICATIVE use ("the problems were several") is given up with it; these
        // words are quantifiers, not gradable properties, in this grammar.
        let surface_is_determiner = self
            .lex
            .entries_for(&s_lc)
            .iter()
            .any(|e| is_closed_class_entry(e) && is_ctor(e.item.cat(), "cat_forall").is_some());
        // Cross-POS NOMINAL prune for a GLOSS-GOVERNED RELATIONAL word (ALWAYS ON — a correctness fix).
        // A surface that governs a named preposition (`concordant WITH`, `dependent ON`, `essential
        // FOR`, `associated WITH` — [`governs_named_preposition`]) must not ALSO be read as a common
        // noun. The third sibling of the two prunes above, and the same argument: the nominal reading is
        // a LEXICON ARTIFACT, here a UMLS qualifier concept whose term string happens to be an adjective
        // (`concordant` -> C4553529 "Concordance").
        //
        // What it costs when the artifact survives: the nominal feeds the predicative kind-raise
        // (`bare_nominal_shifts`), the copula predicates it, and the result asserts membership between
        // two things that cannot be identical under ANY sense assignment — `is_a(classification,
        // Concordance)` on «These classifications were highly concordant with PCR-based MSI phenotyping
        // and with predicted MMR deficiency.», the page's last two `invalid` rows. The governed
        // preposition's object is the ADJECTIVE'S COMPLEMENT, so nominalising the adjective strands it
        // and it reattaches as an adjunct on the subject.
        //
        // PRUNED AT SEEDING, not at the kind-raise. Two reasons, both structural. (1) The bad reading
        // arrives at two different sites — the leaf raise (`is_a(x, C)`) and the raise of a COMPOSED
        // `cat_n(Σx:C. prep_with(x, …))` (`is_a(x, Σ…)`) — and killing the leaf entry removes the base
        // both are built from, where a guard at the raise would have to catch each site. (2)
        // `bare_nominal_shifts` takes a bare `Item` and `Grammar` deliberately carries NO lexicon, so
        // "this surface also has a governed-preposition entry" is not knowable there; `lookup_span`
        // holds the surface and is where the sibling surface-keyed prunes already live.
        //
        // A REFUSAL AT THE KIND-RAISE WAS ALREADY TRIED AND REFUTED (see `kind_raised_nps`): gated on
        // `is_adjective_refined`, it was too broad — it also removed the legitimate "the group is an
        // INDETERMINATE line" and re-gapped its unit. That guard asked "is this nominal adjective-
        // refined?", true of the good case too. The discriminating fact is that here the nominal's HEAD
        // IS the adjective, and that adjective governs a preposition.
        let surface_is_governed_relational = self
            .lex
            .entries_for(&s_lc)
            .iter()
            .any(|e| governs_named_preposition(e.item.cat()));
        // CASE-SENSITIVE ACRONYM MATCH ([`super::all_caps_symbol`]). The index is keyed on lowercased
        // forms, so an all-caps nomenclature SYMBOL is otherwise reachable from the lowercase common
        // noun it happens to spell. `CELL` — HGNC `NS` for the CELP pseudogene (C1413337) and OMIM
        // `ACR` for CEL (C1413336) — is why `MSI cell lines from these four lineages…` carried 16
        // skeletons that read `cell` as a GENE, via `named(…)`, which only a `cat_np` named individual
        // can supply.
        //
        // Applied HERE and not in the index, for two reasons. The index deliberately "does lookup and
        // nothing else" (its `LexicalLookup` note), and `entries_for` receives a LOWERCASED key — the
        // observed token's casing is already gone by then. `lookup_span` still holds the raw surface,
        // and it is where the sibling surface-keyed prunes (`surface_is_function`,
        // `surface_is_determiner`) already live.
        //
        // Not fixable in the drop set, and it should not be: `drops.rs` keeps clean all-caps
        // collisions DELIBERATELY (`CAT` the catalase gene, `SET` the oncogene are real symbols) and
        // its `DROP_TTYS` excludes `ACR`/`NS`. The symbol is legitimate; reaching it from lowercase
        // prose is not.
        let surface_all_caps = spelled_as_symbol(surface);
        let surface_is_closed_modal = !surface_all_caps
            && self
                .lex
                .entries_for(&s_lc)
                .iter()
                .any(|e| is_closed_class_entry(e) && sem_mentions_modal_op(e.item.sem()));
        let surface_is_closed_gq = !surface_all_caps
            && self
                .lex
                .entries_for(&s_lc)
                .iter()
                .any(|e| is_closed_class_entry(e) && is_closed_subject_gq_cat(e.item.cat()));
        let surface_is_closed_non_nominal = !surface_all_caps
            && (is_approximator_adverb(&s_lc)
                || self.lex.entries_for(&s_lc).iter().any(|e| {
                    if !is_closed_class_entry(e) {
                        return false;
                    }
                    if s_lc.contains(' ')
                        || crate::dcg::holes::is_bare_pronoun_sem(e.item.sem())
                        || is_ctor(e.item.cat(), "cat_forall").is_some()
                        || is_closed_subject_gq_cat(e.item.cat())
                        || is_closed_non_gerund_aux_cat(e.item.cat())
                        || is_closed_verbal_negation(e.item.cat(), e.item.sem())
                    {
                        return true;
                    }
                    slash_parts(e.item.cat(), "fwd").is_some_and(|(_, res, arg)| {
                        is_ctor(res, "cat_cp").is_some()
                            || (is_ctor(res, "cat_np").is_some()
                                && is_ctor(arg, "cat_n").is_none()
                                && is_ctor(arg, "cat_np").is_none())
                            || (is_ctor(res, "cat_pp").is_some() && is_ctor(arg, "cat_s").is_some())
                    })
                }));
        let surface_has_wn_verb = self
            .lex
            .entries_for(&s_lc)
            .iter()
            .any(|e| is_wordnet_sense_of_pos(e.sense.as_deref(), "v"));
        // These two ask what the word's FAMILY is to WordNet, over every candidate's entries — not
        // which entries are readings of the surface ([`Self::entries_through`]). `sequencing` is no
        // WordNet noun, but `sequence` is, and that keeps UMLS's noun «Sequencing» on the surface.
        let candidates_have_wn_verb = surface_has_wn_verb
            || candidates.keys().any(|c| {
                self.lex
                    .entries_for(c)
                    .iter()
                    .any(|e| is_wordnet_sense_of_pos(e.sense.as_deref(), "v"))
            });
        let candidates_have_wn_noun = candidates.keys().any(|c| {
            self.lex
                .entries_for(c)
                .iter()
                .any(|e| is_wordnet_noun_sense(e.sense.as_deref()))
        });
        // Cross-POS UMLS clinical-status nominal prune on pure verb surfaces (`excluded` -> UMLS
        // `C2828389` "Exclusion", where WordNet has `exclude.v` and NO WordNet noun sense on any
        // candidate lemma): mirrors `surface_is_governed_relational` below.
        // A verb WordNet lacks ([`crate::dcg::verb_sense_key`]) proves less: WordNet's silence about a
        // noun says nothing there, and `immunoblot` is UMLS's noun and the verb. Its past participle
        // is no noun, so only that form is pruned (`lysed`, an atom of UMLS `C0024348` Lysis).
        let surface_is_participle_of_added_verb = self.lex.entries_for(&s_lc).iter().any(|e| {
            e.sense
                .as_deref()
                .is_some_and(|s| crate::dcg::parse_verb_sense_key(s).is_some())
                && is_past_participle_cat(e.item.cat())
        });
        // The senses the ranker kept for this WORD, or `None` where it kept none or did not rank it.
        let ranked = ranks.filter(|r| self.ranker_kept_a_sense(&candidates, scope, |_| true, r));
        // The prune takes WordNet's word for what the surface is. Where the ranker rejected every
        // sense WordNet has of it, the word is UMLS's noun (`across biological replicates`, a verb to
        // WordNet). An adjective it kept (`Extended Data Figure`) is still WordNet's word.
        let ranker_rejects_wordnet = ranked.is_some_and(|r| {
            !self.ranker_kept_a_sense(
                &candidates,
                scope,
                |e| {
                    let sense = e.sense.as_deref();
                    is_verb_sense(sense) || sense.is_some_and(|s| s.starts_with("wn:"))
                },
                r,
            )
        });
        let surface_is_verb_without_wn_noun = !surface_all_caps
            && !candidates_have_wn_noun
            && !ranker_rejects_wordnet
            && (candidates_have_wn_verb || surface_is_participle_of_added_verb);
        let has_imported_entry = !has_closed(&s_lc)
            && candidates.iter().any(|(c, source)| {
                self.entries_through(c, source)
                    .iter()
                    .any(is_open_class_entry)
            });
        let mut out = Vec::new();
        for (c, source) in &candidates {
            let mut entries = self.scoped(self.entries_through(c, source), scope);
            if !surface_all_caps {
                entries.retain(|e| !super::all_caps_symbol(&e.form));
            }
            if super::all_caps_symbol(surface.trim()) {
                entries.retain(|e| e.sense.as_deref() != Some("unit:postmod"));
            }
            if surface_is_closed_modal {
                entries.retain(|e| e.in_lexicon.is_none());
            }
            if surface_is_closed_gq {
                entries.retain(|e| {
                    e.in_lexicon.is_none()
                        || (!is_adjective_cat(e.item.cat())
                            && !is_wordnet_sense_of_pos(e.sense.as_deref(), "r"))
                });
            }
            if surface_is_function || surface_is_closed_non_nominal {
                entries.retain(|e| {
                    e.in_lexicon.is_none()
                        || !(is_ctor(e.item.cat(), "cat_n").is_some()
                            || is_ctor(e.item.cat(), "cat_np").is_some())
                });
            }
            if surface_is_determiner {
                entries.retain(|e| e.in_lexicon.is_none() || !is_adjective_cat(e.item.cat()));
            }
            if surface_is_governed_relational || surface_is_verb_without_wn_noun {
                // Keyed PER ENTRY, not per surface (eigenius#61-adjacent, `2026-10-08`). The prune
                // above asks "does ANY entry for this surface govern a preposition?" and then drops
                // EVERY nominal, which deletes the common-noun reading of any word that is also a
                // relational adjective. Measured: «the variant», «the patient» and «the dependent»
                // were unparseable — `variant` governs «in», `patient` and `dependent` «with»/«on» —
                // while their plurals parsed, because a derived plural is seeded without the
                // competing adjectival entries. For an engagement whose subject IS variants, and a
                // clinical corpus full of patients, that is not a corner.
                //
                // The discriminator the long note above reaches for — "the nominal's HEAD IS the
                // adjective" — is recorded in the entry's own `sense`: a WordNet NOUN sense
                // (`wn:<lemma>.n.<offset>`) is the source lexicon asserting that this lemma IS a
                // common noun. `concordant`'s only nominal is `umls:C4553529` with NO WordNet noun
                // sense on the surface, so it is a terminological name for a concept whose English
                // realisation is adjectival — exactly the artifact that produced
                // `is_a(classification, Concordance)`. `variant`'s four nominals are
                // `wn:variant.n.…`, independent nouns that have nothing to do with its
                // «in»-governing adjective `wn:variant.a.02505415`.
                entries.retain(|e| {
                    e.in_lexicon.is_none()
                        || !(is_ctor(e.item.cat(), "cat_n").is_some()
                            || is_ctor(e.item.cat(), "cat_np").is_some())
                        || is_wordnet_noun_sense(e.sense.as_deref())
                });
            }
            // **A `-s` surface cannot take a PLURAL subject** (verb-side number refinement). Morphology
            // reduces `affects` to `affect`, and the lemma's entry is the BASE form, whose finite
            // category encodes agreement with a plural/non-3sg subject — so seeding it at a 3sg span
            // let `The genes affects cells.` parse. Traced 2026-07-26: the noun was correctly `pl`
            // throughout and the verb supplied
            // `fwd(bwd(cat_s(dcl, fin), cat_np(Entity, pl)), …)` alongside the correct `sg` one.
            //
            // The nominal counterpart of this is [`with_noun_num`], which REWRITES an underspecified
            // `num_any`; a verb's subject number is already concrete in the lexicon, so the base-form
            // entry is simply the wrong entry for this surface and is dropped rather than restamped.
            //
            // Deliberately keyed on the `-s` detachment alone ([`LemmaSource::s_detached`], by
            // [`crate::dcg::regular_plural_stem`], shared with Morphy and the UMLS importer), NOT on
            // "the candidate was reduced". The importer emits base + gerund/passive participles only,
            // so a PAST-tense surface (`affected`, `ran`) is reachable ONLY through its lemma's finite
            // entry; dropping on any reduction would gap every past-tense verb. Recorded where the
            // stem is taken, from whichever spelling of the surface it detaches from.
            if source.s_detached {
                entries.retain(|e| !has_plural_finite_subject(e.item.cat()));
            }
            if entries.is_empty() {
                continue;
            }
            // Cross-lexicon concept dedup (D63, `docs/notes/d63-wordnet-umls-concept-unification.md`)
            // runs AFTER the sense cap — see the `dedup_same_concept` call below the cap block, and the
            // comment there for why the order (cap-then-dedup) is load-bearing (the `event` case).
            // Adaptive-supertagging sense cap (GH #28): keep at most `cap` entries for this lemma —
            // by contextual plausibility first (the reranker's `ranks`, when present), falling back
            // to the static `sense_rank` (most-frequent first) — cutting WordNet polysemy at the
            // seed. The closed class (≤ cap entries) is untouched. A stable sort preserves seed
            // order within a rank. (`cap` is the per-attempt cap from the widen loop.)
            if let Some(cap) = cap {
                // **The ranker's ELIMINATION signal.** The reranker returns a ranking that may OMIT
                // senses it judges impossible in this sentence; an omitted sense is absent from
                // `ranks`, so `sense_cap_key` sorts it after every ranked one. Without the cut below
                // the cap would simply fill its quota from those rejects — which is exactly how `of`
                // seeded a reading of `BRIP1 wt Allele` and `may` one of `Month of May`: the model
                // ranked the correct sense #0 and the cap, obliged to take TWO, grabbed the next.
                //
                // So at the BASE cap, take no more than the ranker kept. **On widen (cap above the
                // base) the cut is ignored** and the eliminated senses become seedable again — a
                // wrong elimination therefore costs a slower parse, never a grammar gap.
                // **The CLOSED CLASS is never eliminated.** It is the grammatical core — the
                // determiner `each`, the preposition `of` — and the ranker is untrusted. Observed
                // 2026-07-12: the model eliminated the determiner reading of `each` and kept UMLS's
                // "Each (qualifier value)" instead. Counting the closed class is not enough:
                // `sense_cap_key` sorts UNRANKED entries last, so a truncate would drop exactly the
                // entry that must survive. So partition, and cap only the open class.
                // **The reranker's ELIMINATION signal.** Its ranking may OMIT a sense it judges
                // impossible here; an omitted sense is absent from `ranks`, so `sense_cap_key` sorts
                // it after every ranked one. Without the cut below, the cap would simply fill its
                // quota from those rejects — which is how `of` seeded a reading of `BRIP1 wt Allele`
                // and `may` one of `Month of May`: the model ranked the correct sense #0, and the
                // cap, obliged to take TWO, grabbed the next off the list.
                //
                // The cut applies at EVERY cap rung (see below), Pass 2 being the safety net — NOT
                // base-cap-only as it once was. Base-cap-only let widen un-eliminate, which re-seeded
                // the reranker's rejects onto every word the moment ONE word forced a wider cap (the
                // `gene`/`C5849123` bug).
                //
                // KNOWN GAP (2026-07-12): the ranker can eliminate a CLOSED-CLASS reading — it
                // dropped the determiner `each` in favour of UMLS's "Each (qualifier value)".
                // `sense_cap_key` sorts unranked entries last, so the truncate takes exactly the
                // entry that should be exempt. Pass 2 (the ranks-`None` widen) recovers it (the sweep
                // held at `grammar-gap 0`), but the grammatical core should not be eliminable at all.
                //
                // THE UNDERLYING SHAPE (characterised 2026-07-24): the cap is keyed per **SENSE**
                // (`sense_cap_key` reads only sense fields) but truncates per **ENTRY**. One sense
                // legitimately has SEVERAL entries — the same meaning in different grammatical
                // categories: `with` (sense "with") is a noun-modifier `cat_pp/NP`, an argument marker
                // `cat_pp_arg(prep_with)/NP` AND a VP-adjunct `((S\NP)\(S\NP))/NP`; a governed gradable
                // adjective (one WordNet sense) is a predicative `S[adj]\NP`, a `cat_measure`, a
                // `cat_measure/cat_pp_arg(prep)` and a positive-relational `(S[adj]\NP)/cat_pp_arg(prep)`.
                // Those share one key, so the truncate cuts CATEGORIES of a sense the ranker KEPT,
                // arbitrarily by emission order (a stable sort preserves it). Measured consequences: the
                // WRN page's `concordant with …` unit GAPS at base cap and floods on widen (8 of its 16
                // skeletons), `a_subj` seeds only at cap>=4, and Fix A (c)'s positive-relational entry —
                // emitted 4th — never seeds at base cap, so it is inert on the page.
                //
                // TWO FIXES MEASURED AND REJECTED (2026-07-24), both parser-only:
                //  (1) cap by SENSE (keep every category of each kept sense). Same-ranks A/B: readings
                //      724 -> 757, total-skeletons 229 -> 248, **encoded 10 -> 0** (every unit lost
                //      single-reading status) and the target unit stayed at 16. Cap-only readings fell
                //      33% (1741 -> 1169, the avoided widen-floods) but the tracked STRUCTURAL lever
                //      rose — extra categories per sense are genuine added ambiguity in the reranked
                //      regime. Net loss; not shipped.
                //  (1b) cap by SENSE, RE-TESTED 2026-07-25 on the tree that now carries the Eisner
                //      guards (`LeftNotRaised` covering `KindRaised`, `RightNotKindRaised`, the
                //      sortal-name guard), since the first rejection was blamed on duplicate
                //      derivations those guards remove. It is STILL a loss: same-ranks replay gave
                //      encoded 11 -> 4 (the guards recovered part of the earlier 10 -> 0, not enough)
                //      and readings 347 -> 352. Crucially it does NOT fix what motivated the retry:
                //      "does not lead to cell death" needs `lead`'s frame-04 PP-oblique sense
                //      (02555908 "be conducive to" / 02635956 "tend to or result in"), and those are
                //      SEPARATE SENSES among lead's 14 verb senses — not categorial variants of a KEPT
                //      sense. Capping by sense cannot reach a sense the draw never kept. That unit is a
                //      SENSE-RANKING problem (the documented ~5% temperature-0 draw variance over a
                //      2-slot cap), not a cap-mechanics one.
                //  (2) exempt the closed class (`in_lexicon.is_none()`) from the cap — the shape the
                //      note above proposes. It FAILS `sense_reranker_overrides_static_cap_order`, which
                //      is why the earlier attempt failed too: `in_lexicon.is_none()` means UNTAGGED, not
                //      closed-class. Test fixtures and demo entries are untagged as well, and the cap
                //      tests rely on their being capped, so the predicate exempts far more than the
                //      grammatical core. A real fix needs a POSITIVE closed-class marker (or a
                //      category-shape test), not the absence of a lexicon tag.
                // ONE cap rule, in `apply_sense_cap` — counted by SENSE, keeping every category
                // of a kept sense (D69 §7i), with the reranker's ELIMINATION cut applied at EVERY
                // rung including widen. The rung-wide cut is what stops a sentence that widens for
                // ONE word from flooding every OTHER word with that ranker's rejects (the `gene`
                // /`C5849123` bug); its cost — a wrong elimination has no in-Pass-1 recovery — is
                // paid by `recovery_ranks` (D69 §7g), not by loosening the cut here.
                //
                // The ranker judges the WORD, and a word can have several forms: `values` is an entry
                // of its own (verbs, a plural noun) beside `value`. A form none of whose senses it kept
                // was eliminated with the rest; capping that form alone would find nothing ranked in
                // it and fall back to static frequency.
                if let Some(r) = ranked {
                    if !entries.iter().any(|e| is_ranked(e, r)) {
                        entries.retain(|e| !is_eliminated(e, r));
                    }
                }
                let before_cap = entries.clone();
                apply_sense_cap(&mut entries, ranks, cap);
                // The `-s` stem's verb entries are base forms, no reading of the surface: the
                // filter above already took its finite ones.
                if !source.s_detached {
                    keep_a_verb_sense(&mut entries, &before_cap, ranked);
                }
            }
            // **Collapse entries that denote the SAME concept — AFTER the cap** (D63 cross-lexicon
            // unification, `docs/notes/d63-wordnet-umls-concept-unification.md`). Structural `Exp`
            // equality on `(cat, sem)` (full IRIs, never `pretty_term` which shortens an IRI to its
            // local segment and could false-merge two senses); the same predicate as the forest-side
            // [`Self::subsume_duplicates`]. Being an equality it **cannot drop a distinct reading**.
            //
            // The ORDER — cap FIRST, then dedup — is load-bearing. The reranker ranks RAW senses
            // (pre-merge), so a cross-lexicon pair is TWO votes for ONE concept. When the reranker puts
            // a concept's WordNet sense AND its UMLS twin in its top-`cap` positions, capping first
            // keeps both and this dedup collapses them to ONE reading (the word's single best sense).
            // Dedup-BEFORE-the-cap instead dropped the twin and let the cap BACKFILL the freed slot
            // with a LOWER-ranked, contextually-wrong sense — the `event` case (2026-07-16): the ranker
            // ranked event-*happening* #1 and its UMLS twin #2, the wrong event-*circumstance* sense
            // #3; pre-cap dedup promoted circumstance into the cap, so `Each event alone …` never
            // encoded. Cap-then-dedup keeps ≤ `cap` DISTINCT concepts and never seeds past the ranker's
            // top-`cap` raw positions. (The 2026-07-11 measurement that first added the pre-cap dedup
            // found it left encoded UNCHANGED — the freed slot was "immediately refilled"; that refill
            // is this bug.) INERT until a pair is actually merged: distinct-lexicon senses carry
            // different class IRIs, so `(cat, sem)` differs and nothing collapses. O(n²) over one
            // lemma's (already cap-bounded) senses.
            // **The cap is a fragile equilibrium, and removing INVALID entries exposes that** (measured
            // 2026-07-26). The UMLS importer began pruning inflected duplicate forms
            // (`convert::is_inflection_of_sibling`) — 52 505 entries a lemma-keyed lexicon should never
            // have held. Cap-only, that moved exactly three units on the reference page: the germline
            // unit 73 -> 41 (the intended effect — a plural surface stopped carrying a singular
            // reading), and TWO units UP, 18 -> 52 and 40 -> 60, for a net +22.
            //
            // The rise is displacement, not new grammar. `entries_for("models")` and
            // `entries_for("model")` draw on different concepts, and items compete for this cap per
            // candidate and for `CELL_BEAM` per cell; removing entries frees room that refills with a
            // different category — the added skeletons pair a 2-place predicate with a ONE-place one,
            // i.e. the singular's VERB reading (`model`, `arrest`) surfacing where the plural form's
            // noun-only entries used to sit. Those two units were encoding correctly only because the
            // invalid entries happened to occupy the slots.
            //
            // So it is not an argument against pruning invalid forms — it is a second witness that the
            // cap truncates by a criterion (emission order) that carries no linguistic content. See the
            // long note above for two fixes already measured and rejected; this is the same shape.
            dedup_same_concept(&mut entries);
            // Morphological number (D63 §5.1, the Slice-1 deferral): a surface that spells the lemma
            // is singular; one morphology REDUCED to it was inflected, and a noun among its entries
            // got there by a noun reduction ([`Self::entries_through`]), so it is plural. Refine the
            // common noun's underspecified `num_any` to that number so determiner/noun agreement
            // (`every gene` ✓ / `every genes` ✗) bites at composition.
            let num = if source.spelled { "sg" } else { "pl" };
            // Simple-past verb forms whose surface differs from the past participle (`showed` vs
            // `shown`, `began` vs `begun`, `ran` vs `run`, `went` vs `gone`) are not emitted as
            // separate `fpast` entries by the WordNet importer (`head_pps` carries only the
            // participle). They reach their verb entries only by lemmatizer reduction to the base
            // lemma `c`, whose finite entry (`_fp`) carries a `pl` subject slot (`6-agr`). Relax
            // that finite subject slot to `num_any` (= `cat_fin_past`) so singular subjects
            // ("The study showed…", "The study began…") compose with simple-past verbs.
            let is_past_reduction = !source.spelled
                && source.reduced.contains(&Pos::Verb)
                && !s_lc.ends_with("ing")
                && !s_lc.ends_with('s')
                && (!surface_has_wn_verb || s_lc.ends_with("ed"));
            out.extend(entries.iter().map(|e| {
                let it = with_noun_num(&e.item, num);
                if is_past_reduction {
                    with_past_verb_num(&it)
                } else {
                    it
                }
            }));
        }
        self.closed_class_supplements(
            SpanSurface {
                surface,
                s_lc: &s_lc,
                sentence_initial,
            },
            lemmatizer,
            SenseChoice { scope, cap, ranks },
            has_imported_entry,
            ranked,
            &mut out,
        );
        // Bare-nominal shift (core-en `bnp` + the kind-subject reading, D63 §8.5 Slice 3c): a
        // determiner-less plural/mass common noun ALSO seeds its `cat_kind` copula-subject edge
        // ("Genes are cell lines" → subclass_of) and its raised bare-argument NPs (`kind_of(t)`, §7.4).
        // The SAME [`Self::bare_nominal_shifts`] rule runs here at leaf seeding and on composed cells in
        // the CKY (both chart paths), so a compound noun shifts identically to a leaf noun.
        let shifts: Vec<Item> = out
            .iter()
            .flat_map(|it| self.grammar.bare_nominal_shifts(it))
            .collect();
        out.extend(shifts);
        let trimmed = surface.trim();
        let is_identifier_or_proper_token = !trimmed.contains(' ')
            && (trimmed.chars().skip(1).any(|c| c.is_uppercase())
                || trimmed.chars().any(|c| c.is_ascii_digit()));
        if is_identifier_or_proper_token {
            let sg_shifts: Vec<Item> = out
                .iter()
                .flat_map(|it| self.grammar.kind_raised_nps(it, &self.grammar.dets.a, "sg"))
                .collect();
            out.extend(sg_shifts);
            if has_imported_entry
                && !matches!(trimmed, "I" | "A")
                && trimmed.chars().any(|c| c.is_ascii_alphabetic())
                && out.iter().any(|it| is_ctor(it.cat(), "cat_n").is_some())
                && !out.iter().any(|it| {
                    matches!(
                        is_ctor(it.cat(), "cat_n"),
                        Some([_, Exp::InductiveCtor(_, n, _)]) if n == "mass"
                    )
                })
            {
                if let (Some(cat_decl), Some(num_decl), Ok(ent_iri)) = (
                    inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                    inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Num"),
                    Iri::parse("urn:eigenius:lexicon:Entity"),
                ) {
                    let ent_cls = Exp::EigonClass(ent_iri);
                    let mass = Exp::InductiveCtor(num_decl, "mass".into(), Vec::new());
                    let mass_shifts: Vec<Item> = out
                        .iter()
                        .filter_map(|it| {
                            if let Exp::InductiveCtor(decl, name, args) = it.cat() {
                                if name == "cat_n" && args.len() == 2 && args[0] != ent_cls {
                                    let mut c = it.cost();
                                    c.sense_rank = c.sense_rank.saturating_add(2);
                                    return Some(Item::from_parts(
                                        Exp::InductiveCtor(
                                            decl.clone(),
                                            "cat_n".into(),
                                            vec![args[0].clone(), mass.clone()],
                                        ),
                                        it.sem().clone(),
                                        super::super::item::Combinator::Other,
                                        c,
                                    ));
                                }
                            }
                            None
                        })
                        .collect();
                    let had_grounded_mass = !mass_shifts.is_empty();
                    out.extend(mass_shifts);
                    if !had_grounded_mass {
                        let n_mass = Exp::InductiveCtor(
                            cat_decl,
                            "cat_n".into(),
                            vec![ent_cls.clone(), mass],
                        );
                        out.push(Item::from_parts(
                            n_mass,
                            ent_cls,
                            super::super::item::Combinator::Other,
                            super::super::item::Cost::from_sense_rank(8),
                        ));
                    }
                }
            }
        }
        // Non-finite backward VP adverb expansion: imported `data.adv` entries carry only the finite
        // backward category `(S[dcl,fin]\NP)\(S[dcl,fin]\NP)`. Emit the four non-finite verbal
        // siblings (`pass`, `ger`, `bse`, `inf`) so post-verbal adverbs also attach to passive,
        // gerund, bare-infinitive, and `to`-infinitive VPs ("queried directly", "stating precisely").
        let nonfinite_advs: Vec<Item> = out
            .iter()
            .flat_map(|it| {
                super::super::category::nonfinite_bwd_adverb_cats(it.cat())
                    .into_iter()
                    .map(|cat| Item::from_parts(cat, it.sem().clone(), it.prov(), it.cost()))
            })
            .collect();
        if !nonfinite_advs.is_empty()
            && !out
                .iter()
                .any(|it| it.prov() == super::super::item::Combinator::ScopeOperator)
        {
            let adv_cost = nonfinite_advs[0].cost();
            let adv_prov = nonfinite_advs[0].prov();
            if let (Some(cat_decl), Some(m_all)) = (
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                super::super::category::mode_value(&self.grammar.layer, MODE_ALL),
            ) {
                let ident = Exp::Lam(
                    Patt::Var("ADV#x".to_string()),
                    Arc::new(Exp::Var("ADV#x".to_string())),
                );
                let pp_cat = Exp::InductiveCtor(cat_decl.clone(), "cat_pp".into(), Vec::new());
                let fwd_pp = Exp::InductiveCtor(
                    cat_decl.clone(),
                    "fwd".into(),
                    vec![m_all.clone(), pp_cat.clone(), pp_cat],
                );
                out.push(Item::from_parts(fwd_pp, ident.clone(), adv_prov, adv_cost));
                let meas_cat =
                    Exp::InductiveCtor(cat_decl.clone(), "cat_measure".into(), Vec::new());
                let fwd_meas = Exp::InductiveCtor(
                    cat_decl.clone(),
                    "fwd".into(),
                    vec![m_all.clone(), meas_cat.clone(), meas_cat],
                );
                out.push(Item::from_parts(
                    fwd_meas,
                    ident.clone(),
                    adv_prov,
                    adv_cost,
                ));
                if let (Some(mood_decl), Some(fin_decl), Some(num_decl), Ok(ent_iri)) = (
                    inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Mood"),
                    inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Fin"),
                    inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Num"),
                    Iri::parse("urn:eigenius:lexicon:Entity"),
                ) {
                    let dcl = Exp::InductiveCtor(mood_decl, "dcl".into(), Vec::new());
                    let fin = Exp::InductiveCtor(fin_decl, "fin".into(), Vec::new());
                    let num_any = Exp::InductiveCtor(num_decl, "num_any".into(), Vec::new());
                    let s_fin =
                        Exp::InductiveCtor(cat_decl.clone(), "cat_s".into(), vec![dcl, fin]);
                    let np_any = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "cat_np".into(),
                        vec![Exp::EigonClass(ent_iri), num_any],
                    );
                    let vp_fin = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "bwd".into(),
                        vec![m_all.clone(), s_fin, np_any],
                    );
                    let bwd_vp = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "bwd".into(),
                        vec![m_all.clone(), vp_fin.clone(), vp_fin],
                    );
                    let vpadv_mod = Exp::InductiveCtor(
                        cat_decl,
                        "fwd".into(),
                        vec![m_all, bwd_vp.clone(), bwd_vp],
                    );
                    out.push(Item::from_parts(vpadv_mod, ident, adv_prov, adv_cost));
                }
            }
        }
        out.extend(nonfinite_advs);
        out
    }

    /// Closed-class paradigm completions at seed time (Batch 3):
    /// - `"both of"`: partitive quantifier reusing `"all of"`;
    /// - `"I"` (exact uppercase): 1st-person singular pronoun reusing `"we"` (`lexicon:speaker`) with `num_any`;
    /// - `"that"`: standalone demonstrative pronoun reusing `"this"` (`lexicon:anaphor`, `Combinator::Pronoun`);
    /// - `"not"`: non-finite verbal negation siblings (`pss`, `pass`, `ger`) cloned from `not_vp` (`bse`);
    /// - `"all"`: determiner-before-numeral (`the_count_subj`, `the_count_obj`) + fused-head `<det> <num>`
    ///   for `"all"`, `"the"`, `"these"`, `"those"`;
    /// - `"of"`: bare-numeral partitive siblings (`cat_num` alongside `cat_mp(u"1", value)`);
    /// - `"yours"`, `"mine"`, `"ours"`, `"theirs"`: predicative possessive `S[dcl,pred]\NP`;
    /// - `"worth"`: predicative adjective taking a saturated (`S[dcl,ger]\NP`) or patient-gapped
    ///   (`(S[dcl,ger]\NP)/NP`) gerund VP.
    fn closed_class_supplements(
        &self,
        span: SpanSurface<'_>,
        lemmatizer: &dyn Lemmatizer,
        choice: SenseChoice<'_>,
        has_imported_entry: bool,
        ranked: Option<&BTreeMap<String, u32>>,
        out: &mut Vec<Item>,
    ) {
        let SpanSurface {
            surface,
            s_lc,
            sentence_initial,
        } = span;
        let scope = choice.scope;
        use super::super::category::{subst_cat, CatSubst};
        use super::super::item::{Combinator, Cost};

        let has_prep_ctor = |items: &[Item], names: &[&str]| {
            items.iter().any(|it| {
                slash_parts(it.cat(), "fwd").is_some_and(|(_, res, _)| {
                    matches!(
                        is_ctor(res, "cat_pp_arg"),
                        Some([Exp::InductiveCtor(_, n, _)]) if names.contains(&n.as_str())
                    )
                })
            })
        };
        let is_clausal_subordinator = |items: &[Item]| {
            items.iter().any(|it| {
                slash_parts(it.cat(), "fwd").is_some_and(|(_, res, arg)| {
                    is_ctor(arg, "cat_s").is_some()
                        && (slash_parts(res, "bwd")
                            .is_some_and(|(_, s1, s2)| is_ctor(s1, "cat_s").is_some() && s1 == s2)
                            || slash_parts(res, "fwd").is_some_and(|(_, s1, s2)| {
                                is_ctor(s1, "cat_s").is_some() && s1 == s2
                            }))
                })
            })
        };
        // Comma-prefixed clausal subordinator spans (`, because`, `, while`, `, although`, etc.):
        // delegate directly to the subordinator's lexical entries when it is a clausal subordinator.
        if let Some(sub) = s_lc.strip_prefix(", ") {
            let sub_items: Vec<Item> = self
                .scoped(self.lex.entries_for(sub), scope)
                .into_iter()
                .map(|e| e.item)
                .collect();
            if is_clausal_subordinator(&sub_items) {
                out.extend(sub_items);
            }
        }
        // Sentence-initial capitalized coordinating conjunctions (`And`, `But`, `Or`):
        if surface
            .trim()
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_uppercase())
            && matches!(
                self.grammar.reserved.kind(s_lc),
                Some(
                    super::super::reserved::ReservedKind::CoordAnd
                        | super::super::reserved::ReservedKind::CoordOr
                        | super::super::reserved::ReservedKind::ContrastiveBut
                )
            )
        {
            if let (Some(cat_decl), Some(mood_decl), Some(fin_decl), Some(m_all)) = (
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Mood"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Fin"),
                super::super::category::mode_value(&self.grammar.layer, MODE_ALL),
            ) {
                let dcl = Exp::InductiveCtor(mood_decl, "dcl".into(), Vec::new());
                let fin = Exp::InductiveCtor(fin_decl, "fin".into(), Vec::new());
                let s_fin = Exp::InductiveCtor(cat_decl.clone(), "cat_s".into(), vec![dcl, fin]);
                let s_mod =
                    Exp::InductiveCtor(cat_decl, "fwd".into(), vec![m_all, s_fin.clone(), s_fin]);
                let ident = Exp::Lam(
                    Patt::Var("__disc_p".into()),
                    Arc::new(Exp::Var("__disc_p".into())),
                );
                out.push(Item::new(s_mod, ident));
            }
        }
        // Reflexive pronouns (`-self` / `-selves`) emphatic NP and N post-modifiers:
        if (s_lc.ends_with("self") || s_lc.ends_with("selves"))
            && out
                .iter()
                .any(|it| crate::dcg::holes::is_bare_pronoun_sem(it.sem()))
        {
            if let (Some(cat_decl), Some(m_all)) = (
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                super::super::category::mode_value(&self.grammar.layer, MODE_ALL),
            ) {
                let ident = Exp::Lam(
                    Patt::Var("__refl_x".into()),
                    Arc::new(Exp::Var("__refl_x".into())),
                );
                for head_ctor in ["cat_np", "cat_n"] {
                    let arg = Exp::InductiveCtor(
                        cat_decl.clone(),
                        head_ctor.into(),
                        vec![Exp::Var("REFL#T".into()), Exp::Var("REFL#n".into())],
                    );
                    let bwd_mod = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "bwd".into(),
                        vec![m_all.clone(), arg.clone(), arg],
                    );
                    out.push(Item::new(bwd_mod, ident.clone()));
                }
            }
        }
        // Category-keyed post-modification (`cat_pp`, `S[dcl,adj]\NP`, `S[dcl,pass]\NP`, `S[dcl,ger]\NP`)
        // for closed-class indefinite generalized quantifiers (`nothing`, `something`, `anything`,
        // `everything`, `someone`, `somebody`, `anyone`, `anybody`, `everyone`, `everybody`, `nobody`).
        // Keyed on the item's GQ category shape in `out` (before `bare_nominal_shifts` runs).
        if let (Some(cat_decl), Some(m_all), Some(adj_cat), Some(and_iri)) = (
            inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
            super::super::category::mode_value(&self.grammar.layer, MODE_ALL),
            predicative_adjective_cat(&self.grammar.layer),
            inductive_iri(&self.grammar.layer, "urn:eigenius:logic:And"),
        ) {
            let pp_cat = Exp::InductiveCtor(cat_decl.clone(), "cat_pp".into(), Vec::new());
            let mut mod_cats = vec![pp_cat, adj_cat.clone()];
            if let Some((m_vp, s_cat, np_cat)) = slash_parts(&adj_cat, "bwd") {
                let cp_cat = Exp::InductiveCtor(cat_decl.clone(), "cat_cp".into(), Vec::new());
                mod_cats.push(Exp::InductiveCtor(
                    cat_decl.clone(),
                    "fwd".into(),
                    vec![m_vp.clone(), cp_cat, np_cat.clone()],
                ));
                if let Some([mood, Exp::InductiveCtor(fin_decl, _, _)]) = is_ctor(s_cat, "cat_s") {
                    for f_name in ["pass", "ger"] {
                        let f = Exp::InductiveCtor(fin_decl.clone(), f_name.into(), Vec::new());
                        let s_f = Exp::InductiveCtor(
                            cat_decl.clone(),
                            "cat_s".into(),
                            vec![mood.clone(), f],
                        );
                        mod_cats.push(Exp::InductiveCtor(
                            cat_decl.clone(),
                            "bwd".into(),
                            vec![m_vp.clone(), s_f, np_cat.clone()],
                        ));
                    }
                }
            }
            let is_entity_np = |c: &Exp| {
                matches!(
                    is_ctor(c, "cat_np"),
                    Some([Exp::EigonClass(iri), _])
                        if iri.as_str() == "urn:eigenius:lexicon:Entity"
                )
            };
            let mut postmod_gqs = Vec::new();
            for it in out.iter() {
                let is_subj_gq = slash_parts(it.cat(), "fwd").is_some_and(|(_, res, arg)| {
                    is_ctor(res, "cat_s").is_some()
                        && slash_parts(arg, "bwd").is_some_and(|(_, s2, np)| {
                            is_ctor(s2, "cat_s").is_some() && is_entity_np(np)
                        })
                });
                let is_obj_gq = slash_parts(it.cat(), "bwd").is_some_and(|(_, res, arg)| {
                    slash_parts(res, "bwd").is_some_and(|(_, s1, _)| is_ctor(s1, "cat_s").is_some())
                        && slash_parts(arg, "fwd")
                            .is_some_and(|(_, vp2, np_obj)| vp2 == res && is_entity_np(np_obj))
                });
                if is_subj_gq {
                    let p_var = "__indef_P";
                    let v_var = "__indef_V";
                    let x_var = "__indef_x";
                    let px = Exp::App(
                        Arc::new(Exp::Var(p_var.into())),
                        Arc::new(Exp::Var(x_var.into())),
                    );
                    let vx = Exp::App(
                        Arc::new(Exp::Var(v_var.into())),
                        Arc::new(Exp::Var(x_var.into())),
                    );
                    let conj = Exp::const_applied(and_iri.clone(), Vec::new(), vec![px, vx]);
                    let lam_x = Exp::Lam(Patt::Var(x_var.into()), Arc::new(conj));
                    let applied = Exp::App(Arc::new(it.sem().clone()), Arc::new(lam_x));
                    let sem = Exp::Lam(
                        Patt::Var(p_var.into()),
                        Arc::new(Exp::Lam(Patt::Var(v_var.into()), Arc::new(applied))),
                    );
                    for mc in &mod_cats {
                        let cat = Exp::InductiveCtor(
                            cat_decl.clone(),
                            "fwd".into(),
                            vec![m_all.clone(), it.cat().clone(), mc.clone()],
                        );
                        postmod_gqs.push(Item::from_parts(cat, sem.clone(), it.prov(), it.cost()));
                    }
                } else if is_obj_gq {
                    let p_var = "__indef_P";
                    let tv_var = "__indef_TV";
                    let x_var = "__indef_x";
                    let s_var = "__indef_s";
                    let px = Exp::App(
                        Arc::new(Exp::Var(p_var.into())),
                        Arc::new(Exp::Var(x_var.into())),
                    );
                    let tvxs = Exp::App(
                        Arc::new(Exp::App(
                            Arc::new(Exp::Var(tv_var.into())),
                            Arc::new(Exp::Var(x_var.into())),
                        )),
                        Arc::new(Exp::Var(s_var.into())),
                    );
                    let conj = Exp::const_applied(and_iri.clone(), Vec::new(), vec![px, tvxs]);
                    let lam_xs = Exp::Lam(
                        Patt::Var(x_var.into()),
                        Arc::new(Exp::Lam(Patt::Var(s_var.into()), Arc::new(conj))),
                    );
                    let applied = Exp::App(Arc::new(it.sem().clone()), Arc::new(lam_xs));
                    let sem = Exp::Lam(
                        Patt::Var(p_var.into()),
                        Arc::new(Exp::Lam(Patt::Var(tv_var.into()), Arc::new(applied))),
                    );
                    for mc in &mod_cats {
                        let cat = Exp::InductiveCtor(
                            cat_decl.clone(),
                            "fwd".into(),
                            vec![m_all.clone(), it.cat().clone(), mc.clone()],
                        );
                        postmod_gqs.push(Item::from_parts(cat, sem.clone(), it.prov(), it.cost()));
                    }
                }
            }
            out.extend(postmod_gqs);
        }
        // Non-finite verbal negation siblings (`pss`, `pass`, `ger`, `fin`) and backward TV negation
        // derived from any `ScopeOperator` item negating a base VP `fwd(_, S[dcl,bse]\NP, S[dcl,bse]\NP)`.
        if out.iter().any(|it| {
            it.prov() == Combinator::ScopeOperator
                && slash_parts(it.cat(), "fwd").is_some_and(|(_, r, a)| {
                    r == a
                        && slash_parts(r, "bwd").is_some_and(|(_, s, _)| {
                            matches!(
                                is_ctor(s, "cat_s"),
                                Some([_, Exp::InductiveCtor(_, f, _)]) if f == "bse"
                            )
                        })
                })
        }) {
            let mut neg_nonfinite = Vec::new();
            for it in out.iter() {
                if let Some((m_outer, res_vp, arg_vp)) = slash_parts(it.cat(), "fwd") {
                    if res_vp == arg_vp {
                        if let Some((m_vp, s_cat, np_cat)) = slash_parts(res_vp, "bwd") {
                            if let Some([mood, Exp::InductiveCtor(fin_decl, fin_name, _)]) =
                                is_ctor(s_cat, "cat_s")
                            {
                                if fin_name == "bse" {
                                    if let Exp::InductiveCtor(cat_decl, _, _) = it.cat() {
                                        for target_fin in ["pss", "pass", "ger", "fin"] {
                                            let f = Exp::InductiveCtor(
                                                fin_decl.clone(),
                                                target_fin.into(),
                                                Vec::new(),
                                            );
                                            let s_new = Exp::InductiveCtor(
                                                cat_decl.clone(),
                                                "cat_s".into(),
                                                vec![mood.clone(), f],
                                            );
                                            let vp_new = Exp::InductiveCtor(
                                                cat_decl.clone(),
                                                "bwd".into(),
                                                vec![m_vp.clone(), s_new, np_cat.clone()],
                                            );
                                            let cat_new = Exp::InductiveCtor(
                                                cat_decl.clone(),
                                                "fwd".into(),
                                                vec![m_outer.clone(), vp_new.clone(), vp_new],
                                            );
                                            neg_nonfinite.push(Item::from_parts(
                                                cat_new,
                                                it.sem().clone(),
                                                it.prov(),
                                                it.cost(),
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            out.extend(neg_nonfinite);
            if let (
                Some(cat_decl),
                Some(mood_decl),
                Some(fin_decl),
                Some(num_decl),
                Some(m_all),
                Some(false_iri),
                Ok(ent_iri),
            ) = (
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Mood"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Fin"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Num"),
                super::super::category::mode_value(&self.grammar.layer, MODE_ALL),
                inductive_iri(&self.grammar.layer, "urn:eigenius:logic:False"),
                Iri::parse("urn:eigenius:lexicon:Entity"),
            ) {
                let dcl = Exp::InductiveCtor(mood_decl, "dcl".into(), Vec::new());
                let num_any = Exp::InductiveCtor(num_decl, "num_any".into(), Vec::new());
                let np_any = Exp::InductiveCtor(
                    cat_decl.clone(),
                    "cat_np".into(),
                    vec![Exp::EigonClass(ent_iri), num_any],
                );
                let tv_v = "__not_TV";
                let o_v = "__not_o";
                let s_v = "__not_s";
                let app_tv = Exp::App(
                    Arc::new(Exp::App(
                        Arc::new(Exp::Var(tv_v.into())),
                        Arc::new(Exp::Var(o_v.into())),
                    )),
                    Arc::new(Exp::Var(s_v.into())),
                );
                let neg_body = Exp::Arrow(
                    Arc::new(app_tv),
                    Arc::new(Exp::Const(false_iri, Vec::new())),
                );
                let sem = Exp::Lam(
                    Patt::Var(tv_v.into()),
                    Arc::new(Exp::Lam(
                        Patt::Var(o_v.into()),
                        Arc::new(Exp::Lam(Patt::Var(s_v.into()), Arc::new(neg_body))),
                    )),
                );
                for f_name in ["fin", "bse"] {
                    let f = Exp::InductiveCtor(fin_decl.clone(), f_name.into(), Vec::new());
                    let s_f =
                        Exp::InductiveCtor(cat_decl.clone(), "cat_s".into(), vec![dcl.clone(), f]);
                    let vp_f = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "bwd".into(),
                        vec![m_all.clone(), s_f, np_any.clone()],
                    );
                    let tv_f = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "fwd".into(),
                        vec![m_all.clone(), vp_f, np_any.clone()],
                    );
                    for dir in ["bwd", "fwd"] {
                        let mod_tv = Exp::InductiveCtor(
                            cat_decl.clone(),
                            dir.into(),
                            vec![m_all.clone(), tv_f.clone(), tv_f.clone()],
                        );
                        out.push(Item::new(mod_tv, sem.clone()));
                    }
                }
            }
        }
        // Closed-class negative frequency adverb `never`: replaces affirmative WordNet manner senses
        // with scope-bearing logical negation over verbal/adjectival/predicative VPs, TVs, and clauses.
        if s_lc == "never" {
            if let (
                Some(cat_decl),
                Some(mood_decl),
                Some(fin_decl),
                Some(num_decl),
                Some(m_all),
                Some(false_iri),
                Ok(ent_iri),
            ) = (
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Mood"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Fin"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Num"),
                super::super::category::mode_value(&self.grammar.layer, MODE_ALL),
                inductive_iri(&self.grammar.layer, "urn:eigenius:logic:False"),
                Iri::parse("urn:eigenius:lexicon:Entity"),
            ) {
                out.clear();
                let false_prop = Exp::Const(false_iri, Vec::new());
                let dcl = Exp::InductiveCtor(mood_decl, "dcl".into(), Vec::new());
                let ent_cls = Exp::EigonClass(ent_iri);
                let neg_vp_sem = Exp::Lam(
                    Patt::Var("__nev_P".into()),
                    Arc::new(Exp::Lam(
                        Patt::Var("__nev_s".into()),
                        Arc::new(Exp::Arrow(
                            Arc::new(Exp::App(
                                Arc::new(Exp::Var("__nev_P".into())),
                                Arc::new(Exp::Var("__nev_s".into())),
                            )),
                            Arc::new(false_prop.clone()),
                        )),
                    )),
                );
                for (f_name, n_name) in [
                    ("bse", "num_any"),
                    ("adj", "num_any"),
                    ("pred", "num_any"),
                    ("pass", "num_any"),
                    ("pss", "num_any"),
                    ("ger", "num_any"),
                    ("inf", "num_any"),
                    ("fin", "num_any"),
                    ("fin", "sg"),
                    ("fin", "pl"),
                ] {
                    let f = Exp::InductiveCtor(fin_decl.clone(), f_name.into(), Vec::new());
                    let n = Exp::InductiveCtor(num_decl.clone(), n_name.into(), Vec::new());
                    let s_f =
                        Exp::InductiveCtor(cat_decl.clone(), "cat_s".into(), vec![dcl.clone(), f]);
                    let np_n = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "cat_np".into(),
                        vec![ent_cls.clone(), n],
                    );
                    let vp = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "bwd".into(),
                        vec![m_all.clone(), s_f, np_n],
                    );
                    let mod_vp = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "fwd".into(),
                        vec![m_all.clone(), vp.clone(), vp],
                    );
                    out.push(Item::from_parts(
                        mod_vp,
                        neg_vp_sem.clone(),
                        Combinator::ScopeOperator,
                        Cost::ZERO,
                    ));
                }
                let num_any = Exp::InductiveCtor(num_decl.clone(), "num_any".into(), Vec::new());
                let np_any = Exp::InductiveCtor(
                    cat_decl.clone(),
                    "cat_np".into(),
                    vec![ent_cls.clone(), num_any],
                );
                let neg_tv_sem = Exp::Lam(
                    Patt::Var("__nev_TV".into()),
                    Arc::new(Exp::Lam(
                        Patt::Var("__nev_o".into()),
                        Arc::new(Exp::Lam(
                            Patt::Var("__nev_s".into()),
                            Arc::new(Exp::Arrow(
                                Arc::new(Exp::App(
                                    Arc::new(Exp::App(
                                        Arc::new(Exp::Var("__nev_TV".into())),
                                        Arc::new(Exp::Var("__nev_o".into())),
                                    )),
                                    Arc::new(Exp::Var("__nev_s".into())),
                                )),
                                Arc::new(false_prop.clone()),
                            )),
                        )),
                    )),
                );
                for (f_name, n_name) in [
                    ("fin", "num_any"),
                    ("fin", "sg"),
                    ("fin", "pl"),
                    ("bse", "num_any"),
                ] {
                    let f = Exp::InductiveCtor(fin_decl.clone(), f_name.into(), Vec::new());
                    let n = Exp::InductiveCtor(num_decl.clone(), n_name.into(), Vec::new());
                    let s_f =
                        Exp::InductiveCtor(cat_decl.clone(), "cat_s".into(), vec![dcl.clone(), f]);
                    let np_n = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "cat_np".into(),
                        vec![ent_cls.clone(), n],
                    );
                    let vp_f = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "bwd".into(),
                        vec![m_all.clone(), s_f, np_n],
                    );
                    let tv_f = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "fwd".into(),
                        vec![m_all.clone(), vp_f, np_any.clone()],
                    );
                    let mod_tv = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "fwd".into(),
                        vec![m_all.clone(), tv_f.clone(), tv_f],
                    );
                    out.push(Item::from_parts(
                        mod_tv,
                        neg_tv_sem.clone(),
                        Combinator::ScopeOperator,
                        Cost::ZERO,
                    ));
                }
                let f_fin = Exp::InductiveCtor(fin_decl, "fin".into(), Vec::new());
                let s_fin = Exp::InductiveCtor(cat_decl.clone(), "cat_s".into(), vec![dcl, f_fin]);
                let s_mod =
                    Exp::InductiveCtor(cat_decl, "fwd".into(), vec![m_all, s_fin.clone(), s_fin]);
                let neg_s_sem = Exp::Lam(
                    Patt::Var("__nev_p".into()),
                    Arc::new(Exp::Arrow(
                        Arc::new(Exp::Var("__nev_p".into())),
                        Arc::new(false_prop),
                    )),
                );
                out.push(Item::from_parts(
                    s_mod,
                    neg_s_sem,
                    Combinator::ScopeOperator,
                    Cost::ZERO,
                ));
                return;
            }
        }
        // Modal and negative `to`-infinitive predicative adjectives (`able`, `unable`, `incapable`,
        // `impossible`, `unlikely`, `unwilling`): `(S[dcl,pred]\NP)/(S[dcl,inf]\NP)` and
        // `cat_pp/(S[dcl,inf]\NP)` so negative polarity wraps the infinitive complement rather than
        // conjoining affirmatively via `pred_infinitive`.
        if matches!(
            s_lc,
            "able" | "unable" | "incapable" | "impossible" | "unlikely" | "unwilling"
        ) {
            if let (
                Some(cat_decl),
                Some(mood_decl),
                Some(fin_decl),
                Some(num_decl),
                Some(m_all),
                Some(false_iri),
                Ok(poss_iri),
                Ok(ent_iri),
            ) = (
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Mood"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Fin"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Num"),
                super::super::category::mode_value(&self.grammar.layer, MODE_ALL),
                inductive_iri(&self.grammar.layer, "urn:eigenius:logic:False"),
                Iri::parse("urn:eigenius:logic:Possible"),
                Iri::parse("urn:eigenius:lexicon:Entity"),
            ) {
                let dcl = Exp::InductiveCtor(mood_decl, "dcl".into(), Vec::new());
                let num_any = Exp::InductiveCtor(num_decl, "num_any".into(), Vec::new());
                let np_any = Exp::InductiveCtor(
                    cat_decl.clone(),
                    "cat_np".into(),
                    vec![Exp::EigonClass(ent_iri), num_any],
                );
                let f_pred = Exp::InductiveCtor(fin_decl.clone(), "pred".into(), Vec::new());
                let f_inf = Exp::InductiveCtor(fin_decl, "inf".into(), Vec::new());
                let s_pred =
                    Exp::InductiveCtor(cat_decl.clone(), "cat_s".into(), vec![dcl.clone(), f_pred]);
                let s_inf = Exp::InductiveCtor(cat_decl.clone(), "cat_s".into(), vec![dcl, f_inf]);
                let vp_pred = Exp::InductiveCtor(
                    cat_decl.clone(),
                    "bwd".into(),
                    vec![m_all.clone(), s_pred, np_any.clone()],
                );
                let vp_inf = Exp::InductiveCtor(
                    cat_decl.clone(),
                    "bwd".into(),
                    vec![m_all.clone(), s_inf, np_any],
                );
                let pred_inf_cat = Exp::InductiveCtor(
                    cat_decl.clone(),
                    "fwd".into(),
                    vec![m_all.clone(), vp_pred, vp_inf.clone()],
                );
                let pp_cat = Exp::InductiveCtor(cat_decl.clone(), "cat_pp".into(), Vec::new());
                let pp_inf_cat =
                    Exp::InductiveCtor(cat_decl, "fwd".into(), vec![m_all, pp_cat, vp_inf]);
                let v_s = Exp::App(
                    Arc::new(Exp::Var("__abil_V".into())),
                    Arc::new(Exp::Var("__abil_s".into())),
                );
                let poss_vs = Exp::App(Arc::new(Exp::EigonAxiom(poss_iri)), Arc::new(v_s.clone()));
                let false_prop = Exp::Const(false_iri, Vec::new());
                let body = match s_lc {
                    "able" => poss_vs,
                    "unable" | "incapable" | "impossible" => {
                        Exp::Arrow(Arc::new(poss_vs), Arc::new(false_prop))
                    }
                    _ => Exp::Arrow(Arc::new(v_s), Arc::new(false_prop)),
                };
                let sem = Exp::Lam(
                    Patt::Var("__abil_V".into()),
                    Arc::new(Exp::Lam(Patt::Var("__abil_s".into()), Arc::new(body))),
                );
                out.push(Item::from_parts(
                    pred_inf_cat,
                    sem.clone(),
                    Combinator::ScopeOperator,
                    Cost::ZERO,
                ));
                out.push(Item::from_parts(
                    pp_inf_cat,
                    sem,
                    Combinator::ScopeOperator,
                    Cost::ZERO,
                ));
            }
        }
        // Pre-NP modifier GQ expansion: any closed-class pre-NP modifier `fwd(_, cat_np(Entity, sg), cat_np(Entity, sg))`
        // (`all`, `both`, `only`) also modifies generalized quantifiers (`all the variants`, `both these regions`,
        // `only a single variant`).
        if !has_imported_entry
            && out.iter().any(|it| {
                slash_parts(it.cat(), "fwd").is_some_and(|(_, r, a)| {
                    r == a
                        && matches!(
                            is_ctor(r, "cat_np"),
                            Some([Exp::EigonClass(iri), Exp::InductiveCtor(_, n, _)])
                                if iri.as_str() == "urn:eigenius:lexicon:Entity" && n == "sg"
                        )
                })
            })
        {
            if let (Some(cat_decl), Some(mood_decl), Some(m_all)) = (
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Mood"),
                super::super::category::mode_value(&self.grammar.layer, MODE_ALL),
            ) {
                let ident = Exp::Lam(
                    Patt::Var("__gq_mod_Q".into()),
                    Arc::new(Exp::Var("__gq_mod_Q".into())),
                );
                for e in self.lex.entries_for("something") {
                    let gq_cat = e.item.cat().clone();
                    let gq_mod = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "fwd".into(),
                        vec![m_all.clone(), gq_cat.clone(), gq_cat],
                    );
                    out.push(Item::new(gq_mod, ident.clone()));
                }
                if !out
                    .iter()
                    .any(|it| is_ctor(it.cat(), "cat_forall").is_some())
                {
                    let dcl = Exp::InductiveCtor(mood_decl, "dcl".into(), Vec::new());
                    let s1 = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "cat_s".into(),
                        vec![dcl.clone(), Exp::Var("ONLY#f1".into())],
                    );
                    let s2 = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "cat_s".into(),
                        vec![dcl, Exp::Var("ONLY#f2".into())],
                    );
                    let np_t = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "cat_np".into(),
                        vec![Exp::Var("ONLY#T".into()), Exp::Var("ONLY#n".into())],
                    );
                    let vp_t = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "bwd".into(),
                        vec![m_all.clone(), s2, np_t],
                    );
                    let gq_subj = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "fwd".into(),
                        vec![m_all.clone(), s1, vp_t],
                    );
                    let only_gq = Exp::InductiveCtor(
                        cat_decl,
                        "fwd".into(),
                        vec![m_all, gq_subj.clone(), gq_subj],
                    );
                    out.push(Item::from_parts(
                        only_gq,
                        ident,
                        Combinator::Other,
                        Cost::from_sense_rank(4),
                    ));
                }
            }
        }
        // Superlative measure-phrase modifier (`the lowest 10%`) derived from `the_count_plain`:
        if out.iter().any(|it| {
            slash_parts(it.cat(), "fwd").is_some_and(|(_, r, a)| {
                is_ctor(a, "cat_num").is_some()
                    && matches!(
                        is_ctor(r, "cat_forall"),
                        Some([Exp::InductiveCtor(_, n, _), Exp::Lam(_, body)])
                            if n == "pl" && is_ctor(body, "cat_np").is_some()
                    )
            })
        }) {
            if let (Some(cat_decl), Some(m_all)) = (
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                super::super::category::mode_value(&self.grammar.layer, MODE_ALL),
            ) {
                if let Some(mp_one) = super::super::category::measure_phrase_cat(
                    &self.grammar.layer,
                    &crate::units::Unit::dimensionless(),
                    crate::units::convert::Reading::Value,
                ) {
                    let mp_mod = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "fwd".into(),
                        vec![m_all.clone(), mp_one.clone(), mp_one],
                    );
                    let sup_mp_cat = Exp::InductiveCtor(
                        cat_decl,
                        "fwd".into(),
                        vec![
                            m_all,
                            mp_mod,
                            super::super::rules::combinators::cat_sup_mod_cat(),
                        ],
                    );
                    let sem_sup_mp = Exp::Lam(
                        Patt::Var("__tsm_mu".into()),
                        Arc::new(Exp::Lam(
                            Patt::Var("__tsm_q".into()),
                            Arc::new(Exp::Var("__tsm_q".into())),
                        )),
                    );
                    out.push(Item::new(sup_mp_cat, sem_sup_mp));
                }
            }
        }
        // Category-keyed fused-head `<det> <num>` (`all 3`, `the 4`, `these 5`, `those 2`) and
        // partitive `of <num>` (`2 of the 5`): derived from any plural `fwd(m, cat_forall(pl, λT. body), cat_num)`
        // and any `bwd(m, fwd(...), cat_mp(_))` item in `out`.
        if let Ok(ent_iri) = Iri::parse("urn:eigenius:lexicon:Entity") {
            let entity_cls = Exp::EigonClass(ent_iri);
            let mut fused = Vec::new();
            for it in out.iter() {
                if let Some((m, res, arg)) = slash_parts(it.cat(), "fwd") {
                    if is_ctor(arg, "cat_num").is_some() {
                        if let Some(
                            [Exp::InductiveCtor(_, num_name, _), Exp::Lam(Patt::Var(tvar), body)],
                        ) = is_ctor(res, "cat_forall")
                        {
                            if num_name == "pl" && is_ctor(body, "cat_np").is_none() {
                                if let Exp::InductiveCtor(cat_decl, _, _) = it.cat() {
                                    let mut subst = CatSubst::new();
                                    subst.insert(tvar.clone(), entity_cls.clone());
                                    let fused_res = subst_cat(body, &subst);
                                    let fused_cat = Exp::InductiveCtor(
                                        cat_decl.clone(),
                                        "fwd".into(),
                                        vec![m.clone(), fused_res, arg.clone()],
                                    );
                                    let q_var = "__fh_q";
                                    let fused_sem = Exp::Lam(
                                        Patt::Var(q_var.into()),
                                        Arc::new(Exp::App(
                                            Arc::new(Exp::App(
                                                Arc::new(it.sem().clone()),
                                                Arc::new(Exp::Var(q_var.into())),
                                            )),
                                            Arc::new(entity_cls.clone()),
                                        )),
                                    );
                                    fused.push(Item::from_parts(
                                        fused_cat,
                                        fused_sem,
                                        Combinator::Other,
                                        it.cost(),
                                    ));
                                }
                            }
                        }
                    }
                }
            }
            out.extend(fused);
        }
        {
            let mut num_partitives = Vec::new();
            for it in out.iter() {
                if let Some((m, res, arg)) = slash_parts(it.cat(), "bwd") {
                    if is_ctor(arg, "cat_mp").is_some() && is_ctor(res, "fwd").is_some() {
                        if let Exp::InductiveCtor(cat_decl, _, _) = it.cat() {
                            let num_cat =
                                Exp::InductiveCtor(cat_decl.clone(), "cat_num".into(), Vec::new());
                            let new_cat = Exp::InductiveCtor(
                                cat_decl.clone(),
                                "bwd".into(),
                                vec![m.clone(), res.clone(), num_cat],
                            );
                            num_partitives.push(Item::from_parts(
                                new_cat,
                                it.sem().clone(),
                                it.prov(),
                                it.cost(),
                            ));
                        }
                    }
                }
            }
            out.extend(num_partitives);
        }
        // Specialize polymorphic `cat_unit_forall` measure-phrase prepositions and bounds to
        // bare numerals (`cat_num`) and fold factors (`cat_factor`):
        if let Some(cat_decl) = inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat") {
            let num_cat = Exp::InductiveCtor(cat_decl.clone(), "cat_num".into(), Vec::new());
            let fac_cat = Exp::InductiveCtor(cat_decl.clone(), "cat_factor".into(), Vec::new());
            let unit_one = Exp::LitUnit(crate::units::Unit::dimensionless());
            let is_at_or_by = has_prep_ctor(out, &["prep_at", "prep_by"]);
            let is_by = has_prep_ctor(out, &["prep_by"]);
            let bound_mode = out.iter().find_map(|it| {
                if let Some([Exp::Lam(Patt::Var(_), body)]) = is_ctor(it.cat(), "cat_unit_forall") {
                    if let Some((m, res, arg)) = slash_parts(body, "fwd") {
                        if is_ctor(arg, "cat_mp").is_some()
                            && (is_ctor(res, "cat_mpc").is_some()
                                || (is_ctor(res, "cat_mp").is_some() && res == arg))
                        {
                            return Some(m.clone());
                        }
                    }
                }
                None
            });
            let mut unit_specs = Vec::new();
            if let Some(m) = bound_mode {
                let fac_mod = Exp::InductiveCtor(
                    cat_decl.clone(),
                    "fwd".into(),
                    vec![m.clone(), fac_cat.clone(), fac_cat.clone()],
                );
                let num_mod = Exp::InductiveCtor(
                    cat_decl.clone(),
                    "fwd".into(),
                    vec![m, num_cat.clone(), num_cat.clone()],
                );
                let ident = Exp::Lam(
                    Patt::Var("__fac_x".into()),
                    Arc::new(Exp::Var("__fac_x".into())),
                );
                if !out.iter().any(|ex| ex.cat() == &fac_mod) {
                    unit_specs.push(Item::new(fac_mod, ident.clone()));
                }
                if !out.iter().any(|ex| ex.cat() == &num_mod) {
                    unit_specs.push(Item::new(num_mod, ident));
                }
            } else {
                for it in out.iter() {
                    if let Some([Exp::Lam(Patt::Var(_uvar), body)]) =
                        is_ctor(it.cat(), "cat_unit_forall")
                    {
                        if let Some((m, res, arg)) = slash_parts(body, "fwd") {
                            if is_ctor(arg, "cat_mp").is_some() {
                                if !is_by && (!is_at_or_by || is_ctor(res, "cat_pp").is_some()) {
                                    let new_cat = Exp::InductiveCtor(
                                        cat_decl.clone(),
                                        "fwd".into(),
                                        vec![m.clone(), res.clone(), num_cat.clone()],
                                    );
                                    let new_sem = Exp::App(
                                        Arc::new(it.sem().clone()),
                                        Arc::new(unit_one.clone()),
                                    );
                                    unit_specs.push(Item::from_parts(
                                        new_cat,
                                        new_sem,
                                        it.prov(),
                                        it.cost(),
                                    ));
                                } else if is_by && slash_parts(res, "bwd").is_some() {
                                    let new_cat = Exp::InductiveCtor(
                                        cat_decl.clone(),
                                        "fwd".into(),
                                        vec![m.clone(), res.clone(), fac_cat.clone()],
                                    );
                                    let new_sem = Exp::App(
                                        Arc::new(it.sem().clone()),
                                        Arc::new(unit_one.clone()),
                                    );
                                    unit_specs.push(Item::from_parts(
                                        new_cat,
                                        new_sem,
                                        it.prov(),
                                        it.cost(),
                                    ));
                                }
                            }
                        }
                    }
                }
            }
            out.extend(unit_specs);
        }
        {
            let has_dir_prep = has_prep_ctor(out, &["prep_to", "prep_from"]);
            let mut nonfin_preps = Vec::new();
            for it in out.iter() {
                if let Some((m_outer, res_mod, np_arg)) = slash_parts(it.cat(), "fwd") {
                    if let Some((m_bwd, vp1, vp2)) = slash_parts(res_mod, "bwd") {
                        if vp1 == vp2 {
                            if let Some((m_vp, s_cat, np_subj)) = slash_parts(vp1, "bwd") {
                                if let Some([mood, Exp::InductiveCtor(fin_decl, fin_name, _)]) =
                                    is_ctor(s_cat, "cat_s")
                                {
                                    if fin_name == "fin" {
                                        if let Exp::InductiveCtor(cat_decl, _, _) = it.cat() {
                                            let target_fins: &[&str] = if has_dir_prep {
                                                &["bse", "inf", "ger", "pss", "pass", "adj"]
                                            } else {
                                                &["bse", "inf", "ger", "pss", "pass"]
                                            };
                                            for &target_fin in target_fins {
                                                let f = Exp::InductiveCtor(
                                                    fin_decl.clone(),
                                                    target_fin.into(),
                                                    Vec::new(),
                                                );
                                                let s_new = Exp::InductiveCtor(
                                                    cat_decl.clone(),
                                                    "cat_s".into(),
                                                    vec![mood.clone(), f],
                                                );
                                                let vp_new = Exp::InductiveCtor(
                                                    cat_decl.clone(),
                                                    "bwd".into(),
                                                    vec![m_vp.clone(), s_new, np_subj.clone()],
                                                );
                                                let mod_new = Exp::InductiveCtor(
                                                    cat_decl.clone(),
                                                    "bwd".into(),
                                                    vec![m_bwd.clone(), vp_new.clone(), vp_new],
                                                );
                                                let cat_new = Exp::InductiveCtor(
                                                    cat_decl.clone(),
                                                    "fwd".into(),
                                                    vec![m_outer.clone(), mod_new, np_arg.clone()],
                                                );
                                                if !out.iter().any(|ex| ex.cat() == &cat_new) {
                                                    nonfin_preps.push(Item::from_parts(
                                                        cat_new,
                                                        it.sem().clone(),
                                                        it.prov(),
                                                        it.cost(),
                                                    ));
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            out.extend(nonfin_preps);
        }
        // Preposition stranding (`to act against`, `to fall back on`, `that the model is used for`):
        // lift a VP-adjunct `((S[dcl,f]\NP)\(S[dcl,f]\NP))/NP` into `((S[dcl,f]\NP)/NP)\(S[dcl,f]\NP)`.
        if has_prep_ctor(
            out,
            &[
                "prep_against",
                "prep_on",
                "prep_for",
                "prep_with",
                "prep_to",
                "prep_in",
                "prep_from",
            ],
        ) {
            let mut stranded = Vec::new();
            for it in out.iter() {
                if let Some((m_outer, res_mod, np_arg)) = slash_parts(it.cat(), "fwd") {
                    if is_ctor(np_arg, "cat_np").is_some() {
                        if let Some((m_bwd, vp1, vp2)) = slash_parts(res_mod, "bwd") {
                            if vp1 == vp2 {
                                if let Some((_m_vp, s_cat, _np_subj)) = slash_parts(vp1, "bwd") {
                                    if let Some([_mood, Exp::InductiveCtor(_, fin_name, _)]) =
                                        is_ctor(s_cat, "cat_s")
                                    {
                                        if matches!(
                                            fin_name.as_str(),
                                            "fin" | "bse" | "inf" | "pss"
                                        ) {
                                            if let Exp::InductiveCtor(cat_decl, _, _) = it.cat() {
                                                let tv_f = Exp::InductiveCtor(
                                                    cat_decl.clone(),
                                                    "fwd".into(),
                                                    vec![
                                                        m_outer.clone(),
                                                        vp1.clone(),
                                                        np_arg.clone(),
                                                    ],
                                                );
                                                let strand_cat = Exp::InductiveCtor(
                                                    cat_decl.clone(),
                                                    "bwd".into(),
                                                    vec![m_bwd.clone(), tv_f, vp1.clone()],
                                                );
                                                let v_var = "__str_V";
                                                let x_var = "__str_x";
                                                let s_var = "__str_s";
                                                let body = Exp::App(
                                                    Arc::new(Exp::App(
                                                        Arc::new(Exp::App(
                                                            Arc::new(it.sem().clone()),
                                                            Arc::new(Exp::Var(x_var.into())),
                                                        )),
                                                        Arc::new(Exp::Var(v_var.into())),
                                                    )),
                                                    Arc::new(Exp::Var(s_var.into())),
                                                );
                                                let sem = Exp::Lam(
                                                    Patt::Var(v_var.into()),
                                                    Arc::new(Exp::Lam(
                                                        Patt::Var(x_var.into()),
                                                        Arc::new(Exp::Lam(
                                                            Patt::Var(s_var.into()),
                                                            Arc::new(body),
                                                        )),
                                                    )),
                                                );
                                                stranded.push(Item::from_parts(
                                                    strand_cat,
                                                    sem,
                                                    Combinator::Other,
                                                    it.cost(),
                                                ));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            out.extend(stranded);
        }
        // Prepositions taking bare singular abstract/technical nouns (`without result`, `from source`,
        // `on dimerisation`, `for tolerability`, `with criteria`, `alongside Ile380Thr and wild type`,
        // `to cDNA position`, `under neutrality`, `than no <noun>`): emit `/cat_n(Var("PBN#T"), sg)`
        // siblings with `sem = λT:Set. prep_sem(kind_of(T))`. Excluded when the token is a clausal
        // subordinator (`before`, `after`, `until`, `since`, `while`) or `prep_as`.
        if !has_prep_ctor(out, &["prep_as"]) && !is_clausal_subordinator(out) {
            if let (Some(cat_decl), Some(num_decl)) = (
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Num"),
            ) {
                let sg = Exp::InductiveCtor(num_decl, "sg".into(), Vec::new());
                let bare_n = Exp::InductiveCtor(
                    cat_decl.clone(),
                    "cat_n".into(),
                    vec![Exp::Var("PBN#T".into()), sg],
                );
                let mut bare_n_preps = Vec::new();
                for it in out.iter() {
                    if let Some((m, res, arg)) = slash_parts(it.cat(), "fwd") {
                        if let Some([Exp::EigonClass(iri), Exp::InductiveCtor(_, num_name, _)]) =
                            is_ctor(arg, "cat_np")
                        {
                            if iri.as_str() == "urn:eigenius:lexicon:Entity"
                                && num_name == "num_any"
                                && (is_ctor(res, "cat_pp").is_some()
                                    || is_ctor(res, "cat_pp_arg").is_some()
                                    || is_ctor(res, "cat_pp_than").is_some()
                                    || is_vp_adjunct_prep(it.cat()))
                            {
                                let new_cat = Exp::InductiveCtor(
                                    cat_decl.clone(),
                                    "fwd".into(),
                                    vec![m.clone(), res.clone(), bare_n.clone()],
                                );
                                let t_var = "__pbn_T";
                                let new_sem = Exp::Lam(
                                    Patt::Var(t_var.into()),
                                    Arc::new(Exp::App(
                                        Arc::new(it.sem().clone()),
                                        Arc::new(kind_of(Exp::Var(t_var.into()))),
                                    )),
                                );
                                let mut c = it.cost();
                                c.sense_rank = c.sense_rank.saturating_add(4);
                                bare_n_preps.push(Item::from_parts(new_cat, new_sem, it.prov(), c));
                            }
                        }
                    }
                }
                out.extend(bare_n_preps);
            }
        }
        // Predicative adjective taking a gerund VP (`worth <V-ing>`) also takes a direct NP
        // complement (`worth a benchmark`, `worth the effort`): `(S[dcl,adj]\NP)/NP`.
        // Ranked behind `worth_vp`/`worth_tv` so verbal gerunds (`worth stating`, `worth knowing`)
        // win over homographic nominalizations, while genuine NP complements retain both arguments.
        if let (Some(cat_decl), Ok(ent_iri)) = (
            inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
            Iri::parse("urn:eigenius:lexicon:Entity"),
        ) {
            let ent_cls = Exp::EigonClass(ent_iri);
            let mut np_adj_comps = Vec::new();
            for it in out.iter() {
                if let Some((m, res, arg)) = slash_parts(it.cat(), "fwd") {
                    if is_adjective_cat(res) {
                        if let Some((_m_g, s_ger, np_any)) = slash_parts(arg, "bwd") {
                            if matches!(
                                is_ctor(s_ger, "cat_s"),
                                Some([_, Exp::InductiveCtor(_, f, _)]) if f == "ger"
                            ) {
                                let new_cat = Exp::InductiveCtor(
                                    cat_decl.clone(),
                                    "fwd".into(),
                                    vec![m.clone(), res.clone(), np_any.clone()],
                                );
                                let eq_xy = Exp::Id(
                                    Arc::new(ent_cls.clone()),
                                    Arc::new(Exp::Var("__adj_np_x".into())),
                                    Arc::new(Exp::Var("__adj_np_y".into())),
                                );
                                let sem = Exp::Lam(
                                    Patt::Var("__adj_np_y".into()),
                                    Arc::new(Exp::Lam(
                                        Patt::Var("__adj_np_x".into()),
                                        Arc::new(eq_xy),
                                    )),
                                );
                                np_adj_comps.push(Item::from_parts(
                                    new_cat,
                                    sem,
                                    it.prov(),
                                    Cost::from_sense_rank(6),
                                ));
                            }
                        }
                    }
                }
            }
            out.extend(np_adj_comps);
        }
        let cands = self.candidate_lemmas(surface, lemmatizer);
        let has_verb_item = |items: &[Item]| items.iter().any(|it| is_verbal_cat(it.cat()));
        // A productive `un-`/`mis-` + `-ed` participle (`unannotated`, `misannotated`) whose own
        // entries the steps above did not seed takes its STEM's `pss` passive-participle entries, if
        // the stem resolves. A verb the lexicon does not hold seeds nothing, so [`Self::has_token`]
        // reports it missing; lending it another verb's entry would encode a claim the sentence does
        // not make. (A verb sense the sense cap crowded out is kept by [`keep_a_verb_sense`].)
        if !has_verb_item(out) && s_lc.ends_with("ed") {
            if let Some(stem) = s_lc.strip_prefix("un").or_else(|| s_lc.strip_prefix("mis")) {
                if stem.len() >= 6
                    && self
                        .lex
                        .entries_for(stem)
                        .iter()
                        .any(|e| !is_adjective_cat(e.item.cat()))
                    && !self
                        .lex
                        .entries_for(stem)
                        .iter()
                        .any(|e| is_adjective_cat(e.item.cat()))
                {
                    for e in self.scoped(self.lex.entries_for(stem), scope) {
                        out.push(with_past_verb_num(&e.item));
                    }
                }
            }
        }
        // Inchoative / linking copulas (`become`, `stay`, `remain`, etc.): any verb carrying a
        // `LinkingAdj` frame `(S\NP)/(S[dcl,adj]\NP)` also clones the copular frames matching the
        // finiteness and subject-number features present on its `LinkingAdj` items in `out`.
        let has_linking_adj = has_imported_entry
            && out.iter().any(|it| {
                slash_parts(it.cat(), "fwd").is_some_and(|(_, res, arg)| {
                    is_adjective_cat(arg) && slash_parts(res, "bwd").is_some()
                })
            });
        if has_linking_adj {
            let mut has_fin_sg = false;
            let mut has_fin_pl = false;
            let mut has_fin_any = false;
            let mut has_bse = false;
            for it in out.iter() {
                if let Some((_, res, arg)) = slash_parts(it.cat(), "fwd") {
                    if is_adjective_cat(arg) {
                        if let Some((_, s_cat, np_subj)) = slash_parts(res, "bwd") {
                            if let Some([_, Exp::InductiveCtor(_, f, _)]) = is_ctor(s_cat, "cat_s")
                            {
                                if f == "bse" {
                                    has_bse = true;
                                } else if f == "fin" {
                                    if let Some([_, Exp::InductiveCtor(_, num, _)]) =
                                        is_ctor(np_subj, "cat_np")
                                    {
                                        match num.as_str() {
                                            "sg" => has_fin_sg = true,
                                            "pl" => has_fin_pl = true,
                                            "num_any" => has_fin_any = true,
                                            _ => {}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if has_fin_any {
                for e in self.lex.entries_for("is") {
                    out.push(with_past_verb_num(&e.item));
                }
            } else {
                if has_fin_sg {
                    for e in self.lex.entries_for("is") {
                        out.push(e.item);
                    }
                }
                if has_fin_pl {
                    for e in self.lex.entries_for("are") {
                        out.push(e.item);
                    }
                }
            }
            if has_bse {
                for e in self.lex.entries_for("be") {
                    out.push(e.item);
                }
            }
        }
        // Object-predicative lift (`call X benign`, `make X likely`, `rate X benign`, `rank X highest`,
        // `leave X unresolved`, `keep X intact`, `has been called benign`): derived category-wise from
        // any imported transitive verb `(S[dcl,f]\NP)/NP` or passive participle `S[dcl,pss]\NP`.
        if has_imported_entry {
            if let (Some(cat_decl), Some(adj_cat), Some(and_iri)) = (
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                predicative_adjective_cat(&self.grammar.layer),
                inductive_iri(&self.grammar.layer, "urn:eigenius:logic:And"),
            ) {
                let pass_cat = if let Some((m_vp, s_cat, np_cat)) = slash_parts(&adj_cat, "bwd") {
                    if let Some([mood, Exp::InductiveCtor(fin_decl, _, _)]) =
                        is_ctor(s_cat, "cat_s")
                    {
                        let pass = Exp::InductiveCtor(fin_decl.clone(), "pass".into(), Vec::new());
                        let s_pass = Exp::InductiveCtor(
                            cat_decl.clone(),
                            "cat_s".into(),
                            vec![mood.clone(), pass],
                        );
                        Some(Exp::InductiveCtor(
                            cat_decl.clone(),
                            "bwd".into(),
                            vec![m_vp.clone(), s_pass, np_cat.clone()],
                        ))
                    } else {
                        None
                    }
                } else {
                    None
                };
                let mut obj_preds = Vec::new();
                for it in out.iter() {
                    if let Some((m, vp_cat, np_obj)) = slash_parts(it.cat(), "fwd") {
                        if is_ctor(np_obj, "cat_np").is_some() {
                            if let Some((_m_vp, s_cat, _np_subj)) = slash_parts(vp_cat, "bwd") {
                                if let Some([_mood, Exp::InductiveCtor(_, fin_name, _)]) =
                                    is_ctor(s_cat, "cat_s")
                                {
                                    if matches!(fin_name.as_str(), "fin" | "bse" | "inf" | "ger") {
                                        let obj_v = "__op_o";
                                        let pred_v = "__op_P";
                                        let subj_v = "__op_s";
                                        let tv_app = Exp::App(
                                            Arc::new(Exp::App(
                                                Arc::new(it.sem().clone()),
                                                Arc::new(Exp::Var(obj_v.into())),
                                            )),
                                            Arc::new(Exp::Var(subj_v.into())),
                                        );
                                        let p_app = Exp::App(
                                            Arc::new(Exp::Var(pred_v.into())),
                                            Arc::new(Exp::Var(obj_v.into())),
                                        );
                                        let conj = Exp::const_applied(
                                            and_iri.clone(),
                                            Vec::new(),
                                            vec![tv_app, p_app],
                                        );
                                        let sem = Exp::Lam(
                                            Patt::Var(obj_v.into()),
                                            Arc::new(Exp::Lam(
                                                Patt::Var(pred_v.into()),
                                                Arc::new(Exp::Lam(
                                                    Patt::Var(subj_v.into()),
                                                    Arc::new(conj),
                                                )),
                                            )),
                                        );
                                        let inner_adj = Exp::InductiveCtor(
                                            cat_decl.clone(),
                                            "fwd".into(),
                                            vec![m.clone(), vp_cat.clone(), adj_cat.clone()],
                                        );
                                        let cat_adj = Exp::InductiveCtor(
                                            cat_decl.clone(),
                                            "fwd".into(),
                                            vec![m.clone(), inner_adj, np_obj.clone()],
                                        );
                                        obj_preds.push(Item::from_parts(
                                            cat_adj,
                                            sem.clone(),
                                            it.prov(),
                                            it.cost(),
                                        ));
                                        if let Some(ref p_cat) = pass_cat {
                                            let inner_pass = Exp::InductiveCtor(
                                                cat_decl.clone(),
                                                "fwd".into(),
                                                vec![m.clone(), vp_cat.clone(), p_cat.clone()],
                                            );
                                            let cat_pass = Exp::InductiveCtor(
                                                cat_decl.clone(),
                                                "fwd".into(),
                                                vec![m.clone(), inner_pass, np_obj.clone()],
                                            );
                                            obj_preds.push(Item::from_parts(
                                                cat_pass,
                                                sem,
                                                it.prov(),
                                                it.cost(),
                                            ));
                                        }
                                    } else if fin_name == "pss" {
                                        let pred_v = "__op_P";
                                        let obj_v = "__op_o";
                                        let subj_v = "__op_s";
                                        let tv_app = Exp::App(
                                            Arc::new(Exp::App(
                                                Arc::new(it.sem().clone()),
                                                Arc::new(Exp::Var(obj_v.into())),
                                            )),
                                            Arc::new(Exp::Var(subj_v.into())),
                                        );
                                        let p_app = Exp::App(
                                            Arc::new(Exp::Var(pred_v.into())),
                                            Arc::new(Exp::Var(obj_v.into())),
                                        );
                                        let conj = Exp::const_applied(
                                            and_iri.clone(),
                                            Vec::new(),
                                            vec![tv_app, p_app],
                                        );
                                        let sem = Exp::Lam(
                                            Patt::Var(pred_v.into()),
                                            Arc::new(Exp::Lam(
                                                Patt::Var(obj_v.into()),
                                                Arc::new(Exp::Lam(
                                                    Patt::Var(subj_v.into()),
                                                    Arc::new(conj),
                                                )),
                                            )),
                                        );
                                        let cat_pss = Exp::InductiveCtor(
                                            cat_decl.clone(),
                                            "fwd".into(),
                                            vec![m.clone(), it.cat().clone(), adj_cat.clone()],
                                        );
                                        obj_preds.push(Item::from_parts(
                                            cat_pss,
                                            sem,
                                            it.prov(),
                                            it.cost(),
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
                out.extend(obj_preds);
            }
        }
        for prefix in [
            "mis-", "re-", "under-", "over-", "self-", "co-", "out-", "cross-", "pre-", "de-",
            "dis-", "over", "dis",
        ] {
            if let Some(stem) = s_lc.strip_prefix(prefix) {
                let min_stem = if prefix.ends_with('-') { 3 } else { 4 };
                if stem.len() >= min_stem && (prefix.ends_with('-') || out.is_empty()) {
                    let stem_cands = self.candidate_lemmas(stem, lemmatizer);
                    for (c, source) in &stem_cands {
                        for e in self.scoped(self.entries_through(c, source), scope) {
                            if is_ctor(e.item.cat(), "cat_n").is_none()
                                && is_ctor(e.item.cat(), "cat_np").is_none()
                                && !is_adjective_cat(e.item.cat())
                            {
                                out.push(with_past_verb_num(&e.item));
                            }
                        }
                    }
                    if prefix != "mis-"
                        && !out.iter().any(|it| {
                            is_ctor(it.cat(), "cat_n").is_some()
                                || is_ctor(it.cat(), "cat_np").is_some()
                        })
                    {
                        for (c, source) in &stem_cands {
                            let num = if source.spelled { "sg" } else { "pl" };
                            for e in self.scoped(self.entries_through(c, source), scope) {
                                if is_ctor(e.item.cat(), "cat_n").is_some() {
                                    out.push(with_noun_num(&e.item, num));
                                }
                            }
                        }
                    }
                    break;
                }
            }
        }
        // Intransitive / unaccusative alternation: for any `self-` prefixed verb or imported transitive
        // verb `(S[dcl,f]\NP)/NP` lacking a matching intransitive `S[dcl,f]\NP` in `out`, derive the
        // middle/unaccusative `λs. TV(s, s)`.
        if s_lc.starts_with("self-") || has_imported_entry {
            let mut intrans = Vec::new();
            for it in out.iter() {
                if let Some((_m, vp_cat, np_obj)) = slash_parts(it.cat(), "fwd") {
                    if is_ctor(np_obj, "cat_np").is_some()
                        && slash_parts(vp_cat, "bwd").is_some()
                        && !out.iter().any(|ex| ex.cat() == vp_cat)
                    {
                        let s_var = "__unacc_s";
                        let body = Exp::App(
                            Arc::new(Exp::App(
                                Arc::new(it.sem().clone()),
                                Arc::new(Exp::Var(s_var.into())),
                            )),
                            Arc::new(Exp::Var(s_var.into())),
                        );
                        let sem = Exp::Lam(Patt::Var(s_var.into()), Arc::new(body));
                        let mut c = it.cost();
                        if !s_lc.starts_with("self-") {
                            c.sense_rank = c.sense_rank.saturating_add(24);
                        }
                        intrans.push(Item::from_parts(vp_cat.clone(), sem, it.prov(), c));
                    }
                }
            }
            out.extend(intrans);
        }
        if super::all_caps_symbol(surface.trim())
            && surface.trim().len() >= 2
            && !out.is_empty()
            && !out.iter().any(|it| {
                is_ctor(it.cat(), "cat_n").is_some()
                    || is_ctor(it.cat(), "cat_np").is_some()
                    || is_adjective_cat(it.cat())
            })
        {
            if let (Some(cat_decl), Some(num_decl), Ok(ent_iri)) = (
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Num"),
                Iri::parse("urn:eigenius:lexicon:Entity"),
            ) {
                let ent_cls = Exp::EigonClass(ent_iri);
                let sg = Exp::InductiveCtor(num_decl, "sg".into(), Vec::new());
                let np_cat =
                    Exp::InductiveCtor(cat_decl, "cat_np".into(), vec![ent_cls.clone(), sg]);
                out.push(Item::new(np_cat, kind_of(ent_cls)));
            }
        }
        // Identifier / notation / OOV-name designator & classifier completion:
        // Notations (`2KNA`, `p.Ile380Thr`, `v4.1.1`, `v2`, `4.8a`, `P98170`, `NP_001158.2`, `Arg381`,
        // `T369A`, `F371A`, `alpha-2`, `X`) and recurrent OOV names (`gnomAD`, `dbNSFP`, `pLDDT`,
        // `PDB`, `UniProt`, `XIAP`, `BIR2`, `RING`, `cIAP1`, `cIAP2`, `MALT1`, `ACMG`, `PM2`) seed
        // `cat_np(Entity, sg)`. Emit:
        // (1) a `cat_n(Entity, sg)` sibling when no `cat_n` exists, so the token can act as a
        //     determined head noun (`in the RING`, `the solvent-exposed Arg381`) or classifier head
        //     (`PDB 2KNA`, `gnomAD v4.1.1`, `XIAP p.Ile380Thr`, `ACMG PM2`);
        // (2) a `cat_np(ProperName, sg)` sibling consumed exclusively by close-naming apposition
        //     (`name` / `build_name`).
        let trimmed = surface.trim();
        // Productive Greek `-logue` / `-logues` compound nouns (`orthologue`, `paralogue`) when OOV:
        if (s_lc.ends_with("logue") || s_lc.ends_with("logues"))
            && !out.iter().any(|it| is_ctor(it.cat(), "cat_n").is_some())
        {
            let num = if s_lc.ends_with('s') { "pl" } else { "sg" };
            for e in self.scoped(self.lex.entries_for("homolog"), scope) {
                out.push(with_noun_num(&e.item, num));
            }
        }
        // Systematic adjective / modifier completion:
        // (1) Per-POS adjective sense preservation: if `s_lc` has a lexical `is_adjective_cat` entry in
        //     `self.lex` that was crowded out of `out` by nominal senses (`pathogenic`, `benign`,
        //     `ambiguous`, `harmless`, `silent`, `neutral`, `deleterious`), restore the top adjective
        //     sense and its `cat_measure` sibling.
        if !out.iter().any(|it| is_adjective_cat(it.cat())) {
            for (c, source) in &cands {
                let lex_entries = self.entries_not_eliminated(c, source, scope, ranked);
                if let Some(adj_e) = lex_entries
                    .iter()
                    .filter(|e| is_adjective_cat(e.item.cat()))
                    .min_by_key(|e| sense_cap_key(e, ranked))
                {
                    let adj_sense = adj_e.sense.clone();
                    for e in lex_entries {
                        if e.sense == adj_sense
                            && (is_adjective_cat(e.item.cat())
                                || is_ctor(e.item.cat(), "cat_measure").is_some())
                        {
                            out.push(e.item);
                        }
                    }
                    break;
                }
            }
        }
        // (1a) Comparative adjective frame preservation: if `s_lc` is a synthetic comparative adjective
        //      (`worse`, `better`, `less`, etc.) whose `(S[dcl,adj]\NP)/cat_pp_than` frame in `self.lex`
        //      was crowded out of `out` by positive-adjective or nominal senses (`worse.a.01`,
        //      `worse.n.01`), restore the comparative entry.
        let is_cmp_adj = |cat: &Exp| {
            slash_parts(cat, "fwd").is_some_and(|(_, res, arg)| {
                is_adjective_cat(res) && is_ctor(arg, "cat_pp_than").is_some()
            })
        };
        if !out.iter().any(|it| is_cmp_adj(it.cat())) {
            for (c, source) in &cands {
                let lex_entries = self.entries_not_eliminated(c, source, scope, ranked);
                if let Some(cmp_e) = lex_entries
                    .iter()
                    .filter(|e| is_cmp_adj(e.item.cat()))
                    .min_by_key(|e| sense_cap_key(e, ranked))
                {
                    out.push(cmp_e.item.clone());
                    break;
                }
            }
        }
        // Irregular comparative degree grounding (`worse` -> `bad`, `better` -> `good`): upgrade
        // vacuous `true_rel_sem` `(S[dcl,adj]\NP)/cat_pp_than` items to `measurements:gt(mu(x), mu(y))`
        // over the positive adjective's degree scale when present in `self.lex`.
        if matches!(s_lc, "worse" | "better") {
            let pos_lemma = if s_lc == "worse" { "bad" } else { "good" };
            if let (Some(mu_sem), Ok(gt_iri)) = (
                self.scoped(self.lex.entries_for(pos_lemma), scope)
                    .into_iter()
                    .find(|e| is_ctor(e.item.cat(), "cat_measure").is_some())
                    .map(|e| e.item.sem().clone()),
                Iri::parse("urn:eigenius:measurements:gt"),
            ) {
                let mx = Exp::App(
                    Arc::new(mu_sem.clone()),
                    Arc::new(Exp::Var("__cmp_x".into())),
                );
                let my = Exp::App(Arc::new(mu_sem), Arc::new(Exp::Var("__cmp_y".into())));
                let gt_xy = Exp::App(
                    Arc::new(Exp::App(Arc::new(Exp::EigonAxiom(gt_iri)), Arc::new(mx))),
                    Arc::new(my),
                );
                let cmp_sem = Exp::Lam(
                    Patt::Var("__cmp_y".into()),
                    Arc::new(Exp::Lam(Patt::Var("__cmp_x".into()), Arc::new(gt_xy))),
                );
                for it in out.iter_mut() {
                    if is_cmp_adj(it.cat()) && sem_mentions_false(it.sem()) {
                        *it = Item::from_parts(
                            it.cat().clone(),
                            cmp_sem.clone(),
                            it.prov(),
                            Cost::ZERO,
                        );
                    }
                }
                if out
                    .iter()
                    .any(|it| is_adjective_cat(it.cat()) && !sem_mentions_false(it.sem()))
                {
                    out.retain(|it| !is_adjective_cat(it.cat()) || !sem_mentions_false(it.sem()));
                }
            }
        }
        // (1b) Per-POS adverb sense preservation: if `s_lc` has a WordNet adverb (`r`) sense in
        //      `self.lex` that was crowded out of `out` by nominal/verbal/adjectival senses
        //      (`deep`, `well`, `right`, `just`, `even`, `only`), restore the top adverb sense.
        if !out
            .iter()
            .any(|it| !super::super::category::nonfinite_bwd_adverb_cats(it.cat()).is_empty())
        {
            for (c, source) in &cands {
                let lex_entries = self.entries_not_eliminated(c, source, scope, ranked);
                if let Some(adv_e) = lex_entries
                    .iter()
                    .filter(|e| is_wordnet_sense_of_pos(e.sense.as_deref(), "r"))
                    .min_by_key(|e| sense_cap_key(e, ranked))
                {
                    let adv_sense = adv_e.sense.clone();
                    for e in lex_entries {
                        if e.sense == adv_sense {
                            out.push(e.item);
                        }
                    }
                    break;
                }
            }
        }
        // (2) Productive adjectival suffixes (`-ous` like `hemizygous`, `-ic` like `exonic`,
        //     `-able`/`-ible` like `checkable`), participial adjectives (`-ed`/`-ing` with a verbal
        //     entry in `out` or `un-`/`mis-` + `-ed` participle like `misfolded`, `unconserved`,
        //     `tolerated`, `truncating`, `damaging`, `conserved`, `alarming`), hyphenated noun-headed
        //     or `non-` modifiers the lexicon lacks as nouns (`single-submitter`, `one-star`,
        //     `3-prime`, `5-prime`, `per-base`, `non-human`), and OOV technical modifiers (`indel`,
        //     `upside`):
        if !out.iter().any(|it| is_adjective_cat(it.cat())) {
            let is_participle_adj = (s_lc.ends_with("ed") || s_lc.ends_with("ing"))
                && ((has_imported_entry
                    && out.iter().any(|it| {
                        super::super::rules::combinators::participial_restrictor(it.cat(), it.sem())
                            .is_some()
                    }))
                    || s_lc
                        .strip_prefix("un")
                        .or_else(|| s_lc.strip_prefix("mis"))
                        .is_some_and(|st| st.len() >= 4 && !self.lex.entries_for(st).is_empty()));
            let is_hyphen_modifier = hyphen_halves(surface).is_some_and(|(left_w, head_w)| {
                let (left, head) = (left_w.to_lowercase(), head_w.to_lowercase());
                let (left, head) = (left.as_str(), head.as_str());
                let head_entries = self.half_candidates(head_w, scope);
                let is_num_or_unit_range = left.chars().all(|c| c.is_ascii_digit())
                    && (head.chars().all(|c| c.is_ascii_digit())
                        || head_entries
                            .iter()
                            .any(|e| e.sense.as_deref() == Some("unit:postmod")));
                if is_num_or_unit_range {
                    return true;
                }
                if left == "per"
                    && head_entries
                        .iter()
                        .any(|e| is_ctor(e.item.cat(), "cat_n").is_some())
                {
                    return true;
                }
                // A word the lexicon has as a noun («fold-change» is «fold change») modifies as
                // that noun, through the nominal compound rule; composing its halves beside it
                // read `fold-change effects` as effects of a fold kind of change.
                hyphen_compound_parts(s_lc).is_some() && !self.reaches_committed_noun(&cands) && {
                    let head_is_noun_not_adj = head_entries
                        .iter()
                        .any(|e| is_ctor(e.item.cat(), "cat_n").is_some())
                        && !head_entries.iter().any(|e| is_adjective_cat(e.item.cat()));
                    head_is_noun_not_adj
                        && (left == "non"
                            || left == "per"
                            || left.chars().all(|c| c.is_ascii_digit())
                            || !self.half_candidates(left_w, scope).is_empty())
                }
            });
            let is_productive_adj_suffix = (s_lc.len() >= 6 && s_lc.ends_with("ous"))
                || s_lc
                    .strip_suffix("ic")
                    .is_some_and(|st| st.len() >= 3 && !self.lex.entries_for(st).is_empty())
                || s_lc
                    .strip_suffix("able")
                    .or_else(|| s_lc.strip_suffix("ible"))
                    .is_some_and(|st| st.len() >= 3 && !self.lex.entries_for(st).is_empty())
                || (has_imported_entry && (s_lc.ends_with("side") || s_lc.ends_with("del")));
            if is_participle_adj || is_hyphen_modifier || is_productive_adj_suffix {
                if let (Some(adj_cat), Some(false_iri)) = (
                    predicative_adjective_cat(&self.grammar.layer),
                    inductive_iri(&self.grammar.layer, "urn:eigenius:logic:False"),
                ) {
                    let is_ent_np = |c: &Exp| {
                        matches!(
                            is_ctor(c, "cat_np"),
                            Some([Exp::EigonClass(i), _])
                                if i.as_str() == "urn:eigenius:lexicon:Entity"
                        )
                    };
                    let part_sem = if is_participle_adj && has_imported_entry {
                        out.iter().find_map(|it| {
                            let ok_tys = slash_parts(it.cat(), "fwd")
                                .and_then(|(_, vp, obj)| {
                                    let (_, _, subj) = slash_parts(vp, "bwd")?;
                                    Some(is_ent_np(obj) && is_ent_np(subj))
                                })
                                .or_else(|| {
                                    slash_parts(it.cat(), "bwd").map(|(_, _, subj)| is_ent_np(subj))
                                })
                                .unwrap_or(false);
                            if !ok_tys {
                                return None;
                            }
                            super::super::rules::combinators::participial_restrictor(
                                it.cat(),
                                it.sem(),
                            )
                        })
                    } else {
                        None
                    };
                    let cls_sem = if part_sem.is_none() && is_productive_adj_suffix {
                        Iri::parse("urn:eigenius:ontology:is_a")
                            .ok()
                            .and_then(|is_a_iri| {
                                out.iter().find_map(|it| {
                                    let [Exp::EigonClass(ci), _] = is_ctor(it.cat(), "cat_n")?
                                    else {
                                        return None;
                                    };
                                    if ci.as_str() == "urn:eigenius:lexicon:Entity"
                                        || it.sem() != &Exp::EigonClass(ci.clone())
                                    {
                                        return None;
                                    }
                                    let x = "__dom_adj_x";
                                    let app = Exp::App(
                                        Arc::new(Exp::App(
                                            Arc::new(Exp::EigonAxiom(is_a_iri.clone())),
                                            Arc::new(Exp::Var(x.into())),
                                        )),
                                        Arc::new(Exp::EigonClass(ci.clone())),
                                    );
                                    Some(Exp::Lam(Patt::Var(x.into()), Arc::new(app)))
                                })
                            })
                    } else {
                        None
                    };
                    let hyph_sem = if part_sem.is_none() && cls_sem.is_none() && is_hyphen_modifier
                    {
                        hyphen_halves(surface).and_then(|(left_w, head_w)| {
                            let left = left_w.to_lowercase();
                            let left = left.as_str();
                            let head_ci =
                                self.half_entries(head_w, choice)
                                    .into_iter()
                                    .find_map(|e| {
                                        let [Exp::EigonClass(ci), _] =
                                            is_ctor(e.item.cat(), "cat_n")?
                                        else {
                                            return None;
                                        };
                                        (ci.as_str() != "urn:eigenius:lexicon:Entity")
                                            .then(|| ci.clone())
                                    })?;
                            let head_cls = Exp::EigonClass(head_ci);
                            let x = "__dom_adj_x";
                            if left == "non" {
                                let is_a_iri = Iri::parse("urn:eigenius:ontology:is_a").ok()?;
                                let app = Exp::App(
                                    Arc::new(Exp::App(
                                        Arc::new(Exp::EigonAxiom(is_a_iri)),
                                        Arc::new(Exp::Var(x.into())),
                                    )),
                                    Arc::new(head_cls),
                                );
                                let neg = Exp::Arrow(
                                    Arc::new(app),
                                    Arc::new(Exp::Const(false_iri.clone(), Vec::new())),
                                );
                                return Some(Exp::Lam(Patt::Var(x.into()), Arc::new(neg)));
                            }
                            let ck_iri = Iri::parse("urn:eigenius:ontology:compound_kind").ok()?;
                            let left_entries = self.half_entries(left_w, choice);
                            let target_cls = if let Some(adj_sem) = left_entries
                                .iter()
                                .find(|e| {
                                    is_adjective_cat(e.item.cat())
                                        && !sem_mentions_false(e.item.sem())
                                })
                                .map(|e| e.item.sem().clone())
                            {
                                let y = "__hyph_y";
                                Exp::Sig(
                                    Patt::Var(y.into()),
                                    Arc::new(head_cls),
                                    Arc::new(Exp::App(
                                        Arc::new(adj_sem),
                                        Arc::new(Exp::Var(y.into())),
                                    )),
                                )
                            } else if let Some(left_ci) = left_entries.iter().find_map(|e| {
                                let [Exp::EigonClass(ci), _] = is_ctor(e.item.cat(), "cat_n")?
                                else {
                                    return None;
                                };
                                (ci.as_str() != "urn:eigenius:lexicon:Entity").then(|| ci.clone())
                            }) {
                                let y = "__hyph_y";
                                let inner_ck = Exp::App(
                                    Arc::new(Exp::App(
                                        Arc::new(Exp::EigonAxiom(ck_iri.clone())),
                                        Arc::new(Exp::Var(y.into())),
                                    )),
                                    Arc::new(Exp::EigonClass(left_ci)),
                                );
                                Exp::Sig(
                                    Patt::Var(y.into()),
                                    Arc::new(head_cls),
                                    Arc::new(inner_ck),
                                )
                            } else {
                                head_cls
                            };
                            let outer_ck = Exp::App(
                                Arc::new(Exp::App(
                                    Arc::new(Exp::EigonAxiom(ck_iri)),
                                    Arc::new(Exp::Var(x.into())),
                                )),
                                Arc::new(target_cls),
                            );
                            Some(Exp::Lam(Patt::Var(x.into()), Arc::new(outer_ck)))
                        })
                    } else {
                        None
                    };
                    let (sem, cost) = match part_sem.or(cls_sem).or(hyph_sem) {
                        Some(s) => (s, Cost::from_sense_rank(4)),
                        None => {
                            let false_prop = Exp::Const(false_iri, Vec::new());
                            let true_term =
                                Exp::Arrow(Arc::new(false_prop.clone()), Arc::new(false_prop));
                            (
                                Exp::Lam(Patt::Var("__dom_adj_x".into()), Arc::new(true_term)),
                                Cost::from_sense_rank(16),
                            )
                        }
                    };
                    out.push(Item::from_parts(adj_cat, sem, Combinator::Other, cost));
                }
            }
        }
        if s_lc.len() >= 5 && (s_lc.ends_with("-mer") || s_lc.ends_with("-mers")) {
            if let (Some(cat_decl), Some(num_decl), Ok(ent_iri)) = (
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Num"),
                Iri::parse("urn:eigenius:lexicon:Entity"),
            ) {
                let ent_cls = Exp::EigonClass(ent_iri);
                let num_name = if s_lc.ends_with('s') { "pl" } else { "sg" };
                let num = Exp::InductiveCtor(num_decl, num_name.into(), Vec::new());
                let n_cat =
                    Exp::InductiveCtor(cat_decl, "cat_n".into(), vec![ent_cls.clone(), num]);
                out.push(Item::new(n_cat, ent_cls));
            }
        }
        // A capitalized adjective inside a sentence names a label (`the Benign call`, `explicit Benign
        // classifications`): the noun for what the adjective holds of.
        if has_imported_entry
            && !sentence_initial
            && trimmed
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_uppercase())
        {
            let adjective = out
                .iter()
                .filter(|it| is_adjective_cat(it.cat()))
                .min_by_key(|it| it.cost().sense_rank)
                .map(|it| it.sem().clone());
            if let Some(noun) = adjective.and_then(|p| self.noun_of_property(p, "sg", 10)) {
                out.push(noun);
            }
        }
        // Productive `un-` prefix on relational and plain adjectives (`unrelated`, `unrelated to`
        // derived from `related` / `related to`):
        if let Some(stem) = s_lc.strip_prefix("un") {
            if stem.len() >= 4 {
                if let (Some(cat_decl), Some(m_all), Some(adj_cat), Some(false_iri)) = (
                    inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                    super::super::category::mode_value(&self.grammar.layer, MODE_ALL),
                    predicative_adjective_cat(&self.grammar.layer),
                    inductive_iri(&self.grammar.layer, "urn:eigenius:logic:False"),
                ) {
                    let stem_entries = self.lex.entries_for(stem);
                    let false_prop = Exp::Const(false_iri, Vec::new());
                    let true_term =
                        Exp::Arrow(Arc::new(false_prop.clone()), Arc::new(false_prop.clone()));
                    let pp_cat = Exp::InductiveCtor(cat_decl.clone(), "cat_pp".into(), Vec::new());
                    let mut un_rel = Vec::new();
                    for e in &stem_entries {
                        if let Some((_m, res, arg)) = slash_parts(e.item.cat(), "fwd") {
                            if is_ctor(arg, "cat_pp_arg").is_some()
                                && (is_ctor(res, "cat_measure").is_some() || is_adjective_cat(res))
                            {
                                let body = if is_adjective_cat(res) {
                                    let applied = Exp::App(
                                        Arc::new(Exp::App(
                                            Arc::new(e.item.sem().clone()),
                                            Arc::new(Exp::Var("__unr_y".into())),
                                        )),
                                        Arc::new(Exp::Var("__unr_x".into())),
                                    );
                                    Exp::Arrow(Arc::new(applied), Arc::new(false_prop.clone()))
                                } else {
                                    true_term.clone()
                                };
                                let sem_rel = Exp::Lam(
                                    Patt::Var("__unr_y".into()),
                                    Arc::new(Exp::Lam(Patt::Var("__unr_x".into()), Arc::new(body))),
                                );
                                let adj_to = Exp::InductiveCtor(
                                    cat_decl.clone(),
                                    "fwd".into(),
                                    vec![m_all.clone(), adj_cat.clone(), arg.clone()],
                                );
                                un_rel.push(Item::from_parts(
                                    adj_to,
                                    sem_rel.clone(),
                                    Combinator::Other,
                                    Cost::from_sense_rank(4),
                                ));
                                let pp_rel = Exp::InductiveCtor(
                                    cat_decl.clone(),
                                    "fwd".into(),
                                    vec![m_all.clone(), pp_cat.clone(), arg.clone()],
                                );
                                un_rel.push(Item::from_parts(
                                    pp_rel,
                                    sem_rel,
                                    Combinator::Other,
                                    Cost::from_sense_rank(4),
                                ));
                            }
                        }
                    }
                    if !un_rel.is_empty() && !out.iter().any(|it| is_adjective_cat(it.cat())) {
                        let sem_adj = Exp::Lam(Patt::Var("__unr_x".into()), Arc::new(true_term));
                        out.push(Item::new(adj_cat, sem_adj));
                    }
                    out.extend(un_rel);
                }
            }
        }
        // Post-nominal modifier (`cat_pp`) for post-positive imported adjectives (`available`, `proper`,
        // `present`, `possible`):
        if has_imported_entry && out.iter().any(|it| is_adjective_cat(it.cat())) {
            if let (Some(cat_decl), Some(false_iri)) = (
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:logic:False"),
            ) {
                let pp_cat = Exp::InductiveCtor(cat_decl, "cat_pp".into(), Vec::new());
                let adj_cat = predicative_adjective_cat(&self.grammar.layer);
                let sem = adj_cat
                    .as_ref()
                    .and_then(|ac| {
                        out.iter()
                            .filter(|it| it.cat() == ac)
                            .min_by_key(|it| it.cost())
                            .map(|it| it.sem().clone())
                    })
                    .unwrap_or_else(|| {
                        let false_prop = Exp::Const(false_iri, Vec::new());
                        let true_term =
                            Exp::Arrow(Arc::new(false_prop.clone()), Arc::new(false_prop));
                        Exp::Lam(Patt::Var("__post_pp_x".into()), Arc::new(true_term))
                    });
                out.push(Item::from_parts(
                    pp_cat,
                    sem,
                    Combinator::Other,
                    Cost::from_sense_rank(4),
                ));
            }
        }
        // Category-keyed control / causative / complement verb lifts for imported verbs (`let`, `help`,
        // `want`, `need`, `matter`, `report`, etc.):
        if has_imported_entry && has_verb_item(out) {
            let has_subj_control = out.iter().any(|it| {
                slash_parts(it.cat(), "fwd").is_some_and(|(_, res, arg)| {
                    slash_parts(res, "bwd").is_some()
                        && slash_parts(arg, "bwd").is_some_and(|(_, s_cat, _)| {
                            matches!(
                                is_ctor(s_cat, "cat_s"),
                                Some([_, Exp::InductiveCtor(_, f, _)]) if f == "inf"
                            )
                        })
                })
            });
            let has_tv_or_cv = out.iter().any(|it| {
                slash_parts(it.cat(), "fwd").is_some_and(|(_, res, arg)| {
                    slash_parts(res, "bwd").is_some()
                        && (is_ctor(arg, "cat_np").is_some() || is_ctor(arg, "cat_cp").is_some())
                })
            });
            if let (
                Some(cat_decl),
                Some(mood_decl),
                Some(fin_decl),
                Some(num_decl),
                Some(m_all),
                Ok(ent_iri),
            ) = (
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Mood"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Fin"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Num"),
                super::super::category::mode_value(&self.grammar.layer, MODE_ALL),
                Iri::parse("urn:eigenius:lexicon:Entity"),
            ) {
                let mut fin_subj_nps: Vec<Exp> = Vec::new();
                for it in out.iter() {
                    let vp_cand = slash_parts(it.cat(), "fwd")
                        .map(|(_, r, _)| r)
                        .unwrap_or_else(|| it.cat());
                    if let Some((_, s_cat, np_subj)) = slash_parts(vp_cand, "bwd") {
                        if matches!(
                            is_ctor(s_cat, "cat_s"),
                            Some([_, Exp::InductiveCtor(_, f, _)]) if f == "fin"
                        ) && is_ctor(np_subj, "cat_np").is_some()
                            && !fin_subj_nps.contains(np_subj)
                        {
                            fin_subj_nps.push(np_subj.clone());
                        }
                    }
                }
                let dcl = Exp::InductiveCtor(mood_decl, "dcl".into(), Vec::new());
                let num_any = Exp::InductiveCtor(num_decl, "num_any".into(), Vec::new());
                let np_any = Exp::InductiveCtor(
                    cat_decl.clone(),
                    "cat_np".into(),
                    vec![Exp::EigonClass(ent_iri), num_any],
                );
                if has_subj_control {
                    let o_v = "__let_o";
                    let v_v = "__let_V";
                    let s_v = "__let_s";
                    let sem_obj_ctrl = Exp::Lam(
                        Patt::Var(o_v.into()),
                        Arc::new(Exp::Lam(
                            Patt::Var(v_v.into()),
                            Arc::new(Exp::Lam(
                                Patt::Var(s_v.into()),
                                Arc::new(Exp::App(
                                    Arc::new(Exp::Var(v_v.into())),
                                    Arc::new(Exp::Var(o_v.into())),
                                )),
                            )),
                        )),
                    );
                    let ident_vp = Exp::Lam(Patt::Var(v_v.into()), Arc::new(Exp::Var(v_v.into())));
                    let comp_fins: &[&str] = &["bse", "inf", "pass", "adj"];
                    for outer_f in ["fin", "bse"] {
                        let f_out =
                            Exp::InductiveCtor(fin_decl.clone(), outer_f.into(), Vec::new());
                        let s_out = Exp::InductiveCtor(
                            cat_decl.clone(),
                            "cat_s".into(),
                            vec![dcl.clone(), f_out],
                        );
                        let subj_nps: Vec<Exp> = if outer_f == "fin" {
                            fin_subj_nps.clone()
                        } else {
                            vec![np_any.clone()]
                        };
                        for subj_np in subj_nps {
                            let vp_out = Exp::InductiveCtor(
                                cat_decl.clone(),
                                "bwd".into(),
                                vec![m_all.clone(), s_out.clone(), subj_np],
                            );
                            for &inner_f in comp_fins {
                                let f_in = Exp::InductiveCtor(
                                    fin_decl.clone(),
                                    inner_f.into(),
                                    Vec::new(),
                                );
                                let s_in = Exp::InductiveCtor(
                                    cat_decl.clone(),
                                    "cat_s".into(),
                                    vec![dcl.clone(), f_in],
                                );
                                let vp_in = Exp::InductiveCtor(
                                    cat_decl.clone(),
                                    "bwd".into(),
                                    vec![m_all.clone(), s_in, np_any.clone()],
                                );
                                let inner_fwd = Exp::InductiveCtor(
                                    cat_decl.clone(),
                                    "fwd".into(),
                                    vec![m_all.clone(), vp_out.clone(), vp_in.clone()],
                                );
                                out.push(Item::new(inner_fwd.clone(), ident_vp.clone()));
                                let ctrl_cat = Exp::InductiveCtor(
                                    cat_decl.clone(),
                                    "fwd".into(),
                                    vec![m_all.clone(), inner_fwd, np_any.clone()],
                                );
                                out.push(Item::new(ctrl_cat, sem_obj_ctrl.clone()));
                                let tv_out = Exp::InductiveCtor(
                                    cat_decl.clone(),
                                    "fwd".into(),
                                    vec![m_all.clone(), vp_out.clone(), np_any.clone()],
                                );
                                let obj_rel_cat = Exp::InductiveCtor(
                                    cat_decl.clone(),
                                    "fwd".into(),
                                    vec![m_all.clone(), tv_out, vp_in],
                                );
                                let sem_obj_rel = Exp::Lam(
                                    Patt::Var(v_v.into()),
                                    Arc::new(Exp::Lam(
                                        Patt::Var(o_v.into()),
                                        Arc::new(Exp::Lam(
                                            Patt::Var(s_v.into()),
                                            Arc::new(Exp::App(
                                                Arc::new(Exp::Var(v_v.into())),
                                                Arc::new(Exp::Var(o_v.into())),
                                            )),
                                        )),
                                    )),
                                );
                                out.push(Item::new(obj_rel_cat, sem_obj_rel));
                            }
                        }
                    }
                }
                let f_fin = Exp::InductiveCtor(fin_decl, "fin".into(), Vec::new());
                let s_fin = Exp::InductiveCtor(cat_decl.clone(), "cat_s".into(), vec![dcl, f_fin]);
                for fin_np in &fin_subj_nps {
                    let vp_fin = Exp::InductiveCtor(
                        cat_decl.clone(),
                        "bwd".into(),
                        vec![m_all.clone(), s_fin.clone(), fin_np.clone()],
                    );
                    if !s_lc.contains(' ') {
                        if let (Some(adj_cat), Some(and_iri)) = (
                            predicative_adjective_cat(&self.grammar.layer),
                            inductive_iri(&self.grammar.layer, "urn:eigenius:logic:And"),
                        ) {
                            let mat_adj = Exp::InductiveCtor(
                                cat_decl.clone(),
                                "fwd".into(),
                                vec![m_all.clone(), vp_fin.clone(), adj_cat],
                            );
                            for it in out.clone() {
                                if let Some((_, s_c, np_s)) = slash_parts(it.cat(), "bwd") {
                                    if s_c == &s_fin
                                        && matches!(
                                            is_ctor(np_s, "cat_np"),
                                            Some([Exp::EigonClass(i), _])
                                                if i.as_str() == "urn:eigenius:lexicon:Entity"
                                        )
                                    {
                                        let v_app = Exp::App(
                                            Arc::new(it.sem().clone()),
                                            Arc::new(Exp::Var("__mat_s".into())),
                                        );
                                        let m_app = Exp::App(
                                            Arc::new(Exp::Var("__mat_M".into())),
                                            Arc::new(Exp::Var("__mat_s".into())),
                                        );
                                        let conj = Exp::const_applied(
                                            and_iri,
                                            Vec::new(),
                                            vec![v_app, m_app],
                                        );
                                        let sem = Exp::Lam(
                                            Patt::Var("__mat_M".into()),
                                            Arc::new(Exp::Lam(
                                                Patt::Var("__mat_s".into()),
                                                Arc::new(conj),
                                            )),
                                        );
                                        let mut c = it.cost();
                                        c.sense_rank = c.sense_rank.saturating_add(12);
                                        out.push(Item::from_parts(mat_adj, sem, it.prov(), c));
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    if has_tv_or_cv {
                        let numpred =
                            Exp::InductiveCtor(cat_decl.clone(), "cat_numpred".into(), Vec::new());
                        let rep_num = Exp::InductiveCtor(
                            cat_decl.clone(),
                            "fwd".into(),
                            vec![m_all.clone(), vp_fin, numpred],
                        );
                        let ident = Exp::Lam(
                            Patt::Var("__aux_P".into()),
                            Arc::new(Exp::Var("__aux_P".into())),
                        );
                        out.push(Item::from_parts(
                            rep_num,
                            ident,
                            Combinator::Other,
                            Cost::from_sense_rank(4),
                        ));
                    }
                }
            }
        }
        // Imported concept / identifier / acronym nominal completion:
        // (1) If an imported concept seeds only `cat_np(Entity, sg)` (no `cat_n`), emit a `cat_n`
        //     sibling so it can compose with determiners and compound modifiers.
        // (2) If a single-word token with uppercase/digit characters carries `cat_n`, emit its
        //     `cat_np(Entity, sg)` and `cat_np(ProperName, sg)` designator siblings.
        if has_imported_entry && !matches!(trimmed, "I" | "A") {
            if let (Some(cat_decl), Some(num_decl), Ok(ent_iri), Ok(pname_iri)) = (
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Num"),
                Iri::parse("urn:eigenius:lexicon:Entity"),
                Iri::parse("urn:eigenius:lexicon:ProperName"),
            ) {
                let ent_np_item = out
                    .iter()
                    .find(|it| {
                        it.prov() != Combinator::Pronoun
                            && it.prov() != Combinator::KindRaised
                            && !crate::dcg::holes::is_bare_pronoun_sem(it.sem())
                            && (matches!(
                                is_ctor(it.cat(), "cat_np"),
                                Some([Exp::EigonClass(iri), _])
                                    if iri.as_str() != "urn:eigenius:lexicon:ProperName"
                            ) || (!trimmed.contains(' ')
                                && trimmed
                                    .chars()
                                    .any(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                                && matches!(
                                    is_ctor(it.cat(), "cat_n"),
                                    Some([_, Exp::InductiveCtor(_, n, _)]) if n != "mass"
                                )))
                    })
                    .cloned();
                if let Some(np_it) = ent_np_item {
                    let sg = Exp::InductiveCtor(num_decl.clone(), "sg".into(), Vec::new());
                    let pl = Exp::InductiveCtor(num_decl, "pl".into(), Vec::new());
                    let ent_cls = Exp::EigonClass(ent_iri);
                    let is_plural_acronym = !trimmed.contains(' ')
                        && trimmed.len() >= 3
                        && trimmed.ends_with('s')
                        && trimmed[..trimmed.len() - 1]
                            .chars()
                            .any(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
                    let base_entity_sem = if matches!(
                        is_ctor(np_it.cat(), "cat_np"),
                        Some([Exp::EigonClass(iri), _])
                            if iri.as_str() != "urn:eigenius:lexicon:ProperName"
                    ) {
                        np_it.sem().clone()
                    } else if is_ctor(np_it.cat(), "cat_n").is_some() && np_it.sem() != &ent_cls {
                        kind_of(np_it.sem().clone())
                    } else {
                        kind_of(ent_cls.clone())
                    };
                    let fallback_ent_cost = Cost::from_sense_rank(np_it.cost().sense_rank.max(14));
                    let entity_sem_cost = if base_entity_sem == kind_of(ent_cls.clone()) {
                        fallback_ent_cost
                    } else {
                        np_it.cost()
                    };
                    if !out.iter().any(|it| {
                        matches!(
                            is_ctor(it.cat(), "cat_np"),
                            Some([Exp::EigonClass(iri), _])
                                if iri.as_str() != "urn:eigenius:lexicon:ProperName"
                        )
                    }) {
                        let ent_np_cat = Exp::InductiveCtor(
                            cat_decl.clone(),
                            "cat_np".into(),
                            vec![ent_cls.clone(), sg.clone()],
                        );
                        out.push(Item::from_parts(
                            ent_np_cat,
                            base_entity_sem.clone(),
                            Combinator::Other,
                            entity_sem_cost,
                        ));
                    }
                    if is_plural_acronym {
                        let pl_np_cat = Exp::InductiveCtor(
                            cat_decl.clone(),
                            "cat_np".into(),
                            vec![ent_cls.clone(), pl.clone()],
                        );
                        out.push(Item::from_parts(
                            pl_np_cat,
                            base_entity_sem.clone(),
                            Combinator::Other,
                            entity_sem_cost,
                        ));
                    }
                    let np_is_entity = matches!(
                        is_ctor(np_it.cat(), "cat_np"),
                        Some([Exp::EigonClass(iri), _])
                            if iri.as_str() == "urn:eigenius:lexicon:Entity"
                    );
                    if np_is_entity && !out.iter().any(|it| is_ctor(it.cat(), "cat_n").is_some()) {
                        let named_iri = Iri::parse("urn:eigenius:ontology:named")
                            .ok()
                            .filter(|i| self.grammar.layer.resolve(i).is_some());
                        let n_sem = if base_entity_sem != kind_of(ent_cls.clone()) {
                            if let Some(named_ax) = named_iri {
                                let x = "__ne_n";
                                let restr = Exp::App(
                                    Arc::new(Exp::App(
                                        Arc::new(Exp::EigonAxiom(named_ax)),
                                        Arc::new(Exp::Var(x.into())),
                                    )),
                                    Arc::new(base_entity_sem.clone()),
                                );
                                Exp::Sig(
                                    Patt::Var(x.into()),
                                    Arc::new(ent_cls.clone()),
                                    Arc::new(restr),
                                )
                            } else {
                                ent_cls.clone()
                            }
                        } else {
                            ent_cls.clone()
                        };
                        let n_cat = Exp::InductiveCtor(
                            cat_decl.clone(),
                            "cat_n".into(),
                            vec![n_sem.clone(), sg.clone()],
                        );
                        out.push(Item::from_parts(
                            n_cat,
                            n_sem.clone(),
                            Combinator::Other,
                            fallback_ent_cost,
                        ));
                        if is_plural_acronym {
                            let n_pl_cat = Exp::InductiveCtor(
                                cat_decl.clone(),
                                "cat_n".into(),
                                vec![n_sem.clone(), pl],
                            );
                            out.push(Item::from_parts(
                                n_pl_cat,
                                n_sem,
                                Combinator::Other,
                                fallback_ent_cost,
                            ));
                        }
                    }
                    let names_a_class = matches!(
                        &base_entity_sem,
                        Exp::App(f, _)
                            if matches!(
                                f.as_ref(),
                                Exp::EigonAxiom(i)
                                    if i.as_str() == "urn:eigenius:ontology:kind_of"
                            )
                    );
                    // The designator's type index. A name is a `ProperName`; a class word written
                    // as an identifier designates under its OWN class, which the classifier
                    // construction's name slot takes (`Guard::ProperName` asks only for a class
                    // other than `Entity`) and a proper-name slot does not: «KM12» names a cell
                    // line in "cell line KM12", but «p21» in "Increased p21 expression" is the
                    // protein, not a name that `qualified_name` may qualify with "Increased".
                    let designator_index = match &base_entity_sem {
                        Exp::App(_, class) if names_a_class => match class.as_ref() {
                            c @ Exp::EigonClass(_) => Some(c.clone()),
                            _ => None,
                        },
                        _ => Some(Exp::EigonClass(pname_iri.clone())),
                    };
                    if let Some(index) = designator_index.filter(|_| {
                        !trimmed.contains(' ')
                            && trimmed
                                .chars()
                                .any(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                            && (!names_a_class || written_as_identifier(trimmed))
                            && !out.iter().any(|it| {
                                matches!(
                                    is_ctor(it.cat(), "cat_np"),
                                    Some([Exp::EigonClass(iri), _])
                                        if iri.as_str() == "urn:eigenius:lexicon:ProperName"
                                )
                            })
                    }) {
                        let designator_cat =
                            Exp::InductiveCtor(cat_decl, "cat_np".into(), vec![index, sg]);
                        out.push(Item::from_parts(
                            designator_cat,
                            base_entity_sem,
                            Combinator::Other,
                            entity_sem_cost,
                        ));
                    }
                }
            }
        }
        // Productive count-to-mass nominal shift for nominalization / uncountable suffixes when no
        // `mass` entry is present yet:
        if (s_lc.ends_with("ation")
            || s_lc.ends_with("isation")
            || s_lc.ends_with("ization")
            || s_lc.ends_with("ity")
            || s_lc.ends_with("age")
            || s_lc.ends_with(" type")
            || s_lc.ends_with("-type"))
            && !out.iter().any(|it| {
                matches!(
                    is_ctor(it.cat(), "cat_n"),
                    Some([_, Exp::InductiveCtor(_, n, _)]) if n == "mass"
                )
            })
        {
            if let Some(num_decl) = inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Num") {
                let mass = Exp::InductiveCtor(num_decl, "mass".into(), Vec::new());
                let mass_items: Vec<Item> = out
                    .iter()
                    .filter_map(|it| {
                        if let Exp::InductiveCtor(decl, name, args) = it.cat() {
                            if name == "cat_n" && args.len() == 2 {
                                let mut c = it.cost();
                                c.sense_rank = c.sense_rank.saturating_add(4);
                                return Some(Item::from_parts(
                                    Exp::InductiveCtor(
                                        decl.clone(),
                                        "cat_n".into(),
                                        vec![args[0].clone(), mass.clone()],
                                    ),
                                    it.sem().clone(),
                                    it.prov(),
                                    c,
                                ));
                            }
                        }
                        None
                    })
                    .collect();
                out.extend(mass_items);
            }
        }
    }

    /// Transparent `-ly` **adverb** items (D62 Phase 3 — `docs/notes/d62-adverb-semantics-decision.md`).
    /// If `surface` is a single `-ly` form whose adjective base is **known to the lexicon**
    /// (data-driven probe — no hardcoded adverb list), seed identity-sem modifier items at the WRN
    /// attachment categories ([`adverb_modifier_cats`]).
    ///
    /// **This is now the FALLBACK.** The rule was written when `data.adv` was unimported (D62
    /// §8.7.5, deferred for want of a type for a predicate modifier) and its comment claimed
    /// WordNet does not store productive `-ly` adverbs — 2975 of WordNet's 4481 adverb lemmas end
    /// in `-ly`. The verb-adjunct PP fix adopted Luo & Shi: the importer now emits adverb synsets at
    /// `ADV = (e -> t) -> (e -> t)`, and an imported sense seeds the same span with a CONJOINING
    /// denotation. Identity is seeded only where the lexicon carries no adverb sense for the form,
    /// and for the lexicalized DISCOURSE adverbs, which attach at `S/S` / `S\S` and are genuinely
    /// transparent there.
    ///
    /// Empty when the surface isn't an `-ly` form, no adjective base resolves, the lexicon already
    /// has an adverb sense, or the `Cat` inductives are unavailable.
    /// Whether `surface` is a productive `-ly` adverb whose adjective base is **known to the
    /// lexicon** (the data-driven recognition gate, D62 Phase 3). Shared by [`Self::adverb_items`]
    /// (seeding) and [`Self::has_token`] (the missing-lexeme diagnostic), so a derived adverb counts
    /// as *known* — not routed to lexical recovery.
    pub(super) fn is_derived_adverb(&self, surface: &str) -> bool {
        let s = surface.trim().to_lowercase();
        adverb_bases(&s).iter().any(|b| {
            self.lex
                .entries_for(b)
                .iter()
                .any(|e| is_adjective_cat(e.item.cat()))
        })
    }

    fn adverb_items(&self, surface: &str) -> Vec<Item> {
        let s = surface.trim().to_lowercase();
        let lexicalized = is_lexicalized_adverb(&s);
        let approximator = is_approximator_adverb(&s);
        if !lexicalized && !approximator && !self.is_derived_adverb(&s) {
            return Vec::new();
        }
        // An IMPORTED adverb sense already seeds the MANNER positions, with Luo & Shi's `ADV`
        // denotation instead of identity, so seeding them here too would add a reading that asserts
        // strictly less and differs only by having dropped the adverb.
        let imported = self
            .lex
            .entries_for(&s)
            .iter()
            .any(|e| is_wordnet_sense_of_pos(e.sense.as_deref(), "r"));
        // Manner positions (adjective + VP modifier) are the FALLBACK, for a form the lexicon does
        // not carry. The clause positions (`S/S`, `S\S`) are not: a discourse adverb really is
        // transparent at the proposition level, and WordNet types `however`/`therefore`/`thus` as
        // manner adverbs like any other, so the import does not supply that reading. Every one of
        // the lexicalized set is in `data.adv`, which is why this is split rather than gated on
        // `!lexicalized` — that left `however` with identity manner items beside the imported
        // conjoining ones, the same position under two semantics.
        let mut cats = Vec::new();
        if !imported {
            cats.extend(adverb_modifier_cats(&self.grammar.layer).unwrap_or_default());
        }
        if lexicalized {
            cats.extend(sentence_modifier_cats(&self.grammar.layer).unwrap_or_default());
        }
        if approximator {
            cats.extend(approximator_quantifier_cats(&self.grammar.layer).unwrap_or_default());
        }
        if cats.is_empty() {
            return Vec::new();
        }
        // Identity sem `λx. x`: forward/backward application leaves the modified phrase's sem
        // unchanged (β-reduces away at felicity), so the claim `Prop` is exactly the unmodified one.
        let ident = Exp::Lam(
            Patt::Var("ADV#x".to_string()),
            Arc::new(Exp::Var("ADV#x".to_string())),
        );
        cats.into_iter()
            .map(|cat| Item::new(cat, ident.clone()))
            .collect()
    }

    /// Whether `surface` is a morphologically-derived adjective whose parts are **known to the
    /// lexicon** (D63 compound morphology, `docs/notes/d63-compound-morphology.md` §3): a
    /// closed-prefix concatenation (`hypermutable` → `mutable`), a right-headed hyphen compound with a
    /// reading ([`Self::hyphen_compound_items`]), or a denominal `X-<suffix>`. Shared by
    /// [`Self::derived_adjective_items`] (seeding) and [`Self::has_token`] (the missing-lexeme
    /// diagnostic), so a derived adjective counts as *known*. Mirrors [`Self::is_derived_adverb`].
    pub(super) fn is_derived_adjective(&self, surface: &str) -> bool {
        let s = surface.trim().to_lowercase();
        // Slice 1: a closed-prefix stem that is a known adjective, or a hyphen compound with a reading.
        let slice1 = prefix_adjective_bases(&s).iter().any(|b| {
            self.lex
                .entries_for(b)
                .iter()
                .any(|e| is_adjective_cat(e.item.cat()))
        }) || !self
            .hyphen_compound_items(surface, SenseChoice::default())
            .is_empty();
        // Slice 2: `X-<suffix>` (denominal) where X is a known noun and the relation verb is available.
        slice1
            || self
                .denominal_suffix_item(surface, SenseChoice::default())
                .is_some()
    }

    /// Derived-adjective items (D63 compound morphology §3). If `surface` is a recognized derived
    /// adjective ([`Self::is_derived_adjective`]), seed its `ADJ` `Item`(s) on the whole-token span,
    /// modifying nouns through the existing attributive-adjective refine rule (the `attrib` rule in
    /// `combine_nominal_mod`'s table):
    ///   * **Slice 1** (`hypermutable`, `double-stranded`) — the base adjective's own items, the
    ///     prefix / hyphen modifier transparent (identity sem, like the `-ly` adverbs), so
    ///     `hypermutable ≡ mutable`;
    ///   * **Slice 2** (`X-based`) — a constructed `λx. base(x, kind_of(X))` predicate over the
    ///     `base` verb axiom ([`Self::denominal_based_item`]).
    ///
    /// Empty when no base resolves.
    fn derived_adjective_items(
        &self,
        surface: &str,
        choice: SenseChoice<'_>,
        lemmatizer: &dyn Lemmatizer,
    ) -> Vec<Item> {
        let s = surface.trim().to_lowercase();
        // A hyphenated surface whose SPACE spelling has a reading denotes THAT — the multiword
        // reading wins over the right-headed-head identity rule, which would drop the left half
        // (D69 §7h). `candidate_lemmas` seeds the multiword entry for this same span.
        if self.space_spelling_resolves(surface, lemmatizer) {
            return Vec::new();
        }
        let mut out = Vec::new();
        // Slice 1, closed prefix (identity): reuse the base adjective's own items.
        for b in prefix_adjective_bases(&s) {
            for e in self.lex.entries_for(&b) {
                if is_adjective_cat(e.item.cat()) {
                    out.push(e.item);
                }
            }
        }
        // Slice 1, hyphen compound: what the left half contributes depends on what it is.
        out.extend(self.hyphen_compound_items(surface, choice));
        // Slice 2 (denominal `X-<suffix>`): the constructed `rel(…)` predicate over the element's verb.
        if let Some(it) = self.denominal_suffix_item(surface, choice) {
            out.push(it);
        }
        out
    }

    /// The readings of a right-headed hyphen compound `L-H` whose head `H` is a known adjective (D63
    /// compound morphology §3, Slice 1). What `L` contributes depends on what `L` is:
    ///
    /// * a **bound prefix** is a prefix, whatever the lexicon holds for the same letters (`Pan` is
    ///   the chimpanzee genus, `anti` an adjective). A transparent one ([`is_transparent_hyphen_prefix`],
    ///   `pan-essential`) reads as `H`, identity in v1 like `hypermutable`; the others
    ///   ([`OPAQUE_HYPHEN_PREFIXES`]) have NO reading — `non-` negates and `anti-` reverses, so the
    ///   identity reading would invert the claim;
    /// * an **adjective** modifies the head (`double-stranded`): the head's own items, `L`
    ///   transparent (identity sem, v1). This takes precedence when `L` is also a noun — `double` is
    ///   one in WordNet, and a nominal reading of every adjective modifier multiplies the readings of
    ///   ordinary compounds (the reference page went from 652 to 796);
    /// * a **noun or name** that is not an adjective keeps its content without a relation the compound does not write:
    ///   `λx. H(x) ∧ compound_kind(x, L)` (`compound(x, L)` for a name), the vague modifier relation
    ///   the N-N compound rule uses (`ontology.esl`). Where `H` governs a preposition, the compound may
    ///   also be the phrase it abbreviates (`desmopressin-responsive` ≡ `responsive to desmopressin`,
    ///   one proposition with one representation, §2a): the head's relational entry
    ///   `(S[adj]\NP)/cat_pp_arg(prep_P)` ([`governs_named_preposition`]) applied to `L` — a common
    ///   noun as its kind (`kind_of(C)`, as a bare argument commits), a name as itself. That reading is
    ///   a CANDIDATE, not the reading: in `helicase-dead` the noun names what is dead, and `dead`'s
    ///   governed `to` gives «unresponsive to helicases». Selection chooses between them.
    ///
    /// Empty unless `surface` is `L-H`. Each half's senses are chosen as any word's are
    /// ([`Self::half_entries`]); `None` for `scope`, `cap` and `ranks` asks what the halves can be.
    fn hyphen_compound_items(&self, surface: &str, choice: SenseChoice<'_>) -> Vec<Item> {
        let Some((left_w, head_w)) = hyphen_compound_parts(surface) else {
            return Vec::new();
        };
        let (left, head) = (left_w.to_lowercase(), head_w.to_lowercase());
        let (left, head) = (left.as_str(), head.as_str());
        if left == "per" {
            return Vec::new();
        }
        let head_entries = self.half_entries(head_w, choice);
        let mut head_adjs: Vec<Item> = head_entries
            .iter()
            .filter(|e| is_adjective_cat(e.item.cat()))
            .map(|e| e.item.clone())
            .collect();
        if head_adjs.is_empty() {
            if let Some(adj_cat) = predicative_adjective_cat(&self.grammar.layer) {
                for e in &head_entries {
                    if let Some(restr) = super::super::rules::combinators::participial_restrictor(
                        e.item.cat(),
                        e.item.sem(),
                    ) {
                        head_adjs.push(Item::with_cost(adj_cat.clone(), restr, e.item.cost()));
                    }
                }
            }
        }
        if is_transparent_hyphen_prefix(left) {
            return head_adjs;
        }
        if OPAQUE_HYPHEN_PREFIXES.contains(&left) {
            return Vec::new();
        }
        let left_entries = self.half_entries(left_w, choice);
        if left_entries.iter().any(|e| is_adjective_cat(e.item.cat())) {
            return head_adjs;
        }
        let mut out = Vec::new();
        let and = inductive_iri(&self.grammar.layer, "urn:eigenius:logic:And");
        for l in &left_entries {
            // (the complement a governed preposition takes, the modifier relation, its argument)
            let (complement, relation, modifier) = match is_ctor(l.item.cat(), "cat_n") {
                Some([t, _]) => (kind_of(t.clone()), COMPOUND_KIND, l.item.sem().clone()),
                _ if is_ctor(l.item.cat(), "cat_np").is_some() => {
                    (l.item.sem().clone(), COMPOUND, l.item.sem().clone())
                }
                _ => continue,
            };
            // The vague reading: `λx. H(x) ∧ relation(x, L)`.
            if let Some(and) = &and {
                for h in &head_adjs {
                    let x = "__hyc_theta";
                    let sem = Exp::Lam(
                        Patt::Var(x.to_string()),
                        Arc::new(Exp::const_applied(
                            and.clone(),
                            Vec::new(),
                            vec![
                                Exp::App(
                                    Arc::new(h.sem().clone()),
                                    Arc::new(Exp::Var(x.to_string())),
                                ),
                                Exp::App(
                                    Arc::new(Exp::App(
                                        Arc::new(Exp::EigonAxiom(
                                            Iri::parse(relation).expect("modifier axiom iri"),
                                        )),
                                        Arc::new(Exp::Var(x.to_string())),
                                    )),
                                    Arc::new(modifier.clone()),
                                ),
                            ],
                        )),
                    );
                    out.push(Item::with_cost(h.cat().clone(), sem, h.cost()));
                }
            }
            // The phrase the compound may abbreviate: `H P L`.
            for h in head_entries
                .iter()
                .filter(|e| governs_named_preposition(e.item.cat()))
            {
                let Some((_m, adjective, _pp)) = slash_parts(h.item.cat(), "fwd") else {
                    continue;
                };
                out.push(Item::with_cost(
                    adjective.clone(),
                    Exp::App(Arc::new(h.item.sem().clone()), Arc::new(complement.clone())),
                    h.item.cost(),
                ));
            }
        }
        if out.is_empty()
            && !left.chars().all(|c| c.is_ascii_digit() || c == '.')
            && (head.ends_with("ed") || head.ends_with("ing"))
        {
            return head_adjs;
        }
        out
    }

    /// Whether a surface's lookup ([`Self::candidate_lemmas`]) reaches a common noun the lexicon
    /// commits to, in any spelling and inflection; a document glossary's own entries (`doc:`) are
    /// not the lexicon's. Where it does, the hyphen rules that compose the word's halves add
    /// nothing true: the noun is the word, and as a modifier it compounds as any noun does.
    fn reaches_committed_noun(&self, candidates: &BTreeMap<String, LemmaSource>) -> bool {
        candidates.iter().any(|(c, source)| {
            self.entries_through(c, source).iter().any(|e| {
                is_ctor(e.item.cat(), "cat_n").is_some()
                    && !e.sense.as_deref().is_some_and(|s| s.starts_with("doc:"))
            })
        })
    }

    /// Compositional nominal `L-H` items (`four-nucleotide`, `three-class`) when `L-H` is not
    /// already a committed lexicon common noun: refines `H`'s primary `cat_n` with `L`'s
    /// attributive adjective predicate (`Σx:H. L(x)`) or nominal `compound_kind(x, L)`.
    ///
    /// "Committed" is what lookup reaches from the surface ([`Self::candidate_lemmas`]), in any
    /// spelling and inflection: «fold-changes» is the plural of the entry «fold change», and
    /// compounding `fold` with `changes` beside it added a reading the lexicon's term rules out.
    fn hyphen_nominal_compound_items(
        &self,
        surface: &str,
        choice: SenseChoice<'_>,
        lemmatizer: &dyn Lemmatizer,
    ) -> Vec<Item> {
        let Some((left_w, head_w)) = hyphen_compound_parts(surface) else {
            return Vec::new();
        };
        let left_lc = left_w.to_lowercase();
        let left = left_lc.as_str();
        if left == "per"
            || is_transparent_hyphen_prefix(left)
            || OPAQUE_HYPHEN_PREFIXES.contains(&left)
        {
            return Vec::new();
        }
        if self.reaches_committed_noun(&self.candidate_lemmas(surface, lemmatizer)) {
            return Vec::new();
        }
        let Some(cat_decl) = inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat") else {
            return Vec::new();
        };
        let head_entries = self.half_entries(head_w, choice);
        let head_has_wn_n = head_entries
            .iter()
            .any(|e| is_wordnet_noun_sense(e.sense.as_deref()));
        let head_n = head_entries.iter().find(|e| {
            matches!(
                is_ctor(e.item.cat(), "cat_n"),
                Some([Exp::EigonClass(_), _])
            ) && (!head_has_wn_n || is_wordnet_noun_sense(e.sense.as_deref()))
        });
        let Some(h_entry) = head_n else {
            return Vec::new();
        };
        let Some([h_cls, h_num]) = is_ctor(h_entry.item.cat(), "cat_n") else {
            return Vec::new();
        };
        let left_entries = self.half_entries(left_w, choice);
        let x = "__hyc_n";
        let restr_opt =
            if let Some(l_adj) = left_entries.iter().find(|e| is_adjective_cat(e.item.cat())) {
                Some((
                    Exp::App(
                        Arc::new(l_adj.item.sem().clone()),
                        Arc::new(Exp::Var(x.into())),
                    ),
                    l_adj.item.cost(),
                ))
            } else if let Some(ck_iri) = Iri::parse(COMPOUND_KIND)
                .ok()
                .filter(|i| self.grammar.layer.resolve(i).is_some())
            {
                let left_has_wn_n = left_entries
                    .iter()
                    .any(|e| is_wordnet_noun_sense(e.sense.as_deref()));
                left_entries
                    .iter()
                    .find(|e| {
                        matches!(
                            is_ctor(e.item.cat(), "cat_n"),
                            Some([Exp::EigonClass(_), _])
                        ) && (!left_has_wn_n || is_wordnet_noun_sense(e.sense.as_deref()))
                    })
                    .map(|l_n| {
                        (
                            Exp::App(
                                Arc::new(Exp::App(
                                    Arc::new(Exp::EigonAxiom(ck_iri)),
                                    Arc::new(Exp::Var(x.into())),
                                )),
                                Arc::new(l_n.item.sem().clone()),
                            ),
                            l_n.item.cost(),
                        )
                    })
            } else {
                None
            };
        let Some((restr, l_cost)) = restr_opt else {
            return Vec::new();
        };
        let sigma = Exp::Sig(
            Patt::Var(x.into()),
            Arc::new(h_cls.clone()),
            Arc::new(restr),
        );
        let n_cat =
            Exp::InductiveCtor(cat_decl, "cat_n".into(), vec![sigma.clone(), h_num.clone()]);
        let mut cost = h_entry.item.cost();
        cost.sense_rank = cost.sense_rank.saturating_add(l_cost.sense_rank);
        vec![Item::from_parts(
            n_cat,
            sigma,
            super::super::item::Combinator::Compound,
            cost,
        )]
    }

    /// The denominal-suffix adjective `X-E` (D63 compound morphology §3b, generalized from the shipped
    /// `-based` slice — see [`DENOMINAL_SUFFIXES`]): `X-<suffix>` (X a known common noun) seeds a
    /// predicative `ADJ` (`S[adj]\NP`) with sem `λθ. rel(…)`, reusing the element's WordNet verb axiom —
    /// *not* a freshly-minted relation. The verb entry carries the bare 2-place axiom as its sem (like
    /// the demo `affects`; imported WordNet verbs likewise). Argument order is set by the suffix's
    /// `theta_is_object` (passive-participle `rel(θ, X)` vs adjective/active `rel(X, θ)`). Treating the
    /// coarse 2-place axiom as the relation is the v1 representation; the faithful `rel(theme, ground)`
    /// roles and the phrasal `E link X` convergence are the passive-voice / alignment tracks
    /// (`docs/notes/d63-{passive-voice-handling,denominal-suffix-alignment}.md`).
    /// `None` unless `surface` is `X-<suffix>` for a known suffix, X resolves to a common noun, the
    /// element's relation verb is in the lexicon, and the `S[adj]\NP` inductives resolve.
    fn denominal_suffix_item(&self, surface: &str, choice: SenseChoice<'_>) -> Option<Item> {
        let (x_form, tail) = hyphen_halves(surface)?;
        if x_form.len() < 2 {
            return None;
        }
        let &(_, rel_lemma, theta_is_object) = DENOMINAL_SUFFIXES
            .iter()
            .find(|(suf, _, _)| tail.eq_ignore_ascii_case(suf))?;
        // The element's relation — a binary-relation verb (transitive or argument-PP) carries the raw
        // 2-place `Entity → Entity → Prop` axiom as its sem.
        let rel_ax = self
            .lex
            .entries_for(rel_lemma)
            .into_iter()
            .find(|e| is_binary_relation_cat(e.item.cat()))
            .map(|e| e.item.sem().clone())?;
        // X's entity: the noun's class realized as its kind (`kind_of(C)`), as a bare argument commits.
        let x_class = self
            .half_entries(x_form, choice)
            .into_iter()
            .find_map(|e| match is_ctor(e.item.cat(), "cat_n") {
                Some([t, _]) => Some(t.clone()),
                _ => None,
            })?;
        let x_ent = kind_of(x_class);
        let adj_cat = predicative_adjective_cat(&self.grammar.layer)?;
        // sem `λθ. rel(first, second)` — argument order by voice (`theta_is_object`): θ in the object
        // slot for a passive participle (`θ is based on X` → `rel(θ, X)`), the noun in the object slot
        // for an adjective/active element (`θ resembles X` → `rel(X, θ)`).
        let tv = "__den_theta";
        let theta = Exp::Var(tv.to_string());
        let (first, second) = if theta_is_object {
            (theta, x_ent)
        } else {
            (x_ent, theta)
        };
        let sem = Exp::Lam(
            Patt::Var(tv.to_string()),
            Arc::new(Exp::App(
                Arc::new(Exp::App(Arc::new(rel_ax), Arc::new(first))),
                Arc::new(second),
            )),
        );
        Some(Item::new(adj_cat, sem))
    }

    /// Degree-modified adverb items (D62 §2 #5b — `more commonly`, `most notably`, `less frequently`):
    /// a degree word (`more`/`most`/`less`) over a known adverb (derived `-ly` or lexicalized) forms a
    /// transparent **sentence** adverb. Two-token span; the degree contributes nothing to the claim
    /// (transparent, like the bare adverb), so the whole phrase reuses [`sentence_modifier_cats`] +
    /// [`adverb_modifier_cats`] with the identity sem. Empty unless `w0` is a degree word and `w1` a
    /// recognized adverb.
    fn degree_adverb_items(&self, w0: &str, w1: &str) -> Vec<Item> {
        let d = w0.trim().to_lowercase();
        if !matches!(d.as_str(), "more" | "most" | "less" | "least") {
            return Vec::new();
        }
        let a = w1.trim().to_lowercase();
        if !self.is_derived_adverb(&a) && !is_lexicalized_adverb(&a) {
            return Vec::new();
        }
        let mut cats = adverb_modifier_cats(&self.grammar.layer).unwrap_or_default();
        cats.extend(sentence_modifier_cats(&self.grammar.layer).unwrap_or_default());
        if cats.is_empty() {
            return Vec::new();
        }
        let ident = Exp::Lam(
            Patt::Var("ADV#x".to_string()),
            Arc::new(Exp::Var("ADV#x".to_string())),
        );
        cats.into_iter()
            .map(|cat| Item::new(cat, ident.clone()))
            .collect()
    }

    /// Seed the SUPERLATIVE `most` as a LEAF functor `cat_sup_mod / cat_measure`, carrying the
    /// adjective's scale through once it applies (`docs/notes/d63-comparative-phrasal.md` §7a slice 1,
    /// generalized §7b `2026-10-29`).
    ///
    /// `most` has no superlative entry in `closed-class.esl` at all: its two entries there are the
    /// QUANTIFIER (`most genes`) — a homograph, not a wrong category. [`Self::degree_adverb_items`]
    /// does take `most <adverb>`, but TRANSPARENTLY (identity sem), which is right for an adverb under
    /// D62 and wrong for an adjective: `most essential` is not `essential`.
    ///
    /// **A slash, not a two-token item.** Slice 1 seeded `most <adj>` at `[i, i+1]` by reading the
    /// adjective's scale out of the LEAF cell `[i+1][i+1]`. That reaches a one-token adjective and
    /// nothing else, so "the function most **relevant to** …" — where the scale is a saturated
    /// `cat_measure/cat_pp_arg(to)` spanning three tokens — stayed a gap. As a functor the item is
    /// seeded at the leaf and ordinary forward application composes it with a `cat_measure` of ANY
    /// span, which subsumes the two-token case exactly.
    ///
    /// The sem is the IDENTITY on the scale: `cat_sup_mod`'s sem IS `deg_A`, and the maximality lives
    /// in the refine rule where the comparison class is (`refine_sup_apply`).
    fn superlative_functor_items(&self, w0: &str) -> Vec<Item> {
        if !matches!(w0.trim().to_lowercase().as_str(), "most" | "least") {
            return Vec::new();
        }
        // The ARGUMENT slot must be built on the layer's own `lexicon:Cat` declaration, not on
        // `list_decl`. `cat_sup_mod_cat` may sit on `list_decl` because it is only ever matched by
        // ctor NAME (`match_cat`), but an argument slot is unified against a real item's category,
        // and `unify_into`'s atom fallback is `slot == arg` — structural equality, IRI included.
        let cat_decl = match inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat") {
            Some(iri) => iri,
            None => return Vec::new(),
        };
        let Some(m_all) = super::super::category::mode_value(&self.grammar.layer, MODE_ALL) else {
            return Vec::new();
        };
        let m_all_rel = m_all.clone();
        let ctor = |n: &str, args: Vec<Exp>| Exp::InductiveCtor(cat_decl.clone(), n.into(), args);
        let cat = ctor(
            "fwd",
            vec![
                m_all,
                super::super::rules::combinators::cat_sup_mod_cat(),
                ctor("cat_measure", Vec::new()),
            ],
        );
        let ident = Exp::Lam(
            Patt::Var("__sup_mu".into()),
            Arc::new(Exp::Var("__sup_mu".into())),
        );

        // The RELATIONAL form: `(cat_sup_mod_post/cat_pp_arg(P)) / (cat_measure/cat_pp_arg(P))`,
        // which takes a complement-governing adjective ("relevant" as
        // `cat_measure/cat_pp_arg(to)`) and yields a POST-NOMINAL superlative still awaiting that
        // complement. `P` is threaded as a feature VARIABLE rather than `prep_any` so the
        // adjective's own governed preposition survives: "most dependent ON x" composes and
        // "*most dependent TO x" does not. Its sem is the identity for the same reason the plain
        // form's is — applying the result to the PP object yields the scale.
        let prep = Exp::Var("SUP#prep".into());
        let relational = ctor(
            "fwd",
            vec![
                m_all_rel.clone(),
                ctor(
                    "fwd",
                    vec![
                        m_all_rel.clone(),
                        super::super::rules::combinators::cat_sup_mod_post_cat(),
                        ctor("cat_pp_arg", vec![prep.clone()]),
                    ],
                ),
                ctor(
                    "fwd",
                    vec![
                        m_all_rel,
                        ctor("cat_measure", Vec::new()),
                        ctor("cat_pp_arg", vec![prep]),
                    ],
                ),
            ],
        );
        vec![Item::new(cat, ident.clone()), Item::new(relational, ident)]
    }

    /// Seed the PARTITIVE SUPERLATIVE `most <adj> of` as a THREE-token `cat_sup_part` item, carrying
    /// the same scale as [`Self::superlative_mod_items`] (§7b).
    ///
    /// The partitive is a FUSED HEAD — "the most dangerous **of the traps**" has no noun for
    /// `sup_apply` to read a comparison class off, and dropping `most` leaves "*the dangerous of the
    /// traps", which is why token ablation implicates nothing and the gap looked unlocalized.
    ///
    /// `of` is keyed HERE, on the surface, for the same reason `most` is: a `CatRule` triggers on
    /// categories, and every preposition reaches the same `cat_pp / cat_np` shape, so a
    /// category-triggered rule could not tell `of the traps` from `in the cells`. Keying it at seed
    /// time needs no reserved construct and so no ontology edit — unlike `rc_*`, which is bootstrap
    /// data.
    ///
    /// The span is NOT protected (`multiword_spans`), exactly as the two-token item is not: `most`
    /// is also the quantifier determiner and `of` the ordinary preposition, so every competing
    /// reading of these three tokens survives and the forest decides.
    fn superlative_partitive_items(&self, w0: &str, adj_cell: &[Item], w2: &str) -> Vec<Item> {
        if !matches!(w0.trim().to_lowercase().as_str(), "most" | "least")
            || w2.trim().to_lowercase() != "of"
        {
            return Vec::new();
        }
        adj_cell
            .iter()
            .filter(|it| is_ctor(it.cat(), "cat_measure").is_some())
            .map(|it| {
                Item::new(
                    super::super::rules::combinators::cat_sup_part_cat(),
                    it.sem().clone(),
                )
            })
            .collect()
    }

    /// Seed the LEAF cells of a CKY chart — the shared front-end of both the unpacked path
    /// ([`Self::parse_at_cap`]) and the packed forest (D63 blueprint §11 3c.3). Multi-span MWE
    /// [`Self::lookup_span`] + hole-freshening (`$anaphor$`/`$quant$`) + `-ly`/degree adverbs +
    /// fronted participials + leaf forward type-raising, optionally per-cell beamed. Returns the
    /// `n × n` chart (only leaf spans `[i,j]` populated) and the accumulated beam-drop count.
    /// Behaviour-identical to the inline seeding it replaces — the packed path calls it with
    /// `beam = None` (packing bounds the chart, not a beam).
    /// Drop a preposition's VP-adjunct reading at position `p` when the ADJECTIVE head immediately to
    /// its left (`[p-1]`) subcategorizes for exactly that preposition (`X / cat_pp_arg(prep_P)`, X a
    /// `cat_measure` or `S[adj]\NP`) and the surface at `p` offers the matching `cat_pp_arg(prep_P)`
    /// argument marker. The governed PP is then the head's argument, never a free adjunct — so the
    /// `And`-introducing entry (`is_vp_adjunct_prep`) is removed. Adjective-scoped by design (see the
    /// call site); verbs are excluded because they can genuinely both govern and adjunct one preposition.
    /// Single-token head/preposition adjacency (the page's shape); an intervening adverb slips it.
    fn suppress_governed_adjunct(&self, chart: &mut Chart, n: usize) {
        let is_free_prep_adjunct = |cat: &Exp| {
            is_vp_adjunct_prep(cat)
                || slash_parts(cat, "fwd").is_some_and(|(_m, res, _arg)| {
                    is_ctor(res, "cat_pp").is_some()
                        || slash_parts(res, "bwd").is_some_and(|(_, r, a)| {
                            is_ctor(r, "bwd").is_some() && is_ctor(a, "bwd").is_some()
                        })
                })
        };
        let is_to_inf = |cat: &Exp| {
            slash_parts(cat, "fwd").is_some_and(|(_, res, arg)| {
                slash_parts(res, "bwd").is_some_and(|(_, s_r, _)| {
                    matches!(
                        is_ctor(s_r, "cat_s"),
                        Some([_, Exp::InductiveCtor(_, f, _)]) if f == "inf"
                    )
                }) && slash_parts(arg, "bwd").is_some_and(|(_, s_a, _)| {
                    matches!(
                        is_ctor(s_a, "cat_s"),
                        Some([_, Exp::InductiveCtor(_, f, _)]) if f == "bse"
                    )
                })
            })
        };
        for p in 1..n {
            // Infinitive-governing modal/negative adjective (`able`, `unable`, `incapable`,
            // `impossible`, `unlikely`, `unwilling`) immediately before infinitival `to`:
            let governed_inf_neg: Option<bool> = chart[p - 1][p - 1].iter().find_map(|it| {
                if it.prov() != super::super::item::Combinator::ScopeOperator {
                    return None;
                }
                let (_, res, arg) = slash_parts(it.cat(), "fwd")?;
                let is_pred_res = slash_parts(res, "bwd").is_some_and(|(_, s_r, _)| {
                    matches!(
                        is_ctor(s_r, "cat_s"),
                        Some([_, Exp::InductiveCtor(_, f, _)]) if f == "pred"
                    )
                });
                let is_inf_arg = slash_parts(arg, "bwd").is_some_and(|(_, s_a, _)| {
                    matches!(
                        is_ctor(s_a, "cat_s"),
                        Some([_, Exp::InductiveCtor(_, f, _)]) if f == "inf"
                    )
                });
                (is_pred_res && is_inf_arg).then(|| sem_mentions_false(it.sem()))
            });
            if let Some(is_neg_pred) = governed_inf_neg {
                if chart[p][p].iter().any(|it| is_to_inf(it.cat())) {
                    chart[p][p].retain(|it| !is_free_prep_adjunct(it.cat()));
                    if is_neg_pred {
                        chart[p - 1][p - 1].retain(|it| {
                            !is_adjective_cat(it.cat()) && is_ctor(it.cat(), "cat_pp").is_none()
                        });
                    }
                    continue;
                }
            }
            // The preposition governed by an adjective head immediately to the left.
            let governed_prep: Option<Exp> = chart[p - 1][p - 1].iter().find_map(|it| {
                let (_m, res, arg) = slash_parts(it.cat(), "fwd")?;
                let [prep] = is_ctor(arg, "cat_pp_arg")? else {
                    return None;
                };
                (is_ctor(res, "cat_measure").is_some() || is_adjective_cat(res))
                    .then(|| prep.clone())
            });
            let Some(prep) = governed_prep else {
                continue;
            };
            // Disambiguate only when this surface offers BOTH the matching argument marker and a
            // competing VP-adjunct reading — otherwise there is nothing spurious to drop.
            let has_matching_arg = chart[p][p].iter().any(|it| {
                matches!(slash_parts(it.cat(), "fwd"),
                    Some((_m, a, _)) if matches!(is_ctor(a, "cat_pp_arg"), Some([pp]) if *pp == prep))
            });
            let has_adjunct = chart[p][p].iter().any(|it| is_free_prep_adjunct(it.cat()));
            if has_matching_arg && has_adjunct {
                chart[p][p].retain(|it| !is_free_prep_adjunct(it.cat()));
            }
        }
    }

    /// The common noun for the things a property holds of, `Σx:Entity. property(x)`: what an
    /// adjective or participle denotes where it stands as a noun. The category is indexed by that
    /// type, as every refined noun's is, so a functor that reads the index keeps the property. `None`
    /// if the layer declares no lexicon.
    fn noun_of_property(&self, property: Exp, num: &str, rank: u32) -> Option<Item> {
        let layer = &self.grammar.layer;
        let cat_decl = inductive_iri(layer, "urn:eigenius:lexicon:Cat")?;
        let num_decl = inductive_iri(layer, "urn:eigenius:lexicon:Num")?;
        let entity = Exp::EigonClass(Iri::parse("urn:eigenius:lexicon:Entity").ok()?);
        let x = "__np_x";
        let holds = Exp::App(Arc::new(property), Arc::new(Exp::Var(x.into())));
        let sem = Exp::Sig(Patt::Var(x.into()), Arc::new(entity), Arc::new(holds));
        let cat = Exp::InductiveCtor(
            cat_decl,
            "cat_n".into(),
            vec![
                sem.clone(),
                Exp::InductiveCtor(num_decl, num.into(), Vec::new()),
            ],
        );
        Some(Item::from_parts(
            cat,
            sem,
            super::super::item::Combinator::Other,
            super::super::item::Cost::from_sense_rank(rank),
        ))
    }

    pub(super) fn seed_leaves(
        &self,
        tokens: &[Token],
        lemmatizer: &dyn Lemmatizer,
        scope: Option<&[Iri]>,
        cap: Option<usize>,
        ranks: Option<&BTreeMap<String, u32>>,
        beam: Option<usize>,
    ) -> (Chart, usize) {
        let debug = std::env::var("EIGENIUS_PARSE_DEBUG").is_ok();
        let n = tokens.len();
        // chart[i][j] = every item spanning tokens i..=j.
        let mut chart: Chart = vec![vec![Vec::new(); n]; n];

        // 1. Seed lexical spans (multi-span MWE seeding). A multiword form at [i,j] is seeded
        //    ALONGSIDE the items of its parts, so both readings survive into the chart.
        let span_limit = self.lex.span_limit(n);
        for i in 0..n {
            let last = (i + span_limit).min(n);
            for j in i..last {
                if j > i && tokens[j].surface() == "'s" {
                    continue;
                }
                if j > i && tokens[i..=j].iter().any(Token::is_code_literal) {
                    continue;
                }
                let surface = join_surfaces(&tokens[i..=j]);
                if i == j && tokens[i].is_code_literal() {
                    let lit_items: Vec<Item> = self
                        .scoped(self.lex.entries_for(&surface.trim().to_lowercase()), scope)
                        .into_iter()
                        .filter(|e| match e.item.sem() {
                            Exp::EigonResource(r) => r.id().is_some_and(|iri| {
                                iri.as_str().starts_with("urn:eigenius:doc:lit_")
                            }),
                            Exp::Const(iri, _) => iri.as_str().starts_with("urn:eigenius:doc:lit_"),
                            _ => false,
                        })
                        .map(|e| {
                            Item::from_parts(
                                e.item.cat().clone(),
                                e.item.sem().clone(),
                                e.item.prov(),
                                super::super::item::Cost::ZERO,
                            )
                        })
                        .collect();
                    if !lit_items.is_empty() {
                        if let (Some(cat_decl), Some(num_decl), Ok(pname_iri)) = (
                            inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                            inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Num"),
                            Iri::parse("urn:eigenius:lexicon:ProperName"),
                        ) {
                            let sg = Exp::InductiveCtor(num_decl, "sg".into(), Vec::new());
                            let pname_cat = Exp::InductiveCtor(
                                cat_decl,
                                "cat_np".into(),
                                vec![Exp::EigonClass(pname_iri), sg],
                            );
                            let sem = lit_items[0].sem().clone();
                            chart[i][j].extend(lit_items);
                            chart[i][j].push(Item::from_parts(
                                pname_cat,
                                sem,
                                super::super::item::Combinator::Other,
                                super::super::item::Cost::ZERO,
                            ));
                        } else {
                            chart[i][j].extend(lit_items);
                        }
                        continue;
                    }
                }
                for mut it in self.lookup_span(&surface, i == 0, lemmatizer, scope, cap, ranks) {
                    // A BARE pronoun is tagged here, before freshening — afterwards the placeholder
                    // is an ordinary `Exp::Var` and nothing distinguishes it. The tag is what lets
                    // `named_compound` refuse a pronoun as a compound MODIFIER: categorially a
                    // pronoun is a plain `cat_np`, identical to a proper name's, so no pattern can
                    // tell them apart (`Guard::NotPronoun`).
                    if crate::dcg::holes::is_bare_pronoun_sem(it.sem()) {
                        it.set_prov(super::super::item::Combinator::Pronoun);
                    }
                    // Referent-hole freshening (D64): the `lexicon:anaphor` placeholder becomes a
                    // fresh per-occurrence free var (typed `Entity` at felicity).
                    it.set_sem(freshen_anaphor(it.sem(), &hole_base(i, j)));
                    chart[i][j].push(it);
                }
                // Derived `-ly` adverbs (D62 Phase 3): transparent modifier items for a single `-ly`
                // token whose adjective base is known. Single-token spans; identity sem, no holes.
                if i == j {
                    // Quantities and numerals (D95): items built here, not looked up — a measure
                    // phrase for each reading, value and difference, and a numeral's cardinal
                    // determiner. An attached quantity's surface was looked up above like any
                    // token's, so a word it spells keeps its entries (decision 6).
                    chart[i][j].extend(self.measure_items(&tokens[i]));
                    for it in self.adverb_items(&surface) {
                        chart[i][j].push(it);
                    }
                    // Derived adjectives (D63 compound morphology §3, Slice 1): a closed-prefix /
                    // hyphen compound whose base is a known adjective seeds the base's transparent
                    // items on the whole-token span (`hypermutable ≡ mutable`).
                    let choice = SenseChoice { scope, cap, ranks };
                    for it in self.derived_adjective_items(&surface, choice, lemmatizer) {
                        chart[i][j].push(it);
                    }
                    for it in self.hyphen_nominal_compound_items(&surface, choice, lemmatizer) {
                        chart[i][j].push(it);
                    }
                    // Any leaf with a predicative adjective item (`S[dcl,adj]\NP`) but no degree-scale
                    // `cat_measure` item (e.g. derived/hyphen-compound/participial adjectives) gets a
                    // `cat_measure` sibling so degree words (`how`, `more`, `most`, `as`, `too`) compose.
                    if chart[i][j].iter().any(|it| is_adjective_cat(it.cat()))
                        && !chart[i][j]
                            .iter()
                            .any(|it| is_ctor(it.cat(), "cat_measure").is_some())
                    {
                        for e in self.lex.entries_for("essential") {
                            if is_ctor(e.item.cat(), "cat_measure").is_some() {
                                chart[i][j].push(e.item);
                                break;
                            }
                        }
                    }
                    // Fronted participial from a single-token (intransitive) `ger` VP ("arising, …").
                    let fronted: Vec<Item> = chart[i][j]
                        .iter()
                        .filter_map(|it| {
                            front_participial(it.cat(), it.sem(), &self.grammar.layer).map(
                                |(c, s)| {
                                    Item::with_cost(
                                        c,
                                        freshen_anaphor(&s, &hole_base(i, j)),
                                        it.cost(),
                                    )
                                },
                            )
                        })
                        .collect();
                    chart[i][j].extend(fronted);
                }
                // Degree-modified adverb (`more commonly`): a 2-token transparent sentence adverb.
                if j == i + 1 {
                    for it in self.degree_adverb_items(tokens[i].surface(), tokens[j].surface()) {
                        chart[i][j].push(it);
                    }
                }
            }
        }

        // Superlative `most` as a leaf functor (§7a slice 1, generalized §7b) — forward application
        // then reaches a `cat_measure` of any span, where the two-token seed reached only a leaf.
        for i in 0..n {
            let items = self.superlative_functor_items(tokens[i].surface());
            chart[i][i].extend(items);
        }

        // A participle whose head noun is left out, after a numeral, percentage or determiner (`38.8
        // expected`, `10.5% observed`): the plural noun for what the participle holds of. Where a
        // nominal follows (`a patient-derived model`, `the transfected cells`) nothing is left out and
        // the participle modifies it.
        for i in 1..n {
            let s_lc = tokens[i].surface().trim().to_ascii_lowercase();
            let prev_is_num_or_det = tokens[i - 1].surface().ends_with('%')
                || chart[i - 1][i - 1].iter().any(|it| {
                    is_ctor(it.cat(), "cat_num").is_some()
                        || is_ctor(it.cat(), "cat_mp").is_some()
                        || is_quantifier_det(it.cat())
                });
            let head_follows = i + 1 < n
                && chart[i + 1][i + 1]
                    .iter()
                    .any(|it| is_ctor(it.cat(), "cat_n").is_some() || is_adjective_cat(it.cat()));
            if !s_lc.ends_with("ed")
                || !prev_is_num_or_det
                || head_follows
                || chart[i][i].iter().any(|it| {
                    matches!(
                        is_ctor(it.cat(), "cat_n"),
                        Some([_, Exp::InductiveCtor(_, nm, _)]) if nm == "pl"
                    )
                })
            {
                continue;
            }
            use super::super::rules::combinators::{mod_lifts, participial_lifts};
            let property = chart[i][i]
                .iter()
                .flat_map(|it| mod_lifts(it).into_iter().chain(participial_lifts(it)))
                .min_by_key(|it| it.cost().sense_rank)
                .map(|it| it.sem().clone());
            if let Some(noun) = property.and_then(|p| self.noun_of_property(p, "pl", 8)) {
                let shifts = self.grammar.bare_nominal_shifts(&noun);
                chart[i][i].push(noun);
                chart[i][i].extend(shifts);
            }
        }

        // Partitive superlative (`most <adj> of`, §7b) — the same second pass over a 3-token span.
        let parts: Vec<(usize, usize, Vec<Item>)> = (0..n.saturating_sub(2))
            .map(|i| {
                (
                    i,
                    i + 2,
                    self.superlative_partitive_items(
                        tokens[i].surface(),
                        &chart[i + 1][i + 1],
                        tokens[i + 2].surface(),
                    ),
                )
            })
            .filter(|(_, _, items)| !items.is_empty())
            .collect();
        for (i, j, items) in parts {
            chart[i][j].extend(items);
        }

        // RNR head distribution (D63, `docs/notes/d63-rnr-head-distribution.md`): a coordinated
        // pre-nominal modifier list sharing a head noun ("colon, gastric and ovarian cancers") seeds the
        // group-of-lexicalized-kinds reading its shared-head coordination cannot reach (the head sits
        // once at the end — no adjacency to the multiword). NOT bounded by `span_limit` (a coordination
        // is longer than any lexeme); `distribute_head` bails cheaply on a non-coordination. The seeded
        // `cat_group` protects its span (`multiword_spans`), so the composition it supersedes is pruned
        // with the multiword widen fallback — coverage-safe (grammar-gap 0).
        let mut dists: Vec<(usize, usize, Vec<Item>)> = Vec::new();
        for a in 0..n {
            for b in (a + 1)..n {
                let d = self.distribute_head(&tokens[a..=b], lemmatizer, scope, cap, ranks);
                if !d.is_empty() {
                    dists.push((a, b, d));
                }
            }
        }
        for (a, b, d) in dists {
            chart[a][b].extend(d);
        }

        // Argument/adjunct suppression (D63 §8.13): a governed-ADJECTIVE head immediately followed by
        // its subcategorized preposition takes that PP as its ARGUMENT, so the preposition's competing
        // VP-adjunct entry (the `And`-introducing `((S\NP)\(S\NP))/NP`, closed-class.esl `prep_*_sem`)
        // is spurious there and is dropped, leaving only the transparent `cat_pp_arg` marker. Scoped to
        // ADJECTIVE heads (`cat_measure` / `S[adj]\NP` over `cat_pp_arg(prep)`): a governed adjective has
        // no competing adjunct use of its preposition ("dependent on X" is always the complement),
        // unlike a verb ("operate on Monday" — the temporal adjunct is real). Coverage-safe: lifted at
        // the FINAL widen rung (mirroring multiword-preference, line below), so the adjunct entry is
        // re-admitted if suppressing it would gap the sentence — `grammar-gap 0` holds by construction.
        if !matches!(cap, Some(c) if c >= SENSE_CAP_WIDEN_MAX) {
            self.suppress_governed_adjunct(&mut chart, n);
        }

        // Forward bounded type-raising `T` (D63 §8.9 Slice 6-T) at the LEAF cells: a name `NP` lifts
        // to `S/(S\NP)` so it can forward-compose into a relative clause's object-extraction body.
        // ENF (`TypeRaised` provenance) keeps these inert outside extraction. Composed cells are
        // raised in the CKY loop.
        let mut beam_drops = 0usize;
        // ONE definition of what the passive means: `lexicon:passive_sem`, the same term the finite
        // short passive (`is`/`was` + unsaturated TV) carries. Resolved once — the lift fires at
        // every leaf, and decoding the λ-term per item would re-decode it thousands of times. A
        // chain without the entry simply has no short-passive participial route.
        let passive_sem: Option<Exp> = Iri::parse("urn:eigenius:lexicon:passive_sem")
            .ok()
            .and_then(|i| {
                super::super::lexicon::resolve_sem_value(
                    &self.grammar.layer,
                    &crate::ontology::resource::Value::String(i.as_str().to_string()),
                )
                .ok()
            });
        // ONE definition of what a FRONTED adverb means: `lexicon:adv_initial_sem`, applied to the
        // adverb's own `ADV` term by `adv_initial_lifts`. Resolved here for the same reason
        // `passive_sem` is — so the lift and the lexicon cannot drift apart.
        let adv_initial_sem: Option<Exp> = Iri::parse("urn:eigenius:lexicon:adv_initial_sem")
            .ok()
            .and_then(|i| {
                super::super::lexicon::resolve_sem_value(
                    &self.grammar.layer,
                    &crate::ontology::resource::Value::String(i.as_str().to_string()),
                )
                .ok()
            });
        if n > 1 && tokens[0].surface() == "Do" && tokens[1].surface().eq_ignore_ascii_case("not") {
            if let (
                Some(cat_decl),
                Some(mood_decl),
                Some(fin_decl),
                Some(num_decl),
                Some(m_all),
                Ok(ent_iri),
                Ok(spk_iri),
            ) = (
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Mood"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Fin"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Num"),
                super::super::category::mode_value(&self.grammar.layer, MODE_ALL),
                Iri::parse("urn:eigenius:lexicon:Entity"),
                Iri::parse("urn:eigenius:lexicon:speaker"),
            ) {
                let dcl = Exp::InductiveCtor(mood_decl, "dcl".into(), Vec::new());
                let fin = Exp::InductiveCtor(fin_decl.clone(), "fin".into(), Vec::new());
                let bse = Exp::InductiveCtor(fin_decl, "bse".into(), Vec::new());
                let num_any = Exp::InductiveCtor(num_decl, "num_any".into(), Vec::new());
                let s_fin =
                    Exp::InductiveCtor(cat_decl.clone(), "cat_s".into(), vec![dcl.clone(), fin]);
                let s_bse = Exp::InductiveCtor(cat_decl.clone(), "cat_s".into(), vec![dcl, bse]);
                let np_any = Exp::InductiveCtor(
                    cat_decl.clone(),
                    "cat_np".into(),
                    vec![Exp::EigonClass(ent_iri), num_any],
                );
                let vp_bse = Exp::InductiveCtor(
                    cat_decl.clone(),
                    "bwd".into(),
                    vec![m_all.clone(), s_bse, np_any],
                );
                let imp_cat =
                    Exp::InductiveCtor(cat_decl, "fwd".into(), vec![m_all, s_fin, vp_bse]);
                let v_var = "__imp_V";
                let sem = Exp::Lam(
                    Patt::Var(v_var.into()),
                    Arc::new(Exp::App(
                        Arc::new(Exp::Var(v_var.into())),
                        Arc::new(Exp::EigonAxiom(spk_iri)),
                    )),
                );
                chart[0][0].push(Item::new(imp_cat, sem));
            }
        }
        // Sentence-initial affirmative imperative (`Note that S`, `Reconcile X`, `Carry Y into Z`,
        // `Otherwise read X as Y`): at `idx = 0` (or `idx = 1` after a sentence-initial discourse
        // adverb), supply `lexicon:speaker` for the subject of a `bse` VP functor.
        for (imp_idx, row) in chart.iter_mut().enumerate().take(n.min(2)) {
            if imp_idx == 1 && !is_lexicalized_adverb(&tokens[0].surface().to_lowercase()) {
                break;
            }
            if let (Some(cat_decl), Some(mood_decl), Some(fin_decl), Ok(spk_iri)) = (
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Mood"),
                inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Fin"),
                Iri::parse("urn:eigenius:lexicon:speaker"),
            ) {
                let dcl = Exp::InductiveCtor(mood_decl, "dcl".into(), Vec::new());
                let fin = Exp::InductiveCtor(fin_decl, "fin".into(), Vec::new());
                let s_fin = Exp::InductiveCtor(cat_decl.clone(), "cat_s".into(), vec![dcl, fin]);
                let spk = Exp::EigonAxiom(spk_iri);
                let mut imp_items = Vec::new();
                for it in row[imp_idx].iter() {
                    if let Some((m, res, arg)) = slash_parts(it.cat(), "fwd") {
                        if let Some((_m_vp, s_cat, np_subj)) = slash_parts(res, "bwd") {
                            if is_ctor(np_subj, "cat_np").is_some()
                                && (is_ctor(arg, "cat_np").is_some()
                                    || is_ctor(arg, "cat_cp").is_some()
                                    || is_ctor(arg, "cat_pp_arg").is_some())
                                && matches!(
                                    is_ctor(s_cat, "cat_s"),
                                    Some([_, Exp::InductiveCtor(_, fnm, _)]) if fnm == "bse"
                                )
                            {
                                let imp_cat = Exp::InductiveCtor(
                                    cat_decl.clone(),
                                    "fwd".into(),
                                    vec![m.clone(), s_fin.clone(), arg.clone()],
                                );
                                let x_var = "__imp_x";
                                let body = Exp::App(
                                    Arc::new(Exp::App(
                                        Arc::new(it.sem().clone()),
                                        Arc::new(Exp::Var(x_var.into())),
                                    )),
                                    Arc::new(spk.clone()),
                                );
                                let sem = Exp::Lam(Patt::Var(x_var.into()), Arc::new(body));
                                imp_items.push(Item::from_parts(
                                    imp_cat,
                                    sem,
                                    it.prov(),
                                    it.cost(),
                                ));
                            }
                        } else if let Some((m2, vp_cat, arg1)) = slash_parts(res, "fwd") {
                            if let Some((_m_vp, s_cat, np_subj)) = slash_parts(vp_cat, "bwd") {
                                if is_ctor(np_subj, "cat_np").is_some()
                                    && is_ctor(arg, "cat_np").is_some()
                                    && is_ctor(arg1, "cat_pp_arg").is_some()
                                    && matches!(
                                        is_ctor(s_cat, "cat_s"),
                                        Some([_, Exp::InductiveCtor(_, fnm, _)]) if fnm == "bse"
                                    )
                                {
                                    let inner = Exp::InductiveCtor(
                                        cat_decl.clone(),
                                        "fwd".into(),
                                        vec![m2.clone(), s_fin.clone(), arg1.clone()],
                                    );
                                    let imp_cat = Exp::InductiveCtor(
                                        cat_decl.clone(),
                                        "fwd".into(),
                                        vec![m.clone(), inner, arg.clone()],
                                    );
                                    let x_var = "__imp_x";
                                    let y_var = "__imp_y";
                                    let body = Exp::App(
                                        Arc::new(Exp::App(
                                            Arc::new(Exp::App(
                                                Arc::new(it.sem().clone()),
                                                Arc::new(Exp::Var(x_var.into())),
                                            )),
                                            Arc::new(Exp::Var(y_var.into())),
                                        )),
                                        Arc::new(spk.clone()),
                                    );
                                    let sem = Exp::Lam(
                                        Patt::Var(x_var.into()),
                                        Arc::new(Exp::Lam(Patt::Var(y_var.into()), Arc::new(body))),
                                    );
                                    imp_items.push(Item::from_parts(
                                        imp_cat,
                                        sem,
                                        it.prov(),
                                        it.cost(),
                                    ));
                                }
                            }
                        }
                    }
                }
                row[imp_idx].extend(imp_items);
            }
        }
        // Nominal pro-form / modifier `one` (`the clean one`, `a benign one`, `the one place`): only
        // where a determiner introduces it — directly, or across the adjectives between them. A
        // determiner anywhere earlier in the sentence is no evidence: `Panels a through d show
        // representative data from one experiment` read `one` as «an entity».
        let introduced_by_determiner = |chart: &Chart, i: usize| {
            for k in (0..i).rev() {
                if chart[k][k]
                    .iter()
                    .any(|it| is_ctor(it.cat(), "cat_forall").is_some())
                {
                    return true;
                }
                if !chart[k][k].iter().any(|it| is_adjective_cat(it.cat())) {
                    return false;
                }
            }
            false
        };
        for i in 1..n {
            if tokens[i].surface().eq_ignore_ascii_case("one")
                && introduced_by_determiner(&chart, i)
            {
                if let (Some(cat_decl), Some(num_decl), Ok(ent_iri), Some(false_iri)) = (
                    inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Cat"),
                    inductive_iri(&self.grammar.layer, "urn:eigenius:lexicon:Num"),
                    Iri::parse("urn:eigenius:lexicon:Entity"),
                    inductive_iri(&self.grammar.layer, "urn:eigenius:logic:False"),
                ) {
                    let ent_cls = Exp::EigonClass(ent_iri);
                    let sg = Exp::InductiveCtor(num_decl, "sg".into(), Vec::new());
                    let n_cat =
                        Exp::InductiveCtor(cat_decl, "cat_n".into(), vec![ent_cls.clone(), sg]);
                    chart[i][i].push(Item::new(n_cat, ent_cls));
                    let false_prop = Exp::Const(false_iri, Vec::new());
                    let true_term =
                        Exp::Arrow(Arc::new(false_prop.clone()), Arc::new(false_prop.clone()));
                    let mod_sem = Exp::Lam(Patt::Var("__one_x".into()), Arc::new(true_term));
                    chart[i][i].push(Item::new(
                        super::super::rules::combinators::cat_mod_cat(),
                        mod_sem,
                    ));
                }
            }
        }
        for (i, row) in chart.iter_mut().enumerate() {
            let raised = self.grammar.raise_nps(&row[i]);
            row[i].extend(raised);
            // Pre-nominal modifier lift at the LEAF cells (D63 coordinated-modifier category): every
            // modifier-eligible leaf item (lexical adjective, derived/`-based` adjective) → `cat_mod`,
            // so it can coordinate before meeting the head noun. This is the universal leaf point —
            // after ALL seeding paths — mirroring the leaf `raise_nps` above; composed cells lift via
            // the `ModLift` unary shift.
            let mut mods: Vec<Item> = row[i]
                .iter()
                .flat_map(super::super::rules::combinators::mod_lifts)
                .collect();
            // The determiner lift (D95 slice 7d): a determiner that meets a noun modifier before the
            // head it shares with a coordinated one (`five MSS and five MSI cell lines`).
            mods.extend(
                row[i]
                    .iter()
                    .flat_map(super::super::rules::combinators::det_premod_lifts)
                    .collect::<Vec<_>>(),
            );
            // Attributive past-participle lift, GATED: only when this surface has NO lexical adjective
            // (else the WordNet adjective already covers the attributive use, and the rule's
            // reduced-passive reading would just double-seed — "reduced"/"increased"). Where there is
            // no adjective ("predicted"), the rule is the only source of the attributive reading.
            if !row[i].iter().any(|it| is_adjective_cat(it.cat())) {
                let parts: Vec<Item> = row[i]
                    .iter()
                    .flat_map(super::super::rules::combinators::participial_lifts)
                    .collect();
                mods.extend(parts);
            }
            // POST-nominal oblique participial lift — UNGATED, unlike the pre-nominal one above. Its
            // gate exists because a lexical adjective already covers the ATTRIBUTIVE use; there is no
            // adjective entry that covers "compared to MSS cell lines", so there is nothing to
            // double-seed against. Must run at the LEAF: the lift is on the still-unsaturated functor
            // (that is where oblique and transitive are still distinguishable), and `compared` is one
            // token — the `UnaryShift` table only runs over spans of length >= 2.
            mods.extend(
                row[i]
                    .iter()
                    .flat_map(super::super::rules::combinators::oblique_participial_lifts)
                    .collect::<Vec<_>>(),
            );
            // POST-nominal SHORT-PASSIVE lift — the agentless counterpart of the long passive's
            // by-phrase, and the second producer of `pass` (`reduced_relative` accepts nothing
            // else). Same leaf-time requirement as the oblique lift: the source is the unsaturated
            // one-token functor, which is what keeps the saturated `pss` — the relativizer-less
            // subject relative — out.
            if let Some(psem) = passive_sem.as_ref() {
                let lifted: Vec<Item> = row[i]
                    .iter()
                    .flat_map(|it| {
                        super::super::rules::combinators::short_passive_participial_lifts(
                            it,
                            psem,
                            &self.grammar.layer,
                        )
                    })
                    .collect();
                let fronted_pass: Vec<Item> = lifted
                    .iter()
                    .filter_map(|it| {
                        front_participial(it.cat(), it.sem(), &self.grammar.layer).map(|(c, s)| {
                            Item::with_cost(c, freshen_anaphor(&s, &hole_base(i, i)), it.cost())
                        })
                    })
                    .collect();
                mods.extend(lifted);
                mods.extend(fronted_pass);
            }
            // POST-nominal ACTIVE participial lift — the `ger` counterpart, leaf-time for the same
            // mechanical reason: an INTRANSITIVE participle ("waiting") is saturated at one token,
            // and the shift table only runs over spans of length >= 2. The transitive
            // ("carrying the variant") saturates over a longer span and reaches the shift unaided.
            mods.extend(
                row[i]
                    .iter()
                    .flat_map(|it| {
                        super::super::rules::combinators::ger_participial_lifts(
                            it,
                            &self.grammar.layer,
                        )
                    })
                    .collect::<Vec<_>>(),
            );
            // SENTENCE-INITIAL adverb lift — the forward VP pre-modifier lifted to a modifier of
            // the TYPE-RAISED SUBJECT, so «Slowly the gene affects cells.» can attach the adverb
            // left of the subject. Leaf-time for the same reason as the participial lifts above:
            // the shift table only runs over spans of length >= 2, and an adverb is one token.
            // Gated when the surface already owns a lexical subject-GQ modifier (`only_focus_subj`),
            // mirroring the `participial_lifts` gate above so focus particles do not double-seed
            // an intersective manner-adverb reading alongside `ontology:sole`.
            if !row[i]
                .iter()
                .any(|it| super::super::rules::combinators::is_subj_gq_modifier(it.cat()))
            {
                if let Some(asem) = adv_initial_sem.as_ref() {
                    let lifted: Vec<Item> = row[i]
                        .iter()
                        .flat_map(|it| {
                            super::super::rules::combinators::adv_initial_lifts(it, asem)
                        })
                        .collect();
                    mods.extend(lifted);
                }
            }
            row[i].extend(mods);
            // A leaf cell is non-top iff the sentence has >1 token; the beam caps it across all
            // candidate lemmas/POS of the token (`sense_cap` already bounds it per-lemma).
            if n > 1 {
                if let Some(b) = beam {
                    beam_drops += beam_cell(&mut row[i], b);
                }
            }
            if debug {
                eprintln!(
                    "  [parse-debug leaf] cell[{i}..{i}] tok={:?} | {}",
                    tokens[i].surface(),
                    cell_histogram(&row[i])
                );
            }
            // Targeted LEAF dump — the twin of the composed-cell dump in `chart::unpacked`, which
            // only fires inside `for len in 2..=n` and so can never show a single-token cell. Leaf
            // categories are what decide whether a seed-time lift has anything to fire on, so they
            // need their own view. Set `EIGENIUS_DUMP_CELL=i..i`.
            if let Ok(want) = std::env::var("EIGENIUS_DUMP_CELL") {
                if want == format!("{i}..{i}") {
                    eprintln!(
                        "  ===== DUMP leaf[{i}..{i}] tok={:?} ({} items, sample 20) =====",
                        tokens[i].surface(),
                        row[i].len()
                    );
                    for it in row[i].iter().take(20) {
                        eprintln!(
                            "    [{:?} cost={:?}] {}",
                            it.prov(),
                            it.cost(),
                            crate::dcg::pretty::pretty_term(it.cat())
                        );
                    }
                }
            }
        }
        // Every item in a seeded cell is a leaf of the derivations built over it: a lexical entry, or
        // one lifted from it here.
        for (i, row) in chart.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate().skip(i) {
                for it in cell.iter_mut() {
                    let atoms = super::super::verbalize::sense_atoms(it.sem());
                    it.derivation = Some(Derivation::leaf((i, j), atoms));
                }
            }
        }
        (chart, beam_drops)
    }

    /// The items a quantity or numeral token seeds (D95, decisions 1 and 5): a measure phrase for each
    /// unit reading, once as a value (`cat_mp(u, value)`, sem `Quantity(u)`) and once as a difference
    /// (`cat_mp(u, difference)`, sem `Difference(u)`) — for `931g`, four. A quantity's value also
    /// seeds a predicative adjective `S[adj]\NP`, sem `λx. has_quantity(x, u, q)`: the leaf modifier
    /// lift makes it prenominal (`10 μM etoposide`), and the copula takes it (`the temperature was
    /// 37 °C`). A numeral is a bare number, `cat_num`, and a whole number is also a cardinal
    /// determiner stating its count ([`Self::count_determiner`]). A range with a unit seeds a constraint
    /// and a predicate ([`Self::range_items`]); a range of bare numbers, count-range determiners. A
    /// factor seeds `cat_factor` (slice 9). Any other token seeds nothing here.
    fn measure_items(&self, token: &Token) -> Vec<Item> {
        use super::super::preprocess::TokenKind;
        use crate::units::convert::{Converted, Kinds, Reading};
        let layer = &self.grammar.layer;
        let mp = |c: &Converted| {
            super::super::category::measure_phrase_cat(layer, &c.unit, c.reading)
                .map(|cat| Item::new(cat, c.term()))
        };
        let measured = |c: &Converted| {
            let cat = predicative_adjective_cat(layer)?;
            let rel = Iri::parse(HAS_QUANTITY).ok()?;
            layer.resolve(&rel)?;
            let x = "MP#x";
            let app = |f: Exp, a: Exp| Exp::App(Arc::new(f), Arc::new(a));
            let body = app(
                app(
                    app(Exp::EigonAxiom(rel), Exp::Var(x.to_string())),
                    Exp::LitUnit(c.unit.clone()),
                ),
                c.term(),
            );
            Some(Item::new(
                cat,
                Exp::Lam(Patt::Var(x.to_string()), Arc::new(body)),
            ))
        };
        match token.kind() {
            TokenKind::Quantity(q) => q
                .readings
                .iter()
                .flat_map(|r| [mp(&r.value), mp(&r.difference), measured(&r.value)])
                .flatten()
                .collect(),
            TokenKind::Numeral(value) => {
                let dimensionless = |reading| Converted {
                    magnitude: crate::units::Magnitude::rational(value.clone()),
                    unit: crate::units::Unit::dimensionless(),
                    kinds: Kinds::default(),
                    reading,
                };
                // A bare number, not a measure phrase (D95, "Bare numerals and quantities share a
                // carrier, not a category"; slice 7): `5 cells` counts cells, and a measure consumer
                // or a measure bound does not take it.
                let mut items: Vec<Item> = super::super::category::number_cat(&self.grammar.layer)
                    .map(|cat| Item::new(cat, dimensionless(Reading::Value).term()))
                    .into_iter()
                    .collect();
                // A whole number is also a cardinal determiner stating its exact count (D95 slice 7):
                // `1` in `a`'s singular categories, any other in `these`'s plural ones, `0`
                // included — `has_count(…, 0)` reads `0 genes`, where an existential could not.
                // The DIMENSIONLESS MEASURED VALUE as a predicate (D95 slice 7 decision 6's gloss,
                // revisited 2026-10-22): `λx. has_quantity(x, u"1", q)` at `cat_numpred`, which the
                // copula takes — "the observed-to-expected ratio is 0.94". EVERY numeral seeds it,
                // integer included: a ratio of 7 is a measured value as much as 0.94 is, and the
                // count reading stays available alongside.
                //
                // At `cat_numpred` and deliberately NOT at `S[adj]\NP`. A first cut used the
                // predicative adjective behind a provenance guard on `mod_lifts` and measured
                // decision 6's defect straight back: `at least` composed with the leaf first, the
                // composed adjective carried the combinator's provenance rather than the leaf's, and
                // the lift took it. A distinct category cannot be laundered that way — see
                // `lexicon:cat_numpred`.
                if let (Some(cat), Some(rel)) = (
                    super::super::category::numpred_cat(&self.grammar.layer),
                    Iri::parse(HAS_QUANTITY)
                        .ok()
                        .filter(|r| self.grammar.layer.resolve(r).is_some()),
                ) {
                    let x = "NP#x";
                    let app = |f: Exp, a: Exp| Exp::App(Arc::new(f), Arc::new(a));
                    let q = dimensionless(Reading::Value);
                    let body = app(
                        app(
                            app(Exp::EigonAxiom(rel), Exp::Var(x.to_string())),
                            Exp::LitUnit(q.unit.clone()),
                        ),
                        q.term(),
                    );
                    items.push(Item::new(
                        cat,
                        Exp::Lam(Patt::Var(x.to_string()), Arc::new(body)),
                    ));
                }
                if value.is_integer() && value.numer() >= &num_bigint::BigInt::from(0) {
                    let one = num_bigint::BigInt::from(1);
                    let templates = if value.numer() == &one {
                        &self.cardinal_one
                    } else {
                        &self.cardinal_many
                    };
                    let count = dimensionless(Reading::Value).term();
                    items.extend(
                        templates
                            .iter()
                            .filter_map(|cat| self.count_determiner(cat, &count)),
                    );
                } else {
                    items.extend(mp(&dimensionless(Reading::Value)));
                    if value.numer() >= &num_bigint::BigInt::from(0) {
                        let count = dimensionless(Reading::Value).term();
                        items.extend(
                            self.cardinal_many
                                .iter()
                                .filter_map(|cat| self.count_determiner(cat, &count)),
                        );
                    }
                }
                items
            }
            // A range (D95 slice 6c): the constraint `lo ≤ q ≤ hi` a consumer takes through
            // `unit_constraint`, and the predicate the copula takes and `mod_lifts` makes prenominal.
            // A range with a unit or `%` is a measure constraint (slice 6); a range of bare numbers
            // counts (D95 slice 7, decision 5): whole endpoints make a cardinal determiner,
            // `∃q. lo ≤ q ≤ hi ∧ has_count(T, …, q)`, and nothing else, as a numeral is not a measure.
            TokenKind::Range(r) if r.unitless => {
                let whole = |v: &crate::numeric::Rational| {
                    v.is_integer() && v.numer() >= &num_bigint::BigInt::from(0)
                };
                match (r.low.readings.as_slice(), r.high.readings.as_slice()) {
                    ([lo], [hi]) if whole(&r.low.value) && whole(&r.high.value) => {
                        self.count_range_determiners(&lo.value, &hi.value)
                    }
                    _ => Vec::new(),
                }
            }
            // A list with its unit written once (D95 slice 8e): a quantifier over the slot a measure
            // phrase fills, one per reading — `λk. And(k(4 d), k(7 d))` — which a consumer takes as
            // it takes a constraint. Value readings only, and no predicate: `5 and 10 μM etoposide`
            // is not one entity with two concentrations.
            TokenKind::QuantityList(l) => (0..l.members[0].readings.len())
                .filter_map(|j| self.list_item(l, j))
                .collect(),
            TokenKind::Range(r) => r
                .low
                .readings
                .iter()
                .zip(&r.high.readings)
                .flat_map(|(lo, hi)| self.range_items(&lo.value, &hi.value))
                .collect(),
            // A factor (D95 slice 9, decision 1): its value at the dimensionless unit, in the category
            // only the factor comparatives take.
            TokenKind::Factor(value) => {
                let ratio = Converted {
                    magnitude: crate::units::Magnitude::rational(value.clone()),
                    unit: crate::units::Unit::dimensionless(),
                    kinds: Kinds::default(),
                    reading: Reading::Value,
                };
                super::super::category::factor_cat(layer)
                    .map(|cat| Item::new(cat, ratio.term()))
                    .into_iter()
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    /// A cardinal determiner over `cat` stating the count `q` (D95 slice 7, decision 2): a subject
    /// determiner `cat_forall(n, λT. S/(S\\NP_T))` gets `λT.λV. has_count(T, λx. V(x), q)`, an object one
    /// `cat_forall(n, λT. (S\\NP)\\((S\\NP)/NP_T))` gets `λT.λTV.λs. has_count(T, λx. TV(x, s), q)`.
    /// `None` for any other shape, or when the chain lacks `has_count`.
    fn count_determiner(&self, cat: &Exp, q: &Exp) -> Option<Item> {
        let has_count = Iri::parse(HAS_COUNT).ok()?;
        self.grammar.layer.resolve(&has_count)?;
        let [_num, Exp::Lam(_, body)] = super::super::category::is_ctor(cat, "cat_forall")? else {
            return None;
        };
        let app = |f: Exp, a: Exp| Exp::App(Arc::new(f), Arc::new(a));
        let lam = |x: &str, b: Exp| Exp::Lam(Patt::Var(x.into()), Arc::new(b));
        let var = |x: &str| Exp::Var(x.into());
        let count = |scope: Exp| {
            app(
                app(app(Exp::EigonAxiom(has_count.clone()), var("CNT#T")), scope),
                q.clone(),
            )
        };
        // The scope is a λ over `T` in both shapes: a verb phrase's own sem is typed over `Entity`,
        // and the kernel checks a λ at `T → Prop` but does not subtype `Entity → Prop` to it.
        let sem = if super::super::category::is_ctor(body, "fwd").is_some() {
            let scope = lam("CNT#x", app(var("CNT#V"), var("CNT#x")));
            lam("CNT#T", lam("CNT#V", count(scope)))
        } else if super::super::category::is_ctor(body, "bwd").is_some() {
            let scope = lam("CNT#x", app(app(var("CNT#TV"), var("CNT#x")), var("CNT#s")));
            lam("CNT#T", lam("CNT#TV", lam("CNT#s", count(scope))))
        } else {
            return None;
        };
        Some(Item::new(cat.clone(), sem))
    }

    /// A count range's cardinal determiners (D95 slice 7, decision 5), in the plural categories of
    /// `these`: `λT.λV. ∃q. lo ≤ q ≤ hi ∧ has_count(T, λx. V(x), q)`, and its object counterpart.
    fn count_range_determiners(
        &self,
        lo: &crate::units::convert::Converted,
        hi: &crate::units::convert::Converted,
    ) -> Vec<Item> {
        use crate::units::convert::Reading;
        let layer = &self.grammar.layer;
        let build = || -> Option<Vec<Item>> {
            let point =
                super::super::category::measure_phrase_cat(layer, &lo.unit, Reading::Value)?;
            let value_ty = super::super::category::denote_cat(&point).ok()?;
            let le = Iri::parse(UNITS_LE).ok()?;
            layer.resolve(&le)?;
            let has_count = Iri::parse(HAS_COUNT).ok()?;
            layer.resolve(&has_count)?;
            let and = super::super::category::inductive_iri(layer, "urn:eigenius:logic:And")?;
            let unit = Exp::LitUnit(lo.unit.clone());
            let app = |f: Exp, a: Exp| Exp::App(Arc::new(f), Arc::new(a));
            let lam = |x: &str, b: Exp| Exp::Lam(Patt::Var(x.into()), Arc::new(b));
            let var = |x: &str| Exp::Var(x.into());
            let le_app =
                |a: Exp, b: Exp| app(app(app(Exp::EigonAxiom(le.clone()), unit.clone()), a), b);
            let q = "CNT#q";
            let constraint = lam(
                q,
                Exp::const_applied(
                    and.clone(),
                    Vec::new(),
                    vec![le_app(lo.term(), var(q)), le_app(var(q), hi.term())],
                ),
            );
            let count = |scope: Exp| {
                app(
                    app(app(Exp::EigonAxiom(has_count.clone()), var("CNT#T")), scope),
                    var(q),
                )
            };
            let mut out = Vec::new();
            for template in &self.cardinal_many {
                let [_num, Exp::Lam(_, body)] =
                    super::super::category::is_ctor(template, "cat_forall")?
                else {
                    continue;
                };
                // `f q a₁…aₙ` for `constrained_sem`, which quantifies `q` and closes over the args.
                let (consumer, arity) = if super::super::category::is_ctor(body, "fwd").is_some() {
                    let scope = lam("CNT#x", app(var("CNT#V"), var("CNT#x")));
                    (lam(q, lam("CNT#T", lam("CNT#V", count(scope)))), 2)
                } else {
                    let scope = lam("CNT#x", app(app(var("CNT#TV"), var("CNT#x")), var("CNT#s")));
                    (
                        lam(q, lam("CNT#T", lam("CNT#TV", lam("CNT#s", count(scope))))),
                        3,
                    )
                };
                let sem = super::super::rules::combinators::constrained_sem(
                    &consumer,
                    None,
                    &constraint,
                    &value_ty,
                    arity,
                    &and,
                );
                out.push(Item::new(template.clone(), sem));
            }
            Some(out)
        };
        build().unwrap_or_default()
    }

    /// The quantifier a quantity list seeds for its `j`th reading (D95 slice 8e): `cat_mpq(u, value)`
    /// with sem `λk. And(k(q₁), And(k(q₂), …))`, `Or` for a list joined by `or`. `None` when the
    /// members' units differ or the chain lacks the category or the connective.
    fn list_item(&self, list: &super::super::preprocess::QuantityList, j: usize) -> Option<Item> {
        let layer = &self.grammar.layer;
        let values: Vec<&crate::units::convert::Converted> = list
            .members
            .iter()
            .map(|m| m.readings.get(j).map(|r| &r.value))
            .collect::<Option<_>>()?;
        let unit = &values.first()?.unit;
        if values.iter().any(|v| &v.unit != unit) {
            return None;
        }
        let cat = super::super::category::measure_quantifier_cat(
            layer,
            unit,
            crate::units::convert::Reading::Value,
        )?;
        let connective = if list.disjunctive {
            "urn:eigenius:logic:Or"
        } else {
            "urn:eigenius:logic:And"
        };
        let connective = super::super::category::inductive_iri(layer, connective)?;
        let k = "MPQ#k";
        let at = |v: &crate::units::convert::Converted| {
            Exp::App(Arc::new(Exp::Var(k.into())), Arc::new(v.term()))
        };
        let (last, rest) = values.split_last()?;
        let body = rest.iter().rev().fold(at(last), |acc, v| {
            Exp::const_applied(connective.clone(), Vec::new(), vec![at(v), acc])
        });
        Some(Item::new(
            cat,
            Exp::Lam(Patt::Var(k.into()), Arc::new(body)),
        ))
    }

    /// A range's two items (D95 slice 6, decision 8): `cat_mpc(u, value)` with sem
    /// `λq. And(le(u, lo, q), le(u, q, hi))`, and `S[adj]\NP` with sem
    /// `λx. ∃q. And(le(u, lo, q), le(u, q, hi)) ∧ has_quantity(x, u, q)`. Empty when the endpoints'
    /// units differ or the chain lacks the vocabulary.
    fn range_items(
        &self,
        lo: &crate::units::convert::Converted,
        hi: &crate::units::convert::Converted,
    ) -> Vec<Item> {
        use crate::units::convert::Reading;
        let layer = &self.grammar.layer;
        let build = || -> Option<Vec<Item>> {
            if lo.unit != hi.unit {
                return None;
            }
            let point =
                super::super::category::measure_phrase_cat(layer, &lo.unit, Reading::Value)?;
            let constraint_cat =
                super::super::category::measure_constraint_cat(layer, &lo.unit, Reading::Value)?;
            let predicate_cat = predicative_adjective_cat(layer)?;
            let value_ty = super::super::category::denote_cat(&point).ok()?;
            let le = Iri::parse(UNITS_LE).ok()?;
            layer.resolve(&le)?;
            let has_quantity = Iri::parse(HAS_QUANTITY).ok()?;
            layer.resolve(&has_quantity)?;
            let and = super::super::category::inductive_iri(layer, "urn:eigenius:logic:And")?;
            let unit = Exp::LitUnit(lo.unit.clone());
            let app = |f: Exp, a: Exp| Exp::App(Arc::new(f), Arc::new(a));
            let le_app =
                |a: Exp, b: Exp| app(app(app(Exp::EigonAxiom(le.clone()), unit.clone()), a), b);
            let (q, u, x) = ("MP#q", "MP#u", "MP#x");
            let constraint = Exp::Lam(
                Patt::Var(q.into()),
                Arc::new(Exp::const_applied(
                    and.clone(),
                    Vec::new(),
                    vec![
                        le_app(lo.term(), Exp::Var(q.into())),
                        le_app(Exp::Var(q.into()), hi.term()),
                    ],
                )),
            );
            // `λu.λq.λx. has_quantity(x, u, q)` — the consumer the predicate quantifies, as a marker's
            // predicate entry does.
            let has = Exp::Lam(
                Patt::Var(u.into()),
                Arc::new(Exp::Lam(
                    Patt::Var(q.into()),
                    Arc::new(Exp::Lam(
                        Patt::Var(x.into()),
                        Arc::new(app(
                            app(
                                app(Exp::EigonAxiom(has_quantity), Exp::Var(x.into())),
                                Exp::Var(u.into()),
                            ),
                            Exp::Var(q.into()),
                        )),
                    )),
                )),
            );
            let predicate = super::super::rules::combinators::constrained_sem(
                &has,
                Some(&unit),
                &constraint,
                &value_ty,
                1,
                &and,
            );
            Some(vec![
                Item::new(constraint_cat, constraint),
                Item::new(predicate_cat, predicate),
            ])
        };
        build().unwrap_or_default()
    }

    /// **RNR head distribution** (`docs/notes/d63-rnr-head-distribution.md`) — a SEED-time rule (it
    /// needs the lexicon, which the grammar and chart deliberately cannot reach). For a span `[i, j]`
    /// whose prefix `tokens[i..j]` is a pre-nominal modifier COORDINATION and `tokens[j]` is the shared
    /// head, re-look-up each "conjunct + head" compound IN ISOLATION — the isolated surface resolves the
    /// lexicalized concept cleanly, where the shared-head coordination cannot (a multiword lexeme needs
    /// adjacency, and the head sits once at the end) — bare-NP-shift each to its kind, and fold them into
    /// a `cat_group` the distributive rules predicate over. So "colon, gastric and ovarian cancers"
    /// reaches `[kind_of(colon-cancer), …]` rather than a generic cancer with a disjunctive modifier.
    ///
    /// First cut (D63 §8 M-RNR-2): fires only when EVERY conjunct lexicalizes; a mixed list (a conjunct
    /// that only composes, e.g. "ovarian cancer") yields nothing here, and the `cat_mod`/`Or` reading
    /// stands — coverage is never reduced.
    fn distribute_head(
        &self,
        span: &[Token],
        lemmatizer: &dyn Lemmatizer,
        scope: Option<&[Iri]>,
        cap: Option<usize>,
        ranks: Option<&BTreeMap<String, u32>>,
    ) -> Vec<Item> {
        // `span` is `tokens[i..=j]`: the modifier coordination followed by its shared head (last token).
        let Some((head, mods)) = span.split_last() else {
            return Vec::new();
        };
        let head = head.surface();
        let Some(conjuncts) = split_coord_conjuncts(mods, |t| {
            self.grammar.reserved.coord_connective(t).is_some()
        }) else {
            return Vec::new();
        };
        // The shared head's class `H` types the group — each distributed compound `Kᵢ ⊆ H`, so
        // `group_member_fits` sees the type a predicate accepts. NOT `common_super(Kᵢ)`, which for
        // UMLS-CUI compounds is the `Entity` top and fits no concrete slot (Wall 1a).
        let Some(h) = self
            .lookup_span(head, false, lemmatizer, scope, cap, ranks)
            .iter()
            .find_map(|it| match it.cat() {
                Exp::InductiveCtor(_, name, args) if name == "cat_n" && args.len() == 2 => {
                    Some(args[0].clone())
                }
                _ => None,
            })
        else {
            return Vec::new();
        };
        // Per conjunct: the kind NPs of "conjunct + head", looked up IN ISOLATION and bare-NP-shifted.
        // Bail unless EVERY conjunct yields ≥1 lexicalized concept (first-cut all-lexicalized gate).
        let mut per_conjunct: Vec<Vec<Item>> = Vec::with_capacity(conjuncts.len());
        for c in &conjuncts {
            let surface = format!("{c} {head}");
            let raw = self.lookup_span(&surface, false, lemmatizer, scope, cap, ranks);
            // The bare-kind NP of each looked-up common noun: `cat_np(C, num)` with sem `kind_of(C)`,
            // built directly — `bare_nominal_shifts` yields the RAISED subject/object forms, not the
            // plain `cat_np` that `coordinate_np` folds into a group.
            let kinds: Vec<Item> = raw
                .iter()
                .filter_map(|it| match it.cat() {
                    Exp::InductiveCtor(decl, name, args) if name == "cat_n" && args.len() == 2 => {
                        Some(Item::with_cost(
                            // Typed by the head class `H`, sem is the SPECIFIC kind `kind_of(Kᵢ)`.
                            Exp::InductiveCtor(
                                decl.clone(),
                                "cat_np".into(),
                                vec![h.clone(), args[1].clone()],
                            ),
                            kind_of(args[0].clone()),
                            it.cost(),
                        ))
                    }
                    _ => None,
                })
                // Top-ranked sense only (raw is already sense-ranked by cap/reranker): the union is ONE
                // structural reading, so cross-producing N conjuncts × their senses is an Nᵗʰ-power seed
                // explosion (4⁴ on the 4-way cancer list → 192 groups → forest blow-up, Wall 2). Sense
                // choice is the cap/reranker's job downstream, not distribute_head's.
                .take(1)
                .collect();
            if kinds.is_empty() {
                return Vec::new();
            }
            per_conjunct.push(kinds);
        }
        // Connective: `or` anywhere → union; else `and` (a comma list finalizes to conjunction).
        let op = if mods.iter().any(|t| {
            self.grammar.reserved.coord_connective(t.surface()) == Some("urn:eigenius:logic:Or")
        }) {
            "urn:eigenius:logic:Or"
        } else {
            "urn:eigenius:logic:And"
        };
        // One representative cost per conjunct, summed — the distributed compound's seed cost.
        let mut cost = per_conjunct[0][0].cost();
        for c in &per_conjunct[1..] {
            cost = cost.saturating_add(c[0].cost());
        }
        // Fold `coordinate_np` left over the one kind per conjunct into the `cat_group` union.
        let mut groups: Vec<(Exp, Exp)> = per_conjunct[0]
            .iter()
            .map(|it| (it.cat().clone(), it.sem().clone()))
            .collect();
        for conj in &per_conjunct[1..] {
            let mut next = Vec::new();
            for (gc, gs) in &groups {
                for it in conj {
                    if let Some(pair) =
                        coordinate_np(op, gc, gs, it.cat(), it.sem(), &self.grammar.layer)
                    {
                        next.push(pair);
                    }
                }
            }
            groups = next;
        }
        groups
            .into_iter()
            .map(|(cat, sem)| Item::with_cost(cat, sem, cost))
            .collect()
    }
}

/// Candidate adjective bases for a productive `-ly` adverb (D62 Phase 3 derivational rule).
/// Orthographic reverse-derivation; each candidate is probed against the lexicon (data-driven — no
/// hardcoded adverb list), so over-generated noise (a non-word base) simply fails the probe.
fn adverb_bases(surface: &str) -> Vec<String> {
    // Non-adverb `-ly` tokens: chemistry/maths fragments mis-split by S0 (`poly(ADP-ribose)` →
    // `poly`) that happen to end in `-ly` but are never adverbs. An explicit exception so they are
    // not derived even if a base accidentally resolves.
    const NON_ADVERB_LY: &[&str] = &["poly"];
    if surface.len() < 4 || !surface.ends_with("ly") || NON_ADVERB_LY.contains(&surface) {
        return Vec::new();
    }
    let stem = &surface[..surface.len() - 2]; // strip "ly": commonly→common, selectively→selective
    let mut bases = vec![stem.to_string(), format!("{stem}le")]; // stem+le: simply→simple
    if let Some(p) = surface.strip_suffix("ily") {
        bases.push(format!("{p}y")); // -ily→-y: easily→easy
    }
    if let Some(p) = surface.strip_suffix("bly") {
        bases.push(format!("{p}ble")); // -bly→-ble: favourably→favourable
    }
    if let Some(p) = surface.strip_suffix("ally") {
        bases.push(p.to_string());
        if let Some(rest) = p.strip_prefix("haem") {
            bases.push(format!("hem{rest}"));
        }
    }
    if let Some(p) = surface.strip_suffix("uly") {
        bases.push(format!("{p}ue")); // -uly→-ue: truly→true, duly→due
    }
    if surface.ends_with("lly") {
        bases.push(surface[..surface.len() - 1].to_string()); // -lly→-ll: fully→full
        bases.push(format!("{}e", &surface[..surface.len() - 2])); // -lly→-le: wholly→whole
    }
    bases.sort();
    bases.dedup();
    bases
}

/// Candidate adjective bases for a **closed-prefix** derived adjective (D63 compound morphology,
/// `docs/notes/d63-compound-morphology.md` §3, Slice 1): a prefix `{hyper,hypo,poly,multi,mono}`
/// concatenated onto a known adjective (`hypermutable` → `mutable`) — orthographic reverse-derivation,
/// each candidate probed against the lexicon in [`Parser::is_derived_adjective`] (data-driven, no
/// hardcoded adjective list; a non-adjective base simply fails the probe). The prefix is transparent in
/// v1 (identity sem — the derived word reuses the base's items), so only the stem is returned. A
/// hyphenated surface has no prefix base; its halves are [`hyphen_compound_parts`].
fn prefix_adjective_bases(surface: &str) -> Vec<String> {
    let s = surface.trim().to_lowercase();
    if s.contains('-') {
        return Vec::new();
    }
    let mut bases: Vec<String> = ADJ_PREFIXES
        .iter()
        .filter_map(|p| s.strip_prefix(p))
        .filter(|stem| stem.len() >= 3)
        .map(str::to_string)
        .collect();
    bases.sort();
    bases.dedup();
    bases
}

/// Productive biomedical adjective prefixes, concatenated (`hypermutable`) — a declarative closed
/// set, not a corpus-frequency splitter (§2 "closed affix inventory, not frequency splitting").
const ADJ_PREFIXES: &[&str] = &["hyper", "hypo", "poly", "multi", "mono", "inter"];

/// Whether `left` is a bound prefix read as TRANSPARENT in a hyphen compound (identity, v1 — degree
/// and scope deferred, as for [`ADJ_PREFIXES`]): the concatenated set written with a hyphen, and
/// `pan-` («pan-essential», «pan-nuclear»), which is written only with one.
fn is_transparent_hyphen_prefix(left: &str) -> bool {
    left == "pan" || ADJ_PREFIXES.contains(&left)
}

/// Bound prefixes whose meaning a hyphen compound does not get yet. They have NO reading rather than
/// identity — `non-homologous` read as `homologous`, `anti-proliferative` as `proliferative` inverts
/// the claim — and are never looked up as words (`anti` is a WordNet adjective, `self` a noun).
const OPAQUE_HYPHEN_PREFIXES: &[&str] = &[
    "anti", "co", "de", "inter", "intra", "meta", "mid", "non", "post", "pre", "pro", "re", "self",
    "semi", "sub", "trans", "un",
];

/// The vague modifier relations of `ontology.esl`, as the N-N compound rules use them: a named
/// modifier (`compound`) and a common-noun kind (`compound_kind`).
const COMPOUND: &str = "urn:eigenius:ontology:compound";
const COMPOUND_KIND: &str = "urn:eigenius:ontology:compound_kind";

/// The halves `(left, head)` of a **right-headed hyphen compound** `L-H` (D63 compound morphology §3,
/// Slice 1): the head (last segment) carries the category, and [`Parser::hyphen_compound_items`]
/// decides what the left half contributes. `None` for a head shorter than three letters, and for a
/// denominal suffix (`-based`/`-like`/…), which [`Parser::denominal_suffix_item`] handles — excluding
/// those fixes the `-like` over-generation (§3b).
fn hyphen_compound_parts(surface: &str) -> Option<(&str, &str)> {
    let (left, head) = hyphen_halves(surface)?;
    let is_denominal = DENOMINAL_SUFFIXES
        .iter()
        .any(|(suf, _, _)| head.eq_ignore_ascii_case(suf));
    (head.len() >= 3 && !is_denominal).then_some((left, head))
}

/// The halves `(left, head)` of a hyphenated token as written, split at its LAST hyphen — the split
/// every hyphen path of the seed reads. `None` unless both sides have letters.
pub(super) fn hyphen_halves(surface: &str) -> Option<(&str, &str)> {
    let (left, head) = surface.trim().rsplit_once('-')?;
    (!left.is_empty() && !head.is_empty()).then_some((left, head))
}

/// The halves of a hyphenated token that the seed reads as WORDS, as written: it looks up their
/// senses ([`Parser::half_entries`]), so the contextual ranker is asked about them like any word. A
/// bound prefix (`pan-`, `non-`, `per-`) and a denominal suffix (`-based`) are morphology, never
/// looked up as words.
pub(super) fn hyphen_word_halves(surface: &str) -> Vec<&str> {
    let Some((left, head)) = hyphen_halves(surface) else {
        return Vec::new();
    };
    let left_lc = left.to_lowercase();
    let mut out = Vec::new();
    if left_lc != "per"
        && !is_transparent_hyphen_prefix(&left_lc)
        && !OPAQUE_HYPHEN_PREFIXES.contains(&left_lc.as_str())
    {
        out.push(left);
    }
    if !DENOMINAL_SUFFIXES
        .iter()
        .any(|(suf, _, _)| head.eq_ignore_ascii_case(suf))
    {
        out.push(head);
    }
    out
}

/// Whether a surface is spelled as a symbol — all capitals, a capital after the first letter, a
/// digit, or the plural of an all-capitals symbol (`ESTs`). Only such a spelling admits an entry
/// whose own form is an all-capitals symbol: `cell` is not the CELP pseudogene.
pub(super) fn spelled_as_symbol(surface: &str) -> bool {
    let t = surface.trim();
    super::all_caps_symbol(t)
        || t.strip_suffix('s')
            .is_some_and(|stem| stem.len() >= 2 && super::all_caps_symbol(stem))
        || t.chars().skip(1).any(|c| c.is_ascii_uppercase())
        || t.chars().any(|c| c.is_ascii_digit())
}

/// Lexicalized (non-`-ly`) transparent **discourse adverbs** (D62 connectives batch): closed-class
/// adverbs that don't derive from an adjective but are inert for a scientific claim, so they get the
/// same transparent treatment as `-ly` adverbs (plus clause-level `S/S`/`S\S` attachment).
pub(super) fn is_lexicalized_adverb(surface: &str) -> bool {
    // Discourse / TRANSITIONAL connective adverbs (core-en `adv.xsl` `Transitional-Adverb`): inert
    // for a scientific claim (transparent sem) but attaching at the clause level (`S/S`/`S\S`), so a
    // sentence-initial `Thus, …` / `Hence, …` wraps the matrix. The comma after a sentence-initial one
    // is absorbed in the CKY (fronted-modifier comma absorption).
    const LEXICALIZED_ADVERBS: &[&str] = &[
        "also",
        // Shares WordNet synset `r00047534` ("in addition") with `also`, and is the same additive
        // discourse connective. Listed so `closed_class` can withhold the imported MANNER entries
        // on it without leaving the surface unknown.
        "too",
        "however",
        "yet",
        "thus",
        "therefore",
        "hence",
        "consequently",
        "moreover",
        "furthermore",
        "additionally",
        "subsequently",
        "similarly",
        "conversely",
        "notably",
        "importantly",
        "thereby",
        "nonetheless",
        "nevertheless",
        "instead",
        "otherwise",
        "then",
        "still",
        "already",
    ];
    LEXICALIZED_ADVERBS.contains(&surface)
}

/// Closed-class approximator adverbs (CGEL Ch. 5 §7.2): pre-modify universal/negative generalized
/// quantifiers (`almost nothing`, `almost every X`, `nearly all Y`) as well as adjectives/VPs.
pub(super) fn is_approximator_adverb(surface: &str) -> bool {
    matches!(surface, "almost" | "nearly" | "virtually" | "practically")
}

/// The relation a measured value predicates of an entity (`ontology.esl`), which a quantity's
/// predicative-adjective item applies ([`Parser::measure_items`]).
const HAS_QUANTITY: &str = "urn:eigenius:ontology:has_quantity";
/// `units:le` — a range's endpoints bound its value (D95 slice 6c).
const UNITS_LE: &str = "urn:eigenius:units:le";
/// `ontology:has_count` — a cardinal's exact count (D95 slice 7).
const HAS_COUNT: &str = "urn:eigenius:ontology:has_count";

/// The productive denominal-adjective suffixes (D63 compound morphology §3b, generalized from the
/// shipped `-based` slice). Each row is `(suffix_tail, relation_lemma, theta_is_object)`:
///   * `relation_lemma` — the verb lemma whose **2-place** axiom is the relation ([`is_binary_relation_cat`]).
///     Adjective-voice suffixes (`-like`, `-dependent`, `-related`) route to the corresponding *verb*
///     (`resemble`/`depend`/`relate`), since the 1-place adjective (`like`) is not a relation.
///   * `theta_is_object` — the modified noun's role, which fixes the argument order. **Passive-participle**
///     suffixes (`θ is based/mediated/… BY/ON X`) make θ the object → `rel(θ, X)`; **adjective/active**
///     suffixes (`θ resembles / depends on X`) make θ the subject → `rel(X, θ)`. Under the object-first
///     verb convention both render `rel(a, b)` = "b ⟨rel⟩ a".
///
/// Every tail here is also excluded from the Slice-1 hyphen-compound rule ([`hyphen_compound_parts`]),
/// which fixes the `-like` over-generation (`like` is a WordNet adjective, so Slice-1 would otherwise
/// seed identity `like(x)` and drop `X`). A tail whose `relation_lemma` is absent from the lexicon just
/// fails the probe → the token stays OOV (fail-safe), never a wrong reading. `-specific` is omitted
/// (no verb relation; needs a minted `specific_to` — deferred).
const DENOMINAL_SUFFIXES: &[(&str, &str, bool)] = &[
    ("based", "base", true),
    ("mediated", "mediate", true),
    ("derived", "derive", true),
    ("induced", "induce", true),
    ("like", "resemble", false),
    ("dependent", "depend", false),
    ("related", "relate", false),
];

/// **Collapse entries that denote the SAME concept** — structural `Exp` equality on `(cat, sem)`,
/// full IRIs (never `super::super::pretty_term`, which shortens an IRI to its local segment and could
/// false-merge two distinct senses). Being an equality it **cannot drop a distinct reading**: a
/// different category, or a different denotation, survives.
///
/// The same predicate `Parser::subsume_duplicates` applies to the parsed forest. What this
/// earns is the **ORDER**: `subsume_duplicates` runs *after* parsing, by which point the sense cap
/// has already spent a slot on the duplicate and the chart has already built it. Run at seed time —
/// **before the cap** — a duplicate never consumes a cap slot at all, which is the point, because
/// with `SENSE_CAP = 2` a word gets only two of them.
///
/// **Why it matters** (D63, `docs/notes/d63-wordnet-umls-concept-unification.md`): WordNet and UMLS
/// each mint their own class for the same concept — `state` is `wn:n00024720` *and*
/// `umlscui:C1442792`, with verbatim-identical glosses. Measured over the WRN page (2026-07-11),
/// **47% of ranked words spent BOTH cap slots on such a cross-lexicon pair**, so no genuine
/// alternative could seed at all.
///
/// **INERT until the lexica are unified**: two entries from different lexica carry different class
/// IRIs, so `(cat, sem)` differs and nothing collapses. It fires only once the alignment layer makes
/// both entries denote one class. O(n²) over one lemma's senses, which is small.
pub(super) fn dedup_same_concept(entries: &mut FormEntries) {
    if entries.len() < 2 {
        return;
    }
    let mut kept: Vec<usize> = Vec::with_capacity(entries.len());
    for i in 0..entries.len() {
        let dup = kept.iter().any(|&j| {
            entries[j].item.cat() == entries[i].item.cat()
                && entries[j].item.sem() == entries[i].item.sem()
        });
        if !dup {
            kept.push(i);
        }
    }
    if kept.len() == entries.len() {
        return;
    }
    let mut i = 0usize;
    entries.retain(|_| {
        let keep = kept.contains(&i);
        i += 1;
        keep
    });
}

/// Whether `surface` is written as an identifier: a letter, then letters and digits with at least
/// one digit («KM12», «GRCh38», «v6»). An identifier designates whatever its lexicon entry is, so a
/// class word written as one is also a name — UMLS's «KM12» is the cell line, and "cell line KM12"
/// names it. An acronym is not («RNA» in "guide RNA" names no guide), and neither is a word that
/// starts with a digit («4c» is a figure panel, «99th» an ordinal).
fn written_as_identifier(surface: &str) -> bool {
    surface
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic())
        && surface.chars().all(|c| c.is_ascii_alphanumeric())
        && surface.chars().any(|c| c.is_ascii_digit())
}

/// **The sense cap keeps a verb sense of a lemma that has one** (`kept` is what [`apply_sense_cap`]
/// left of `all`). Where the cap took every verb sense, the lemma's best one by the cap's key that
/// the ranker did not eliminate is restored, in every category it has.
///
/// The cap orders a word's senses by frequency, and a participle's own adjective and noun senses
/// (`limited`: seven adjectives and «a limited express train») come first, so a cap of two left
/// `can be limited by toxicity` no passive, only the adjective. This was a rescue over the whole
/// surface, firing only where no lemma seeded a verb at all; once `limited` reached its lemma
/// `limit` only as a verb ([`super::Parser::entries_through`]), the lemma's verb entries
/// suppressed it and the participle under `limited` never returned. The cap is per lemma, so what
/// it crowds out is restored per lemma. A filter's removal is not the cap's and stays removed: a
/// modal surface keeps its closed-class verb and none of the open-class `can`.
pub(super) fn keep_a_verb_sense(
    kept: &mut Vec<LexEntry>,
    all: &[LexEntry],
    ranked: Option<&BTreeMap<String, u32>>,
) {
    let is_verb = |e: &LexEntry| is_verb_sense(e.sense.as_deref());
    if kept.iter().any(is_verb) {
        return;
    }
    let verbs: Vec<&LexEntry> = all
        .iter()
        .filter(|e| is_verb(e) && ranked.is_none_or(|r| !is_eliminated(e, r)))
        .collect();
    let Some(best) = verbs
        .iter()
        .min_by_key(|e| sense_cap_key(e, ranked))
        .and_then(|e| e.sense.clone())
    else {
        return;
    };
    kept.extend(
        verbs
            .into_iter()
            .filter(|e| e.sense.as_deref() == Some(best.as_str()))
            .cloned(),
    );
}

/// The sense cap as the seed applies it: how many of `entries` survive, and which.
///
/// Exposed so the widen ladder can ask what a word is left with WITHOUT re-deriving the rule
/// (D69 §7g). `eff = min(cap, ranked)` — the ranker's elimination cut — then a sort by
/// [`sense_cap_key`] and a truncate.
pub(super) fn apply_sense_cap(
    entries: &mut Vec<LexEntry>,
    ranks: Option<&BTreeMap<String, u32>>,
    cap: usize,
) {
    // **THE CAP COUNTS SENSES, AND KEEPS EVERY CATEGORY OF A KEPT SENSE** (D69 §7i).
    //
    // It used to count ENTRIES. One sense legitimately owns several entries — the same meaning in
    // different grammatical categories (`C0388246` as count and as mass; a verb sense in bse /
    // fin-sg / fin-pl frames) — so a cap of 2 was routinely spent on two categorial variants of ONE
    // sense, and the next sense never reached the chart. Two measured consequences, both of them
    // wrong READINGS rather than merely lost ambiguity:
    //
    //   * «screens»: the top-ranked verb sense owns 4 entries, so no NOUN survived, the phrase
    //     could not be built, and the recovery path substituted "a white or silvered surface where
    //     pictures can be projected" for C0220908 «Screening procedure».
    //   * «WRN»: `C0388246` owns 2 entries (count + mass) and took both slots, so `C1337007`'s
    //     PROPER-NOUN entry — WRN the gene, the individual the pin wants — never seeded. That is
    //     the standing "Axis B" miss.
    //
    // The two axes are different and the system already separates them elsewhere: sense ambiguity
    // is Lever A (this cap — «breaks» offers 75 senses and that is what the cap is for), while one
    // sense appearing in several categories is a SYNTACTIC axis, which the cell beam (Lever B)
    // bounds. Counting entries silently spent Lever A's budget on Lever B's axis.
    let mut eff = cap;
    if let Some(r) = ranks {
        let ranked: BTreeSet<&str> = entries
            .iter()
            .filter_map(|e| e.sense.as_deref())
            .filter(|s| r.contains_key(*s))
            .collect();
        if !ranked.is_empty() {
            eff = eff.min(ranked.len());
        }
    }
    let distinct: BTreeSet<&str> = entries
        .iter()
        .filter_map(|e| e.sense.as_deref())
        .filter(|s| !matches!(*s, "unit:postmod" | "supp:open"))
        .collect();
    if distinct.len() <= eff {
        return; // already within the cap, counted by sense
    }
    entries.sort_by_key(|e| sense_cap_key(e, ranks));
    // Walk the sorted entries and keep every entry whose sense is among the first `eff` DISTINCT
    // senses. An entry with no sense label (the closed class, test fixtures) is kept: it has no
    // sense to count and the cap has never been the right instrument for it.
    let has_open = entries.iter().any(is_open_class_entry);
    let mut kept_senses: BTreeSet<&str> = BTreeSet::new();
    let mut keep: Vec<bool> = Vec::with_capacity(entries.len());
    for e in entries.iter() {
        let k = match e.sense.as_deref() {
            None | Some("unit:postmod" | "supp:open") => true,
            _ if ranks.is_none() && has_open && is_closed_class_entry(e) => true,
            Some(s) if kept_senses.contains(s) => true,
            Some(s) if kept_senses.len() < eff => {
                kept_senses.insert(s);
                true
            }
            Some(_) => false,
        };
        keep.push(k);
    }
    let mut it = keep.into_iter();
    entries.retain(|_| it.next().unwrap_or(false));
}

/// A category's **frame**: its head constructor plus, for a slash category, the head constructor of
/// the ARGUMENT it takes — `fwd/cat_np`, `fwd/cat_cp`, `bwd/cat_np`.
///
/// [`cat_shape`] is deliberately coarse and answers "what slot could this fill". That is the wrong
/// question for [`super::Parser::recovery_ranks`], which must answer "can this word still do what it
/// could do". A verb wanting an object NP and a verb wanting a that-clause are BOTH `fwd`, so under
/// `cat_shape` a word can lose its clausal frame entirely and nothing looks missing.
///
/// Measured (D69 §7k, `2026-08-15`): «These observations suggest that WRN dependency is not simply a
/// result of MMR deficiency.» — the draw kept `suggest` senses `00930806` (`fwd/cat_np` only) and
/// `00930368` (`fwd/cat_np` + `bwd/cat_np`) and ELIMINATED `00927430`, the only sense carrying
/// `fwd/cat_cp`. Under `cat_shape` the full set `{fwd, bwd}` equals the survivors, so targeted
/// recovery promoted nothing, the sentence failed at every cap, and Pass 2 rescued it by discarding
/// ALL TEN words' rankings — which is how Turcot syndrome and the WRN protein-kind reached the
/// reading. Under `cat_frame` the lost `fwd/cat_cp` is visible and only `suggest` is touched.
///
/// **The number index is deliberately NOT part of this key** (added `2026-08-15`, REMOVED the same day
/// after measurement — D70 §1c). Including it looked right: «Germline mutations … cause Lynch
/// syndrome.» has `cat_n(C4552100, num_any)` kept and `cat_n(C1333990, num_any|mass)` eliminated, so a
/// lost `cat_n/mass` frame would let the rescue restore the bare-noun reading. It does — by restoring a
/// DIFFERENT CONCEPT. Elimination is hard (the cap does not backfill an omitted sense), so the only way
/// to obtain a mass variant is to resurrect the sense that carries one, and that sense denotes
/// something else. Measured consequences on one page: «lynch syndrome» C4552100 → C1333990, which is
/// the same disease under its former name (Hereditary Nonpolyposis Colorectal Cancer) and therefore
/// looked like a success; «mmr deficiency» C4522088 → C0265325, «Mismatch Repair Deficiency» replaced
/// by **Turcot syndrome**, which is simply wrong. One mechanism, and it is unsound in both: a parse must
/// not swap in a different concept to obtain a countability variant. That a swap sometimes lands on a
/// synonym is luck.
///
/// A slash's argument is a different case and stays in the key: promoting another SENSE OF THE SAME
/// WORD to restore a lost syntactic frame changes which reading is reachable, not which entity is
/// being denoted. The bare-standing problem the number index was reaching for is real, and belongs to
/// countability assignment (D70 O1) rather than to sense recovery.
///
/// Kept SEPARATE from `cat_shape` on purpose: `cat_shape` is also the [`apply_sense_cap`] key, where
/// a finer grain would change which categories survive the cap for every word in every sentence.
/// Two callers, two questions, two keys.
pub(super) fn cat_frame(cat: &Exp) -> String {
    let head = cat_shape(cat);
    // A SLASH's argument only. NOT the number index of a `cat_n` — see the doc-comment above.
    match slash_parts(cat, "fwd").or_else(|| slash_parts(cat, "bwd")) {
        Some((_m, _res, arg)) => format!("{head}/{}", cat_shape(arg)),
        None => head,
    }
}

/// The head constructor of a category — `cat_n`, `cat_np`, `fwd`, `bwd`, … — as a coarse
/// "what slot could this fill" key (D69 §7g).
pub(super) fn cat_shape(cat: &Exp) -> String {
    let mut head = cat;
    while let Exp::App(f, _) = head {
        head = f;
    }
    match head {
        Exp::Const(iri, _) => iri.local_name().to_string(),
        Exp::InductiveCtor(_, n, _) => n.clone(),
        Exp::EigonClass(i) | Exp::EigonAxiom(i) => {
            i.as_str().rsplit(':').next().unwrap_or("?").to_string()
        }
        other => format!("{other:?}").chars().take(16).collect(),
    }
}

pub(super) fn sense_cap_key(
    e: &LexEntry,
    ranks: Option<&BTreeMap<String, u32>>,
) -> (bool, u32, u32) {
    let ctx = e
        .sense
        .as_ref()
        .and_then(|s| ranks.and_then(|m| m.get(s).copied()));
    (ctx.is_none(), ctx.unwrap_or(0), e.item.cost().sense_rank)
}

/// Whether the contextual ranker kept this entry's sense.
fn is_ranked(e: &LexEntry, ranks: &BTreeMap<String, u32>) -> bool {
    e.sense.as_deref().is_some_and(|s| ranks.contains_key(s))
}

/// Whether the contextual ranker, having judged this entry's word, left its sense out. The closed
/// class and the entries without a sense of their own are not the ranker's to eliminate.
fn is_eliminated(e: &LexEntry, ranks: &BTreeMap<String, u32>) -> bool {
    !is_ranked(e, ranks)
        && !matches!(
            e.sense.as_deref(),
            None | Some("unit:postmod" | "supp:open")
        )
        && !is_closed_class_entry(e)
}

/// Instantiate a common noun's underspecified `num_any` with the surface number.
/// Only a `cat_n(T, num_any)` item is refined (to `cat_n(T, <num>)`); verbs,
/// names, and multiword leaves pass through unchanged. The `lexicon:Num` decl is
/// reused from the existing `num_any` ctor, so no decl lookup is needed.
/// Whether an entry's `sense` is a WordNet **noun** sense — `wn:<lemma>.n.<offset>`.
///
/// This is the source lexicon's own part-of-speech claim, and it is what distinguishes a word that
/// IS a common noun from a concept whose nominal name is a terminological artifact. A `umls:<cui>`
/// sense carries no such claim: the UMLS names a concept, and one of its English names may be
/// adjectival (`concordant` for C4553529), which is how a nominal entry appears for a surface that
/// has no noun reading at all.
fn is_closed_class_entry(e: &LexEntry) -> bool {
    e.in_lexicon.is_none()
        && !e
            .sense
            .as_deref()
            .is_some_and(|s| matches!(s, "unit:postmod" | "supp:open") || s.starts_with("doc:"))
}

fn is_open_class_entry(e: &LexEntry) -> bool {
    e.in_lexicon.is_some()
        || e.sense
            .as_deref()
            .is_some_and(|s| s == "supp:open" || s.starts_with("doc:"))
}

fn sem_mentions_modal_op(exp: &Exp) -> bool {
    const MODALS: &[&str] = &[
        "urn:eigenius:lexicon:Possible",
        "urn:eigenius:lexicon:Necessary",
        "urn:eigenius:lexicon:Will",
        "urn:eigenius:lexicon:Would",
        "urn:eigenius:lexicon:Should",
    ];
    match exp {
        Exp::EigonClass(iri) | Exp::EigonAxiom(iri) | Exp::Const(iri, _) => {
            MODALS.contains(&iri.as_str())
        }
        Exp::App(f, a)
        | Exp::Arrow(f, a)
        | Exp::Pair(f, a)
        | Exp::Pi(_, f, a)
        | Exp::Sig(_, f, a)
        | Exp::Ann(f, a) => sem_mentions_modal_op(f) || sem_mentions_modal_op(a),
        Exp::Lam(_, b) | Exp::Fst(b) | Exp::Snd(b) => sem_mentions_modal_op(b),
        Exp::Id(t, a, b) | Exp::Apart(t, a, b) => {
            sem_mentions_modal_op(t) || sem_mentions_modal_op(a) || sem_mentions_modal_op(b)
        }
        Exp::InductiveCtor(_, _, args) => args.iter().any(sem_mentions_modal_op),
        _ => false,
    }
}

fn sem_mentions_false(exp: &Exp) -> bool {
    match exp {
        Exp::EigonClass(iri) | Exp::EigonAxiom(iri) | Exp::Const(iri, _) => {
            iri.as_str() == "urn:eigenius:logic:False"
        }
        Exp::App(f, a)
        | Exp::Arrow(f, a)
        | Exp::Pair(f, a)
        | Exp::Pi(_, f, a)
        | Exp::Sig(_, f, a)
        | Exp::Ann(f, a) => sem_mentions_false(f) || sem_mentions_false(a),
        Exp::Lam(_, b) | Exp::Fst(b) | Exp::Snd(b) => sem_mentions_false(b),
        Exp::Id(t, a, b) | Exp::Apart(t, a, b) => {
            sem_mentions_false(t) || sem_mentions_false(a) || sem_mentions_false(b)
        }
        Exp::InductiveCtor(_, _, args) => args.iter().any(sem_mentions_false),
        _ => false,
    }
}

fn is_closed_subject_gq_cat(cat: &Exp) -> bool {
    let Some((_, res, arg)) = slash_parts(cat, "fwd") else {
        return false;
    };
    if is_ctor(res, "cat_s").is_none() {
        return false;
    }
    let Some((_, vp_res, vp_arg)) = slash_parts(arg, "bwd") else {
        return false;
    };
    is_ctor(vp_res, "cat_s").is_some() && is_ctor(vp_arg, "cat_np").is_some()
}

fn is_closed_non_gerund_aux_cat(cat: &Exp) -> bool {
    let Some((_, res, arg)) = slash_parts(cat, "fwd") else {
        return false;
    };
    let Some((_, res_s, res_np)) = slash_parts(res, "bwd") else {
        return false;
    };
    let Some((_, arg_s, arg_np)) = slash_parts(arg, "bwd") else {
        return false;
    };
    if is_ctor(res_np, "cat_np").is_none() || is_ctor(arg_np, "cat_np").is_none() {
        return false;
    }
    let out_ok = matches!(
        is_ctor(res_s, "cat_s"),
        Some([_, Exp::InductiveCtor(_, f, _)]) if matches!(f.as_str(), "fin" | "bse" | "pss" | "inf")
    );
    let in_ok = matches!(
        is_ctor(arg_s, "cat_s"),
        Some([_, Exp::InductiveCtor(_, f, _)]) if matches!(f.as_str(), "bse" | "pss" | "pass" | "ger" | "adj")
    );
    out_ok && in_ok
}

fn is_closed_verbal_negation(cat: &Exp, sem: &Exp) -> bool {
    let Some((_, res, arg)) = slash_parts(cat, "bwd").or_else(|| slash_parts(cat, "fwd")) else {
        return false;
    };
    res == arg && is_verbal_cat(res) && sem_mentions_false(sem)
}

fn is_verbal_cat(cat: &Exp) -> bool {
    if let Some((_m, res, arg)) = slash_parts(cat, "bwd") {
        if is_ctor(arg, "cat_np").is_some() {
            if let Some([_, Exp::InductiveCtor(_, f, _)]) = is_ctor(res, "cat_s") {
                return matches!(f.as_str(), "fin" | "bse" | "ger" | "pss" | "pass" | "inf");
            }
        }
        return false;
    }
    if let Some((_m, res, _arg)) = slash_parts(cat, "fwd") {
        return is_verbal_cat(res);
    }
    false
}

/// Whether a category is a verb's past-participle form: its clause is `cat_s(_, pss)`.
fn is_past_participle_cat(cat: &Exp) -> bool {
    if let Some((_m, res, _arg)) = slash_parts(cat, "fwd").or_else(|| slash_parts(cat, "bwd")) {
        return is_past_participle_cat(res);
    }
    matches!(is_ctor(cat, "cat_s"), Some([_, Exp::InductiveCtor(_, f, _)]) if f == "pss")
}

/// Whether `sense` is a verb's: a WordNet verb synset, or the sense of a verb WordNet lacks
/// ([`crate::dcg::verb_sense_key`]).
fn is_verb_sense(sense: Option<&str>) -> bool {
    is_wordnet_sense_of_pos(sense, "v")
        || sense.is_some_and(|s| crate::dcg::parse_verb_sense_key(s).is_some())
}

fn is_wordnet_noun_sense(sense: Option<&str>) -> bool {
    is_wordnet_sense_of_pos(sense, "n")
}

/// The part of speech of an open-class entry, the key a surface's morphological reduction admits
/// it under ([`LemmaSource`]): its WordNet synset's, a verb WordNet lacks
/// ([`crate::dcg::verb_sense_key`]), and otherwise its category's — a common noun or a name, a
/// predicative adjective, a verb. `None` for the closed class, which lists its own forms, and for
/// an open-class category that is none of these.
pub(super) fn open_class_pos(e: &LexEntry) -> Option<Pos> {
    if !is_open_class_entry(e) {
        return None;
    }
    let sense = e.sense.as_deref();
    for (tag, pos) in [
        ("n", Pos::Noun),
        ("v", Pos::Verb),
        ("a", Pos::Adj),
        ("r", Pos::Adv),
    ] {
        if is_wordnet_sense_of_pos(sense, tag) {
            return Some(pos);
        }
    }
    if is_verb_sense(sense) {
        return Some(Pos::Verb);
    }
    let cat = e.item.cat();
    let head = std::iter::successors(Some(cat), |c| slash_parts(c, "fwd").map(|(_, res, _)| res))
        .last()
        .unwrap_or(cat);
    if is_ctor(head, "cat_n").is_some() || is_ctor(head, "cat_np").is_some() {
        Some(Pos::Noun)
    } else if is_adjective_cat(cat) {
        Some(Pos::Adj)
    } else if is_verbal_cat(cat) {
        Some(Pos::Verb)
    } else {
        None
    }
}

/// Whether `sense` is a WordNet sense key of part of speech `pos` — `wn:<lemma>.<pos>.<offset>`,
/// the shape the importer's `sense_key` emits.
fn is_wordnet_sense_of_pos(sense: Option<&str>, pos: &str) -> bool {
    let Some(rest) = sense.and_then(|s| s.strip_prefix("wn:")) else {
        return false;
    };
    // `wn:variant.n.05840650` → the POS is the component before the offset.
    let mut parts = rest.rsplit('.');
    let _offset = parts.next();
    parts.next() == Some(pos)
}

/// Whether a category takes a **plural subject on a FINITE clause** — it contains the subject slot
/// `bwd(cat_s(_, fin), cat_np(_, pl))` at any depth, so it matches an intransitive VP as well as a
/// transitive verb's `fwd(VP, obj)` and any further-curried frame. A BASE-form VP is
/// `bwd(cat_s(_, bse), cat_np(_, num_any))` and never matches, which is what keeps the check off
/// infinitives and participles.
fn has_plural_finite_subject(cat: &Exp) -> bool {
    if let Some((_m, res, arg)) = slash_parts(cat, "bwd") {
        let finite = matches!(is_ctor(res, "cat_s"),
            Some([_, Exp::InductiveCtor(_, f, _)]) if f == "fin");
        let plural_subj = matches!(is_ctor(arg, "cat_np"),
            Some([_, Exp::InductiveCtor(_, n, _)]) if n == "pl");
        if finite && plural_subj {
            return true;
        }
    }
    match cat {
        Exp::InductiveCtor(_, _, args) => args.iter().any(has_plural_finite_subject),
        _ => false,
    }
}

pub(super) fn with_noun_num(it: &Item, num_name: &str) -> Item {
    if let Exp::InductiveCtor(decl, name, args) = it.cat() {
        if name == "cat_n" && args.len() == 2 {
            if let Exp::InductiveCtor(num_decl, n, _) = &args[1] {
                if n == "num_any" {
                    let num =
                        Exp::InductiveCtor(num_decl.clone(), num_name.to_string(), Vec::new());
                    return Item::from_parts(
                        Exp::InductiveCtor(decl.clone(), name.clone(), vec![args[0].clone(), num]),
                        it.sem().clone(),
                        it.prov(),
                        it.cost(),
                    );
                }
            }
        }
    }
    it.clone()
}

/// Relax a plural finite subject slot `bwd(m, cat_s(_, fin), cat_np(T, pl))` at any functor depth
/// to `bwd(m, cat_s(_, fin), cat_np(T, num_any))` when seeding a simple-past verb surface via
/// lemmatizer reduction to its base lemma.
fn relax_finite_subj_to_num_any(cat: &Exp) -> Exp {
    if let Exp::InductiveCtor(decl, name, args) = cat {
        if name == "bwd" && args.len() == 3 {
            let finite = matches!(is_ctor(&args[1], "cat_s"),
                Some([_, Exp::InductiveCtor(_, f, _)]) if f == "fin");
            if finite {
                if let Exp::InductiveCtor(np_decl, np_name, np_args) = &args[2] {
                    if np_name == "cat_np" && np_args.len() == 2 {
                        if let Exp::InductiveCtor(num_decl, n, _) = &np_args[1] {
                            if n == "pl" {
                                let num_any = Exp::InductiveCtor(
                                    num_decl.clone(),
                                    "num_any".to_string(),
                                    Vec::new(),
                                );
                                let new_np = Exp::InductiveCtor(
                                    np_decl.clone(),
                                    np_name.clone(),
                                    vec![np_args[0].clone(), num_any],
                                );
                                return Exp::InductiveCtor(
                                    decl.clone(),
                                    name.clone(),
                                    vec![args[0].clone(), args[1].clone(), new_np],
                                );
                            }
                        }
                    }
                }
            }
        }
        return Exp::InductiveCtor(
            decl.clone(),
            name.clone(),
            args.iter().map(relax_finite_subj_to_num_any).collect(),
        );
    }
    cat.clone()
}

fn with_past_verb_num(it: &Item) -> Item {
    if !has_plural_finite_subject(it.cat()) {
        return it.clone();
    }
    Item::from_parts(
        relax_finite_subj_to_num_any(it.cat()),
        it.sem().clone(),
        it.prov(),
        it.cost(),
    )
}

/// **RNR head distribution** (`docs/notes/d63-rnr-head-distribution.md` §4) — split a candidate
/// pre-nominal modifier-coordination slice on its connectives into the conjunct token-runs, so the
/// caller can re-look-up each "conjunct + head" compound in isolation. `is_conn(t)` holds for a
/// coordination connective (comma / `and` / `or`). Returns the conjunct surfaces, each joined by single
/// spaces ("colon", "double stranded"); `None` unless there are ≥2 non-empty conjuncts separated ONLY by
/// connectives — a leading / trailing / doubled connective, or a single conjunct, is not a coordination.
fn split_coord_conjuncts(tokens: &[Token], is_conn: impl Fn(&str) -> bool) -> Option<Vec<String>> {
    let mut conjuncts: Vec<&[Token]> = Vec::new();
    let mut start = 0;
    for (k, t) in tokens.iter().enumerate() {
        if is_conn(t.surface()) {
            if k == start {
                return None; // a leading or doubled connective — malformed
            }
            conjuncts.push(&tokens[start..k]);
            start = k + 1;
        }
    }
    if conjuncts.is_empty() || start == tokens.len() {
        return None; // a single conjunct, or a trailing connective
    }
    conjuncts.push(&tokens[start..]);
    Some(conjuncts.into_iter().map(join_surfaces).collect())
}

#[cfg(test)]
mod governed_relational_tests {
    use super::is_wordnet_noun_sense;

    /// The prune for a governed-relational surface must be keyed on the ENTRY, and the entry's
    /// `sense` is where the source lexicon states its part of speech.
    ///
    /// Both cases below are the measured ones. `concordant` is why the prune exists: its only
    /// nominal is `umls:C4553529`, a terminological name for a concept whose English realisation is
    /// adjectival, and nominalising it strands the `with`-complement and yields
    /// `is_a(classification, Concordance)` — a pinned `invalid` row. `variant` is why the prune was
    /// too broad: it governs «in» AND has four independent WordNet noun senses, so dropping every
    /// nominal on the surface made «the variant» unparseable — in a system whose subject is variants.
    /// `patient` («with») and `dependent` («on»/«upon») were affected the same way.
    #[test]
    fn only_a_wordnet_noun_sense_survives_the_governed_relational_prune() {
        // Kept: WordNet asserts the lemma is a common noun.
        assert!(is_wordnet_noun_sense(Some("wn:variant.n.05840650")));
        assert!(is_wordnet_noun_sense(Some("wn:patient.n.10405694")));
        assert!(is_wordnet_noun_sense(Some("wn:dependent.n.10004804")));
        // Dropped: a UMLS concept name carries no part-of-speech claim, and `concordant` has no
        // WordNet noun sense on the surface at all.
        assert!(!is_wordnet_noun_sense(Some("umls:C4553529")));
        assert!(!is_wordnet_noun_sense(Some("umls:C0030705")));
        // Dropped: the adjectival sense of the very same lemma.
        assert!(!is_wordnet_noun_sense(Some("wn:variant.a.02505415")));
        assert!(!is_wordnet_noun_sense(Some("wn:concordant.a.00577122")));
        // Absent or malformed senses claim nothing.
        assert!(!is_wordnet_noun_sense(None));
        assert!(!is_wordnet_noun_sense(Some("wn:variant")));
        assert!(!is_wordnet_noun_sense(Some("")));
    }
}

#[cfg(test)]
mod pro_form_one_tests {
    use super::*;
    use crate::layer::{LayerBuilder, LayerStorage};

    fn demo_parser() -> Parser {
        let ctx = crate::testing::bootstrap_context();
        let demo = include_str!("../../../../experiments/lexicon/lexicon.esl");
        let resources = crate::esl::compile(demo, ctx.head()).expect("the demo lexicon compiles");
        let mut builder = LayerBuilder::new("demo", Some(Arc::clone(ctx.head())));
        for resource in resources {
            builder.add_resource(resource).expect("add a resource");
        }
        Parser::build(Arc::new(builder.build(LayerStorage::in_memory())))
    }

    /// Whether `one` in `text` is seeded as the pro-form — its vacuous modifier reading.
    fn one_is_pro_form(parser: &Parser, text: &str) -> bool {
        let tokens = parser.tokenize(text);
        let i = tokens
            .iter()
            .position(|t| t.surface() == "one")
            .expect("the text has `one`");
        let identity = super::super::super::lemmatizer::Identity;
        let (chart, _) = parser.seed_leaves(&tokens, &identity, None, None, None, None);
        chart[i][i]
            .iter()
            .any(|it| matches!(it.sem(), Exp::Lam(Patt::Var(x), _) if x == "__one_x"))
    }

    /// A determiner introduces the pro-form `one`, directly or across adjectives. One earlier in the
    /// sentence does not: «Panels a through d show representative data from one experiment» read
    /// `one` as «an entity» because the letter `a` was a determiner.
    #[test]
    fn a_determiner_introduces_the_pro_form_one() {
        let parser = demo_parser();
        assert!(one_is_pro_form(&parser, "HeLa affects the one"));
        assert!(one_is_pro_form(&parser, "HeLa affects the large one"));
        assert!(!one_is_pro_form(&parser, "The gene affects one cell line"));
    }
}

#[cfg(test)]
mod rnr_tests {
    use super::split_coord_conjuncts;
    use crate::dcg::preprocess::tokenize;
    use crate::dcg::quantity::ProseUnits;

    // The preprocessor makes the comma a token of its own; connectives are `,` / `and` / `or`.
    fn is_conn(t: &str) -> bool {
        matches!(t, "," | "and" | "or")
    }

    fn split(s: &str) -> Option<Vec<String>> {
        split_coord_conjuncts(&tokenize(s, &ProseUnits::none()), is_conn)
    }

    #[test]
    fn splits_a_four_way_comma_list() {
        assert_eq!(
            split("colon, gastric, endometrial and ovarian"),
            Some(vec![
                "colon".into(),
                "gastric".into(),
                "endometrial".into(),
                "ovarian".into()
            ])
        );
    }

    #[test]
    fn or_list_keeps_multitoken_conjuncts() {
        assert_eq!(
            split("insertion or deletion"),
            Some(vec!["insertion".into(), "deletion".into()])
        );
        assert_eq!(
            split("double stranded or single stranded"),
            Some(vec!["double stranded".into(), "single stranded".into()])
        );
    }

    #[test]
    fn rejects_non_coordinations() {
        assert_eq!(split("colon"), None);
        assert_eq!(split("colon and"), None);
        assert_eq!(split("and colon"), None);
        assert_eq!(split("colon and and gastric"), None);
    }
}
