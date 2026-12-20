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

//! **The parser** (D62 §8.8.1): a surface string → the forest of typed parses.
//!
//! Four stages, and the last one is the only one that decides anything:
//!
//! 1. **tokenize** the input ([`tokenize`]: [`super::lex`], then [`super::preprocess`]);
//! 2. **seed** the chart ([`seed`]) — for every token span (bounded by the longest multiword form),
//!    reduce the surface to candidate lemmas via the [`Lemmatizer`] and look them up in the lexicon.
//!    A multiword entry (`cell line`, `act on`) seeds its whole span *alongside* the single-token items
//!    for its parts: the MWE-vs-compositional ambiguity is carried as competing chart edges, not
//!    resolved here. Ranking, capping and beaming happen at this stage — all of them bounded and
//!    reversible (widen-on-failure), so a bad rank costs a re-parse, never a missed parse;
//! 3. **compose** — CKY over the categorial rules ([`super::rules`]), driven by [`super::chart`];
//! 4. **gate** ([`felicity`]) — the KERNEL type-checks the assembled sem against `⟦cat⟧`. A parse is
//!    admitted iff the kernel types it. Nothing else here is trusted to judge that.
//!
//! Then [`resolve`] (D64) binds any referent holes against the discourse — again propose-then-gate: the
//! untrusted proposer suggests an antecedent, the kernel re-checks the substitution.
//!
//! The parser returns the WHOLE forest (no selection, no commit). Selecting one parse and committing it
//! as a `lexicon:Sentence` is the encoding institution's job (§8.8.2–8.8.3); an empty forest is a
//! first-class outcome (no admissible parse), **not an error**.
//!
//! It reaches the lexicon only through [`LexicalLookup`](super::lexicon::LexicalLookup) — a two-method
//! trait held as `Arc<dyn …>`, so parsing cannot re-accrete onto the lexicon. It reaches the grammar
//! only through [`Grammar`](super::grammar::Grammar) — a value, not a service, so no rule can reach for
//! a word. (This module was called `lookup`, and was a `form → entries` map, before it grew all of the
//! above.)

// The stages, as child modules. Each holds the `impl Parser` block for the stage it names.
mod felicity;
mod paths;
mod resolve;
mod seed;

// Re-exported so `dcg::parse::X` keeps resolving exactly as before the split (`dcg/mod.rs` and
// `pipeline.rs` import these paths).
pub use felicity::{HoleInfo, HoleKind, OpenParse};
pub use resolve::{
    Candidate, ClaimLander, DiscourseRun, Proposal, ProposeCtx, Proposer, ResolutionOutcome,
    ResolvedBinding, SelectionOutcome, SentenceOutcome, SentenceResolution,
};

use super::category::{is_adjective_cat, is_vp_adjunct_prep};
use super::holes::{freshen_anaphor, hole_base};
use felicity::{is_finite_clause, FelicitousOutcome};
use seed::{is_approximator_adverb, is_lexicalized_adverb};

use super::grammar::{DetTemplates, Grammar};
use super::lexicon::{read_description, FormEntries, LexEntry, LexicalIndex, LexicalLookup};
use super::preprocess::{join_surfaces, Token};
use super::quantity::ProseUnits;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::layer::{Layer, ResolveMemoScope};
use crate::nbe::check::{check, exp_mentions_var, CheckCtx};
use crate::nbe::env::Rho;
use crate::nbe::env_global::GlobalMemoScope;
use crate::nbe::eval::eval_env;
use crate::nbe::readback::try_readback_val;
use crate::nbe::term::{Exp, Patt};
use crate::nbe::val::{Neut, Val};
use crate::ontology::Iri;

use super::category::{
    adverb_modifier_cats, denote_cat, is_ctor, predicative_adjective_cat, sentence_modifier_cats,
};
use super::item::Item;
use super::lemmatizer::{Lemmatizer, Pos};
use super::rules::constructions::front_participial;

use super::reserved::{ReservedKind, ReservedTable};
use super::sense_ranker::{SenseCandidate, SenseRanker, WordSenses};

/// The default sense floor: a ranked sense weighing less is eliminated. A ranking without
/// probabilities weighs a sense it ranks 1 and one it leaves out 0, so any floor above 0 eliminates
/// exactly the senses such a ranker omits, as before 2026-10-01; a provider's probabilities are cut
/// at the floor, which the sense-rank instrument calibrates.
pub const DEFAULT_SENSE_FLOOR: f64 = 0.02;

/// Default forest cap (D63 §8.7 Stage B): `parse` returns at most this many parses,
/// the lowest-cost (most-frequent-sense) first; the rest are dropped with a log line.
/// Chosen from the scale-up baselines — short sentences over full-WordNet polysemy
/// reach ~2k well-typed parses, so this bounds the forest while keeping every
/// plausible reading; it sits far above any closed-class / demo forest, so those are
/// unaffected (no truncation, order preserved by the stable cost-0 sort).
///
/// **256 → 2048 (2026-07-25).** At 256 this was not a safety bound, it was deciding the grammar: on
/// "PARP-1 inhibitors are successful in cancers with deficiencies in homologous recombination." the
/// reported structure count tracked the constant itself — k=256 → 2 skeletons, 1024 → 6, 2048 → 13,
/// with the fully-nested (correct) reading last in every prefix. A result that scales smoothly with
/// an arbitrary constant is a measurement of the constant. Raised with the [`CLASSIFY_BUDGET`] log
/// as the standing signal for whether it still binds; see that constant for why a fixed number is a
/// step rather than the design.
pub const DEFAULT_FOREST_CAP: usize = 2048;

/// **Felicity budget**: how many felicitous readings a parse takes from its full-span candidates.
/// The felicity gate runs BEFORE the budget, so what it counts are readings, told apart by their
/// normal form, not derivations. Each candidate offered to the gate costs a full eval/readback/check
/// of an **impredicative-∃** GQ sem, and the top chart cell is unbeamed (Lever B beams only
/// `len < n`): with sub-cells beamed to `cell_beam` it can hold up to ~`cell_beam²·n` candidates,
/// and checking all of them OOMs (witnessed: ~400 doubly-∃ candidates SIGKILL the process). The
/// checks are bounded by [`MAX_READING_TRIES`](super::chart::extract::MAX_READING_TRIES), cheapest
/// first.
///
/// **Normal forms, not sems (2026-12-19).** Until then the budget took unreduced candidates and the
/// gate ran on what it took, so a meaning reached by ten derivations took ten shares. Measured
/// 2026-12-18 on the 740 WRN sentences: 333 reached the budget; normalized as the gate normalizes
/// them, their structures numbered a median 9.5 times fewer (2,704 → 192), 331 of the 333 fell under
/// 2,048, and in 191 a distinct reading first appeared past position 2,048, where nothing saw it.
/// Counted by normal form, 65 of the 740 reach the budget (320 before), and 261 extractions reach
/// a node's `MAX_ATTEMPTS` instead (33 before): a sentence's meanings are known only once each root
/// structure has been read, which took a median 1,150 felicity checks per extraction and 16,384 at
/// most. The run took 46 minutes against 21.
///
/// The budget is spent on **distinct sems** ([`retain_distinct_sems`]), not on raw candidates. A
/// duplicate costs a full NbE eval and buys nothing: `subsume_duplicates` collapses it afterwards
/// anyway. Witnessed 2026-07-25 on "We also identified MSI cell lines from rare lineages." — after
/// core-en `bnp` gave a bare kind a plain `cat_np`, every kind-argument reading acquired a second
/// derivation and the unit reached **376 candidates carrying 44 distinct sems** (88% duplicate
/// mass). The duplicates filled the 256 window, pushing that unit's correct nested-PP readings —
/// which sit higher in the cost order than the flat VP-adjunct ones — out of it entirely: 4
/// structural skeletons → 2, with no diagnostic, and `grammar-gap` blind to it because the sentence
/// still parsed. Pre-`bnp` the same unit fitted (192 candidates) and kept all 4. Deduplicating
/// first is what makes "bounds the work without changing the result" true rather than aspirational.
///
/// …and it is spent across **distinct bracketings** of the normal form
/// ([`skeleton::spread_over_keys`]), not down a cost prefix, because a cost prefix is biased
/// *systematically* against the correct reading: a deeper derivation costs more, so the first thing a
/// prefix drops is the deeply-nested PP attachment.
///
/// On the packed path the candidates are not all built first: the budget is what
/// [`Extractor::best`](super::chart::extract::Extractor::best) is asked for, with the gate as its
/// reading function, and it takes distinct readings, one per bracketing before a second of any.
///
/// **THE NUMBER IS A STEP, NOT THE DESIGN.** There is no constant at which this stops binding —
/// candidate count grows with length and coordination density, and at 4096 the page's 24-token unit
/// ("Project Achilles and project DRIVE identified WRN as…") still offered 5920 distinct candidates.
/// The OOM justification above is also STALE: the witnessed ~400-candidate SIGKILL predates the
/// distinct-sem dedup, so those 400 raw candidates would be far fewer evals today, and nobody has
/// re-measured where the real limit sits. 2048 is adopted because it is strictly better than 256 on
/// every measurement taken, and because the truncation is no longer silent — it LOGS what it drops,
/// and once the expected-reading corpus covers all 62 units a truncated-away correct reading trips
/// the faithfulness gate instead of hiding in an improving metric. That pairing (loud log + full
/// pin coverage) is the feedback loop this constant never had; an outcome-keyed adaptive rule
/// ("stop when the last N evals yield no new post-felicity skeleton") is only worth building if
/// that loop shows the fixed number still costing us readings.
pub const CLASSIFY_BUDGET: usize = DEFAULT_FOREST_CAP;

/// Upper bound for widen-on-failure of the sense cap (GH #28): when a capped parse of an
/// all-known-vocabulary sentence yields nothing, the cap is doubled up to this many senses per
/// lemma, then the attempt is abandoned (rather than going uncapped, which would re-OOM long
/// sentences). The final β-level of bounded adaptive supertagging.
pub const SENSE_CAP_WIDEN_MAX: usize = 16;

/// Upper bound for widen-on-failure of the **cell beam** (GH #28 Lever 2): when a capped parse of an
/// all-known-vocabulary sentence yields nothing, the per-cell beam is doubled (alongside the sense
/// cap) up to this many items per cell, then the attempt is abandoned. This pays the wider beam ONLY
/// for known sentences that need the structural headroom (measured: the CNL's grammar-complete
/// sentences cross at beam 128–256), while sentences that parse at the base beam never widen — so the
/// base beam stays the OOM defense for the long-sentence common case. Bounded (not uncapped) so a
/// genuinely intractable sentence can't re-OOM the chart.
pub const CELL_BEAM_WIDEN_MAX: usize = 512;

/// Which pass of the widen ladder ([`Parser::parse_widening`]) produced the forest.
///
/// The ladder is not a detail: **whether the contextual sense ranking was still in force when a
/// sentence parsed decides what its readings can contain.** Pass 2 throws the ranking away for every
/// word and lets static frequency choose, so a sentence that falls to it can carry a sense the ranker
/// explicitly rejected — which looks, from the outside, exactly like the ranker being wrong.
///
/// That ambiguity was unresolvable until this type existed. Two anomalies in
/// «These observations suggest that WRN dependency is not simply a result of MMR deficiency.» —
/// `MMR deficiency` resolving to Turcot syndrome though the ranker KEPT `C4522088`, and `WRN`
/// realising as a kind though the ranker put the gene individual at rank 0 — were both attributed to
/// "the ranker's answer is not reaching the parse" with no way to confirm it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WidenPass {
    /// Pass 1 — the contextual sense ranking in force (or the static order, when no ranker is
    /// configured). The elimination cut holds at every rung.
    #[default]
    Ranked,
    /// Pass 1b — targeted recovery (D69 §7g): the ranking KEPT, with the highest-ranked sense of each
    /// lost category shape promoted for the words that lost one. Strictly narrower than Pass 2.
    TargetedRecovery,
    /// Pass 2 — the static-frequency fallback: the ranking discarded for EVERY word. A reading from
    /// here is not evidence about the ranker; the ranker did not choose it.
    StaticFallback,
    /// Every pass and rung was exhausted without a forest.
    Exhausted,
}

/// Which rung of the widen ladder produced a forest, and what it cost to get there.
///
/// Returned by [`Parser::parse_scoped_open_traced`]. `cap`/`beam` are the settings that SUCCEEDED,
/// so a value above the configured base means the sentence needed widening; `attempts` counts every
/// `attempt()` call across all passes, so it is the honest cost of the parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WidenTrace {
    /// The pass that produced the forest.
    pub pass: WidenPass,
    /// Total parse attempts across every pass and rung (≥ 1 for any completed parse).
    pub attempts: usize,
    /// The sense cap that succeeded (`None` = uncapped).
    pub cap: Option<usize>,
    /// The cell beam that succeeded (`None` = the packed path, which has no beam rung).
    pub beam: Option<usize>,
    /// Targeted recovery (Pass 1b): `None` = it never ran, because no word had lost a category SHAPE
    /// for it to promote; `Some(n)` = it ran, promoting `n` senses. Distinguishing these is the whole
    /// point — a unit that reaches [`WidenPass::StaticFallback`] with `None` was never a candidate for
    /// the narrow rescue, while one with `Some(n)` had the narrow rescue TRIED AND FAIL, and those want
    /// different fixes. Recorded because deducing it from `attempts` arithmetic is possible but fragile
    /// (it assumes the rung count per pass, which the beam rung changes).
    pub recovery_promoted: Option<usize>,
}

impl WidenTrace {
    /// Whether the contextual sense ranking was still in force for the forest that came back.
    /// `false` means static frequency chose the senses, so the readings are NOT evidence about the
    /// ranker's judgment.
    pub fn ranking_survived(&self) -> bool {
        matches!(self.pass, WidenPass::Ranked | WidenPass::TargetedRecovery)
    }

    /// Whether the forest came from the first attempt — no widening, no fallback.
    pub fn is_base_rung(&self) -> bool {
        self.attempts <= 1 && self.pass == WidenPass::Ranked
    }
}

/// The **processing parameters** of a parse — every knob that is a decision about *how hard to look*,
/// not about what the language means. Kept in one struct, owned by [`Parser`], and deliberately NOT on
/// the lexicon: a lexicon has no opinion about beam widths.
#[derive(Default)]
pub struct ParseConfig {
    /// Optional **sense cap** (adaptive supertagging, D63 parsing-scale plan / GH #28): seed at
    /// most this many entries per lemma, the lowest-`sense_rank` (most-frequent / highest-prior)
    /// first. `None` = uncapped (default). Caps the WordNet sense-polysemy that drives the chart
    /// blow-up on long sentences; the closed class (1–few entries per form) is unaffected. Pair with
    /// widen-on-failure for completeness.
    sense_cap: Option<usize>,
    /// Optional **contextual sense reranker** (GH #28) — the *strong* form of the sense cap. When set
    /// (and a `sense_cap` is active), a per-sentence pre-pass asks the (untrusted) ranker to reorder
    /// each content word's candidate senses by contextual plausibility, so the senses the cap *keeps*
    /// are the ones most likely in this sentence — not merely the statically most-frequent. The ranker
    /// only reorders the seed beam; the kernel felicity gate still decides validity and widen-on-failure
    /// recovers a wrongly down-ranked sense, so a bad rank costs a re-parse, never a missed parse.
    sense_ranker: Option<Box<dyn SenseRanker + Send + Sync>>,
    /// The weight below which a ranked sense is eliminated, where the ranker weighs senses
    /// ([`super::sense_ranker::WordRanking`]); `None` is [`DEFAULT_SENSE_FLOOR`].
    sense_floor: Option<f64>,
    /// Optional **per-cell beam** (Lever B — GH #28). Each CKY chart cell is capped to this many
    /// lowest-`Cost` items after it is built, bounding the chart's intermediate growth (the source of
    /// the full-lexicon OOM; the per-lemma `sense_cap` alone does not stop a fully-known,
    /// structurally-complex sentence's composed cells from blowing up over a dense lexicon). Applied to
    /// every non-top cell; leaf cells stay governed by `sense_cap` and the top cell by
    /// [`DEFAULT_FOREST_CAP`]. **Inexact** — like any beam it may drop a constituent the only full parse
    /// needed — so it is opt-in; `None` = the exact (unbounded) chart.
    cell_beam: Option<usize>,
    /// **Combinatory-core spike**: when set, the CKY also applies the additional CCG combinators —
    /// crossed composition (`>Bx`/`<Bx`), backward harmonic composition (`<B`), and generalized
    /// type-raising — alongside the hand-built rules, to measure how much of the composition long tail
    /// the general combinators subsume. Default `false` = the established rule-by-rule path.
    combinatory_core: bool,
    /// **Cross-POS prune** experiment (GH#28): when a surface token has a CLOSED-class (grammatical,
    /// `in_lexicon = None`) reading — it's a known function word — drop its open-class **nominal**
    /// (`cat_n`/`cat_np`) readings, the dense-lexicon noise that feeds the compound rule (`can`→
    /// container, `for`→noun, `is`→beryllium) into the sentence-spanning noun-pile. Open-class VERB/ADJ
    /// readings are KEPT (so `is`→the copula survives). Acts at seed time, so widen-on-failure cannot
    /// re-admit the dropped nouns. Opt-in; default off.
    pos_prune: bool,
    /// **Packed-forest parsing** (D63 blueprint, GH#28 Option A): route a parse to the node-level packed
    /// CKY + lazy extractor instead of the flat beamed chart. Packing collapses the
    /// same-`cat_shape` sense-product into one node per signature, so combination is O(1) per node-pair.
    /// **Default ON**: the packed CKY mirrors every construct and is proven equivalent to the unpacked
    /// path (the differential oracle); `with_packing(false)` pins the unpacked baseline.
    packing: bool,
}

/// **The parsing backbone**: surface string → the forest of typed parses.
///
/// It owns every *stage* — seeding, sense ranking, both CKY drivers, the widen ladder, the felicity
/// gate, and D64 resolution — and reaches the lexicon only through [`LexicalLookup`]. That separation is
/// the point: the lexicon answers questions about words, the parser decides what to do with the answers,
/// and neither can quietly become the other.
pub struct Parser {
    /// The lexicon, behind the fence. `Arc<dyn …>` (not a concrete `LexicalIndex`) so the parser is
    /// *structurally* confined to lookup — and so an alternative lexicon can be substituted.
    lex: Arc<dyn LexicalLookup>,
    /// The rules' world: the chain, the reserved-word triggers, and the resolved category templates.
    /// The rules are `impl Grammar` — they cannot see the lexicon at all.
    grammar: Grammar,
    /// The unit vocabulary as prose spells it, which the preprocessor reads quantities against (D95).
    units: ProseUnits,
    /// The cardinal determiner categories a numeral seeds: `1` the quantifier categories of `a`
    /// (singular), any other whole number those of `these` (plural), taken from [`DetTemplates`].
    /// Seeding keeps each category and builds the sem with the numeral's own count (D95 slice 7;
    /// slice 7d, decision 11, for the number words).
    cardinal_one: Vec<Exp>,
    cardinal_many: Vec<Exp>,
    /// The processing parameters ([`ParseConfig`]).
    config: ParseConfig,
    /// The document this parser is reading, as sentences, for the reranker's CONTEXT WINDOW.
    /// `None` ⇒ rank each sentence in isolation (the prior behaviour). Set with
    /// [`Parser::with_document`]; the sweep supplies the page.
    document: Option<Arc<Vec<String>>>,
    /// Sentences of context on EACH side of the ranked sentence. **Default 0 — off**, so a plain
    /// parser reproduces the isolated-sentence behaviour the committed baseline was measured under.
    /// The context window CHANGES the reranker's answer (and is unproven), so it is opt-in: set it
    /// (with a document) via [`Parser::with_document`], driven by the `--context-window` measurement arm.
    context_sentences: usize,
}

/// Memoizes the kernel's chain lookups ([`Layer::resolve`] and `Env::lookup`) while held, on the
/// current thread.
///
/// The gate evaluates and type-checks every full-span candidate, and the candidates of one sentence
/// mention the same few declarations. Without the memo each mention walks the chain and decodes the
/// declaration again: 173 s of a 221 s parse of the 62-unit WRN page (2026-12-16, wordnet + UMLS +
/// HPO snapshot), against 15 s of 59 s with it.
///
/// Sound because a [`Parser`] reads one immutable `Arc<Layer>` for its whole life. Held for one
/// sentence, not one document, so the entries are bounded by what one sentence's candidates mention.
/// The memos are thread-local: each [`Parser::resolve_document`] worker holds its own.
struct ChainMemo {
    _resolve: ResolveMemoScope,
    _globals: GlobalMemoScope,
}

impl ChainMemo {
    fn new() -> Self {
        Self {
            _resolve: ResolveMemoScope::new(),
            _globals: GlobalMemoScope::new(),
        }
    }
}

/// Whether a token seeds items of its own, whatever the lexicon holds: a numeral, a quantity, a
/// range, a list or a factor, whose items seeding builds (D95).
fn seeds_itself(t: &Token) -> bool {
    matches!(
        t.kind(),
        super::preprocess::TokenKind::Numeral(_)
            | super::preprocess::TokenKind::Quantity(_)
            | super::preprocess::TokenKind::Range(_)
            | super::preprocess::TokenKind::QuantityList(_)
            | super::preprocess::TokenKind::Factor(_)
    )
}

/// The default context-window size the `--context-window` arm turns on. A passage, not a corpus:
/// enough to fix the domain (genomics vs geography) without burying the target sentence.
pub const CONTEXT_SENTENCES: usize = 2;

impl Parser {
    /// Build a parser over `layer` — the one-call path: constructs the [`LexicalIndex`] and wraps it.
    /// Use [`Parser::over`] instead to share ONE index across several parsers (e.g. to A/B a config
    /// without paying for the index twice).
    pub fn build(layer: Arc<Layer>) -> Self {
        let lex = Arc::new(LexicalIndex::build(Arc::clone(&layer)));
        Parser::over(lex, layer)
    }

    /// Build a parser over an existing lexicon. `lex` is taken as `Arc<dyn LexicalLookup>` — the parser
    /// only ever asks it for entries, so any lookup will do (a shared index, a test double, a
    /// document-augmented overlay).
    pub fn over(lex: Arc<dyn LexicalLookup>, layer: Arc<Layer>) -> Self {
        // The grammar is resolved ONCE, here: the reserved-word triggers from the ontology, and the
        // determiner category templates from the lexicon. This is the only moment the grammar reads the
        // lexicon; from here on the rules hold values, not a lookup.
        let units = ProseUnits::load(&layer);
        let dets = DetTemplates::resolve(lex.as_ref());
        let quantifiers = |cats: &[Exp]| -> Vec<Exp> {
            cats.iter()
                .filter(|c| super::category::is_quantifier_det(c))
                .cloned()
                .collect()
        };
        let (cardinal_one, cardinal_many) = (quantifiers(&dets.a), quantifiers(&dets.these));
        let grammar = Grammar {
            reserved: ReservedTable::load(&layer),
            dets,
            layer,
        };
        Parser {
            lex,
            grammar,
            units,
            cardinal_one,
            cardinal_many,
            config: ParseConfig {
                packing: true, // default ON (§11 3g.2 / B9)
                ..ParseConfig::default()
            },
            document: None,
            context_sentences: 0,
        }
    }

    /// Set the per-lemma **sense cap** (adaptive supertagging — GH #28): keep at most `n` entries
    /// per lemma, lowest `sense_rank` first. Cuts WordNet sense-polysemy at the seed to keep the
    /// chart tractable on long sentences. Builder-style; default (unset) is uncapped.
    pub fn with_sense_cap(mut self, n: usize) -> Self {
        self.config.sense_cap = Some(n);
        self
    }

    /// Set the **per-cell beam** (Lever B — GH #28): cap every non-top CKY cell to `n`
    /// lowest-`Cost` items, bounding the chart's intermediate growth so a fully-known
    /// structurally-complex sentence doesn't OOM over a dense lexicon (where the per-lemma
    /// `sense_cap` alone is insufficient). Inexact (may drop a constituent the only full parse
    /// needed); builder-style, default (unset) is the exact unbounded chart.
    pub fn with_cell_beam(mut self, n: usize) -> Self {
        self.config.cell_beam = Some(n);
        self
    }

    /// Enable the **combinatory-core spike**: apply the additional CCG combinators (crossed +
    /// backward-harmonic composition, generalized type-raising) alongside the hand-built rules.
    /// Builder-style; default off (the established rule-by-rule path). For the A/B port measurement.
    pub fn with_combinatory_core(mut self, on: bool) -> Self {
        self.config.combinatory_core = on;
        self
    }

    /// Enable the **cross-POS prune** experiment (GH#28): drop a function word's open-class nominal
    /// readings (see the `pos_prune` field doc). Builder-style; default off.
    pub fn with_pos_prune(mut self, on: bool) -> Self {
        self.config.pos_prune = on;
        self
    }

    /// Toggle **packed-forest parsing** ([`Self::packing`]) — node-level packing + lazy
    /// extraction, gated at parse time on the grammar being index-independent. Builder-style; **default
    /// ON** (§11 3g.2 / B9). Pass `false` to pin the unpacked baseline (the differential oracle, A/B
    /// probes) — otherwise packed is used for every index-independent, construct-free sentence.
    pub fn with_packing(mut self, on: bool) -> Self {
        self.config.packing = on;
        self
    }

    /// Set the **contextual sense reranker** (GH #28) — the strong form of the sense cap. With a
    /// cap active, a per-sentence pre-pass asks `ranker` to reorder each content word's candidate
    /// senses by contextual plausibility, so the cap keeps the senses most likely *in this
    /// sentence*, not merely the statically most-frequent. No-op without a [`Self::with_sense_cap`]
    /// (the ranker only influences which senses the cap drops). Builder-style; default is the plain
    /// static `sense_rank` cap.
    pub fn with_sense_ranker(mut self, ranker: Box<dyn SenseRanker + Send + Sync>) -> Self {
        self.config.sense_ranker = Some(ranker);
        self
    }

    /// The weight below which a ranked sense is eliminated ([`DEFAULT_SENSE_FLOOR`] unless set).
    pub fn with_sense_floor(mut self, floor: f64) -> Self {
        self.config.sense_floor = Some(floor);
        self
    }

    /// Supply the DOCUMENT (its sentences) and the context-window size for the contextual reranker.
    /// `window` sentences on EACH side of the ranked sentence enter the prompt; **`window == 0` is
    /// off** — each sentence is ranked alone, the behaviour the committed baseline was measured under.
    /// Builder-style; the `--context-window` measurement arm passes [`CONTEXT_SENTENCES`].
    ///
    /// A non-zero window CHANGES the ranker's question, hence its cache key: a `ranks.json` recorded
    /// under a different window MISSES rather than replaying a stale answer.
    pub fn with_document(mut self, sentences: Vec<String>, window: usize) -> Self {
        self.document = Some(Arc::new(sentences));
        self.context_sentences = window;
        self
    }

    /// The tokens the parser seeds `text` from: [`super::lex`], then [`super::preprocess`] with the
    /// chain's unit vocabulary, so `37 °C` is one quantity token. Every consumer of this parser's token
    /// stream — seeding, the widen gate, the harnesses — reads it through here, so they agree on it.
    pub fn tokenize(&self, text: &str) -> Vec<Token> {
        super::preprocess::tokenize(text, &self.units)
    }

    /// Whether any lexical entry exists for `surface` — the raw lowercased surface, or
    /// any lemma the [`Lemmatizer`] yields across the parts of speech. Scope-independent.
    ///
    /// This is the **missing-lexeme signal** the encoding pipeline (D62 §7.6a) keys lazy
    /// lexical recovery off: when a parse comes back empty, a token for which this is
    /// `false` is an unknown word (route to lexical recovery / search+inject), whereas an
    /// empty parse with all tokens known is a grammar gap (route to reformulation).
    pub fn has_token(&self, surface: &str, lemmatizer: &dyn Lemmatizer) -> bool {
        let s_lc = surface.trim().to_lowercase();
        // Coordinating conjunctions (`and`/`or`/`but`) are consumed by the parser's
        // coordination rule, not a lexical entry — known, not missing (D63 §8.4).
        if self.grammar.reserved.coord_connective(&s_lc).is_some() {
            return true;
        }
        if (s_lc.len() >= 5 && (s_lc.ends_with("-mer") || s_lc.ends_with("-mers")))
            || (s_lc.ends_with("logue") || s_lc.ends_with("logues"))
            || s_lc.split_once('-').is_some_and(|(l, r)| {
                !l.is_empty()
                    && !r.is_empty()
                    && ((l.chars().all(|c| c.is_ascii_digit())
                        && (r.chars().all(|c| c.is_ascii_digit())
                            || !self.lex.entries_for(r).is_empty()))
                        || (matches!(l, "non" | "per") && !self.lex.entries_for(r).is_empty()))
            })
        {
            return true;
        }
        for prefix in [
            "mis-", "re-", "under-", "over-", "self-", "co-", "out-", "cross-", "pre-", "de-",
            "dis-", "over", "dis",
        ] {
            if let Some(stem) = s_lc.strip_prefix(prefix) {
                let min_stem = if prefix.ends_with('-') { 3 } else { 4 };
                if stem.len() >= min_stem && self.has_token(stem, lemmatizer) {
                    return true;
                }
            }
        }
        // Exactly the lemmas the SEEDER will try ([`super::seed`] opens with the same call), so a
        // token this reports missing is a token the parser could not have seeded. The list used to
        // be re-derived here — raw surface, Morphy lemmas, the hyphen rule — and had drifted: it
        // omitted the domain-plural fallback, so a UMLS-only plural whose singular is an entry
        // (`indels`, `biomarkers` — neither singular is a WordNet lemma, so Morphy cannot reduce
        // them) was reported as a missing lexeme while the parser seeded it. Measured on the XIAP
        // certification log, that was 2% of the page's distinct OOV.
        if self
            .candidate_lemmas(surface, lemmatizer)
            .iter()
            .any(|(c, source)| !self.entries_through(c, source).is_empty())
        {
            return true;
        }
        // A productive `-ly` adverb whose adjective base is known, a lexicalized discourse adverb, or
        // a morphologically-derived adjective whose base is known (D63 compound morphology §3), is
        // parseable — *known*, not a missing lexeme.
        self.is_derived_adverb(&s_lc)
            || is_lexicalized_adverb(&s_lc)
            || is_approximator_adverb(&s_lc)
            || self.is_derived_adjective(surface)
    }

    /// Diagnostic (D62/GH#28 function-word-noise analysis): every resolved entry for `surface`
    /// (raw lowercased + each lemma across POS), tagged **closed-class** (`in_lexicon = None`, the
    /// grammatical core) vs **open-class** (a wordnet/umls sense). Returns `(closed_class, cat,
    /// sense)` per entry. Used to enumerate the spurious open-class noun senses that function words
    /// (`is`/`an`/`a`/`between`) pick up from the dense lexicon and feed into the compound rule.
    pub fn debug_form_entries(
        &self,
        surface: &str,
        lemmatizer: &dyn Lemmatizer,
    ) -> Vec<(bool, String, String)> {
        let mut out = Vec::new();
        let mut seen: BTreeSet<(bool, String, String)> = BTreeSet::new();
        for (cand, source) in self.candidate_lemmas(surface, lemmatizer) {
            for e in self.scoped(self.entries_through(&cand, &source), None) {
                let row = (
                    e.in_lexicon.is_none(),
                    super::pretty_term(e.item.cat()),
                    e.sense.clone().unwrap_or_default(),
                );
                if seen.insert(row.clone()) {
                    out.push(row);
                }
            }
        }
        out
    }

    /// Every sense a span of `text`'s tokens can take, with the span's words: the spans seeding
    /// looks up, up to six tokens and never across a comma. How a document's named individual is
    /// named by the span that introduced it ([`crate::dcg::verbalize::unit_sense_names`]).
    pub fn span_senses(&self, text: &str, lemmatizer: &dyn Lemmatizer) -> Vec<(String, String)> {
        let tokens = self.tokenize(text);
        let n = tokens.len();
        let limit = self.lex.span_limit(n).min(6);
        let mut out = Vec::new();
        for i in 0..n {
            for j in i..(i + limit).min(n) {
                if tokens[j].is_comma() {
                    break;
                }
                let words = super::preprocess::join_surfaces(&tokens[i..=j]);
                for (_closed, _cat, sense) in self.debug_form_entries(&words, lemmatizer) {
                    if !sense.is_empty() {
                        out.push((words.clone(), sense));
                    }
                }
            }
        }
        out
    }

    /// Diagnostic (D1, `docs/notes/d63-nominal-modification-normal-form.md` §8): for each **adjective**
    /// entry resolved for `surface`, the [`super::category::ModifierClass`] its restrictor sem falls
    /// into — so the D1 classifier's verdict can be confirmed against the corpus's *real* lexicon
    /// (`attractive` → `Gradable`, a Boolean adjective → `Intersective`) rather than constructed sems.
    /// Returns `(cat, sense, class)` per distinct adjective entry.
    pub fn debug_modifier_classes(
        &self,
        surface: &str,
        lemmatizer: &dyn Lemmatizer,
    ) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
        for (cand, source) in self.candidate_lemmas(surface, lemmatizer) {
            for e in self.scoped(self.entries_through(&cand, &source), None) {
                if !is_adjective_cat(e.item.cat()) {
                    continue;
                }
                let cat = super::pretty_term(e.item.cat());
                let sense = e.sense.clone().unwrap_or_default();
                if !seen.insert((cat.clone(), sense.clone())) {
                    continue;
                }
                let class = super::category::modifier_class(e.item.sem());
                out.push((cat, sense, format!("{class:?}")));
            }
        }
        out
    }

    /// Apply the per-parse lexicon **scope** (D65 §4) to one form's resolved
    /// `(item, in_lexicon)` pairs, returning the surviving [`Item`]s with their
    /// leaf `cost.lexicon_order` stamped from the scope:
    ///
    /// - `scope = None` (default) — keep everything, `lexicon_order` stays 0
    ///   (behaviour-preserving, unordered whole chain);
    /// - `scope = Some(order)` — keep an entry iff its `in_lexicon` is in `order`
    ///   (its position becomes `lexicon_order`, the primary rank key), **or** it is
    ///   untagged (`in_lexicon = None` ⇒ always-available, e.g. the closed class).
    ///   A tagged entry whose lexicon is outside the scope is dropped.
    fn scoped(&self, entries: FormEntries, scope: Option<&[Iri]>) -> Vec<LexEntry> {
        entries
            .into_iter()
            .filter_map(|mut e| match scope {
                None => Some(e),
                Some(order) => match &e.in_lexicon {
                    None => Some(e), // untagged = always available
                    Some(lx) => order.iter().position(|s| s == lx).map(|pos| {
                        e.item.category.cost.lexicon_order = pos as u32;
                        e
                    }),
                },
            })
            .collect()
    }

    /// Every candidate lemma for a surface, with how the surface reaches it: each spelling of the
    /// surface ([`spelling_lemmas`]) and every lemma morphology reduces that spelling to,
    /// de-duplicated. The shared seam used by [`Self::lookup_span`] (seeding),
    /// [`Self::contextual_sense_ranks`] (the rerank pre-pass) and the OOV check, so all three see
    /// exactly the same candidate set; read a candidate's entries through [`Self::entries_through`],
    /// which applies its [`LemmaSource`].
    ///
    /// The spellings are the surface as written and two variants, each taken only where it
    /// RESOLVES (spells an entry, or reduces to one), so neither invents a reading:
    /// - its American spelling (`tumours` → `tumors`);
    /// - **hyphen-joined multiword** (D69 §7h): its SPACE form. The corpus writes
    ///   «microsatellite-stable»; the lexicon holds «microsatellite stable» = C4321493
    ///   «Microsatellite Stable». Without this the token falls to the right-headed hyphen-compound
    ///   rule, which treats the left half as transparent and reads the term as plain «stable» — the
    ///   qualifier that carries the entire content silently disappears from the proposition
    ///   (measured 2026-08-13: «microsatellite» occurs in none of that sentence's 10 readings).
    ///   `double-stranded` has no multiword entry and keeps the head rule.
    ///
    /// A variant is a spelling like the surface, so morphology reduces it the same way: «fold-changes»
    /// is «fold changes», the plural of the entry «fold change». Taken unreduced, as the space form
    /// once was, it reached only an entry spelled exactly so, and the plural of every UMLS term the
    /// lexicon keys with a space was unknown when written with a hyphen.
    fn candidate_lemmas(
        &self,
        surface: &str,
        lemmatizer: &dyn Lemmatizer,
    ) -> BTreeMap<String, LemmaSource> {
        let trimmed = surface.trim();
        let lower = trimmed.to_lowercase();
        if let Some(stem) = trimmed
            .strip_suffix('s')
            .filter(|st| st.len() >= 2 && all_caps_symbol(st))
        {
            let mut candidates: BTreeMap<String, LemmaSource> = BTreeMap::new();
            candidates.entry(lower).or_default().spelled = true;
            let source = candidates.entry(stem.to_lowercase()).or_default();
            source.reduced.insert(Pos::Noun);
            source.s_detached = true;
            return candidates;
        }
        let mut candidates = spelling_lemmas(trimmed, lemmatizer);
        let variants = [british_to_american(&lower), space_spelling(&lower)];
        for variant in variants.into_iter().flatten() {
            for (c, source) in self.resolving_lemmas(&variant, lemmatizer) {
                let into = candidates.entry(c).or_default();
                into.spelled |= source.spelled;
                into.reduced.extend(source.reduced);
                into.s_detached |= source.s_detached;
            }
        }
        if written_in_mixed_case(trimmed) {
            for source in candidates.values_mut() {
                source.written = Some(trimmed.to_string());
            }
        }
        candidates
    }

    /// [`spelling_lemmas`] of a variant spelling where one of them has a reading, and none where
    /// none does: a variant only adds what it reaches.
    fn resolving_lemmas(
        &self,
        variant: &str,
        lemmatizer: &dyn Lemmatizer,
    ) -> BTreeMap<String, LemmaSource> {
        let found = spelling_lemmas(variant, lemmatizer);
        if found
            .iter()
            .any(|(c, source)| !self.entries_through(c, source).is_empty())
        {
            found
        } else {
            BTreeMap::new()
        }
    }

    /// Whether a hyphenated surface's SPACE spelling has a reading: it spells an entry or reduces to
    /// one, which [`Self::candidate_lemmas`] seeds on the surface's span.
    pub(super) fn space_spelling_resolves(
        &self,
        surface: &str,
        lemmatizer: &dyn Lemmatizer,
    ) -> bool {
        space_spelling(&surface.trim().to_lowercase())
            .is_some_and(|spaced| !self.resolving_lemmas(&spaced, lemmatizer).is_empty())
    }

    /// The entries of `lemma` that are readings of a surface reaching it through `source`: all of
    /// them where the surface spells the lemma, and otherwise those of a part of speech morphology
    /// reduced the surface under. `plotted` reduces to `plot` as a verb only, so the noun `plot` is
    /// not among them — it would be seeded as a PLURAL noun (the surface differs from the lemma),
    /// reading `Plotted` as «plots».
    fn entries_through(&self, lemma: &str, source: &LemmaSource) -> FormEntries {
        let mut entries = self.lex.entries_for(lemma);
        if let Some(written) = &source.written {
            let mixed: Vec<&str> = words_of(written)
                .filter(|w| written_in_mixed_case(w))
                .collect();
            entries.retain(|e| {
                let form: Vec<&str> = words_of(&e.form).collect();
                mixed
                    .iter()
                    .all(|w| form.iter().any(|f| spells_as_written(w, f)))
            });
        }
        if !source.spelled {
            entries.retain(|e| seed::open_class_pos(e).is_none_or(|p| source.reduced.contains(&p)));
        }
        entries
    }

    /// Parse prose into the forest of typed sentence parses: every full-span `S`
    /// derivation whose assembled sem type-checks to `Prop`. Returns the WHOLE
    /// forest (ambiguity included); an empty `Vec` means no admissible parse.
    ///
    /// Unscoped (the whole composed chain, unordered) — see [`Self::parse_scoped`]
    /// for the per-parse lexicon scope (D65 §4).
    pub fn parse(&self, text: &str, lemmatizer: &dyn Lemmatizer) -> Vec<Item> {
        self.parse_scoped(text, lemmatizer, None)
    }

    /// Parse with an optional **lexicon scope** (D65 §4): an ordered list of
    /// `lexicon:Lexicon` IRIs. Only entries whose `lexicon:in_lexicon` is in the
    /// scope (or untagged — always-available, e.g. the closed class) seed the
    /// chart, and each entry's position in the list becomes its leaf
    /// `lexicon_order` — the **primary** rank key, so earlier-listed lexica rank
    /// first (soft precedence; later lexica stay in the forest, no shadowing).
    /// `scope = None` is the unordered whole chain (backward-compatible).
    pub fn parse_scoped(
        &self,
        text: &str,
        lemmatizer: &dyn Lemmatizer,
        scope: Option<&[Iri]>,
    ) -> Vec<Item> {
        self.parse_scoped_open(text, lemmatizer, scope).0
    }

    /// Parse with optional scope, returning **both** the closed forest and the **open**
    /// (hole-bearing) forest (D64 open-parse carrier). A pronoun seeds a referent *hole*
    /// (a fresh free variable); a full-span `S` whose felicitous sem still carries holes is
    /// an [`OpenParse`] — type-checked (each hole bound to `Entity`) but not a closed final
    /// parse, awaiting the D64 resolver. The closed forest is identical to what
    /// [`Self::parse_scoped`] returns; `parse` / `parse_scoped` are thin closed-only wrappers.
    pub fn parse_open(
        &self,
        text: &str,
        lemmatizer: &dyn Lemmatizer,
    ) -> (Vec<Item>, Vec<OpenParse>) {
        self.parse_scoped_open(text, lemmatizer, None)
    }

    /// Parse with optional scope, returning the closed + open forests. Applies the **sense cap**
    /// (`with_sense_cap`) and **cell beam** (`with_cell_beam`) with **widen-on-failure** (GH #28): try
    /// at the base cap+beam; if it yields *no* parse at all (closed and open both empty) **and** the
    /// failure could be a pruning artifact — i.e. every (prose) token is lexically known, so it is not
    /// an OOV miss — retry with **both** doubled (sense cap up to [`SENSE_CAP_WIDEN_MAX`], cell beam up
    /// to [`CELL_BEAM_WIDEN_MAX`]). So neither the cap (a dropped sense) nor the beam (a dropped
    /// structural constituent — the dominant blocker for the grammar-complete CNL sentences, which
    /// cross at beam 128–256) ever *loses* a parse a known-vocabulary sentence would get, while
    /// OOV-blocked sentences don't waste retries and sentences that parse at the base settings never
    /// pay the wider ones. Escalating both each round bounds the retries to ~log2 of the wider span.
    pub fn parse_scoped_open(
        &self,
        text: &str,
        lemmatizer: &dyn Lemmatizer,
        scope: Option<&[Iri]>,
    ) -> (Vec<Item>, Vec<OpenParse>) {
        let (closed, open, _) = self.parse_scoped_open_traced(text, lemmatizer, scope);
        (closed, open)
    }

    /// [`Self::parse_scoped_open`] plus the [`WidenTrace`] — which pass and rung of the widen ladder
    /// actually produced this forest.
    ///
    /// Use this wherever a reading is being JUDGED. A forest from [`WidenPass::StaticFallback`] was
    /// chosen by static frequency with the contextual ranking discarded, so blaming (or crediting) the
    /// sense ranker for it is a category error — and the two are indistinguishable from the readings
    /// alone, which is what made the 2026-08-14 `WRN` / `MMR deficiency` anomalies unfalsifiable.
    pub fn parse_scoped_open_traced(
        &self,
        text: &str,
        lemmatizer: &dyn Lemmatizer,
        scope: Option<&[Iri]>,
    ) -> (Vec<Item>, Vec<OpenParse>, WidenTrace) {
        // One sentence = one gap report, however many cap rungs the widen ladder runs
        // (`chart::boundary`). Clearing here, at the per-SENTENCE entry point, is what makes the
        // per-rung dedup inside the instrument mean "this rung repeats the previous rung" rather than
        // "this sentence repeats the previous sentence".
        super::chart::boundary::reset_rung_dedup();
        let _memo = ChainMemo::new();
        // ROUTER (D63 Option A, blueprint §11 3b.3): route to the packed CKY + lazy extractor
        // when packing is enabled, the combinatory-core spike is off, and this sentence is not
        // pied-piping (the one construct the packed forest builds no edge for — `parse_needs_unpacked`).
        // Concrete selectional slots are packed per-cell now (they key finer via `node_sig`), so the
        // dense-lexicon corpus takes this path. Otherwise the unpacked beamed path (the oracle baseline,
        // and the fallback for the combinatory-core spike / pied-piping).
        if self.config.packing
            && !self.config.combinatory_core
            && !self.parse_needs_unpacked(&self.tokenize(text), lemmatizer, scope)
        {
            return self.parse_packed(text, lemmatizer, scope);
        }
        self.parse_unpacked(text, lemmatizer, scope)
    }

    /// Per-parse packability guard (D63 Option A, blueprint §11 3b.2). Returns `true` if this sentence
    /// must use the UNPACKED path. As of §11 3g.3 the packed CKY mirrors every token-keyed sem-reading
    /// construct (coordination, the reciprocal, `but not`, the restrictive relative, the appositive,
    /// the fronted-modifier comma) plus the wh-determiner `which` (an ordinary leaf), and as of the
    /// per-cell packing refinement ([`super::chart::forest::node_sig`]) a concrete selectional argument slot
    /// no longer forces the unpacked path — such items just key finer ([`super::pretty::cat_key`]) so
    /// they never wrongly share a node, while the index-independent majority still packs by
    /// `cat_shape`. So one **completeness** carve-out remains:
    /// - **pied-piping** (`[prep] which [subj] [VP]`) — a ternary rule the packed forest builds no edge
    ///   for (rare, non-piling), detected structurally (a `which` right after a VP-adjunct preposition)
    ///   and routed to the unpacked path. It is not a soundness case; the packed forest simply cannot
    ///   express it yet.
    fn parse_needs_unpacked(
        &self,
        tokens: &[Token],
        lemmatizer: &dyn Lemmatizer,
        scope: Option<&[Iri]>,
    ) -> bool {
        let n = tokens.len();
        // Pied-piping `[prep] which`: the packed forest builds no edge for this ternary construct, so
        // route it unpacked. A `which` right after a VP-adjunct preposition is pied-piping; a `which`
        // after a noun is the packed which-relative, and a sentence-initial / post-determiner `which`
        // is the packed wh-determiner.
        for p in 1..n {
            if !self
                .grammar
                .reserved
                .is(tokens[p].surface(), ReservedKind::WhRelativizer)
            {
                continue;
            }
            if self
                .lookup_span(
                    tokens[p - 1].surface(),
                    p == 1,
                    lemmatizer,
                    scope,
                    None,
                    None,
                )
                .iter()
                .any(|it| is_vp_adjunct_prep(it.cat()))
            {
                return true;
            }
        }
        false
    }

    /// Whether an (unscoped) parse of `text` would take the **packed** path (D63 Option A): packing
    /// enabled, no combinatory-core spike, and the sentence index-independent + construct-free (the
    /// [`Self::parse_needs_unpacked`] guard). The routing decision is otherwise unobservable —
    /// packed ≡ unpacked by construction (the differential oracle) — so this exposes it for tests to
    /// assert *which* path a sentence takes (blueprint §11 3f.2).
    pub fn routes_packed(&self, text: &str, lemmatizer: &dyn Lemmatizer) -> bool {
        self.config.packing
            && !self.config.combinatory_core
            && !self.parse_needs_unpacked(&self.tokenize(text), lemmatizer, None)
    }

    /// The **parse-attempt policy** shared by both chart paths (reorganization plan Phase 1) — the
    /// reranker two-pass and the widen-on-failure escalation, written once and parameterized by the
    /// `attempt` that actually parses at a given `(cap, beam, ranks)`.
    ///
    /// Pass 1 runs under the contextual sense ranking (computed ONCE per parse — one ranker call, not
    /// one per widen iteration); pass 2 is the **static-rank fallback** (GH #28). The reranker is
    /// UNTRUSTED: if its ordering yields no parse even at the max cap/beam, and the failure could be a
    /// pruning artifact (every prose token known — not an OOV miss), retry ONCE under the plain static
    /// `sense_rank` order. The reranker can bury a *construction-triggered category variant* — e.g. the
    /// `cat_measure` reading of a gradable nominalization (`greater dependence on X than Y`) — that
    /// static rank + widen would keep, and escalating the cap WITHIN the reranked order never recovers
    /// it. So a bad rank costs a re-parse, never a missed parse.
    ///
    /// `initial_beam` is the escalation ladder's beam rung: `self.config.cell_beam` for the unpacked path, and
    /// **`None` for the packed path** — packing bounds the chart, not a per-cell beam, so the beam never
    /// participates there and only the sense cap escalates. That single argument is the entire
    /// difference between the two paths' policies (it was two near-identical functions, `widen_packed` /
    /// `widen_unpacked`, before Phase 1).
    fn parse_widening<F>(
        &self,
        text: &str,
        lemmatizer: &dyn Lemmatizer,
        scope: Option<&[Iri]>,
        initial_beam: Option<usize>,
        attempt: F,
    ) -> (Vec<Item>, Vec<OpenParse>, WidenTrace)
    where
        F: Fn(
            Option<usize>,
            Option<usize>,
            Option<&BTreeMap<String, u32>>,
        ) -> (Vec<Item>, Vec<OpenParse>),
    {
        let ranks = self.contextual_sense_ranks(text, lemmatizer, scope);
        let mut trace = WidenTrace::default();
        // Pass 1 — the reranked order (static, if no ranker configured).
        let (closed, open) = self.widen(
            text,
            lemmatizer,
            initial_beam,
            ranks.as_ref(),
            &attempt,
            &mut trace,
        );
        if !closed.is_empty() || !open.is_empty() {
            trace.pass = WidenPass::Ranked;
            return (closed, open, trace);
        }
        if ranks.is_some() && self.every_token_seeds(text, lemmatizer) {
            // Pass 1b — TARGETED RECOVERY (D69 §7g). Pass 2 below rescues the sentence by throwing
            // the ranking away for EVERY word, and then every word takes its most frequent sense.
            // Measured cost of that: «We analysed data from large-scale silencing screens.» parsed
            // with «screens» = "a white or silvered surface where pictures can be projected",
            // because the ranker had wrongly eliminated the nominal senses of «silencing» and the
            // elimination cut holds at every widen rung, so Pass 1 could never build the noun
            // phrase. Five of that sentence's words were ranked correctly and all five were
            // discarded to rescue the two that were not.
            //
            // So first retry with the ranking dropped ONLY for the words that lost a category
            // SHAPE to the cut — the ones that cannot fill any slot they could have filled. Every
            // other word keeps its ranking. Strictly narrower than Pass 2, and tried before it.
            if let Some(r) = ranks.as_ref() {
                if let Some((recovered, promoted)) = self.recovery_ranks(text, lemmatizer, scope, r)
                {
                    trace.recovery_promoted = Some(promoted);
                    let (c, o) = self.widen(
                        text,
                        lemmatizer,
                        initial_beam,
                        Some(&recovered),
                        &attempt,
                        &mut trace,
                    );
                    if !c.is_empty() || !o.is_empty() {
                        trace.pass = WidenPass::TargetedRecovery;
                        return (c, o, trace);
                    }
                }
            }
            // Pass 2 — the static-rank fallback: the ranking dropped everywhere.
            let (c, o) = self.widen(text, lemmatizer, initial_beam, None, &attempt, &mut trace);
            trace.pass = if c.is_empty() && o.is_empty() {
                WidenPass::Exhausted
            } else {
                WidenPass::StaticFallback
            };
            return (c, o, trace);
        }
        trace.pass = WidenPass::Exhausted;
        (closed, open, trace)
    }

    /// One full **widen-on-failure escalation** under a FIXED sense order (`ranks`): parse at the base
    /// cap/beam, and while an all-known-vocabulary sentence yields nothing, escalate and retry. Returns
    /// the first non-empty forest, or the empty pair when the escalation is exhausted / an OOV blocks
    /// widening (an OOV miss is not a pruning miss, so it must not buy retries).
    ///
    /// Escalates **beam-first**: grow the cell beam (keeping the sense cap LOW) until it maxes
    /// ([`CELL_BEAM_WIDEN_MAX`]), then grow the sense cap ([`SENSE_CAP_WIDEN_MAX`]). Raising the cap
    /// admits more senses per lemma, which re-crowds the chart and can beam out the very constituent a
    /// wider beam was meant to keep — so a beam-limited sentence is best recovered at a low cap + wide
    /// beam, not both wide at once. A `None` beam (the packed path) simply never grows, leaving the cap
    /// as the only rung.
    fn widen<F>(
        &self,
        text: &str,
        lemmatizer: &dyn Lemmatizer,
        initial_beam: Option<usize>,
        ranks: Option<&BTreeMap<String, u32>>,
        attempt: &F,
        trace: &mut WidenTrace,
    ) -> (Vec<Item>, Vec<OpenParse>)
    where
        F: Fn(
            Option<usize>,
            Option<usize>,
            Option<&BTreeMap<String, u32>>,
        ) -> (Vec<Item>, Vec<OpenParse>),
    {
        let mut cap = self.config.sense_cap;
        let mut beam = initial_beam;
        loop {
            let (closed, open) = attempt(cap, beam, ranks);
            trace.attempts += 1;
            if !closed.is_empty() || !open.is_empty() {
                trace.cap = cap;
                trace.beam = beam;
                return (closed, open);
            }
            // Widen only if a pruning artifact could be the cause (every token seeds).
            if !self.every_token_seeds(text, lemmatizer) {
                return (closed, open);
            }
            let grew_beam = match beam {
                Some(b) if b < CELL_BEAM_WIDEN_MAX => {
                    beam = Some((b * 2).min(CELL_BEAM_WIDEN_MAX));
                    true
                }
                _ => false,
            };
            let widened = grew_beam
                || match cap {
                    Some(c) if c < SENSE_CAP_WIDEN_MAX => {
                        cap = Some((c * 2).min(SENSE_CAP_WIDEN_MAX));
                        true
                    }
                    _ => false,
                };
            if !widened {
                return (closed, open);
            }
        }
    }

    /// A ranking adjusted for a TARGETED RECOVERY (D69 §7g), or `None` when nothing needs it.
    ///
    /// For every word whose surviving entries lost a category FRAME that its full entry set had —
    /// it can no longer do something it could have done — PROMOTE that word's highest-ranked sense of
    /// each missing frame to the front of the ranking. Everything else keeps its order.
    ///
    /// The key is [`seed::cat_frame`] (head constructor + the argument it takes), NOT the coarser
    /// [`seed::cat_shape`]. With `cat_shape` a verb that lost its that-clause frame still looked
    /// intact, because a clausal and a transitive verb are both `fwd` — see D69 §7k, where that
    /// blindness sent three of the page's 62 units to Pass 2 and cost every word in them its
    /// ranking.
    ///
    /// Promote rather than un-rank. Un-ranking a word drops it to STATIC FREQUENCY, which is how
    /// «screens» ends up as a projection surface: the screening concept C0220908 is rare, so
    /// frequency buries it however much the ranker liked it. Promotion keeps the ranker's
    /// judgment and merely lets the sense it chose actually reach the chart.
    ///
    /// Called only after a parse has already failed. The alternative on that path is Pass 2,
    /// which discards the ranking for every word in the sentence.
    fn recovery_ranks(
        &self,
        text: &str,
        lemmatizer: &dyn Lemmatizer,
        scope: Option<&[Iri]>,
        ranks: &BTreeMap<String, u32>,
    ) -> Option<(BTreeMap<String, u32>, usize)> {
        let cap = self.config.sense_cap?;
        let mut promote: BTreeSet<String> = BTreeSet::new();
        // SPANS, not tokens — the same enumeration `contextual_sense_ranks` uses to build the
        // ranking. The two must agree on what a "word" is: the ranker ranks (and can therefore
        // ELIMINATE the senses of) a multiword span like «Lynch syndrome», but this loop used to see
        // only «Lynch» and «syndrome», so a multiword blocker was invisible to the rescue by
        // construction and the sentence could only be saved by Pass 2 discarding every word's
        // ranking. Measured on «Germline mutations in the MMR genes … cause Lynch syndrome.», whose
        // sole blocking word is that span (D69 §7k).
        let tokens = self.tokenize(text);
        let n = tokens.len();
        let span_limit = self.lex.span_limit(n);
        for i in 0..n {
            let last = (i + span_limit).min(n);
            for j in i..last {
                let surface = join_surfaces(&tokens[i..=j]).to_lowercase();
                let mut all: Vec<crate::dcg::lexicon::LexEntry> = Vec::new();
                for (cand, source) in self.candidate_lemmas(&surface, lemmatizer) {
                    all.extend(self.scoped(self.entries_through(&cand, &source), scope));
                }
                promote_lost_frames(&all, ranks, cap, &mut promote);
            }
        }
        // The halves of a hyphenated token, which the ranker ranks as words of their own
        // (`contextual_sense_ranks`) and the seed reads through `half_entries`.
        for t in tokens.iter().filter(|t| !t.is_code_literal()) {
            for half in seed::hyphen_word_halves(t.surface().trim()) {
                promote_lost_frames(&self.half_candidates(half, scope), ranks, cap, &mut promote);
            }
        }
        if promote.is_empty() {
            return None;
        }
        // Shift every existing rank by one and put the promoted senses at 0, so their entries sort
        // ahead of everything and the cap admits them.
        let promoted = promote.len();
        let mut out: BTreeMap<String, u32> = ranks
            .iter()
            .map(|(k, v)| (k.clone(), v.saturating_add(1)))
            .collect();
        for sense in promote {
            out.insert(sense, 0);
        }
        Some((out, promoted))
    }

    /// Whether every token of `text` other than a comma has a lexical entry ([`Self::has_token`]) or
    /// lies in a multiword one ([`Self::in_a_multiword`]) — no missing lexeme ([`Self::unknown_words`])
    /// and no numeral or symbol the lexicon does not know ([`Self::unseedable_tokens`]). Gates
    /// widen-on-failure: a token that seeds nothing leaves its span uncoverable at every cap and beam,
    /// so widening cannot help (D95, "Numerals reach the parser and seed nothing").
    fn every_token_seeds(&self, text: &str, lemmatizer: &dyn Lemmatizer) -> bool {
        let tokens = self.tokenize(text);
        tokens.iter().enumerate().all(|(i, t)| {
            t.is_comma()
                || seeds_itself(t)
                || self.has_token(t.surface(), lemmatizer)
                || self.in_a_multiword(&tokens, i, lemmatizer)
        })
    }

    /// Whether token `i` lies inside a span of two or more tokens that has lexical entries, as
    /// seeding looks spans up: `None` in `None of the samples` seeds through the partitive `none of`,
    /// though `none` alone has no entry. Only a token [`Self::has_token`] refuses reaches this.
    fn in_a_multiword(&self, tokens: &[Token], i: usize, lemmatizer: &dyn Lemmatizer) -> bool {
        let limit = self.lex.span_limit(tokens.len());
        (0..=i).rev().take(limit).any(|a| {
            ((a + 1).max(i)..tokens.len())
                .take_while(|&b| b - a < limit)
                .any(|b| {
                    !self
                        .lookup_span(
                            &join_surfaces(&tokens[a..=b]),
                            a == 0,
                            lemmatizer,
                            None,
                            None,
                            None,
                        )
                        .is_empty()
                })
        })
    }

    /// The tokens of `text` that are neither words nor commas — numerals and symbols — and have no
    /// lexical entry, alone or in a multiword one, in order. Each seeds nothing, so its sentence
    /// cannot parse; unlike a missing lexeme, no lexicon entry is expected to fix it.
    pub fn unseedable_tokens(&self, text: &str, lemmatizer: &dyn Lemmatizer) -> Vec<String> {
        let tokens = self.tokenize(text);
        tokens
            .iter()
            .enumerate()
            .filter(|(i, t)| {
                !t.is_word()
                    && !t.is_comma()
                    && !seeds_itself(t)
                    && !self.has_token(t.surface(), lemmatizer)
                    && !self.in_a_multiword(&tokens, *i, lemmatizer)
            })
            .map(|(_, t)| t.surface().to_string())
            .collect()
    }

    /// The word tokens of `text` with no lexical entry ([`Self::has_token`]) and in no multiword
    /// entry ([`Self::in_a_multiword`]), in order — the **missing-lexeme** signal, and the one
    /// definition of it, which the encoding harnesses read. A comma, a numeral or a
    /// [`NonProse`](super::preprocess::TokenKind::NonProse) token is not a word, so it is never missing
    /// ([`Self::unseedable_tokens`] reports the last two).
    pub fn unknown_words(&self, text: &str, lemmatizer: &dyn Lemmatizer) -> Vec<String> {
        let tokens = self.tokenize(text);
        tokens
            .iter()
            .enumerate()
            .filter(|(i, t)| {
                t.is_word()
                    && !self.has_token(t.surface(), lemmatizer)
                    && !self.in_a_multiword(&tokens, *i, lemmatizer)
            })
            .map(|(_, t)| t.surface().to_string())
            .collect()
    }

    /// The per-sentence **contextual sense ranking** (GH #28): for each content-word span with
    /// more candidate senses than the cap (the only words the cap actually truncates), ask the
    /// (untrusted) [`SenseRanker`] to reorder its senses by contextual plausibility, and fold the
    /// result into a flat `sense → rank` map the seed cap then sorts by. Returns `None` — i.e. the
    /// plain static `sense_rank` cap — when no ranker or no cap is configured, when the sentence
    /// has no over-cap polysemous word, or when the ranker reply is malformed (it only reorders a
    /// beam; a bad reply degrades to the static order, never a missed parse).
    ///
    /// Run ONCE per parse (before the widen loop), against the *initial* cap: widening only raises
    /// the cap (fewer words need ranking), so a map computed at the initial cap stays valid — its
    /// extra entries simply go unused. The ranker reasons over each sense's `core:description`
    /// gloss, resolved from the entry's `sem` entity.
    fn contextual_sense_ranks(
        &self,
        text: &str,
        lemmatizer: &dyn Lemmatizer,
        scope: Option<&[Iri]>,
    ) -> Option<BTreeMap<String, u32>> {
        let ranker = self.config.sense_ranker.as_deref()?;
        let cap = self.config.sense_cap?; // ranking only matters when the cap can drop senses
        let tokens = self.tokenize(text);
        let n = tokens.len();
        if n == 0 {
            return None;
        }
        let span_limit = self.lex.span_limit(n);

        // Gather, per over-cap span, its pooled candidate senses (deduped by sense key), and for a
        // part of a written word, that word (`WordSenses::within`).
        let mut surfaces: Vec<String> = Vec::new();
        let mut withins: Vec<Option<String>> = Vec::new();
        let mut cands: Vec<Vec<SenseCandidate>> = Vec::new();
        for i in 0..n {
            let last = (i + span_limit).min(n);
            for j in i..last {
                if j > i && tokens[i..=j].iter().any(Token::is_code_literal) {
                    continue;
                }
                if i == j
                    && tokens[i].is_code_literal()
                    && self
                        .lex
                        .entries_for(&tokens[i].surface().trim().to_lowercase())
                        .iter()
                        .any(|e| match e.item.sem() {
                            Exp::EigonResource(r) => r.id().is_some_and(|iri| {
                                iri.as_str().starts_with("urn:eigenius:doc:lit_")
                            }),
                            Exp::Const(iri, _) => iri.as_str().starts_with("urn:eigenius:doc:lit_"),
                            _ => false,
                        })
                {
                    continue;
                }
                let surface = join_surfaces(&tokens[i..=j]);
                let mut senses: Vec<SenseCandidate> = Vec::new();
                let mut seen: BTreeSet<String> = BTreeSet::new();
                // CASE-SENSITIVE ACRONYM MATCH — the SAME filter `lookup_span` applies, and it has to
                // be here too or the ranker is asked about senses that can never seed.
                //
                // This pass reaches `entries_for` DIRECTLY rather than through `lookup_span`, so
                // until now it saw the unfiltered candidate list: for a lowercase `cell` it offered
                // the ranker the CELP pseudogene alongside the ordinary noun. Two costs, and the
                // second is the one that matters. The wasted prompt line is cosmetic. But the ranker
                // returns an ELIMINATION signal — at the base cap the seeder takes no more senses
                // than the ranker kept — so an impossible sense competing for a top-`cap` slot can
                // displace a real one, and the displaced sense is then unavailable to the parse.
                //
                // Deliberately NOT measurable with the cap-only instrument: this whole function is
                // gated on `sense_ranker`, so cap-only never executes it. Its reach was measured
                // instead as rank-key misses against the tracked recording — see the commit.
                let surface_all_caps = seed::spelled_as_symbol(&surface);
                for (c, source) in self.candidate_lemmas(&surface, lemmatizer) {
                    for e in self.scoped(self.entries_through(&c, &source), scope) {
                        if !surface_all_caps && all_caps_symbol(&e.form) {
                            continue;
                        }
                        if let Some(c) = self.sense_candidate(&e) {
                            if seen.insert(c.sense.clone()) {
                                senses.push(c);
                            }
                        }
                    }
                }
                // Rank EVERY polysemous word — not only the ones the cap would truncate.
                //
                // The old trigger was `senses.len() > cap`, on the reasoning that ranking only
                // matters when the cap can drop something. That was true when the ranker could only
                // REORDER. Now it can ELIMINATE, and a word with exactly `cap` senses — one real,
                // one junk — was never shown to the model at all, so both seeded unfiltered. The
                // cost is a slightly longer prompt; the gain is that the junk filter reaches every
                // ambiguous word.
                let _ = cap;
                if senses.len() > 1 {
                    surfaces.push(surface);
                    withins.push(None);
                    cands.push(senses);
                }
            }
        }
        // The halves of a hyphenated token are words the seed reads (`seed::hyphen_word_halves`):
        // each half's senses seed a hyphen compound, so each is asked about, with the token it is
        // part of. Unasked, «Cas9-expressing» seeded every sense of `express`.
        for t in &tokens {
            if t.is_code_literal() {
                continue;
            }
            let whole = t.surface().trim();
            for half in seed::hyphen_word_halves(whole) {
                let mut senses: Vec<SenseCandidate> = Vec::new();
                let mut seen: BTreeSet<String> = BTreeSet::new();
                for e in self.half_candidates(half, scope) {
                    if let Some(c) = self.sense_candidate(&e) {
                        if seen.insert(c.sense.clone()) {
                            senses.push(c);
                        }
                    }
                }
                if senses.len() > 1 {
                    surfaces.push(half.to_string());
                    withins.push(Some(whole.to_string()));
                    cands.push(senses);
                }
            }
        }
        if cands.is_empty() {
            return None;
        }

        let words: Vec<WordSenses> = surfaces
            .iter()
            .zip(&withins)
            .zip(&cands)
            .map(|((s, w), c)| WordSenses {
                surface: s,
                within: w.as_deref(),
                candidates: c,
            })
            .collect();
        // `None` = the ranker did not answer (failure, or a replay miss). Degrade to the static
        // cap, exactly as a malformed reply does — and, crucially, the recorder writes nothing,
        // so the non-answer is not frozen into the draw (D69 §7e).
        let rankings = ranker.rank(text, &self.document_context(text), &words)?;
        if rankings.len() != words.len() {
            return None; // malformed reply ⇒ degrade to the static cap
        }
        // Flatten to `sense → rank`, the senses below the floor eliminated (absent). A sense shared
        // across overlapping spans keeps its best (min) contextual rank.
        let floor = self.config.sense_floor.unwrap_or(DEFAULT_SENSE_FLOOR);
        let mut map: BTreeMap<String, u32> = BTreeMap::new();
        for (ranking, word_cands) in rankings.iter().zip(&cands) {
            for (pos, ci) in ranking.kept(floor).enumerate() {
                if let Some(c) = word_cands.get(ci) {
                    map.entry(c.sense.clone())
                        .and_modify(|r| *r = (*r).min(pos as u32))
                        .or_insert(pos as u32);
                }
            }
        }
        Some(map)
    }

    /// What the ranker is shown for one entry: its sense label, the gloss it reasons over, and what
    /// the sense denotes. `None` for an entry with no sense of its own.
    ///
    /// The gloss the reranker reads. Priority:
    ///   1. the ENTRY's own `core:description` — the only place a function word
    ///      can say what it means (its `sem` is an inline λ-term, so it carries
    ///      no description of its own);
    ///   2. the `sem` entity's description (WordNet synsets, UMLS concepts);
    ///   3. the category, as a last resort.
    ///
    /// Before (1), a function word rendered as a BLANK LINE and the prompt asked
    /// the model to choose between `""` and a full NCI definition. It eliminated
    /// the determiner `each` and the focus particle `alone` — correctly, given
    /// that we told it nothing. A prompt we built badly, not a model failure.
    fn sense_candidate(&self, e: &LexEntry) -> Option<SenseCandidate> {
        let sense = e.sense.clone()?;
        let gloss = e
            .gloss
            .clone()
            .or_else(|| self.sem_gloss(e.item.sem()))
            .unwrap_or_else(|| {
                format!(
                    "grammatical (function-word) reading; category {}",
                    super::pretty_term(e.item.cat())
                )
            });
        Some(SenseCandidate {
            sense,
            gloss,
            sem: super::pretty_term(e.item.sem()),
        })
    }

    /// The surrounding sentences for `text` — `context_sentences` on each side, joined. Empty when the
    /// window is off (the default), no document was supplied, or `text` is not one of its sentences.
    fn document_context(&self, text: &str) -> String {
        if self.context_sentences == 0 {
            return String::new(); // window off (default) — rank in isolation
        }
        let Some(doc) = self.document.as_ref() else {
            return String::new();
        };
        let t = text.trim();
        let Some(i) = doc.iter().position(|s| s.trim() == t) else {
            return String::new();
        };
        let lo = i.saturating_sub(self.context_sentences);
        let hi = (i + self.context_sentences + 1).min(doc.len());
        doc[lo..hi]
            .iter()
            .map(|s| s.trim())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The `core:description` gloss the reranker reasons over for a leaf item's sense: the description
    /// of the FIRST chain entity found in a pre-order walk of `sem` that carries one.
    ///
    /// A bare noun / UMLS sem is an `EigonClass` at the ROOT — resolved directly, as before. A gradable
    /// adjective's sem is `λx. gt(deg_X(x), std_X)`, whose sense gloss is carried on the NESTED `deg_X`
    /// axiom — "the sense's semantic anchor" (`crates/eigenius-wordnet/src/convert.rs`, D63 §6a index
    /// c), likewise a verb's synset gloss on its verb axiom — so the walk must descend the `Lam`/`App`
    /// to reach it. Before this, only the root was checked, so every gradable adjective (and any sense
    /// whose concept is nested) rendered to the reranker as the bare-category fallback
    /// ("grammatical (function-word) reading; category …"), which read as a function word to omit and
    /// lost to any described UMLS concept competing for the surface. Grammar operators (`gt`, `And`,
    /// `kind_of`, the determiner λ-terms) carry no `core:description`, so the first hit is always the
    /// sense anchor. `None` (→ the category fallback) when nothing in the term is described — a genuine
    /// closed-class λ-term.
    fn sem_gloss(&self, sem: &Exp) -> Option<String> {
        match sem {
            Exp::EigonResource(r) => {
                if let Some(d) = read_description(r) {
                    return Some(d);
                }
            }
            Exp::EigonClass(i) | Exp::EigonAxiom(i) => {
                if let Some(r) = self.grammar.layer.resolve(i) {
                    if let Some(d) = read_description(r.as_ref()) {
                        return Some(d);
                    }
                }
            }
            _ => {}
        }
        Self::sem_subterms(sem)
            .into_iter()
            .find_map(|child| self.sem_gloss(child))
    }

    /// The immediate sub-expressions a gloss walk ([`Self::sem_gloss`]) descends into — the
    /// lambda-calculus core plus inductive-ctor args, which is every shape a lexical sem takes
    /// (`Lam`/`App` for adjectives and verbs, pairs/projections, annotations, `compound_kind`-style
    /// ctors). Variants that never wrap a described concept in a lexical sem (literals, sorts,
    /// data/case, codata) yield none; a missed variant only stops the walk there (→ the category
    /// fallback), never a wrong gloss.
    pub(super) fn sem_subterms(e: &Exp) -> Vec<&Exp> {
        match e {
            Exp::Lam(_, b) | Exp::Con(_, b) | Exp::Fst(b) | Exp::Snd(b) => vec![b.as_ref()],
            Exp::App(a, b) | Exp::Arrow(a, b) | Exp::Times(a, b) | Exp::Pair(a, b) => {
                vec![a.as_ref(), b.as_ref()]
            }
            Exp::Pi(_, a, b) | Exp::Sig(_, a, b) => vec![a.as_ref(), b.as_ref()],
            Exp::Ann(a, b) => vec![a.as_ref(), b.as_ref()],
            Exp::InductiveCtor(_, _, args) => args.iter().collect(),
            _ => Vec::new(),
        }
    }
}

/// IRI of the referent-hole placeholder constant (`axiom lexicon:anaphor : lexicon:Entity`):
/// a pronoun entry stores this, and the lookup bridge freshens it into a per-occurrence free
/// variable at parse time (D64 open-parse carrier).
/// IRI of the universal entity class — the type of a (Slice-1) referent hole.
const ENTITY_IRI: &str = "urn:eigenius:lexicon:Entity";

// The bare-plural/mass **deferred-quantifier** machinery — the determiner sems (`quant_apply`,
// `deferred_quant_subj_sem`, `deferred_quant_obj_sem`), the `$quanthole$` sentinel + `freshen_quant`,
// `quant_hole_type`/`quant_hole_base`, the per-span registration, and the `HoleKind::Quantification`
// variant — was RETIRED with the D63 kind-predication reshape (Phase B, 2026-07-04). Bare mass AND bare
// plural now commit to the closed kind-predication `kind_of(t)` (`LexicalIndex::kind_raised_nps`), so no
// quantification hole is ever produced; the full-UMLS re-measure confirmed OPEN=0 (§7.2), which
// justified removing it rather than leaving it inert. The `EntityRef` referent hole (pronouns/possessors
// → D64, `freshen_anaphor`) is unrelated and stays.

// `kind_subj_sem` / `kind_obj_sem` (the Phase-A committed determiner sems) were folded into
// [`LexicalIndex::kind_raised_nps`] (D63 reshape §7.4): the raised subject/object sems are now built
// there directly, with `kind_of(t)` pre-substituted, so the kind shift never routes through `apply`'s
// `DetRefine` witness-projection (which mis-fired `Fst(kind_of(Σ))` on refined/compound nouns).

/// Whether `s` is an **ALL-CAPS symbol** — at least one cased character, and none of them lowercase
/// (`CELL`, `DNA`, `MSH2`, `BILE SALT-DEPENDENT LIPASE`; not `cell`, `RecQ`, `cAMP`, `Microsatellite
/// Instability`, `2026`).
///
/// This is the discriminator for CASE-SENSITIVE ACRONYM MATCHING (the refinement
/// [`super::lexicon::LexicalIndex`] documents as deferred from v1). The lexical index is keyed on
/// LOWERCASED forms and must stay that way — sentence-initial `Cell lines…` has to reach the lemma
/// `cell` — but that fold also makes an all-caps nomenclature symbol reachable from the lowercase
/// common noun it happens to spell. So the rule is applied at the point of use and is DELIBERATELY
/// ASYMMETRIC ([`Parser::lookup_span`]):
///
/// - an all-caps ENTRY (`CELL`) is reachable only from an all-caps OBSERVED token;
/// - a non-all-caps entry (`cell`, `RecQ`, `Microsatellite Instability`) is reachable from any
///   casing, exactly as before.
///
/// The asymmetry is the whole design. Making the match symmetric (exact case both ways) breaks
/// sentence-initial capitalisation, and keying on "contains an uppercase" instead of "is all-caps"
/// would stop Title-case terminology — `Microsatellite Instability`, `Werner Syndrome` — from
/// matching the lowercase prose that actually mentions it. All-caps is the narrowest predicate that
/// separates a nomenclature SYMBOL from a name.
///
/// Measured over MRCONSO 2026AA: 178,664 distinct all-caps English atoms, of which **4,319**
/// lowercase onto a WordNet common-noun lemma. 24 of those surfaces occur on the WRN reference page,
/// and every one except `DNA`/`RNA` occurs there ONLY in lowercase — so the rule removes the
/// spurious symbol sense without costing a single real symbol mention on that page.
///
/// What this gives up: a document writing a human gene symbol in lowercase (`wrn`) no longer reaches
/// it. That is the same tradeoff already accepted for `as`=arsenic — the document glossary is the
/// recovery path — and lowercase is not the convention for human gene symbols.
pub fn all_caps_symbol(s: &str) -> bool {
    let mut saw_upper = false;
    for c in s.chars() {
        if c.is_lowercase() {
            return false;
        }
        saw_upper |= c.is_uppercase();
    }
    saw_upper
}

/// How a surface reaches a candidate lemma ([`Parser::candidate_lemmas`]). A lemma keeps the part
/// of speech it was reduced under: `plotted` is a form of the verb `plot` and of no noun.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct LemmaSource {
    /// The surface SPELLS the lemma — itself, its American spelling, or its hyphen-as-space form.
    /// Uninflected: every entry of the lemma is a reading, and a noun is singular.
    pub(super) spelled: bool,
    /// The parts of speech under which morphology reduced the surface to the lemma. Where the
    /// surface does not spell it, only an open-class entry of one of these is a reading, and a noun
    /// among them is plural.
    pub(super) reduced: BTreeSet<Pos>,
    /// Morphology reached the lemma by detaching a final `-s` from a spelling of the surface — the
    /// noun plural's, or the verb's third person singular ([`Lemmatizer::regular_plural_stem`]).
    pub(super) s_detached: bool,
    /// The surface as written, where its letter case is spelling ([`written_in_mixed_case`]): an
    /// entry is a reading of it only if its form spells each mixed-case word of the surface, case
    /// included ([`spells_as_written`]). The other words match as any word does: «cDNA libraries»
    /// reaches the entry «cDNA library», and «mRNA sequencing» the entry «mRNA Sequencing».
    pub(super) written: Option<String>,
}

/// A hyphenated word written with spaces (`fold-changes` → `fold changes`). `None` unless every
/// hyphen joins two parts: in `-0.5` the hyphen is a minus sign, and `0.5` is another word.
fn space_spelling(lower: &str) -> Option<String> {
    (lower.contains('-') && lower.split('-').all(|part| !part.trim().is_empty()))
        .then(|| lower.replace('-', " "))
}

/// One spelling of a surface and the lemmas morphology reduces it to: the spelling itself
/// ([`LemmaSource::spelled`]), the [`Lemmatizer`]'s lemmas in each part of speech, and the regular
/// plural's stem.
///
/// The stem is the **domain-plural fallback** (D63 §5.1, [`Lemmatizer::regular_plural_stem`]): a
/// DOMAIN-lexicon plural the (validated) lemmatizer can't reduce (`biomarkers` — `biomarker` ∉
/// WordNet) gets its crude singular stem here, so a real entry for that singular is offered a PLURAL
/// reading (stem ≠ surface ⇒ pl in [`Parser::lookup_span`]) and takes the bare-plural kind shift.
/// `None` under a no-morphology lemmatizer, so `Identity`-based demo parses are unaffected. The `-s`
/// detachment is the noun plural and the verb's third person singular alike (`immunoblots`, a verb
/// WordNet lacks, reaches its verb only through this stem).
fn spelling_lemmas(spelling: &str, lemmatizer: &dyn Lemmatizer) -> BTreeMap<String, LemmaSource> {
    let mut out: BTreeMap<String, LemmaSource> = BTreeMap::new();
    out.entry(spelling.trim().to_lowercase())
        .or_default()
        .spelled = true;
    for pos in [Pos::Noun, Pos::Verb, Pos::Adj, Pos::Adv] {
        for lemma in lemmatizer.lemmas(spelling, pos) {
            out.entry(lemma.trim().to_lowercase())
                .or_default()
                .reduced
                .insert(pos);
        }
    }
    if let Some(stem) = lemmatizer.regular_plural_stem(spelling) {
        let source = out.entry(stem.trim().to_lowercase()).or_default();
        source.reduced.extend([Pos::Noun, Pos::Verb]);
        source.s_detached = true;
    }
    out
}

/// Whether `surface` has a capital right after a small letter (`EnVision`, `edgeR`, `HeLa`, `mRNA`).
/// No English word is written so, so the case is the word's spelling, not its position: `EnVision`
/// (a plate reader) is not the verb `envision`, `edgeR` (an R package) not an `edger`, `HeLa` not
/// the goddess `Hela`. Such a surface reaches only entries spelled as it is ([`LemmaSource::written`]);
/// one with none is unknown, and the document glossary names it. A capital opening a word, or a word
/// in capitals throughout, says nothing about the word.
pub(super) fn written_in_mixed_case(surface: &str) -> bool {
    surface
        .chars()
        .zip(surface.chars().skip(1))
        .any(|(a, b)| a.is_lowercase() && b.is_uppercase())
}

/// The words of a surface or a form, split at spaces and hyphens: «CellTiter-Glo» is two.
fn words_of(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| c.is_whitespace() || c == '-')
        .filter(|w| !w.is_empty())
}

/// Whether the form word `f` spells the written word `w`, letter case included: the same word, or
/// `w` its plural («shRNAs» of «shRNA»).
///
/// Word by word, because the case is spelling only in the mixed-case word. Comparing the whole
/// written span with the form lost every multiword entry whose OTHER words differ — by inflection
/// («cDNA libraries» is no prefix of «cDNA library») or by the source's capitals («mRNA Sequencing»
/// in UMLS) — and with them the recorded readings of «Duplicate cDNA libraries were sequenced on an
/// Illumina NextSeq 500 instrument at DFCI.» and «The mRNA sequencing experiment was performed once
/// with two biological replicates.».
fn spells_as_written(w: &str, f: &str) -> bool {
    w.strip_prefix(f)
        .is_some_and(|rest| matches!(rest, "" | "s" | "es"))
}

/// Systematic British-to-American orthographic suffix normalization (`-ise` → `-ize`,
/// `-isation` → `-ization`, `-lled`/`-lling` → `-led`/`-ling`, `-logue` → `-log`).
pub(super) fn british_to_american(s_lc: &str) -> Option<String> {
    for (brit, amer) in [
        ("isations", "izations"),
        ("isation", "ization"),
        ("ising", "izing"),
        ("ised", "ized"),
        ("ises", "izes"),
        ("ise", "ize"),
        ("lling", "ling"),
        ("lled", "led"),
        ("logues", "logs"),
        ("logue", "log"),
    ] {
        if let Some(stem) = s_lc.strip_suffix(brit) {
            if stem.len() >= 3 {
                return Some(format!("{stem}{amer}"));
            }
        }
    }
    None
}

/// For one word's entries `all`, the senses a targeted recovery promotes ([`Parser::recovery_ranks`]):
/// for every category frame the sense cap removed, the word's highest-ranked sense of that frame —
/// one the ranker kept if there is one, otherwise every sense of the frame.
fn promote_lost_frames(
    all: &[crate::dcg::lexicon::LexEntry],
    ranks: &BTreeMap<String, u32>,
    cap: usize,
    promote: &mut BTreeSet<String>,
) {
    if all.len() < 2 {
        return;
    }
    let full: BTreeSet<String> = all.iter().map(|e| seed::cat_frame(e.item.cat())).collect();
    let mut kept = all.to_vec();
    seed::apply_sense_cap(&mut kept, Some(ranks), cap);
    let survived: BTreeSet<String> = kept.iter().map(|e| seed::cat_frame(e.item.cat())).collect();
    // The highest-RANKED entry of each shape the cut removed. Sorting by the cap's own key
    // means "highest-ranked" is exactly what the cap would have taken next.
    let mut by_rank = all.to_vec();
    by_rank.sort_by_key(|e| seed::sense_cap_key(e, Some(ranks)));
    for shape in full.difference(&survived) {
        let of_shape = |e: &&crate::dcg::lexicon::LexEntry| seed::cat_frame(e.item.cat()) == *shape;
        // Prefer a sense the ranker KEPT for this shape — its judgment, merely unreachable
        // past the cap (the «screens» case: C0220908 ranked 4th, cap 2).
        let ranked_pick = by_rank
            .iter()
            .filter(of_shape)
            .find(|e| e.sense.as_deref().is_some_and(|s| ranks.contains_key(s)))
            .and_then(|e| e.sense.clone());
        if let Some(sense) = ranked_pick {
            promote.insert(sense);
            continue;
        }
        // Otherwise the ranker eliminated EVERY sense of this shape — the «silencing» case,
        // where it kept two verb senses and dropped all the nominals. Nothing of its
        // judgment survives to promote, so restore the word's senses of the missing shape
        // and let the cap (and, if the parse still fails, the widen ladder) choose among
        // them. This is the only branch that overrides an elimination, and it fires only
        // when that elimination made the word unable to fill any slot it could fill.
        promote.extend(
            by_rank
                .iter()
                .filter(of_shape)
                .filter_map(|e| e.sense.clone()),
        );
    }
}

#[cfg(test)]
mod all_caps_symbol_tests {
    use super::all_caps_symbol;

    /// The predicate separates a nomenclature SYMBOL from a name and from ordinary prose.
    #[test]
    fn flags_symbols_and_spares_names() {
        // Symbols — reachable only from an all-caps token once the filter is on.
        for s in [
            "CELL",
            "DNA",
            "RNA",
            "MSI",
            "WRN",
            "MSH2",
            "A",
            "BILE SALT-DEPENDENT LIPASE",
        ] {
            assert!(all_caps_symbol(s), "{s} is an all-caps symbol");
        }
        // NOT symbols. `RecQ`/`cAMP` are mixed-case gene forms and `Microsatellite Instability` is
        // Title-case terminology: keying on "contains an uppercase" instead of "is all-caps" would
        // stop all three from matching the lowercase prose that mentions them.
        for s in [
            "cell",
            "RecQ",
            "cAMP",
            "Microsatellite Instability",
            "Werner Syndrome",
            "microsatellite-stable",
        ] {
            assert!(!all_caps_symbol(s), "{s} must NOT be treated as a symbol");
        }
        // No cased character at all ⇒ not a symbol (never filters anything).
        for s in ["2026", "-", "", "4-1"] {
            assert!(!all_caps_symbol(s), "{s} has no cased character");
        }
    }

    /// **The asymmetry is the design.** A symmetric (exact-case) rule would break sentence-initial
    /// capitalisation, which is why v1 folded case in the first place. Encoded as the two directions
    /// the filter in [`Parser::lookup_span`] actually takes.
    #[test]
    fn asymmetry_keeps_sentence_initial_capitalisation_working() {
        // Observed token side: `Cell` (sentence-initial) is NOT all-caps, so the filter engages and
        // drops all-caps entries — while the lowercase lemma entry `cell`, which is what
        // `Cell lines were distinct.` must reach, is not all-caps and so survives.
        assert!(!all_caps_symbol("Cell"));
        assert!(!all_caps_symbol("cell"));
        // …and the symbol is still reachable when the document actually writes it as a symbol.
        assert!(all_caps_symbol("CELL"));
    }
}

fn iri(s: &str) -> Iri {
    Iri::parse(s).expect("valid lexicon iri")
}

#[cfg(test)]
mod tests {
    use super::seed::{dedup_same_concept, sense_cap_key};
    use super::{FormEntries, LexEntry};
    use crate::dcg::item::{Combinator, Cost, Item};
    use crate::nbe::term::Exp;
    use crate::ontology::Iri;
    use std::collections::BTreeMap;

    fn iri(s: &str) -> Exp {
        Exp::EigonClass(Iri::parse(s).unwrap())
    }

    /// One entry: its category, its denotation, and the sense label it came in under.
    fn entry(cat: Exp, sem: Exp, sense: &str) -> LexEntry {
        LexEntry {
            item: Item::from_parts(cat, sem, Combinator::Other, Cost::default()),
            in_lexicon: None,
            sense: Some(sense.to_string()),
            gloss: None,
            form: String::new(),
        }
    }

    /// A hyphen joining two words spells a space; a minus sign before a number does not, or
    /// `-0.5` would be looked up as `0.5`.
    #[test]
    fn only_a_joining_hyphen_spells_a_space() {
        use super::space_spelling;
        assert_eq!(
            space_spelling("fold-changes").as_deref(),
            Some("fold changes")
        );
        assert_eq!(space_spelling("g2-m-phase").as_deref(), Some("g2 m phase"));
        assert_eq!(space_spelling("-0.5"), None);
        assert_eq!(space_spelling("-1"), None);
        assert_eq!(space_spelling("pre-"), None);
        assert_eq!(space_spelling("changes"), None);
    }

    /// `cat_frame` must separate a verb that wants an OBJECT from one that wants a THAT-CLAUSE.
    /// `cat_shape` cannot: both are `fwd`, which is why targeted recovery was blind to «suggest»
    /// losing its only clausal sense and three units fell to Pass 2 (D69 §7k).
    #[test]
    fn cat_frame_separates_frames_that_cat_shape_conflates() {
        use crate::dcg::parse::seed::{cat_frame, cat_shape};
        use crate::nbe::term::{InductiveDecl, Name};
        use std::sync::Arc;

        fn decl(local: &str) -> Arc<InductiveDecl> {
            Arc::new(InductiveDecl {
                uparams: Vec::new(),
                iri: Iri::parse(&format!("urn:eigenius:lexicon:{local}")).unwrap(),
                name: Name::from(local),
                params: Vec::new(),
                indices: Vec::new(),
                sort: Exp::sort(0),
                ctors: Vec::new(),
            })
        }
        let ctor = |local: &str, args: Vec<Exp>| {
            Exp::InductiveCtor(decl(local).iri.clone(), Name::from(local), args)
        };
        let m = ctor("m_all", vec![]);
        let vp = ctor(
            "bwd",
            vec![m.clone(), ctor("cat_s", vec![]), ctor("cat_np", vec![])],
        );
        // `suggest a thing` vs `suggest that S` — same head, different argument.
        let transitive = ctor("fwd", vec![m.clone(), vp.clone(), ctor("cat_np", vec![])]);
        let clausal = ctor("fwd", vec![m.clone(), vp.clone(), ctor("cat_cp", vec![])]);

        assert_eq!(
            cat_shape(&transitive),
            cat_shape(&clausal),
            "the blind spot"
        );
        assert_eq!(cat_frame(&transitive), "fwd/cat_np");
        assert_eq!(cat_frame(&clausal), "fwd/cat_cp");
        assert_ne!(
            cat_frame(&transitive),
            cat_frame(&clausal),
            "losing the clausal frame must be visible to recovery_ranks"
        );
        // A non-slash category is unchanged, so nothing that is not a functor moves.
        let noun = ctor("cat_n", vec![]);
        assert_eq!(cat_frame(&noun), cat_shape(&noun));

        // The NUMBER index must NOT split a frame. A mass and a count entry of the same concept are
        // ONE frame, so `recovery_ranks` can never see "the mass variant is missing" and resurrect a
        // ranker-eliminated sense to supply it — which would substitute a different CONCEPT to fix a
        // countability gap (D70 §1c: C4522088 «Mismatch Repair Deficiency» → C0265325 «Turcot
        // syndrome»). Bare-standing capability belongs to countability assignment, not sense recovery.
        let count = ctor(
            "cat_n",
            vec![ctor("C4522088", vec![]), ctor("num_any", vec![])],
        );
        let mass = ctor(
            "cat_n",
            vec![ctor("C4522088", vec![]), ctor("mass", vec![])],
        );
        assert_eq!(
            cat_frame(&count),
            cat_frame(&mass),
            "a number index must not make the mass entry look like a lost frame"
        );
    }

    /// The trace's whole purpose is answering "was the ranking in force?", so that predicate is
    /// pinned rather than left to the reader of a `#[derive(Debug)]` dump. `StaticFallback` says NO:
    /// Pass 2 discards the ranking for every word, so a reading from there is not evidence about the
    /// ranker — the distinction the 2026-08-14 WRN / MMR anomalies turned on.
    #[test]
    fn only_the_ranked_passes_count_as_the_ranking_being_in_force() {
        use super::{WidenPass, WidenTrace};
        let with = |pass| WidenTrace {
            pass,
            ..Default::default()
        };
        assert!(with(WidenPass::Ranked).ranking_survived());
        assert!(with(WidenPass::TargetedRecovery).ranking_survived());
        assert!(
            !with(WidenPass::StaticFallback).ranking_survived(),
            "Pass 2 drops the ranking — its readings are not the ranker's choice"
        );
        assert!(!with(WidenPass::Exhausted).ranking_survived());
    }

    /// `is_base_rung` must mean "ranked order, first attempt" — the silent case. A widened parse and a
    /// fallback parse both have to be visible, or the instrument reports nothing where it matters.
    #[test]
    fn the_base_rung_is_the_first_attempt_under_the_ranking() {
        use super::{WidenPass, WidenTrace};
        assert!(WidenTrace {
            pass: WidenPass::Ranked,
            attempts: 1,
            cap: Some(2),
            beam: Some(64),
            recovery_promoted: None,
        }
        .is_base_rung());
        assert!(
            !WidenTrace {
                pass: WidenPass::Ranked,
                attempts: 2,
                cap: Some(4),
                beam: Some(64),
                recovery_promoted: None,
            }
            .is_base_rung(),
            "a widened parse is not the base rung"
        );
        assert!(
            !WidenTrace {
                pass: WidenPass::StaticFallback,
                attempts: 1,
                cap: Some(2),
                beam: Some(64),
                recovery_promoted: Some(3),
            }
            .is_base_rung(),
            "a fallback parse is never the base rung, however few attempts it took"
        );
    }

    /// The reranker's ranking OMITS a sense ⇒ it is eliminated ⇒ the cap must NOT backfill from it.
    ///
    /// The real failure this pins (WRN page, 2026-07-11): the word `of` had 6 candidate senses. The
    /// model correctly ranked the closed-class preposition #0 and omitted the rest — but the ranking
    /// was "completed" by re-appending them, and `SENSE_CAP = 2`, obliged to take TWO, seeded
    /// `umls:C1879775` = **BRIP1 wt Allele**. A gene, as a reading of "of".
    #[test]
    fn an_omitted_sense_is_eliminated_and_the_cap_does_not_backfill() {
        let cat = iri("urn:eigenius:lexicon:cat_np");
        let mut e: FormEntries = vec![
            entry(cat.clone(), iri("urn:eigenius:lexicon:of"), "of"), // the closed-class preposition
            entry(
                cat.clone(),
                iri("urn:eigenius:umlscui:C1879775"),
                "umls:C1879775",
            ), // BRIP1!
            entry(
                cat.clone(),
                iri("urn:eigenius:umlscui:C0919490"),
                "umls:C0919490",
            ), // SPI1 gene
        ];
        // The ranker kept ONE sense and omitted the other two — they are absent from the map.
        let ranks: BTreeMap<String, u32> = [("of".to_string(), 0u32)].into_iter().collect();

        // Sorting alone puts the eliminated senses last (sense_cap_key keys on `ctx.is_none()`)…
        e.sort_by_key(|x| sense_cap_key(x, Some(&ranks)));
        assert_eq!(
            e[0].sense.as_deref(),
            Some("of"),
            "the ranked sense sorts first"
        );

        // …and the cut is what stops a cap of 2 from taking the gene anyway.
        let ranked = e
            .iter()
            .filter(|x| x.sense.as_deref().is_some_and(|s| ranks.contains_key(s)))
            .count();
        assert_eq!(ranked, 1, "the ranker kept exactly one sense");
        let cap = 2usize;
        assert_eq!(
            cap.min(ranked.max(1)),
            1,
            "effective cap is 1, not 2 — no backfill"
        );
    }

    #[test]
    fn dedup_collapses_entries_that_denote_the_same_concept() {
        // The shape the WordNet/UMLS alignment produces: two entries, one per lexicon, made to
        // denote ONE class — identical (cat, sem), differing only in the sense label they arrived
        // with. They must collapse to a single seed, so the pair consumes ONE cap slot, not two.
        let cat = iri("urn:eigenius:lexicon:cat_np");
        let concept = iri("urn:eigenius:wn:n00024720"); // `state`, the canonical class
        let mut e: FormEntries = vec![
            entry(cat.clone(), concept.clone(), "wn:state.n.00024720"),
            entry(cat.clone(), concept.clone(), "umls:C1442792"), // redefined to the same class
        ];
        dedup_same_concept(&mut e);
        assert_eq!(e.len(), 1, "one concept ⇒ one seed ⇒ one cap slot");
        // Seed order is preserved: the FIRST occurrence survives, so the cap's ranking is unaffected.
        assert_eq!(e[0].sense.as_deref(), Some("wn:state.n.00024720"));
    }

    #[test]
    fn dedup_never_drops_a_distinct_reading() {
        // The half that must not break. Being an EQUALITY on (cat, sem), the dedup can only remove
        // an exact duplicate — never a real alternative.
        let np = iri("urn:eigenius:lexicon:cat_np");
        let n = iri("urn:eigenius:lexicon:cat_n");
        let a = iri("urn:eigenius:wn:n00024720");
        let b = iri("urn:eigenius:wn:n05696199");
        let mut e: FormEntries = vec![
            entry(np.clone(), a.clone(), "s1"),
            entry(n.clone(), a.clone(), "s2"), // SAME concept, DIFFERENT category (e.g. mass vs count)
            entry(np.clone(), b.clone(), "s3"), // SAME category, DIFFERENT concept
        ];
        dedup_same_concept(&mut e);
        assert_eq!(
            e.len(),
            3,
            "different cat, or different sem, is a distinct reading — keep it"
        );
    }

    #[test]
    fn dedup_is_inert_on_todays_lexicon() {
        // Before alignment, WordNet and UMLS mint DIFFERENT classes for the same meaning — so
        // (cat, sem) differs and nothing collapses. This is why the dedup can land on its own and be
        // verified as a no-op against the reference measurement, ahead of the alignment layer.
        let cat = iri("urn:eigenius:lexicon:cat_np");
        let mut e: FormEntries = vec![
            entry(
                cat.clone(),
                iri("urn:eigenius:wn:n00024720"),
                "wn:state.n.00024720",
            ),
            entry(
                cat.clone(),
                iri("urn:eigenius:umlscui:C1442792"),
                "umls:C1442792",
            ),
        ];
        dedup_same_concept(&mut e);
        assert_eq!(
            e.len(),
            2,
            "un-aligned lexica: two classes, two seeds — nothing collapses"
        );
    }
}
