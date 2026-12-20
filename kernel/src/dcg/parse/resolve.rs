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
//! **Open-parse resolution** (D64): binding the referent HOLES an open parse carries — a pronoun or
//! possessor left a fresh free variable at seed time — to concrete antecedents, and closing the parse.
//!
//! The parser's job ends at a felicitous but HOLE-BEARING term ([`OpenParse`], produced by the felicity
//! gate); this is the stage that hands those holes to a [`Proposer`] (the untrusted LLM resolver lives
//! in `super::super::resolver_llm`), substitutes the accepted bindings, and re-checks. The kernel stays
//! the oracle: a proposal is only ever *offered*, and a binding that does not type-check is rejected.

use super::*;

use crate::dcg::pretty::pretty_term;
use crate::dcg::reading_ranker::{
    first_collision, DocumentContext, PriorSelection, ReadingCandidate, ReadingRanker, SenseAt,
};
use crate::dcg::skeleton::skeleton_of;
use crate::dcg::verbalize::{
    concept_notes, predication, resource_label, structure_links, unit_sense_names, verbalize, Vb,
};
use crate::ontology::Resource;

/// Cap on FULL re-gates ([`Parser::resolve_open`] calls) per [`Parser::resolve_with`] search —
/// the kernel's self-protection against an over-proposing (untrusted) proposer: per-hole vetoes
/// prune linearly before the search, but a multi-hole parse whose whole-term re-gate keeps
/// failing would otherwise walk the full assignment cross-product at one term-sized
/// eval+check each. Exhaustion fails CLOSED (the parse stays open). 64 mirrors the chart's
/// cell-beam scale: the winner is expected within the first few ranked assignments.
const MAX_REGATE_ATTEMPTS: usize = 64;
/// Cap on the readings resolution adds to a sentence's pool ([`ReadingPool::add_resolved`]). A
/// resolution that repeats a pooled reading, closed or resolved, adds none and does not count.
/// The discourse harvest reads at most this many of an unselected pool's readings, or of the open
/// parses of a sentence left open.
const MAX_RESOLVED_OPEN_PER_SENTENCE: usize = 64;

/// A sentence's readings, closed ∪ resolved-open, one per proposition modulo αη-conversion: two
/// open parses resolving to the same closed proposition (or an η-expanded `λG#0. f(G#0)` beside
/// `f`) are ONE reading, the η-normal term kept when both appear. `audits` is index-aligned with
/// `items`: closed readings have none; resolved-open readings carry their bindings to emission
/// when chosen.
#[derive(Default)]
struct ReadingPool {
    items: Vec<Item>,
    audits: Vec<Option<ResolutionOutcome>>,
    seen: BTreeMap<String, usize>,
}

impl ReadingPool {
    /// Pools `item`; true iff the pool did not hold its reading.
    fn push(&mut self, item: Item, audit: Option<ResolutionOutcome>) -> bool {
        let key = alpha_eta_key(item.sem());
        let is_eta_normal = alpha_key(item.sem()) == key;
        match self.seen.get(&key).copied() {
            None => {
                self.seen.insert(key, self.items.len());
                self.items.push(item);
                self.audits.push(audit);
                true
            }
            Some(idx) => {
                if is_eta_normal && alpha_key(self.items[idx].sem()) != key {
                    self.items[idx] = item;
                    self.audits[idx] = audit;
                }
                false
            }
        }
    }

    /// Pools resolved readings until [`MAX_RESOLVED_OPEN_PER_SENTENCE`] of them are new. `resolved`
    /// is pulled lazily: the open parses after that are never resolved.
    fn add_resolved(&mut self, resolved: impl IntoIterator<Item = (Item, ResolutionOutcome)>) {
        let mut resolved = resolved.into_iter();
        let mut added = 0usize;
        while added < MAX_RESOLVED_OPEN_PER_SENTENCE {
            let Some((item, res)) = resolved.next() else {
                break;
            };
            added += usize::from(self.push(item, Some(res)));
        }
    }
}

impl Parser {
    /// Resolve an [`OpenParse`] by substituting each hole with a proposed antecedent and
    /// **re-gating** through the kernel (D64 §4 — the trusted half of anaphora resolution; the
    /// untrusted proposer only ever *suggests* antecedents). `bindings` maps a hole's
    /// [`HoleInfo::var`] to its antecedent term (e.g. `EigonResource`/`EigonClass` for a chain
    /// entity). Each hole is bound to the antecedent's *value* during evaluation, so the
    /// resulting normal form is **closed**; it is then checked to inhabit `⟦cat⟧`. Returns the
    /// resolved closed [`Item`] iff every hole is bound and the closed term type-checks — a
    /// type-mismatched antecedent (e.g. a `Gene` where the predicate needs a `CellLine`) makes
    /// the check fail and yields `None`, exactly the kernel veto that keeps the LLM from having
    /// the last word. A leftover (unbound) hole likewise fails closed.
    pub fn resolve_open(&self, open: &OpenParse, bindings: &[(String, Exp)]) -> Option<Item> {
        let antes: Vec<(String, Ante)> = bindings
            .iter()
            .map(|(v, e)| (v.clone(), Ante::One(e.clone())))
            .collect();
        self.resolve_open_ante(open, &antes)
    }

    /// The set-aware resolution core. The open sem is `λ(h₀:T₀)…(hₙ:Tₙ). body` (D64 — a
    /// parametric proposition); resolution is APPLICATION in binder order, then β-reduction and
    /// the closed re-gate. A SET binding (D68 §5) resolves DISTRIBUTIVELY: the whole
    /// application is built once per member and the results conjoin under `logic:And` — exactly
    /// the term the grammar builds for the spelled-out coordination. At most ONE set binding
    /// per parse (a second needs the pairwise-vs-product decision deferred with collective
    /// readings — fail closed). A hole with no binding ⇒ `None`; the re-gate (empty Γ) rejects
    /// an antecedent that itself still carries a free variable.
    fn resolve_open_ante(&self, open: &OpenParse, bindings: &[(String, Ante)]) -> Option<Item> {
        // Per-hole antecedents in BINDER order, each past the veto.
        //
        // **The hole-type veto, enforced HERE.** β-reduction ERASES the Π-binder's type
        // annotation, and after substitution the antecedent only meets the body's own argument
        // types (typically the wide `Entity` of a verb slot) — so the whole-term check below
        // cannot see a restrictor. Checking `antecedent : Tᵢ` before applying is what makes a
        // demonstrative's restrictor typing real ("these findings" resolves only to findings);
        // for a SET, every member is checked. Subsumption comes with it: the checker's
        // intensional resource-inhabits-class rule walks `Layer::is_subclass_of`, so
        // subclass-typed antecedents (and, via the D68 alignment, kind-classed claims) are
        // accepted. (Found by the slice-2 veto test: without this check, the Gene-for-CellLine
        // antecedent resolved — the veto did not exist.)
        let mut per_hole: Vec<&Ante> = Vec::with_capacity(open.holes.len());
        for hole in &open.holes {
            let ante = bindings
                .iter()
                .find(|(v, _)| *v == hole.var)
                .map(|(_, a)| a)?;
            if !self.hole_accepts_ante(hole, ante) {
                return None;
            }
            per_hole.push(ante);
        }
        self.resolve_open_ante_checked(open, &per_hole)
    }

    /// Re-gate `open` given per-hole antecedents that have ALREADY passed [`Self::hole_accepts_ante`].
    fn resolve_open_ante_checked(&self, open: &OpenParse, per_hole: &[&Ante]) -> Option<Item> {
        let set_count = per_hole
            .iter()
            .filter(|a| matches!(a, Ante::Each(_)))
            .count();
        if set_count > 1 {
            return None; // two set bindings ⇒ product-vs-pairwise ambiguity — fail closed
        }

        // One fully-applied normal form per set member (or exactly one when no set binds).
        let variants: Vec<Exp> = match per_hole.iter().position(|a| matches!(a, Ante::Each(_))) {
            None => vec![self.apply_holes(open, per_hole, None)?],
            Some(k) => {
                let Ante::Each(ms) = per_hole[k] else {
                    unreachable!()
                };
                ms.iter()
                    .map(|m| self.apply_holes(open, per_hole, Some((k, m))))
                    .collect::<Option<Vec<_>>>()?
            }
        };
        // Conjoin the variants (right-nested; `flatten_and_exp`-compatible either way). The
        // single-variant path never touches `logic:And` — identical to pre-set behavior.
        let nf = if variants.len() == 1 {
            variants.into_iter().next().expect("len==1")
        } else {
            let and = super::super::category::inductive_iri(
                &self.grammar.layer,
                "urn:eigenius:logic:And",
            )?;
            variants
                .into_iter()
                .rev()
                .reduce(|acc, v| Exp::const_applied(and.clone(), Vec::new(), vec![v, acc]))
                .expect("non-empty variants")
        };

        let expected = denote_cat(open.item.cat()).ok()?;
        let expected_val = eval_env(&expected, &Rho::Nil, &self.grammar.env()).ok()?;
        // Closed re-gate: empty Γ, so any leftover hole is an unbound variable ⇒ fail closed.
        let mut ctx = CheckCtx::with_layer(Rho::Nil, Vec::new(), Arc::clone(&self.grammar.layer));
        check(&mut ctx, &nf, &expected_val).ok()?;
        Some(open.item.with_sem(nf))
    }

    /// Apply every hole's antecedent in binder order and β-reduce to the normal form. `member`
    /// substitutes the given term at the set hole's position (`Ante::Each` holes have no single
    /// term of their own).
    fn apply_holes(
        &self,
        open: &OpenParse,
        per_hole: &[&Ante],
        member: Option<(usize, &Exp)>,
    ) -> Option<Exp> {
        let mut term = open.item.sem().clone();
        for hole in &open.holes {
            if peel_sig_base(&hole.ty).1 > 0 {
                term = strip_fst_of_var(&term, &hole.var);
            }
        }
        for (i, ante) in per_hole.iter().enumerate() {
            let arg = match (ante, member) {
                (Ante::One(e), _) => e,
                (Ante::Each(_), Some((k, m))) if i == k => m,
                (Ante::Each(_), _) => return None, // a set hole with no member selected
            };
            term = Exp::App(Arc::new(term), Arc::new(arg.clone()));
        }
        // `try_readback_val`, not `readback_val`. The antecedents come
        // from an untrusted Proposer, so applying them can leave a stuck application —
        // a resource in function position is the witnessed shape. `eval` already
        // reports that as `None` through `.ok()?`; readback has to match, or the same
        // candidate that eval would have rejected panics instead. This is the fix the
        // felicity gate already carries, on the other path that evaluates un-vetted
        // terms.
        let val = eval_env(&term, &Rho::Nil, &self.grammar.env()).ok()?;
        try_readback_val(0, &val).ok()
    }

    /// Resolve **every** hole of an [`OpenParse`] via an (untrusted) [`Proposer`], substituting
    /// and re-gating through the kernel (D64 §4, the resolve loop). Per hole, the in-scope
    /// `candidates` are FIRST filtered by the RESTRICTOR VETO ([`Self::hole_accepts`]) — the
    /// veto is a per-(hole, candidate) fact, so it runs LINEARLY here, never inside the
    /// assignment cross-product (an all-candidates proposer on a two-hole parse otherwise
    /// re-checks every pair; the first close-out run spent 50 min there) — and only the
    /// type-passing subset is PRESENTED to the proposer (plan §2.4: the LLM never wastes prompt
    /// tokens ranking candidates the kernel would veto; its indices refer to the presented
    /// list). The depth-first search over the proposer-ranked assignments then re-gates whole
    /// parses, first success wins, capped at [`MAX_REGATE_ATTEMPTS`] full re-gates — the kernel
    /// self-protects against an over-proposing proposer (the proposer is untrusted input;
    /// "bounded by its list lengths" is not a bound the kernel may rely on). **Fail-closed**
    /// everywhere: a hole with every candidate vetoed, a proposer that returns no ranking, and
    /// a search that exhausts its budget all yield `None` — no committed parse. The proposer
    /// never decides felicity; [`Self::resolve_open`] (the kernel) does.
    pub fn resolve_with(
        &self,
        open: &OpenParse,
        doc: &DocumentContext,
        candidates: &[Candidate],
        proposer: &dyn Proposer,
    ) -> Option<(Item, ResolutionOutcome)> {
        let _memo = ChainMemo::new();
        let mut doc_cache = ResolveCache::default();
        let mut sent_cache = BTreeMap::new();
        self.resolve_with_cached(
            open,
            doc,
            candidates,
            proposer,
            &mut doc_cache,
            &mut sent_cache,
        )
    }

    #[allow(clippy::type_complexity)]
    fn resolve_with_cached(
        &self,
        open: &OpenParse,
        doc: &DocumentContext,
        candidates: &[Candidate],
        proposer: &dyn Proposer,
        doc_cache: &mut ResolveCache,
        sent_cache: &mut BTreeMap<
            (String, String, Option<String>),
            Option<(Vec<(Candidate, Ante)>, Option<String>, Option<f64>)>,
        >,
    ) -> Option<(Item, ResolutionOutcome)> {
        let mut ranked: Vec<Vec<(Candidate, Ante)>> = Vec::with_capacity(open.holes.len());
        let mut audits: Vec<(Option<String>, Option<f64>)> = Vec::with_capacity(open.holes.len());
        for hole in &open.holes {
            let (base_ty, _) = peel_sig_base(&hole.ty);
            let ty_key = pretty_term(base_ty);
            let count_key = hole.count.as_ref().map(pretty_term);
            let sent_key = (hole.var.clone(), ty_key.clone(), count_key.clone());
            let entry = if let Some(cached) = sent_cache.get(&sent_key) {
                cached.clone()
            } else {
                // The type pre-filter: (candidate, antecedent) pairs the veto admits for THIS hole
                // (a set candidate passes iff every member does).
                let fits: Vec<(&Candidate, Ante)> = candidates
                    .iter()
                    .filter_map(|c| {
                        let c_key = c.key();
                        let ante = doc_cache
                            .antes
                            .entry(c_key.clone())
                            .or_insert_with(|| self.antecedent_ante(c))
                            .clone()?;
                        let veto_key = (ty_key.clone(), count_key.clone(), ante_veto_key(c));
                        let accepts = *doc_cache
                            .veto
                            .entry(veto_key)
                            .or_insert_with(|| self.hole_accepts_ante(hole, &ante));
                        accepts.then_some((c, ante))
                    })
                    .collect();
                let computed = if fits.is_empty() {
                    None
                } else {
                    let presented: Vec<Candidate> =
                        fits.iter().map(|(c, _)| (*c).clone()).collect();
                    let proposal = proposer.propose(&ProposeCtx {
                        doc,
                        hole,
                        candidates: &presented,
                    });
                    let antes: Vec<(Candidate, Ante)> = proposal
                        .ranked
                        .iter()
                        .filter_map(|&i| fits.get(i)) // out-of-range ⇒ ignored (untrusted input)
                        .map(|(c, a)| ((*c).clone(), a.clone()))
                        .collect();
                    if antes.is_empty() {
                        None
                    } else {
                        Some((antes, proposal.rationale, proposal.confidence))
                    }
                };
                sent_cache.insert(sent_key, computed.clone());
                computed
            };
            let (antes, rationale, confidence) = entry?;
            audits.push((rationale, confidence));
            ranked.push(antes);
        }
        let mut budget = MAX_REGATE_ATTEMPTS;
        let (item, chosen) = self.search_resolve(open, &ranked, &mut Vec::new(), &mut budget)?;
        // The audit: what the kernel ACCEPTED, per hole — the emission-side sibling of
        // `SelectionOutcome` (the §2.4 proposal record stores what was ASKED).
        let bindings = open
            .holes
            .iter()
            .zip(chosen)
            .zip(audits)
            .map(
                |((h, antecedent), (rationale, confidence))| ResolvedBinding {
                    hole: h.var.clone(),
                    antecedent,
                    rationale,
                    confidence,
                },
            )
            .collect();
        Some((item, ResolutionOutcome { bindings }))
    }

    /// Does `ante` inhabit the hole's declared type? The RESTRICTOR VETO as a standalone
    /// per-(hole, antecedent) fact — [`Self::resolve_open`] enforces the same check per binding
    /// (the soundness authority for direct callers); [`Self::resolve_with`] uses it to filter
    /// each hole's candidates BEFORE the assignment search.
    fn hole_accepts(&self, hole: &HoleInfo, ante: &Exp) -> bool {
        let (base_ty, _) = peel_sig_base(&hole.ty);
        let Ok(ty_val) = eval_env(base_ty, &Rho::Nil, &self.grammar.env()) else {
            return false;
        };
        if try_readback_val(0, &ty_val).is_err() {
            return false;
        };
        let base_ante = peel_ante_kind_base(ante);
        let mut ctx = CheckCtx::with_layer(Rho::Nil, Vec::new(), Arc::clone(&self.grammar.layer));
        check(&mut ctx, &base_ante, &ty_val).is_ok()
    }

    /// Depth-first search over per-hole ranked antecedents: assign one antecedent per hole, then
    /// re-gate the whole assignment via [`Self::resolve_open_ante_checked`]; the first that
    /// type-checks closed wins, and a kernel veto backtracks to the next candidate (the trust
    /// boundary driving retry). `budget` caps the total number of full re-gates (fail closed on
    /// exhaustion). Returns the closed item plus the accepted candidates in hole order (the
    /// binding audit).
    fn search_resolve<'a>(
        &self,
        open: &OpenParse,
        ranked: &'a [Vec<(Candidate, Ante)>],
        acc: &mut Vec<&'a Ante>,
        budget: &mut usize,
    ) -> Option<(Item, Vec<Candidate>)> {
        let i = acc.len();
        if i == ranked.len() {
            if *budget == 0 {
                return None;
            }
            *budget -= 1;
            return self
                .resolve_open_ante_checked(open, acc)
                .map(|it| (it, Vec::new()));
        }
        for (cand, ante) in &ranked[i] {
            if *budget == 0 {
                return None;
            }
            acc.push(ante);
            if let Some((it, mut rest)) = self.search_resolve(open, ranked, acc, budget) {
                rest.insert(0, cand.clone());
                return Some((it, rest));
            }
            acc.pop();
        }
        None
    }

    /// The antecedent for a proposed [`Candidate`]: an individual resolves through the chain to
    /// its sem (`None` if the IRI does not resolve, so a stale candidate fails closed before
    /// re-gating); a kind IS its harvested `kind_of(…)` term; a claim IS its carried resource;
    /// a claim SET is one antecedent per member, resolved distributively (D68 §5).
    fn antecedent_ante(&self, cand: &Candidate) -> Option<Ante> {
        match cand {
            Candidate::Individual { iri, .. } => {
                self.grammar.layer.resolve(iri)?;
                Some(Ante::One(super::super::lexicon::resolve_sem(
                    &self.grammar.layer,
                    iri,
                )))
            }
            Candidate::Kind { term, .. } => Some(Ante::One(term.clone())),
            Candidate::Claim { resource, .. } => {
                Some(Ante::One(Exp::EigonResource(Box::new(resource.clone()))))
            }
            Candidate::ClaimSet { members, .. } => {
                if members.is_empty() {
                    return None;
                }
                Some(Ante::Each(
                    members
                        .iter()
                        .map(|r| Exp::EigonResource(Box::new(r.clone())))
                        .collect(),
                ))
            }
        }
    }

    /// Does the veto admit `ante` for `hole`? A set antecedent passes iff EVERY member does —
    /// the distributive reading predicates each member, so each must inhabit the restrictor. A
    /// counted hole (`these two genetic events`, D95 slice 7d) also needs an antecedent of its size:
    /// a set of that many members, or one antecedent for a count of 1. A count the veto cannot read
    /// admits nothing.
    fn hole_accepts_ante(&self, hole: &HoleInfo, ante: &Ante) -> bool {
        if let Some(q) = &hole.count {
            let size = match ante {
                Ante::One(e) => ante_count_size(e),
                Ante::Each(ms) => ms.len(),
            };
            if super::super::holes::count_value(q) != Some(size) {
                return false;
            }
        }
        match ante {
            Ante::One(e) => self.hole_accepts(hole, e),
            Ante::Each(ms) => ms.iter().all(|m| self.hole_accepts(hole, m)),
        }
    }

    /// **Stage C — the discourse resolve loop** (D64 §4, `docs/design/d64-llm-anaphora-resolution.md`).
    /// Parse the document's `sentences` IN ORDER, threading a growing candidate set of antecedents.
    ///
    /// **Pooled competition** (plan §2.2): each sentence's reading pool is its CLOSED readings ∪
    /// the open readings whose holes RESOLVE against the discourse — every open parse is tried via
    /// [`Self::resolve_with`] (the untrusted `proposer` suggests, the kernel re-gates), so a closed
    /// reading no longer silently kills an anaphoric one, and a reading whose holes cannot resolve
    /// drops out (the kernel veto acting as a selection filter). A pool of one is `Encoded`; a pool
    /// of several goes to the `ranker` (below); an empty pool is `Open` (holes but no resolution —
    /// **fail-closed**, never a wrong closed parse) or `Gap`. Then harvest the sentence's discourse
    /// referents — named entities AND kinds ([`Self::discourse_candidates`]) — into the candidate
    /// set, **most-recent-first**, for later sentences.
    ///
    /// This is the piece D64 §4 leaves to the caller: the resolver primitives already exist, but nothing
    /// assembled candidates or threaded the discourse. The `proposer` is impl-agnostic — a deterministic
    /// mock in tests, the live `AnthropicProposer` (`use-llm`) end to end, or the orchestrator bridge
    /// (Phase 2). Recency is the only salience signal we model; the proposer does the ranking (§4).
    /// Only PRIOR-discourse referents are candidates (intra-sentential binding is a refinement).
    ///
    /// **Reading selection** (D63 `docs/notes/d63-reading-selection.md`): when the pool holds SEVERAL
    /// readings and a `ranker` is installed, the ranker chooses one — in document context (the
    /// surrounding text + the glosses of prior selections) — and the sentence becomes `Encoded` with a
    /// [`SelectionOutcome`] audit record. No ranker, or a ranker abstention, keeps the fail-open
    /// `Ambiguous` outcome. There is no kernel veto on this choice (every pooled candidate
    /// type-checks — the resolved-open ones through the re-gate); the audit record + the offline
    /// faithfulness gate are the controls.
    pub fn resolve_document(&self, run: &DiscourseRun<'_>) -> Vec<SentenceResolution> {
        let DiscourseRun {
            document,
            sentences,
            lemmatizer,
            proposer,
            ranker,
            lander,
            scope,
        } = *run;
        // `document` is the RAW surrounding text (the ranker/proposer record keys hash it — a
        // synthesized join of `sentences` would be a different string than the recordings key
        // on, and every replay would MISS); `sentences` is its segmentation, in order.
        let mut candidates: Vec<Candidate> = Vec::new();
        if sentences
            .first()
            .is_some_and(|first| first.trim().to_lowercase().starts_with("this document "))
        {
            let doc_entries = self.scoped(self.lex.entries_for("document"), scope);
            if !doc_entries.is_empty() {
                let empty = BTreeMap::new();
                let vb = Vb::surface(&empty, &self.grammar.layer);
                let mut seen = BTreeSet::new();
                for e in doc_entries {
                    if let Some([cls, _]) = super::super::category::is_ctor(e.item.cat(), "cat_n") {
                        self.emit_kind_candidate(cls, &vb, &mut candidates, &mut seen);
                    }
                }
            }
        }
        let mut prior: Vec<PriorSelection> = Vec::new();
        // The same-kind claim run (D68 §5): consecutively-landed claims sharing a discourse-kind
        // class, offered as the plural SET antecedent. Any sentence that lands nothing (or a
        // different kind) breaks it.
        let mut run: Vec<Resource> = Vec::new();
        let mut run_kind: Option<Iri> = None;
        let mut doc_cache = ResolveCache::default();
        let mut out = Vec::with_capacity(sentences.len());
        let parse_batch = std::env::var("EIGENIUS_PARSE_BATCH")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|&n| n >= 1)
            .unwrap_or(8);
        let parse_concurrency = std::env::var("EIGENIUS_PARSE_CONCURRENCY")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|&n| n >= 1)
            .unwrap_or(4);
        let workers = sentences.len().min(parse_batch).min(parse_concurrency);
        std::thread::scope(|s_scope| {
            type ParsePair = (Vec<Item>, Vec<OpenParse>);
            let pool_channels = if workers > 1 {
                let (job_tx, job_rx) = std::sync::mpsc::channel::<(usize, usize)>();
                let job_rx = std::sync::Arc::new(std::sync::Mutex::new(job_rx));
                let (done_tx, done_rx) = std::sync::mpsc::channel::<(usize, ParsePair)>();
                for _ in 0..workers {
                    let rx = std::sync::Arc::clone(&job_rx);
                    let tx = done_tx.clone();
                    s_scope.spawn(move || loop {
                        let next_job = rx.lock().expect("parse worker job lock").recv();
                        let Ok((slot, global_idx)) = next_job else {
                            break;
                        };
                        let parsed =
                            self.parse_scoped_open(sentences[global_idx], lemmatizer, scope);
                        if tx.send((slot, parsed)).is_err() {
                            break;
                        }
                    });
                }
                drop(done_tx);
                Some((job_tx, done_rx))
            } else {
                None
            };

            for (batch_idx, batch) in sentences.chunks(parse_batch).enumerate() {
                let base_idx = batch_idx * parse_batch;
                let mut parsed_batch: Vec<Option<ParsePair>> = if batch.len() <= 1 {
                    batch
                        .iter()
                        .map(|s| Some(self.parse_scoped_open(s, lemmatizer, scope)))
                        .collect()
                } else if let Some((ref job_tx, ref done_rx)) = pool_channels {
                    for slot in 0..batch.len() {
                        job_tx
                            .send((slot, base_idx + slot))
                            .expect("parse worker pool active");
                    }
                    let mut slots = (0..batch.len()).map(|_| None).collect::<Vec<_>>();
                    for _ in 0..batch.len() {
                        let (slot, parsed) =
                            done_rx.recv().expect("parse worker completed batch slot");
                        slots[slot] = Some(parsed);
                    }
                    slots
                } else {
                    batch
                        .iter()
                        .map(|s| Some(self.parse_scoped_open(s, lemmatizer, scope)))
                        .collect()
                };
                for (local_idx, s) in batch.iter().enumerate() {
                    let ordinal = base_idx + local_idx;
                    let (closed, open) = parsed_batch[local_idx]
                        .take()
                        .expect("every batch slot parsed");
                    let mut pool = ReadingPool::default();
                    for it in closed {
                        pool.push(it, None);
                    }
                    {
                        // The proposer gets the SAME document context as the reading ranker (§2.4):
                        // surrounding text + prior selections. Scoped: it borrows `prior`, which the
                        // gloss threading below appends to.
                        let doc_ctx = DocumentContext {
                            document,
                            sentence: s,
                            // The proposer reads no constituent spans.
                            tokens: &[],
                            prior_selections: &prior,
                            // The proposer ranks ANTECEDENTS, not readings; its candidates carry their
                            // own surfaces, so there is no concept legend to add here.
                            concepts: &[],
                        };
                        // One memo for the sentence's whole pool of open parses; dropped before the
                        // lander runs, which may commit.
                        let _memo = ChainMemo::new();
                        let mut sent_cache = BTreeMap::new();
                        pool.add_resolved(open.iter().filter_map(|o| {
                            self.resolve_with_cached(
                                o,
                                &doc_ctx,
                                &candidates,
                                proposer,
                                &mut doc_cache,
                                &mut sent_cache,
                            )
                        }));
                    }
                    let ReadingPool {
                        items: mut pool,
                        mut audits,
                        ..
                    } = pool;
                    let mut selection = None;
                    let mut resolution = None;
                    let outcome = if pool.len() == 1 {
                        resolution = audits.pop().expect("len==1");
                        SentenceOutcome::Encoded(pool.pop().expect("len==1"))
                    } else if pool.len() > 1 {
                        match ranker.and_then(|r| {
                            self.select_reading(r, document, s, lemmatizer, &prior, &pool)
                        }) {
                            Some((idx, sel)) => {
                                let item = pool.remove(idx);
                                resolution = audits.remove(idx);
                                selection = Some(sel);
                                SentenceOutcome::Encoded(item)
                            }
                            None => {
                                resolution = audits.into_iter().flatten().next();
                                SentenceOutcome::Ambiguous(pool)
                            }
                        }
                    } else if let Some(o) = open.first() {
                        if std::env::var("EIGENIUS_TRACE_GATE").is_ok() {
                            eprintln!("  !! UNRESOLVED [{ordinal}] holes={:?}", o.holes);
                        }
                        SentenceOutcome::Open(o.clone())
                    } else {
                        SentenceOutcome::Gap
                    };
                    // Thread the discourse: the chosen reading's gloss joins the document context of the
                    // later sentences (sequential consistency) and is handed to the lander. Threaded
                    // UNCONDITIONALLY since §2.4 — the anaphora proposer consumes prior selections too.
                    let mut landed: Option<(Resource, String)> = None;
                    if let SentenceOutcome::Encoded(item) = &outcome {
                        let gloss = match &selection {
                            Some(sel) => sel.chosen_gloss.clone(),
                            None => self.reading_gloss(s, lemmatizer, item),
                        };
                        if let Some(l) = lander {
                            landed = l.land(ordinal, s, &gloss, item);
                        }
                        prior.push(PriorSelection { ordinal, gloss });
                    }
                    // The same-kind run: extend on a same-kind landing, restart on a different kind,
                    // break on no landing (consecutiveness is part of the set's meaning).
                    match &landed {
                        Some((res, _)) => {
                            let kind = claim_kind(res);
                            if kind.is_some() && kind == run_kind {
                                run.push(res.clone());
                            } else {
                                run = vec![res.clone()];
                                run_kind = kind;
                            }
                        }
                        None => {
                            run.clear();
                            run_kind = None;
                        }
                    }
                    let harvest: Vec<&Exp> = match &outcome {
                        SentenceOutcome::Encoded(item) => vec![item.sem()],
                        SentenceOutcome::Ambiguous(items) => items
                            .iter()
                            .take(MAX_RESOLVED_OPEN_PER_SENTENCE)
                            .map(Item::sem)
                            .collect(),
                        SentenceOutcome::Open(_) => open
                            .iter()
                            .take(MAX_RESOLVED_OPEN_PER_SENTENCE)
                            .map(|o| peel_hole_lams(o.item.sem(), o.holes.len()))
                            .collect(),
                        SentenceOutcome::Gap => Vec::new(),
                    };
                    let hole_tys: Vec<(&Exp, Option<&Exp>)> = open
                        .iter()
                        .take(MAX_RESOLVED_OPEN_PER_SENTENCE)
                        .flat_map(|o| &o.holes)
                        .filter(|h| h.kind == HoleKind::EntityRef && !is_entity_top(&h.ty))
                        .map(|h| (&h.ty, h.count.as_ref()))
                        .collect();
                    if !harvest.is_empty() || !hole_tys.is_empty() || landed.is_some() {
                        let mut fresh = Vec::new();
                        // This sentence's landed claim leads (it IS the sentence), then the grown
                        // same-kind set, then the sem's own referents.
                        if let Some((res, surface)) = landed {
                            fresh.push(Candidate::Claim {
                                resource: res,
                                surface,
                            });
                            if run.len() >= 2 {
                                let kind = run_kind.clone().expect("run has a kind");
                                // The grown set REPLACES any smaller run of the same kind (its key
                                // changes as it grows, so the generic dedup below cannot).
                                candidates.retain(
                                |c| !matches!(c, Candidate::ClaimSet { kind: k, .. } if *k == kind),
                            );
                                let local = kind.as_str().rsplit(':').next().unwrap_or("claim");
                                fresh.push(Candidate::ClaimSet {
                                    surface: format!(
                                        "the last {} {} claims, together",
                                        run.len(),
                                        local
                                    ),
                                    kind,
                                    members: run.clone(),
                                });
                            }
                        }
                        fresh.extend(
                            self.discourse_candidates_many(s, lemmatizer, &harvest, &hole_tys),
                        );
                        // Most-recent-first WITHOUT duplicates: a referent re-mentioned now moves to the
                        // front (recency is the salience signal); its older entry is dropped.
                        let fresh_keys: BTreeSet<String> =
                            fresh.iter().map(Candidate::key).collect();
                        candidates.retain(|c| !fresh_keys.contains(&c.key()));
                        fresh.append(&mut candidates);
                        fresh.truncate(2_048);
                        candidates = fresh;
                    }
                    out.push(SentenceResolution {
                        outcome,
                        selection,
                        resolution,
                    });
                    if sentences.len() >= 50
                        && ((ordinal + 1).is_multiple_of(25) || ordinal + 1 == sentences.len())
                    {
                        eprintln!(
                            "  [progress] discourse loop: {}/{} units processed",
                            ordinal + 1,
                            sentences.len()
                        );
                    }
                }
                if doc_cache.veto.len() > 65_536 {
                    doc_cache.veto.clear();
                }
                if doc_cache.antes.len() > 8_192 {
                    doc_cache.antes.clear();
                }
                #[cfg(all(target_os = "linux", target_env = "gnu"))]
                {
                    unsafe extern "C" {
                        fn malloc_trim(pad: usize) -> std::ffi::c_int;
                    }
                    // Release freed chart heap pages back to the OS between batches.
                    unsafe {
                        let _ = malloc_trim(0);
                    }
                }
            }
            drop(pool_channels);
        });
        out
    }

    /// The discourse-antecedent candidates a sentence's resolved/surviving sems contribute (D64 §4,
    /// plan §2.3): every `EigonResource` — a committed named entity — and every CLOSED nominal kind
    /// subterm in first-mention order, deduplicated across `sems` so the top-ranked reading's
    /// referents lead while alternative WordNet senses from the ambiguous pool remain available.
    fn discourse_candidates_many(
        &self,
        sentence: &str,
        lemmatizer: &dyn Lemmatizer,
        sems: &[&Exp],
        hole_tys: &[(&Exp, Option<&Exp>)],
    ) -> Vec<Candidate> {
        let names = unit_sense_names(sentence, self, lemmatizer, &self.grammar.layer);
        let vb = Vb::surface(&names, &self.grammar.layer);
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        for sem in sems {
            self.walk_candidates(sem, &vb, &mut out, &mut seen);
        }
        for &(ty, count) in hole_tys {
            if let Some(q) = count {
                self.emit_counted_candidate(ty, q, &vb, &mut out, &mut seen);
            } else {
                self.emit_kind_candidate(ty, &vb, &mut out, &mut seen);
            }
            self.walk_candidates(ty, &vb, &mut out, &mut seen);
        }
        for tok in self.tokenize(sentence) {
            for lemma in self.candidate_lemmas(tok.surface(), lemmatizer).into_keys() {
                for nom in derived_nominal_forms(&lemma) {
                    for e in self.scoped(self.lex.entries_for(&nom), None) {
                        if let Some([cls, _]) =
                            super::super::category::is_ctor(e.item.cat(), "cat_n")
                        {
                            self.emit_kind_candidate(cls, &vb, &mut out, &mut seen);
                        }
                    }
                }
            }
        }
        // Sibling `cat_n` synset completion for already-committed nominal classes: when a prior
        // sentence committed one WordNet/UMLS `cat_n` sense of a noun (`request` -> UMLS,
        // `position` -> sense 1) and a subsequent sentence's definite/demonstrative anaphor selects
        // a sibling `cat_n` sense of that same lemma, emit the sibling `cat_n` classes after the
        // exact candidates so exact synset matches retain priority while cross-sentence synset
        // drift does not trigger `cut_unresolved`.
        let mut committed_classes: BTreeSet<Iri> = BTreeSet::new();
        for cand in &out {
            if let Candidate::Kind { term, .. } = cand {
                let target = match term {
                    Exp::App(f, k) => match f.as_ref() {
                        Exp::EigonAxiom(i) if i.as_str() == "urn:eigenius:ontology:kind_of" => {
                            Some(k.as_ref())
                        }
                        Exp::App(f0, k0)
                            if matches!(
                                f0.as_ref(),
                                Exp::EigonAxiom(i)
                                    if i.as_str() == "urn:eigenius:ontology:the_count"
                            ) =>
                        {
                            Some(k0.as_ref())
                        }
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(t) = target {
                    if let Exp::EigonClass(iri) = t {
                        committed_classes.insert(iri.clone());
                    }
                    let (base, depth) = peel_sig_base(t);
                    if depth > 0 {
                        if let Exp::EigonClass(iri) = base {
                            committed_classes.insert(iri.clone());
                        }
                    }
                }
            }
        }
        if !committed_classes.is_empty() {
            for tok in self.tokenize(sentence) {
                for (lemma, source) in self.candidate_lemmas(tok.surface(), lemmatizer) {
                    let entries = self.scoped(self.entries_through(&lemma, &source), None);
                    let lemma_committed = entries.iter().any(|e| {
                        let Some([cls, _]) = super::super::category::is_ctor(e.item.cat(), "cat_n")
                        else {
                            return false;
                        };
                        let (base, _) = peel_sig_base(cls);
                        matches!(cls, Exp::EigonClass(i) if committed_classes.contains(i))
                            || matches!(base, Exp::EigonClass(i) if committed_classes.contains(i))
                    });
                    if lemma_committed {
                        for e in entries {
                            if let Some([cls, _]) =
                                super::super::category::is_ctor(e.item.cat(), "cat_n")
                            {
                                self.emit_kind_candidate(cls, &vb, &mut out, &mut seen);
                            }
                        }
                    }
                }
            }
        }
        out
    }

    fn emit_kind_candidate(
        &self,
        k: &Exp,
        vb: &Vb,
        out: &mut Vec<Candidate>,
        seen: &mut BTreeSet<String>,
    ) {
        let kind_of = Iri::parse("urn:eigenius:ontology:kind_of").expect("valid IRI");
        let mut push_target = |target: &Exp| {
            if !matches!(target, Exp::Sig(..) | Exp::EigonClass(..)) || is_entity_top(target) {
                return;
            }
            let term = Exp::App(
                Arc::new(Exp::EigonAxiom(kind_of.clone())),
                Arc::new(target.clone()),
            );
            let key = format!("k:{}", pretty_term(&term));
            if seen.insert(key) {
                out.push(Candidate::Kind {
                    surface: verbalize(&term, vb),
                    term,
                });
            }
        };
        if closed_under(k, &mut Vec::new()) {
            push_target(k);
        }
        let (base, depth) = peel_sig_base(k);
        if depth > 0 && closed_under(base, &mut Vec::new()) {
            push_target(base);
        }
    }

    fn emit_counted_candidate(
        &self,
        k: &Exp,
        q: &Exp,
        vb: &Vb,
        out: &mut Vec<Candidate>,
        seen: &mut BTreeSet<String>,
    ) {
        if closed_under(q, &mut Vec::new()) {
            let the_count = Iri::parse("urn:eigenius:ontology:the_count").expect("valid IRI");
            let mut push_counted = |target: &Exp| {
                if !matches!(target, Exp::Sig(..) | Exp::EigonClass(..)) || is_entity_top(target) {
                    return;
                }
                let term = Exp::App(
                    Arc::new(Exp::App(
                        Arc::new(Exp::EigonAxiom(the_count.clone())),
                        Arc::new(target.clone()),
                    )),
                    Arc::new(q.clone()),
                );
                let key = format!("k:{}", pretty_term(&term));
                if seen.insert(key) {
                    out.push(Candidate::Kind {
                        surface: verbalize(&term, vb),
                        term,
                    });
                }
            };
            if closed_under(k, &mut Vec::new()) {
                push_counted(k);
            }
            let (base, depth) = peel_sig_base(k);
            if depth > 0 && closed_under(base, &mut Vec::new()) {
                push_counted(base);
            }
        }
        self.emit_kind_candidate(k, vb, out, seen);
    }

    fn walk_candidates(
        &self,
        e: &Exp,
        vb: &Vb,
        out: &mut Vec<Candidate>,
        seen: &mut BTreeSet<String>,
    ) {
        if let Exp::App(f, k) = e {
            if matches!(
                f.as_ref(),
                Exp::EigonAxiom(i)
                    if i.as_str() == "urn:eigenius:ontology:kind_of"
                        || i.as_str() == "urn:eigenius:ontology:the"
            ) {
                self.emit_kind_candidate(k, vb, out, seen);
                // Keep walking INSIDE the kind/definite: a refined kind's restrictor mentions
                // further referents ("data sets **for genes**…" — the inner kind is anaphorable too).
                self.walk_candidates(k, vb, out, seen);
                return;
            }
            if let Exp::App(f0, arg0) = f.as_ref() {
                if matches!(
                    f0.as_ref(),
                    Exp::EigonAxiom(i) if i.as_str() == "urn:eigenius:ontology:the_count"
                ) {
                    self.emit_counted_candidate(arg0, k, vb, out, seen);
                    self.walk_candidates(arg0, vb, out, seen);
                    self.walk_candidates(k, vb, out, seen);
                    return;
                }
                if matches!(
                    f0.as_ref(),
                    Exp::EigonAxiom(i)
                        if i.as_str() == "urn:eigenius:ontology:is_a"
                            || i.as_str() == "urn:eigenius:core:is_a"
                            || i.as_str() == "urn:eigenius:ontology:compound_kind"
                ) {
                    self.emit_kind_candidate(k, vb, out, seen);
                }
                if matches!(
                    f0.as_ref(),
                    Exp::EigonAxiom(i) if i.as_str() == "urn:eigenius:ontology:subclass_of"
                ) {
                    self.emit_kind_candidate(arg0, vb, out, seen);
                    self.emit_kind_candidate(k, vb, out, seen);
                }
                if let Exp::App(f00, k0) = f0.as_ref() {
                    if matches!(
                        f00.as_ref(),
                        Exp::EigonAxiom(i) if i.as_str() == "urn:eigenius:ontology:has_count"
                    ) {
                        self.emit_counted_candidate(k0, k, vb, out, seen);
                        self.walk_candidates(k0, vb, out, seen);
                        self.walk_candidates(arg0, vb, out, seen);
                        self.walk_candidates(k, vb, out, seen);
                        return;
                    }
                }
            }
        }
        if let Exp::Pi(_, dom, _) = e {
            self.emit_kind_candidate(dom, vb, out, seen);
        }
        match e {
            Exp::EigonResource(res) => {
                if let Some(iri) = res.id() {
                    let surface = resource_label(iri, &self.grammar.layer).unwrap_or_else(|| {
                        iri.as_str().rsplit(':').next().unwrap_or("").to_string()
                    });
                    let cand = Candidate::Individual {
                        iri: iri.clone(),
                        surface,
                    };
                    if seen.insert(cand.key()) {
                        out.push(cand);
                    }
                }
            }
            Exp::App(a, b)
            | Exp::Arrow(a, b)
            | Exp::Times(a, b)
            | Exp::Pair(a, b)
            | Exp::Pi(_, a, b)
            | Exp::Sig(_, a, b)
            | Exp::Ann(a, b) => {
                self.walk_candidates(a, vb, out, seen);
                self.walk_candidates(b, vb, out, seen);
            }
            Exp::Id(t, a, b) | Exp::Apart(t, a, b) => {
                self.walk_candidates(t, vb, out, seen);
                self.walk_candidates(a, vb, out, seen);
                self.walk_candidates(b, vb, out, seen);
            }
            Exp::Lam(_, b) | Exp::Fst(b) | Exp::Snd(b) => self.walk_candidates(b, vb, out, seen),
            Exp::InductiveCtor(_, _, args) => {
                for a in args {
                    self.walk_candidates(a, vb, out, seen);
                }
            }
            _ => {}
        }
    }

    /// Present a sentence's surviving readings to the (untrusted) `ranker` — grouped by skeleton,
    /// glossed by the shared verbaliser ([`crate::dcg::verbalize`]) — and map its choice back to an
    /// index into `closed`. `None` = abstain (no selection, or a malformed reply — an out-of-range
    /// index abstains rather than panicking; the ranker is untrusted input).
    ///
    /// Public because the measurement harness drives it directly (per-unit, with its own parse
    /// config and document order) while [`Self::resolve_document`] drives it in the pipeline —
    /// ONE presentation function for both, so the gate measures exactly what the pipeline runs.
    pub fn select_reading(
        &self,
        ranker: &dyn ReadingRanker,
        document: &str,
        sentence: &str,
        lemmatizer: &dyn Lemmatizer,
        prior: &[PriorSelection],
        closed: &[Item],
    ) -> Option<(usize, SelectionOutcome)> {
        let names = unit_sense_names(sentence, self, lemmatizer, &self.grammar.layer);
        // The chooser's register (D69 §4): the ranker is being asked which reading is right, and
        // in Surface these 120 readings render to 4 strings.
        let vb = Vb::expanded(&names, &self.grammar.layer);
        // The sentence as the parser split it: what each reading's derivation indexes, so its
        // constituents and the words that introduced each concept can be shown (eigenius#59).
        let tokens: Vec<String> = self
            .tokenize(sentence)
            .iter()
            .map(|t| t.surface().to_string())
            .collect();
        let skels: Vec<String> = closed.iter().map(|it| skeleton_of(it.sem())).collect();
        // Present GROUPED BY SKELETON, ordered by each skeleton group's lowest-cost parse
        // (`first_seen` index in cost-sorted `closed`) rather than ASCII byte order of `skeleton_of`
        // (where `'A'`/`'E'`/`'F'` otherwise sort ahead of `'§'` and evict lowest-cost readings from
        // `MAX_STRUCTURES_SHOWN`).
        let mut first_seen: BTreeMap<&str, usize> = BTreeMap::new();
        for (idx, sk) in skels.iter().enumerate() {
            first_seen.entry(sk.as_str()).or_insert(idx);
        }
        let mut order: Vec<usize> = (0..closed.len()).collect();
        order.sort_by(|&a, &b| {
            first_seen[skels[a].as_str()]
                .cmp(&first_seen[skels[b].as_str()])
                .then_with(|| a.cmp(&b))
        });
        let cands: Vec<ReadingCandidate> = order
            .iter()
            .map(|&i| {
                let it = &closed[i];
                // Each concept named by the words of the leaf that introduced it in THIS reading,
                // else by its lemma; and the constituents its derivation builds.
                let (mut words, constituents, senses_at) = match it.derivation() {
                    Some(d) => (
                        d.leaf_words(&tokens),
                        d.constituents()
                            .into_iter()
                            .filter(|&(a, b)| b > a)
                            .collect(),
                        d.leaves()
                            .into_iter()
                            .filter(|l| !l.atoms.is_empty())
                            .filter_map(|l| {
                                Some(SenseAt {
                                    span: l.span,
                                    words: tokens.get(l.span.0..=l.span.1)?.join(" "),
                                    atoms: l.atoms.clone(),
                                })
                            })
                            .collect(),
                    ),
                    None => (BTreeMap::new(), Vec::new(), Vec::new()),
                };
                for (key, name) in &names {
                    words.entry(key.clone()).or_insert_with(|| name.clone());
                }
                ReadingCandidate {
                    skeleton: skels[i].clone(),
                    gloss: verbalize(it.sem(), &vb),
                    sem: pretty_term(it.sem()),
                    constituents,
                    links: structure_links(it.sem(), &Vb::surface(&words, &self.grammar.layer)),
                    predication: predication(it.sem()).map(str::to_string),
                    senses_at,
                    forest_rank: i,
                }
            })
            .collect();
        // The legend: every concept these readings name, once, with the chain's definition
        // (D69 §4). Built from the pool, not per candidate, so the definitions appear once.
        let sems: Vec<&Exp> = closed.iter().map(|it| it.sem()).collect();
        let concepts = concept_notes(&sems, &vb);
        let ctx = DocumentContext {
            document,
            sentence,
            tokens: &tokens,
            prior_selections: prior,
            concepts: &concepts,
        };
        // D69 §3 — the invariant, enforced before ANY ranker sees the pool: candidates that
        // render identically cannot be chosen between. A model asked to do it answers anyway,
        // with a rationale about whatever axes happen to be visible; the pin arm would match
        // several; the replay arm would key on an ambiguous presentation. Fail closed and name
        // the two sems, so the renderer gets fixed instead of the symptom.
        if let Some((i, j)) = first_collision(&cands, ranker) {
            eprintln!(
                "reading-ranker: ABSTAINED on «{}» — candidates [{i}] and [{j}] render                  identically, so the choice between them cannot be put to a ranker (D69).\n                   rendering: {}\n  sem [{i}]: {}\n  sem [{j}]: {}",
                sentence.trim(),
                cands[i].gloss,
                cands[i].sem,
                cands[j].sem
            );
            return None;
        }
        let sel = ranker.select(&ctx, &cands)?;
        let chosen = *order.get(sel.chosen)?;
        let outcome = SelectionOutcome {
            chosen_skeleton: cands[sel.chosen].skeleton.clone(),
            chosen_sem: cands[sel.chosen].sem.clone(),
            // SURFACE, deliberately — not the `Expanded` string the ranker was shown. This gloss
            // is threaded into the DISCOURSE (later sentences' context, the kind classifier, the
            // anaphora proposer's priors), and those consumers are reading the sentence, not
            // choosing between renderings of it. Letting the chooser's register leak into them
            // would degrade three prompts to fix one — and would invalidate their recorded draws
            // every time the ranker's presentation changed (D69 §6).
            chosen_gloss: self.reading_gloss(sentence, lemmatizer, &closed[chosen]),
            rationale: sel.rationale,
            runner_up_skeletons: sel
                .runners_up
                .iter()
                .filter_map(|&i| cands.get(i))
                .map(|c| c.skeleton.clone())
                .collect(),
            candidates: cands.len(),
        };
        Some((chosen, outcome))
    }

    /// The chosen reading's gloss for the ranker's prior-selection context (a uniquely-encoded or
    /// anaphora-resolved sentence doesn't go through [`Self::select_reading`], so its gloss is
    /// computed here). Public for drivers that thread the discourse themselves (the encoding
    /// pipeline's ranked arm) — the SAME gloss function keeps their replay keys compatible.
    pub fn reading_gloss(
        &self,
        sentence: &str,
        lemmatizer: &dyn Lemmatizer,
        item: &Item,
    ) -> String {
        let names = unit_sense_names(sentence, self, lemmatizer, &self.grammar.layer);
        verbalize(item.sem(), &Vb::surface(&names, &self.grammar.layer))
    }
}

fn alpha_key(e: &Exp) -> String {
    pretty_term(&alpha_norm_exp(e, &BTreeMap::new(), 0))
}

fn alpha_eta_key(e: &Exp) -> String {
    pretty_term(&alpha_norm_exp(&eta_norm_exp(e), &BTreeMap::new(), 0))
}

fn alpha_bind_patt(p: &Patt, env: &mut BTreeMap<String, String>, depth: &mut usize) -> Patt {
    match p {
        Patt::Unit => Patt::Unit,
        Patt::Var(x) => {
            let fresh = format!("G#{}", *depth);
            *depth += 1;
            env.insert(x.clone(), fresh.clone());
            Patt::Var(fresh)
        }
        Patt::Pair(a, b) => {
            let a2 = alpha_bind_patt(a, env, depth);
            let b2 = alpha_bind_patt(b, env, depth);
            Patt::Pair(Box::new(a2), Box::new(b2))
        }
    }
}

fn alpha_norm_exp(e: &Exp, env: &BTreeMap<String, String>, depth: usize) -> Exp {
    match e {
        Exp::Var(x) => match env.get(x) {
            Some(y) => Exp::Var(y.clone()),
            None => Exp::Var(x.clone()),
        },
        Exp::Lam(p, body) => {
            let mut env2 = env.clone();
            let mut d2 = depth;
            let p2 = alpha_bind_patt(p, &mut env2, &mut d2);
            Exp::Lam(p2, Arc::new(alpha_norm_exp(body, &env2, d2)))
        }
        Exp::Pi(p, dom, cod) => {
            let dom2 = alpha_norm_exp(dom, env, depth);
            let mut env2 = env.clone();
            let mut d2 = depth;
            let p2 = alpha_bind_patt(p, &mut env2, &mut d2);
            Exp::Pi(p2, Arc::new(dom2), Arc::new(alpha_norm_exp(cod, &env2, d2)))
        }
        Exp::Sig(p, dom, cod) => {
            let dom2 = alpha_norm_exp(dom, env, depth);
            let mut env2 = env.clone();
            let mut d2 = depth;
            let p2 = alpha_bind_patt(p, &mut env2, &mut d2);
            Exp::Sig(p2, Arc::new(dom2), Arc::new(alpha_norm_exp(cod, &env2, d2)))
        }
        Exp::App(f, a) => Exp::App(
            Arc::new(alpha_norm_exp(f, env, depth)),
            Arc::new(alpha_norm_exp(a, env, depth)),
        ),
        Exp::Arrow(a, b) => Exp::Arrow(
            Arc::new(alpha_norm_exp(a, env, depth)),
            Arc::new(alpha_norm_exp(b, env, depth)),
        ),
        Exp::Times(a, b) => Exp::Times(
            Arc::new(alpha_norm_exp(a, env, depth)),
            Arc::new(alpha_norm_exp(b, env, depth)),
        ),
        Exp::Pair(a, b) => Exp::Pair(
            Arc::new(alpha_norm_exp(a, env, depth)),
            Arc::new(alpha_norm_exp(b, env, depth)),
        ),
        Exp::Ann(x, t) => Exp::Ann(
            Arc::new(alpha_norm_exp(x, env, depth)),
            Arc::new(alpha_norm_exp(t, env, depth)),
        ),
        Exp::Fst(x) => Exp::Fst(Arc::new(alpha_norm_exp(x, env, depth))),
        Exp::Snd(x) => Exp::Snd(Arc::new(alpha_norm_exp(x, env, depth))),
        Exp::Id(t, a, b) => Exp::Id(
            Arc::new(alpha_norm_exp(t, env, depth)),
            Arc::new(alpha_norm_exp(a, env, depth)),
            Arc::new(alpha_norm_exp(b, env, depth)),
        ),
        Exp::Apart(t, a, b) => Exp::Apart(
            Arc::new(alpha_norm_exp(t, env, depth)),
            Arc::new(alpha_norm_exp(a, env, depth)),
            Arc::new(alpha_norm_exp(b, env, depth)),
        ),
        Exp::InductiveCtor(d, n, args) => Exp::InductiveCtor(
            d.clone(),
            n.clone(),
            args.iter().map(|x| alpha_norm_exp(x, env, depth)).collect(),
        ),
        other => other.clone(),
    }
}

fn eta_norm_exp(e: &Exp) -> Exp {
    match e {
        Exp::Lam(Patt::Var(x), body) => {
            let b = eta_norm_exp(body);
            if let Exp::App(f, arg) = &b {
                if matches!(arg.as_ref(), Exp::Var(y) if y == x)
                    && !crate::nbe::check::exp_mentions_var(f, x)
                {
                    return (**f).clone();
                }
            }
            Exp::Lam(Patt::Var(x.clone()), Arc::new(b))
        }
        Exp::Lam(p, body) => Exp::Lam(p.clone(), Arc::new(eta_norm_exp(body))),
        Exp::App(f, a) => Exp::App(Arc::new(eta_norm_exp(f)), Arc::new(eta_norm_exp(a))),
        Exp::Arrow(a, b) => Exp::Arrow(Arc::new(eta_norm_exp(a)), Arc::new(eta_norm_exp(b))),
        Exp::Times(a, b) => Exp::Times(Arc::new(eta_norm_exp(a)), Arc::new(eta_norm_exp(b))),
        Exp::Pair(a, b) => Exp::Pair(Arc::new(eta_norm_exp(a)), Arc::new(eta_norm_exp(b))),
        Exp::Pi(p, d, c) => Exp::Pi(
            p.clone(),
            Arc::new(eta_norm_exp(d)),
            Arc::new(eta_norm_exp(c)),
        ),
        Exp::Sig(p, d, c) => Exp::Sig(
            p.clone(),
            Arc::new(eta_norm_exp(d)),
            Arc::new(eta_norm_exp(c)),
        ),
        Exp::Ann(x, t) => Exp::Ann(Arc::new(eta_norm_exp(x)), Arc::new(eta_norm_exp(t))),
        Exp::Fst(x) => Exp::Fst(Arc::new(eta_norm_exp(x))),
        Exp::Snd(x) => Exp::Snd(Arc::new(eta_norm_exp(x))),
        Exp::Id(t, a, b) => Exp::Id(
            Arc::new(eta_norm_exp(t)),
            Arc::new(eta_norm_exp(a)),
            Arc::new(eta_norm_exp(b)),
        ),
        Exp::Apart(t, a, b) => Exp::Apart(
            Arc::new(eta_norm_exp(t)),
            Arc::new(eta_norm_exp(a)),
            Arc::new(eta_norm_exp(b)),
        ),
        Exp::InductiveCtor(d, n, args) => Exp::InductiveCtor(
            d.clone(),
            n.clone(),
            args.iter().map(eta_norm_exp).collect(),
        ),
        other => other.clone(),
    }
}

/// The outcome of encoding one sentence — the classified result of [`Parser::resolve_document`]
/// (and the document pipeline). Fail-closed: a sentence that cannot be encoded is `Open` or `Gap`, never
/// a silently-dropped or wrong closed parse.
#[derive(Clone)]
pub enum SentenceOutcome {
    /// A single closed, resolved proposition — the encoded knowledge (`item.sem()` is the `Prop`).
    Encoded(Item),
    /// Multiple readings survive — closed parses and/or discourse-resolved open parses (the §2.2
    /// pool): the sentence parses but carries unresolved sense/structural/referential ambiguity.
    Ambiguous(Vec<Item>),
    /// Parsed but carries an unresolved referent hole — the anaphora proposer found no antecedent.
    Open(OpenParse),
    /// No parse — an OOV token, or an all-known-tokens grammar gap.
    Gap,
}

/// Everything one document's discourse loop needs, as one value.
///
/// These are seven genuinely-required inputs to a single operation, not accumulated configuration —
/// but seven positional arguments (three of them `Option`) is a shape where a caller can transpose
/// two and still compile. Clippy's `too_many_arguments` said so when `scope` was added (D71 §7.1);
/// bundling is the fix, suppressing the lint would have been the wedge.
pub struct DiscourseRun<'a> {
    /// The RAW surrounding text. The ranker and proposer record keys hash it, so a synthesized join
    /// of `sentences` would be a different string than the recordings key on and every replay would
    /// MISS.
    pub document: &'a str,
    /// `document`'s segmentation, in order.
    pub sentences: &'a [&'a str],
    pub lemmatizer: &'a dyn Lemmatizer,
    pub proposer: &'a dyn Proposer,
    /// Collapses an ambiguous forest to one reading. `None` leaves it `Ambiguous` (fail-open).
    pub ranker: Option<&'a dyn ReadingRanker>,
    /// Lands each encoded claim inside the loop, so a later demonstrative can refer to it.
    pub lander: Option<&'a dyn ClaimLander>,
    /// D65 §4 parse scope — ordered `lexicon:Lexicon` IRIs, position is the rank's primary key.
    /// `None` is the whole chain.
    pub scope: Option<&'a [Iri]>,
}

/// One sentence's result from the discourse loop: the classified outcome plus, when a reading
/// ranker chose among several surviving readings, the selection audit record, and, when the
/// encoded reading came from a RESOLVED open parse, the binding audit.
#[derive(Clone)]
pub struct SentenceResolution {
    pub outcome: SentenceOutcome,
    /// `Some` iff a [`ReadingRanker`] selection collapsed an ambiguous forest to the `Encoded`
    /// reading. Uniquely-encoded, resolved-open, and abstained sentences carry `None`.
    pub selection: Option<SelectionOutcome>,
    /// `Some` iff the `Encoded` reading is a RESOLVED open parse — the accepted anaphora
    /// bindings (D67 §3, emitted downstream as `enc:AnaphorBinding`s). `Ambiguous` pools drop
    /// their members' audits (fail-open is terminal; only an encoded reading lands).
    pub resolution: Option<ResolutionOutcome>,
}

/// The binding audit of a resolved open parse: what the kernel ACCEPTED, per hole — the
/// emission-side record (the §2.4 proposal record stores what the proposer was ASKED). Sibling
/// of [`SelectionOutcome`].
#[derive(Clone, Debug)]
pub struct ResolutionOutcome {
    /// One entry per hole, in binder order.
    pub bindings: Vec<ResolvedBinding>,
}

/// One accepted binding: the hole, the candidate the kernel's re-gate accepted for it, and the
/// proposer's stated rationale/confidence for that hole's ranking (verbatim; `None` from
/// deterministic proposers — note the rationale describes the RANKING, and the accepted
/// candidate is the first type-passing entry of it, not necessarily its top pick).
#[derive(Clone, Debug)]
pub struct ResolvedBinding {
    pub hole: String,
    pub antecedent: Candidate,
    pub rationale: Option<String>,
    pub confidence: Option<f64>,
}

/// The audit record of an automated reading selection (`docs/notes/d63-reading-selection.md` §3):
/// what was chosen, why, and what it beat. Downstream emission records it as the claim's
/// `enc:DecisionPoint`. There is no kernel veto on the choice — this record and the offline
/// faithfulness gate are the controls.
#[derive(Clone, Debug)]
pub struct SelectionOutcome {
    /// The chosen reading's sense-erased skeleton — the structure key (the grammar-faithfulness
    /// pins and the skeleton adjudication ledger are written in it).
    pub chosen_skeleton: String,
    /// The chosen reading's pretty-printed sem — the READING's identity (structure + senses),
    /// the key the reading-level adjudication ledger is written in.
    pub chosen_sem: String,
    /// The chosen reading's verbalised gloss.
    pub chosen_gloss: String,
    /// The ranker's stated reason, verbatim.
    pub rationale: String,
    /// The remaining candidates' skeletons in the ranker's preference order.
    pub runner_up_skeletons: Vec<String>,
    /// How many readings competed.
    pub candidates: usize,
}

/// The discourse-KIND class of a landed claim: the first `is_a` entry that is not the
/// pipeline-record class `enc:EncodedClaim` (D68 §2 — the two-axis claim carries both). `None`
/// for a claim with no kind class (it forms no run).
fn claim_kind(res: &Resource) -> Option<Iri> {
    res.is_a()
        .iter()
        .find(|c| c.as_str() != "urn:eigenius:encoding:EncodedClaim")
        .cloned()
}

/// Is `e` closed under the binders WITHIN it (no variable bound outside)? The harvest
/// pre-filter for kind candidates — a subterm mentioning an enclosing binder's variable is not a
/// self-standing discourse referent. Unhandled `Exp` variants pass (the empty-Γ re-gate in
/// [`Parser::resolve_open`] remains the authority on closedness).
fn closed_under(e: &Exp, bound: &mut Vec<String>) -> bool {
    fn bind(p: &Patt, bound: &mut Vec<String>) -> usize {
        match p {
            Patt::Var(n) => {
                bound.push(n.clone());
                1
            }
            Patt::Pair(a, b) => bind(a, bound) + bind(b, bound),
            Patt::Unit => 0,
        }
    }
    match e {
        Exp::Var(v) => bound.iter().any(|b| b == v),
        Exp::Lam(p, b) => {
            let n = bind(p, bound);
            let ok = closed_under(b, bound);
            bound.truncate(bound.len() - n);
            ok
        }
        Exp::Pi(p, a, b) | Exp::Sig(p, a, b) => {
            let ok_a = closed_under(a, bound);
            let n = bind(p, bound);
            let ok_b = closed_under(b, bound);
            bound.truncate(bound.len() - n);
            ok_a && ok_b
        }
        Exp::App(a, b) | Exp::Arrow(a, b) | Exp::Times(a, b) | Exp::Pair(a, b) | Exp::Ann(a, b) => {
            closed_under(a, bound) && closed_under(b, bound)
        }
        Exp::Id(t, a, b) | Exp::Apart(t, a, b) => {
            closed_under(t, bound) && closed_under(a, bound) && closed_under(b, bound)
        }
        Exp::Fst(x) | Exp::Snd(x) => closed_under(x, bound),
        Exp::InductiveCtor(_, _, args) => args.iter().all(|a| closed_under(a, bound)),
        _ => true,
    }
}

fn peel_sig_base(mut ty: &Exp) -> (&Exp, usize) {
    let mut depth = 0;
    while let Exp::Sig(_, dom, _) = ty {
        ty = dom;
        depth += 1;
    }
    (ty, depth)
}

fn peel_hole_lams(mut e: &Exp, count: usize) -> &Exp {
    for _ in 0..count {
        match e {
            Exp::Lam(_, body) => e = body,
            _ => break,
        }
    }
    e
}

fn strip_fst_of_var(e: &Exp, target: &str) -> Exp {
    let go = |x: &Exp| strip_fst_of_var(x, target);
    match e {
        Exp::Fst(inner) => {
            let inner = go(inner);
            if matches!(&inner, Exp::Var(v) if v == target) {
                inner
            } else {
                Exp::Fst(Arc::new(inner))
            }
        }
        Exp::Snd(inner) => Exp::Snd(Arc::new(go(inner))),
        Exp::App(f, a) => Exp::App(Arc::new(go(f)), Arc::new(go(a))),
        Exp::Lam(p, b) => Exp::Lam(p.clone(), Arc::new(go(b))),
        Exp::Pi(p, a, b) => Exp::Pi(p.clone(), Arc::new(go(a)), Arc::new(go(b))),
        Exp::Sig(p, a, b) => Exp::Sig(p.clone(), Arc::new(go(a)), Arc::new(go(b))),
        Exp::Arrow(a, b) => Exp::Arrow(Arc::new(go(a)), Arc::new(go(b))),
        Exp::Times(a, b) => Exp::Times(Arc::new(go(a)), Arc::new(go(b))),
        Exp::Pair(a, b) => Exp::Pair(Arc::new(go(a)), Arc::new(go(b))),
        Exp::Ann(a, b) => Exp::Ann(Arc::new(go(a)), Arc::new(go(b))),
        Exp::Id(t, a, b) => Exp::Id(Arc::new(go(t)), Arc::new(go(a)), Arc::new(go(b))),
        Exp::Apart(t, a, b) => Exp::Apart(Arc::new(go(t)), Arc::new(go(a)), Arc::new(go(b))),
        Exp::InductiveCtor(d, n, args) => {
            Exp::InductiveCtor(d.clone(), n.clone(), args.iter().map(go).collect())
        }
        other => other.clone(),
    }
}

fn ante_count_size(e: &Exp) -> usize {
    if let Exp::App(f, q) = e {
        if let Exp::App(f0, _) = f.as_ref() {
            if matches!(
                f0.as_ref(),
                Exp::EigonAxiom(i) if i.as_str() == "urn:eigenius:ontology:the_count"
            ) {
                if let Some(n) = super::super::holes::count_value(q) {
                    return n;
                }
            }
        }
    }
    1
}

fn is_entity_top(e: &Exp) -> bool {
    matches!(e, Exp::EigonClass(i) if i.as_str() == "urn:eigenius:lexicon:Entity")
}

/// A candidate antecedent for anaphora resolution (D64 §4, plan §2.3, D68), with its READABLE
/// surface form for the proposer to rank against. The resolver assembles these from the
/// discourse context ([`Parser::resolve_document`]); the (untrusted) [`Proposer`] selects among
/// them by index, and the kernel re-gates.
#[derive(Clone, Debug)]
pub enum Candidate {
    /// A committed named entity — an in-scope chain individual.
    Individual { iri: Iri, surface: String },
    /// A kind made discourse-referent by a prior sentence — a closed `ontology:kind_of(…)` term
    /// (possibly Σ-refined: ⟦MSI cell lines⟧). The kernel's derived-kind-predication coercion
    /// lets it inhabit a restrictor-typed hole iff its base class subsumes into the restrictor.
    Kind { term: Exp, surface: String },
    /// A landed claim of this document (D68): the BUILT resource travels with the candidate
    /// (the `Kind` pattern — no layer lookup). The checker reads `is_a` — including the
    /// discourse-KIND class (`enc:Finding`, …) — off the embedded resource; only the
    /// subsumption walk (kind class → lexicon class, the curated alignment layer) consults the
    /// chain.
    Claim { resource: Resource, surface: String },
    /// The maximal run of consecutively-landed same-kind claims (D68 §5) — a plural
    /// demonstrative's SET antecedent, resolved DISTRIBUTIVELY (`And` over per-member
    /// applications; every member must pass the restrictor veto). `kind` is the shared
    /// discourse-kind class — the run key.
    ClaimSet {
        kind: Iri,
        members: Vec<Resource>,
        surface: String,
    },
}

impl Candidate {
    /// The surface form presented to the proposer.
    pub fn surface(&self) -> &str {
        match self {
            Candidate::Individual { surface, .. }
            | Candidate::Kind { surface, .. }
            | Candidate::Claim { surface, .. }
            | Candidate::ClaimSet { surface, .. } => surface,
        }
    }

    /// The candidate's stable identity — the dedup/recency key of the discourse candidate set,
    /// and the identity the proposal record/replay key is written in.
    pub fn key(&self) -> String {
        match self {
            Candidate::Individual { iri, .. } => format!("i:{}", iri.as_str()),
            Candidate::Kind { term, .. } => format!("k:{}", pretty_term(term)),
            Candidate::Claim { resource, .. } => format!(
                "c:{}",
                resource.id().map(|i| i.as_str()).unwrap_or_default()
            ),
            Candidate::ClaimSet { kind, members, .. } => {
                let ids: Vec<&str> = members
                    .iter()
                    .filter_map(|r| r.id())
                    .map(|i| i.as_str())
                    .collect();
                format!("s:{}:{}", kind.as_str(), ids.join(","))
            }
        }
    }
}

/// A veto-checked antecedent as the resolution core consumes it: one term, or a SET of terms a
/// plural reference distributes over (D68 §5).
#[derive(Clone)]
enum Ante {
    One(Exp),
    Each(Vec<Exp>),
}

/// Document-scoped cache for [`Parser::resolve_with_cached`]: `antecedent_ante` per candidate key,
/// and `hole_accepts_ante` per `(hole.ty, hole.count, cand.key())`. Both are pure functions over
/// `&self.grammar.layer`, which is immutable across a [`Parser::resolve_document`] run.
#[derive(Default)]
struct ResolveCache {
    antes: BTreeMap<String, Option<Ante>>,
    veto: BTreeMap<(String, Option<String>, String), bool>,
}

/// The LANDING seam (D67 §4 / D68 §6): turns an encoded sentence into its landed claim resource
/// so LATER sentences can refer to it («These findings…»). Implemented outside the kernel — the
/// grader and kind classifier live in the reasoning layer — behind this trait, the same
/// inversion as [`Proposer`]/[`ReadingRanker`]. The impl owns and accumulates the full claim
/// clusters (traces, decision records); the discourse loop threads only the claim RESOURCE
/// (whose `is_a` carries the discourse-kind class) plus a display surface into the candidate
/// set, and keys the same-kind run assembly off the resource's kind class.
pub trait ClaimLander {
    /// Attach the document layer (`base + Stage-A glossary`) before `resolve_document` runs so
    /// D47 proposition encoders that infer binder domains on `Exp::Lam` can resolve doc-local
    /// glossary classes and individuals.
    fn set_layer(&self, _layer: &std::sync::Arc<crate::layer::Layer>) {}

    /// Land sentence `ordinal`'s encoded reading. `gloss` is the reading's verbalization (the
    /// same string threaded as the ranker/proposer prior context). `None` = nothing landed
    /// (the sentence contributes no claim antecedent, and any same-kind run BREAKS).
    fn land(
        &self,
        ordinal: usize,
        sentence: &str,
        gloss: &str,
        item: &Item,
    ) -> Option<(Resource, String)>;
}

/// The context handed to a [`Proposer`] for one referent hole (plan §2.4): the full
/// [`DocumentContext`] — the SAME context the reading ranker gets (surrounding input text, the
/// target sentence, the glosses of prior sentences' selected readings), because "these lines"
/// is resolved by the surrounding prose, not the bare sentence — plus the hole (its restrictor
/// type + kind) and the candidate antecedents ALREADY FILTERED to the hole's type (the §2.4
/// pre-filter; `ctx.candidates` is the presented list the proposal's indices refer to). Number
/// features (sg/pl of the anaphor) are NOT yet carried — [`HoleInfo`] has no number; threading
/// it needs the felicity gate to capture cat features at freshening, a later increment.
pub struct ProposeCtx<'a> {
    pub doc: &'a DocumentContext<'a>,
    pub hole: &'a HoleInfo,
    pub candidates: &'a [Candidate],
}

/// A proposer's answer for one hole: candidate indices ranked most-preferred first (into the
/// presented `ctx.candidates`; empty ⇒ unresolvable; out-of-range indices are ignored), plus the
/// audit fields a live proposer supplies (recorded verbatim; `None` from deterministic impls).
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Proposal {
    pub ranked: Vec<usize>,
    /// Why this ranking — one sentence, recorded into the run's proposal artifact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
    /// The proposer's own confidence in its TOP pick, `0.0..=1.0`. Advisory: nothing gates on
    /// it yet; it is recorded so a later slice can calibrate abstention against it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
}

impl Proposal {
    /// A ranking with no audit fields — the deterministic-impl convenience.
    pub fn ranked(ranked: Vec<usize>) -> Self {
        Self {
            ranked,
            rationale: None,
            confidence: None,
        }
    }
}

/// The **untrusted** anaphora proposer (D64 §4): given a hole and the presented candidates,
/// return a ranked [`Proposal`]. The proposer only ever *selects among the assembled candidates*
/// — it cannot introduce an antecedent of its own, which is what lets a kind (a term, not an
/// IRI) be a candidate at all — and the kernel re-gates every selection
/// ([`Parser::resolve_open`]). Impls: deterministic mocks (tests), the record/replay pair
/// (`crate::dcg::proposer_record`), a feature-gated live LLM client (`use-llm`), and the
/// production orchestrator bridge — all behind this one trait, so the algorithm is impl-agnostic.
pub trait Proposer {
    fn propose(&self, ctx: &ProposeCtx) -> Proposal;

    /// What this proposer's prompt shows of the document context — what a recorded answer of it
    /// is keyed by ([`crate::dcg::proposer_record::ProposalRecord`]).
    fn context_view(&self) -> crate::dcg::reading_ranker::ContextView {
        crate::dcg::reading_ranker::ContextView::Whole
    }
}

impl<T: Proposer + ?Sized> Proposer for Box<T> {
    fn propose(&self, ctx: &ProposeCtx) -> Proposal {
        (**self).propose(ctx)
    }
    fn context_view(&self) -> crate::dcg::reading_ranker::ContextView {
        (**self).context_view()
    }
}

impl<T: Proposer + ?Sized> Proposer for std::sync::Arc<T> {
    fn propose(&self, ctx: &ProposeCtx) -> Proposal {
        (**self).propose(ctx)
    }
    fn context_view(&self) -> crate::dcg::reading_ranker::ContextView {
        (**self).context_view()
    }
}

fn derived_nominal_forms(lemma: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(stem) = lemma
        .strip_suffix("ise")
        .or_else(|| lemma.strip_suffix("ize"))
    {
        if stem.len() >= 3 {
            out.push(format!("{stem}isation"));
            out.push(format!("{stem}ization"));
        }
    }
    if let Some(stem) = lemma.strip_suffix("ate") {
        if stem.len() >= 3 {
            out.push(format!("{stem}ation"));
        }
    }
    if let Some(stem) = lemma.strip_suffix("ical") {
        if stem.len() >= 3 {
            out.push(format!("{stem}ity"));
        }
    }
    if let Some(stem) = lemma.strip_suffix("able") {
        if stem.len() >= 3 {
            out.push(format!("{stem}ability"));
        }
    }
    if let Some(stem) = lemma.strip_suffix("ible") {
        if stem.len() >= 3 {
            out.push(format!("{stem}ibility"));
        }
    }
    out
}

fn peel_ante_kind_base(e: &Exp) -> Exp {
    if let Exp::App(f, k) = e {
        if matches!(
            f.as_ref(),
            Exp::EigonAxiom(i)
                if i.as_str() == "urn:eigenius:ontology:kind_of"
                    || i.as_str() == "urn:eigenius:ontology:the"
        ) {
            let (base, depth) = peel_sig_base(k);
            if depth > 0 {
                return Exp::App(f.clone(), Arc::new(base.clone()));
            }
        }
        if let Exp::App(f0, k0) = f.as_ref() {
            if matches!(
                f0.as_ref(),
                Exp::EigonAxiom(i) if i.as_str() == "urn:eigenius:ontology:the_count"
            ) {
                let (base, depth) = peel_sig_base(k0);
                if depth > 0 {
                    return Exp::App(
                        Arc::new(Exp::App(f0.clone(), Arc::new(base.clone()))),
                        k.clone(),
                    );
                }
            }
        }
    }
    e.clone()
}

fn ante_veto_key(c: &Candidate) -> String {
    match c {
        Candidate::Kind { term, .. } => format!("k:{}", pretty_term(&peel_ante_kind_base(term))),
        other => other.key(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dcg::item::Combinator;
    use crate::dcg::Cost;
    use std::cell::Cell;

    fn reading(i: usize) -> Item {
        let sem = Exp::EigonClass(Iri::parse(&format!("urn:eigenius:test:c{i}")).unwrap());
        Item::from_parts(Exp::Unit, sem, Combinator::Other, Cost::ZERO)
    }

    /// Resolutions repeating a closed reading (c0) and each other (c1 twice) add nothing, so the
    /// pool takes 64 resolved readings, c1..=c64, and resolves nothing after c64. Counting
    /// resolutions, it stopped at c62.
    #[test]
    fn a_repeated_resolution_does_not_spend_the_cap() {
        let mut pool = ReadingPool::default();
        assert!(pool.push(reading(0), None));
        let stream = [0, 1, 1].into_iter().chain(2..=80);
        let pulled = Cell::new(0usize);
        pool.add_resolved(stream.map(|i| {
            pulled.set(pulled.get() + 1);
            (reading(i), ResolutionOutcome { bindings: vec![] })
        }));
        let want: Vec<String> = (0..=MAX_RESOLVED_OPEN_PER_SENTENCE)
            .map(|i| pretty_term(reading(i).sem()))
            .collect();
        let pooled: Vec<String> = pool.items.iter().map(|it| pretty_term(it.sem())).collect();
        assert_eq!(pooled, want);
        assert_eq!(pool.audits.len(), pool.items.len());
        assert!(pool.audits[0].is_none());
        assert!(pool.audits[1..].iter().all(Option::is_some));
        assert_eq!(pulled.get(), 3 + (MAX_RESOLVED_OPEN_PER_SENTENCE - 1));
    }
}
