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
//! **The two parse paths** — the routed alternatives the widen ladder actually calls.
//!
//! Each is the same three-step orchestration, and each is `impl Parser` because each needs all three
//! stages: **seed** the leaf cells (needs the lexicon), **drive** the chart (needs only the grammar —
//! `super::super::chart`), and **gate** the full-span candidates through the kernel (`super::felicity`).
//!
//! They live here, with the bridge, rather than with the chart drivers they call. That is the split the
//! compiler insisted on: a driver is a pure grammar operation and can be handed to anyone; ORCHESTRATING
//! one means touching the lexicon and the felicity gate, which is the bridge's job, not the chart's.

use super::super::chart::extract::{Extraction, Extractor, MAX_READING_TRIES};
use super::super::chart::forest::{Forest, NodeId};
use super::super::preprocess::join_surfaces;
use super::*;

/// Collapse candidates carrying the **same sem term**, keeping the lowest-cost derivation of each.
///
/// Call on a cost-sorted list, immediately before the [`CLASSIFY_BUDGET`] truncation: `retain` keeps
/// the first occurrence, which after the sort is the cheapest. Syntactic (pre-β) identity only —
/// derivations that differ merely in reduction order are left for `subsume_duplicates` to collapse
/// on definitional equality after the felicity gate. That is the point: this pass is cheap (one
/// `Debug` render per candidate) and runs BEFORE the budget is spent, so a reading that is genuinely
/// distinct is not evicted by n copies of a reading already in the window. See [`CLASSIFY_BUDGET`]
/// for the witnessed case (376 candidates → 44 sems, correct readings truncated away).
fn retain_distinct_sems<T>(candidates: &mut Vec<T>, sem: impl Fn(&T) -> &Exp) {
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    candidates.retain(|c| seen.insert(format!("{:?}", sem(c))));
}

/// The nodes that span the whole sentence as a finite clause or a wh-question.
pub(crate) fn clause_roots(forest: &Forest) -> Vec<NodeId> {
    forest.cells[0][forest.cells.len() - 1]
        .values()
        .copied()
        .filter(|&id| {
            let c = forest.nodes[id].rep.cat();
            is_finite_clause(c) || is_ctor(c, "cat_q").is_some()
        })
        .collect()
}

/// Log what an extraction took from a forest. A cut is never silent: it drops readings the grammar DID
/// derive while the unit still parses, so no coverage metric can see it.
fn report_extraction<R>(extracted: &Extraction<R>, cap: Option<usize>, text: &str, nodes: usize) {
    let (readings, structures) = (extracted.items.len(), extracted.structures);
    if extracted.more {
        eprintln!(
            "dcg::parse (packed): CLASSIFY_BUDGET took {readings} reading(s) over {structures} \
             structure(s) and left others in the forest for {text:?}"
        );
    }
    if extracted.stopped > 0 {
        eprintln!(
            "dcg::parse (packed): {} search(es) reached their limit for {text:?} — extraction may \
             be partial",
            extracted.stopped
        );
    }
    if std::env::var("EIGENIUS_PARSE_DEBUG").is_ok() {
        eprintln!(
            "dcg::parse (packed): cap={cap:?} {text:?} forest nodes={nodes} finite \
             candidates={readings} (distinct-skel={structures} more={} tried={})",
            extracted.more, extracted.tried
        );
    }
}

fn is_bse_verb_cat(cat: &Exp) -> bool {
    use super::super::category::slash_parts;
    if let Some((_m, s_cat, np_subj)) = slash_parts(cat, "bwd") {
        return is_ctor(np_subj, "cat_np").is_some()
            && matches!(
                is_ctor(s_cat, "cat_s"),
                Some([_, Exp::InductiveCtor(_, fnm, _)]) if fnm == "bse"
            );
    }
    if let Some((_m, res, _arg)) = slash_parts(cat, "fwd") {
        return is_bse_verb_cat(res);
    }
    false
}

fn has_initial_imperative_verb(tokens: &[Token], leaves: &super::super::chart::Chart) -> bool {
    let n = tokens.len();
    if n == 0 || tokens[0].surface() == "Do" {
        return false;
    }
    for (imp_idx, row) in leaves.iter().enumerate().take(n.min(2)) {
        if imp_idx == 1 && !super::seed::is_lexicalized_adverb(&tokens[0].surface().to_lowercase())
        {
            break;
        }
        if row[imp_idx].iter().any(|it| is_bse_verb_cat(it.cat())) {
            return true;
        }
    }
    false
}

fn is_imperative_root_vp(cat: &Exp) -> bool {
    use super::super::category::slash_parts;
    let Some((_m, s_cat, np_subj)) = slash_parts(cat, "bwd") else {
        return false;
    };
    is_ctor(np_subj, "cat_np").is_some()
        && matches!(
            is_ctor(s_cat, "cat_s"),
            Some([Exp::InductiveCtor(_, m, _), Exp::InductiveCtor(_, f, _)])
                if m == "dcl" && (f == "fin" || f == "bse")
        )
}

fn saturate_imperative_vp(it: &Item) -> Option<Item> {
    use super::super::category::slash_parts;
    let (_m, s_cat, np_subj) = slash_parts(it.cat(), "bwd")?;
    is_ctor(np_subj, "cat_np")?;
    let [mood, Exp::InductiveCtor(fin_decl, fnm, _)] = is_ctor(s_cat, "cat_s")? else {
        return None;
    };
    if !matches!(mood, Exp::InductiveCtor(_, m, _) if m == "dcl")
        || !matches!(fnm.as_str(), "fin" | "bse")
    {
        return None;
    }
    let Exp::InductiveCtor(cat_decl, _, _) = s_cat else {
        return None;
    };
    let spk = Iri::parse("urn:eigenius:lexicon:speaker").ok()?;
    let fin = Exp::InductiveCtor(fin_decl.clone(), "fin".into(), Vec::new());
    let s_fin = Exp::InductiveCtor(cat_decl.clone(), "cat_s".into(), vec![mood.clone(), fin]);
    let sem = Exp::App(Arc::new(it.sem().clone()), Arc::new(Exp::EigonAxiom(spk)));
    let mut sat = Item::from_parts(s_fin, sem, it.prov(), it.cost());
    sat.derivation = it.derivation.clone();
    Some(sat)
}

impl Parser {
    /// The grammar, the packed forest of `text` with every sense seeded and its [`clause_roots`], for
    /// tests of the chart.
    #[cfg(test)]
    pub(crate) fn forest_of(&self, text: &str) -> (&Grammar, Forest, Vec<NodeId>) {
        let tokens = self.tokenize(text);
        let identity = super::super::lemmatizer::Identity;
        let (leaves, _) = self.seed_leaves(&tokens, &identity, None, None, None, None);
        let forest = self.grammar.build_forest(&leaves, &tokens, true);
        let roots = clause_roots(&forest);
        (&self.grammar, forest, roots)
    }

    /// Packed-forest parse (D63 Option A, blueprint §11 3d): the shared attempt policy
    /// ([`Self::parse_widening`]) over the packed forest + lazy extractor
    /// ([`Self::parse_packed_at_cap`]), with **no beam rung** — packing bounds the chart, so only the
    /// sense cap can drop a needed sense and only the cap escalates. Reached only for
    /// index-independent, construct-free sentences (the router's guard), so it is equivalent to
    /// [`Self::parse_unpacked`] on those (the differential oracle, 3f).
    pub(super) fn parse_packed(
        &self,
        text: &str,
        lemmatizer: &dyn Lemmatizer,
        scope: Option<&[Iri]>,
    ) -> (Vec<Item>, Vec<OpenParse>, super::WidenTrace) {
        self.parse_widening(text, lemmatizer, scope, None, |cap, _beam, ranks| {
            self.parse_packed_at_cap(text, lemmatizer, scope, cap, ranks)
        })
    }

    /// One packed-forest parse at a fixed sense `cap` (the widen-loop body of [`Self::parse_packed`]):
    /// build the shared forest ([`Self::build_forest`]), extract the top span's readings
    /// ([`Extractor::best`]), and apply the felicity pop-filter ([`Self::classify_felicitous`]) — routing
    /// each survivor to the closed or open forest, exactly as [`Self::parse_at_cap`] does.
    fn parse_packed_at_cap(
        &self,
        text: &str,
        lemmatizer: &dyn Lemmatizer,
        scope: Option<&[Iri]>,
        cap: Option<usize>,
        ranks: Option<&BTreeMap<String, u32>>,
    ) -> (Vec<Item>, Vec<OpenParse>) {
        let tokens = self.tokenize(text);
        let n = tokens.len();
        if n == 0 {
            return (Vec::new(), Vec::new());
        }
        // Seeding is the PARSER's job (it needs the lexicon); driving the chart is the GRAMMAR's (it
        // does not). Hoisting the seed out of `build_forest` is what makes the packed driver
        // lexicon-free — it is handed the leaf cells and never asks where they came from.
        let (leaves, _drops) = self.seed_leaves(&tokens, lemmatizer, scope, cap, ranks, None);
        // Multiword preference (prefer a span-covering lexicalized multiword over its compositional
        // kind-compound). Kept through the ENTIRE cap-widen ladder, lifted only at the FINAL rung
        // (cap == SENSE_CAP_WIDEN_MAX): a sentence that widens for unrelated (sense-crowding) reasons
        // keeps its compounds collapsed instead of re-exploding, and coverage still falls back to the
        // compositional splits at the last rung, so `grammar-gap 0` holds. Safe to keep on through
        // widen because the overlap boundary-exception (`multiword_protected_splits`) stops an
        // overlapping multiword from gapping — otherwise it would stay gapping to the max rung and
        // explode there (the ×88 regression this cut had before the root fix).
        let prefer_multiword = !matches!(cap, Some(c) if c >= SENSE_CAP_WIDEN_MAX);
        let forest = self
            .grammar
            .build_forest(&leaves, &tokens, prefer_multiword);
        let mut extractor = Extractor::new(&self.grammar, &forest);

        let top = clause_roots(&forest);

        // Forest derivation trace (set `EIGENIUS_TRACE_FOREST`, see `chart::trace`): print HOW the
        // forest was built — the hyperedge tree, which cells combine under which rule at which split.
        // Fires once per cap attempt; the header carries the `protected_split` vector so a base-cap
        // run (integrity on) and a widened one (integrity off) can be diffed to name the edge
        // multiword span-integrity removed.
        if let Ok(spec) = std::env::var("EIGENIUS_TRACE_FOREST") {
            let mw_spans = super::super::chart::multiword_spans(&leaves);
            let protected =
                super::super::chart::multiword_protected_splits(&leaves, prefer_multiword);
            let header = format!(
                "===== FOREST TRACE cap={cap:?} prefer_multiword={prefer_multiword} \
                 multiword_spans={mw_spans:?} protected_split={protected:?} nodes={} tokens={:?} =====",
                forest.nodes.len(),
                tokens.iter().map(|t| t.surface()).collect::<Vec<_>>(),
            );
            eprint!(
                "{}",
                super::super::chart::trace::forest_trace(&forest, &tokens, &top, &spec, &header)
            );
        }

        // Ambiguity profile (set `EIGENIUS_TRACE_AMBIGUITY`, optionally to a core threshold; see
        // `chart::ambiguity`): how many structures the roots hold and which rules multiply them.
        if let Ok(spec) = std::env::var("EIGENIUS_TRACE_AMBIGUITY") {
            let threshold = spec
                .parse::<f64>()
                .unwrap_or(super::super::chart::ambiguity::DEFAULT_CORE_THRESHOLD);
            eprint!(
                "{}",
                super::super::chart::ambiguity::ambiguity_profile(
                    &self.grammar,
                    &forest,
                    &tokens,
                    &top,
                    text,
                    threshold,
                )
            );
        }

        // Gap-boundary localization (set `EIGENIUS_GAP_BOUNDARY`, see `chart::boundary`): when the
        // sentence produced NO top-span clause, say where the derivation stopped and which two
        // categories refused to combine there. Gated on `top.is_empty()` because that is the only
        // case it answers — a sentence that parsed has no boundary to find, and printing for it would
        // drown the gaps in a page run. Fires once per cap rung, like the trace above; the header
        // carries the cap so an early rung and the widened one can be told apart.
        if top.is_empty() && std::env::var("EIGENIUS_GAP_BOUNDARY").is_ok() {
            let header = format!(
                "===== GAP BOUNDARY cap={cap:?} nodes={} tokens={:?} =====",
                forest.nodes.len(),
                tokens.iter().map(|t| t.surface()).collect::<Vec<_>>(),
            );
            // The token-keyed binary rules are span-keyed, so only the parser holds what they need.
            // The instrument asks whether one actually COMBINES a seam's pair — not whether a site
            // merely exists there: `trig_appose_group` emits a site at every split of every cell, so
            // site existence is true everywhere and diagnoses nothing.
            let bin_rule_combines =
                |l_span: (usize, usize), r_span: (usize, usize), l: &Item, r: &Item| {
                    self.grammar
                        .binary_sites(&tokens, l_span.0, r_span.1)
                        .into_iter()
                        .filter(|site| site.left == l_span && site.right == r_span)
                        .any(|site| self.grammar.apply_bin_rule(site.rule, l, r).is_some())
                };
            eprint!(
                "{}",
                super::super::chart::boundary::gap_report(
                    &forest,
                    &tokens,
                    &top,
                    &self.grammar.layer,
                    &bin_rule_combines,
                    &header,
                )
            );
        }

        // An imperative has no finite clause over the full span: saturate its root verb phrase.
        let imperative_roots: Vec<NodeId> = if has_initial_imperative_verb(&tokens, &leaves) {
            forest.cells[0][n - 1]
                .values()
                .copied()
                .filter(|&id| is_imperative_root_vp(forest.nodes[id].rep.cat()))
                .collect()
        } else {
            Vec::new()
        };
        // Hole context for classification — identical to the unpacked path. Only the referent
        // (`EntityRef`, pronoun/possessor → D64) hole remains; the bare-plural/mass quantification hole
        // was retired with the kind-predication reshape (Phase B).
        let entity_ty = Exp::EigonClass(iri(ENTITY_IRI));
        let types_ok = eval_env(&entity_ty, &Rho::Nil, &self.grammar.env()).is_ok();
        let mut hole_specs: Vec<(String, Exp, HoleKind)> = Vec::new();
        if types_ok {
            for i in 0..n {
                for j in i..n {
                    hole_specs.push((hole_base(i, j), entity_ty.clone(), HoleKind::EntityRef));
                }
            }
        }

        // The felicity gate (the only type-check, at the top span) is the extractor's reading
        // function, so the budget is spent on felicitous normal forms: a structure is a meaning's,
        // and a reading the gate refuses takes no share.
        let classify = |it: &Item| self.classify_reading(it, types_ok, &hole_specs);
        let mut extracted = extractor.best(&top, CLASSIFY_BUDGET, classify);
        if extracted.items.is_empty() {
            extracted = extractor.best(&imperative_roots, CLASSIFY_BUDGET, |it| {
                saturate_imperative_vp(it).and_then(|vp| classify(&vp))
            });
        }
        report_extraction(&extracted, cap, text, forest.nodes.len());

        // Closed / open forests.
        let mut forest_out: Vec<Item> = Vec::new();
        let mut open: Vec<OpenParse> = Vec::new();
        for reading in extracted.items {
            match reading {
                FelicitousOutcome::Closed(c) => forest_out.push(c),
                FelicitousOutcome::Open(o) => open.push(o),
            }
        }
        Self::subsume_duplicates(&mut forest_out); // D3: collapse definitionally-equal readings
        forest_out.sort_by_key(|it| it.cost());
        forest_out.truncate(DEFAULT_FOREST_CAP);
        // The open readings stay in the order the budget took them, a structure's first before any
        // structure's second: the resolver closes a prefix of them (`MAX_RESOLVED_OPEN_PER_SENTENCE`),
        // and in cost order that prefix is a few structures' sense variants.
        {
            let mut uniq: Vec<OpenParse> = Vec::with_capacity(open.len());
            for o in open.drain(..) {
                let dup = uniq.iter().any(|u| {
                    u.item.sem() == o.item.sem()
                        && u.holes.len() == o.holes.len()
                        && u.holes.iter().zip(&o.holes).all(|(a, b)| {
                            a.var == b.var && a.ty == b.ty && a.kind == b.kind && a.count == b.count
                        })
                });
                if !dup {
                    uniq.push(o);
                }
            }
            open = uniq;
        }

        // Ambiguity attribution (`chart::attribute`): which span, which rule, which senses drive this
        // unit's reading count. Runs HERE — after the felicity filter and dedup — so a sense site can
        // be intersected against the readings that actually SURVIVED; attributing the raw forest
        // instead over-counts (~60x) and ranks nothing. `EIGENIUS_TRACE_ATTRIBUTION` prints the
        // per-unit block; the `dcg::attribution` roll-up (armed by the sweep) records it for the
        // cross-unit aggregate. Read-only: the parse result is already final above.
        let want_render = std::env::var("EIGENIUS_TRACE_ATTRIBUTION").is_ok();
        let want_record = super::super::attribution::is_enabled();
        if !top.is_empty() && (want_render || want_record) {
            let attr = forest.attribute(&tokens, &top, &forest_out, &self.grammar.layer);
            if want_render {
                if let Some(report) = attr.render(&join_surfaces(&tokens)) {
                    eprint!("{report}");
                }
            }
            if want_record {
                super::super::attribution::record(&tokens, &attr);
            }
        }

        (forest_out, open)
    }
}

impl Parser {
    /// The readings the felicity budget takes from the flat chart's full-span `candidates`: each
    /// classified (`classify`, the felicity gate) in cost order, at most [`MAX_READING_TRIES`], one per
    /// distinct reading, then spread over the structures of their normal forms
    /// ([`skeleton::spread_over_keys`] says why a flat cost prefix is wrong) and cut to
    /// [`CLASSIFY_BUDGET`] — what [`Extractor::best`] takes from a packed forest.
    fn budgeted_readings(
        &self,
        mut candidates: Vec<&Item>,
        classify: &dyn Fn(&Item) -> Option<FelicitousOutcome>,
        text: &str,
        debug: bool,
        cap: Option<usize>,
    ) -> Vec<FelicitousOutcome> {
        use super::super::chart::extract::Reading;
        let n_candidates = candidates.len();
        candidates.sort_by_key(|it| it.cost());
        retain_distinct_sems(&mut candidates, |it| it.sem());
        let distinct_sems = candidates.len();
        let mut seen: std::collections::BTreeSet<super::super::chart::extract::Key> =
            std::collections::BTreeSet::new();
        let mut readings: Vec<FelicitousOutcome> = Vec::new();
        for (k, it) in candidates.iter().enumerate() {
            if k == MAX_READING_TRIES {
                eprintln!(
                    "dcg::parse: {MAX_READING_TRIES} reading(s) tried of {distinct_sems} for \
                     {text:?} — extraction may be partial"
                );
                break;
            }
            if debug {
                eprintln!(
                    "  [parse-debug cap={cap:?}] classify candidate {k}/{n_candidates}\n      cat={}\n      sem={}",
                    super::super::pretty_term(it.cat()),
                    super::super::pretty_term(it.sem())
                );
            }
            if let Some(reading) = classify(it) {
                if seen.insert(reading.identity()) {
                    readings.push(reading);
                }
            }
        }
        let distinct = readings.len();
        let mut readings =
            crate::dcg::skeleton::spread_over_keys(readings, |reading| reading.structure());
        readings.truncate(CLASSIFY_BUDGET);
        if distinct > readings.len() {
            eprintln!(
                "dcg::parse: CLASSIFY_BUDGET dropped {} distinct reading(s) of {distinct} for {text:?}",
                distinct - readings.len(),
            );
        }
        if debug {
            eprintln!(
                "  [parse-debug cap={cap:?}] full-span candidates {n_candidates} → {distinct_sems} \
                 distinct sem(s) → {distinct} distinct reading(s) → {} taken (CLASSIFY_BUDGET)",
                readings.len()
            );
        }
        readings
    }

    /// Unpacked (flat, beamed) parse — the differential-oracle baseline, and the path the router takes
    /// for the combinatory-core spike and pied-piping. The shared attempt policy
    /// ([`Self::parse_widening`]) over the item-level CKY ([`Self::parse_at_cap`]), with
    /// [`Self::cell_beam`] as the escalation ladder's beam rung (the packed path passes `None` there).
    pub(super) fn parse_unpacked(
        &self,
        text: &str,
        lemmatizer: &dyn Lemmatizer,
        scope: Option<&[Iri]>,
    ) -> (Vec<Item>, Vec<OpenParse>, super::WidenTrace) {
        self.parse_widening(
            text,
            lemmatizer,
            scope,
            self.config.cell_beam,
            |cap, beam, ranks| self.parse_at_cap(text, lemmatizer, scope, cap, ranks, beam),
        )
    }

    fn parse_at_cap(
        &self,
        text: &str,
        lemmatizer: &dyn Lemmatizer,
        scope: Option<&[Iri]>,
        cap: Option<usize>,
        ranks: Option<&BTreeMap<String, u32>>,
        beam: Option<usize>,
    ) -> (Vec<Item>, Vec<OpenParse>) {
        let tokens = self.tokenize(text);
        let n = tokens.len();
        if n == 0 {
            return (Vec::new(), Vec::new());
        }
        // Parse-failure instrumentation (set `EIGENIUS_PARSE_DEBUG=1`): per-cell stats, flushed, so
        // the last line before an OOM/SIGKILL localizes the blow-up cell + cap level.
        let debug = std::env::var("EIGENIUS_PARSE_DEBUG").is_ok();

        // 1. Seed the leaf cells (shared with the packed path, §11 3c.3).
        let (mut chart, mut beam_drops) =
            self.seed_leaves(&tokens, lemmatizer, scope, cap, ranks, beam);

        // 2. Drive the chart. Seeding needed the lexicon; DRIVING does not — the grammar is handed the
        //    seeded cells and composes them, so the two CKY drivers are pure grammar operations.
        // Multiword-preference cut kept through the ENTIRE widen ladder (beam-first, then cap), lifted
        // only at the FINAL rung (both maxed) so a sentence that widens for unrelated reasons keeps its
        // compounds collapsed; the last rung re-admits the compositional kind-compound, keeping
        // `grammar-gap 0`. Mirrors the packed path above so the differential oracle holds.
        let prefer_multiword = !(matches!(cap, Some(c) if c >= SENSE_CAP_WIDEN_MAX)
            && matches!(beam, Some(b) if b >= CELL_BEAM_WIDEN_MAX));
        beam_drops += self.grammar.drive_unpacked(
            &mut chart,
            &tokens,
            beam,
            self.config.combinatory_core,
            prefer_multiword,
            debug,
        );
        if beam_drops > 0 {
            eprintln!(
                "dcg::parse: cell-beam (Lever B) dropped {beam_drops} items (beam={})",
                beam.unwrap_or(0),
            );
        }

        // 3. The forest: full-span `S` items whose assembled sem — once **NbE-
        //    reduced** (the determiner lambdas β-apply away to a normal form) — the
        //    kernel confirms inhabits `Prop`. Reducing first is essential: a
        //    composed determiner sentence is a redex-heavy `App(λ…, …)` tree, and
        //    `check_infer` cannot synthesize a bare lambda's type.
        // The hole context for classification (D64 carrier): for every span `[i,j]`, a referent hole
        // (`Entity`/`EntityRef`, a pronoun/possessor). The bare-plural/mass quantification hole was
        // retired with the kind-predication reshape (Phase B — bare plural/mass now commit to
        // `kind_of(t)`, `Parser::kind_raised_nps`). A candidate mentions only the hole vars it
        // actually carries; `classify_felicitous` filters to those.
        let entity_ty = Exp::EigonClass(iri(ENTITY_IRI));
        // Degenerate guard (preserved): if the hole type can't even be evaluated, fall back to the
        // closed-only path. Normally it evals fine.
        let types_ok = eval_env(&entity_ty, &Rho::Nil, &self.grammar.env()).is_ok();
        let mut hole_specs: Vec<(String, Exp, HoleKind)> = Vec::new();
        if types_ok {
            for i in 0..n {
                for j in i..n {
                    hole_specs.push((hole_base(i, j), entity_ty.clone(), HoleKind::EntityRef));
                }
            }
        }

        // Full-span candidates: a **finite** declarative/polar `S` (denotes `Prop`) or a
        // wh-question `Q(T)` (denotes `T → Prop`, D63 §8.5). The finiteness gate rejects a bare
        // base/infinitival clause as a standalone root; partial functors are dropped.
        // The top cell is unbeamed and can hold thousands of candidates over the full lexicon, and
        // each felicity check NbE-evals an impredicative-∃ GQ sem, so classifying all of them OOMs:
        // [`Self::budgeted_readings`] classifies the cheapest [`MAX_READING_TRIES`] and keeps
        // [`CLASSIFY_BUDGET`] readings.
        let mut candidates: Vec<&Item> = chart[0][n - 1]
            .iter()
            .filter(|it| {
                // Complete results: a **finite** declarative/polar `S` (denotes `Prop`) or a
                // wh-question `Q(T)` (denotes `T → Prop`, D63 §8.5). The finiteness gate rejects a
                // bare base/infinitival clause (`S[_,bse]`) as a standalone root; partial functors
                // are dropped. NOTE: the sem shape cannot discriminate here — a well-formed
                // determiner-subject clause is an unreduced `App` redex (subject-GQ applied to the
                // VP), structurally identical to a pathological reading; only β-reduction in the
                // felicity gate below tells them apart.
                is_finite_clause(it.cat()) || is_ctor(it.cat(), "cat_q").is_some()
            })
            .collect();
        let tried_imp_fallback = candidates.is_empty();
        let imp_fallback: Vec<Item> =
            if !tried_imp_fallback || !has_initial_imperative_verb(&tokens, &chart) {
                Vec::new()
            } else {
                chart[0][n - 1]
                    .iter()
                    .filter_map(saturate_imperative_vp)
                    .collect()
            };
        candidates.extend(imp_fallback.iter());
        let classify = |it: &Item| self.classify_reading(it, types_ok, &hole_specs);
        let mut readings = self.budgeted_readings(candidates, &classify, text, debug, cap);
        if readings.is_empty()
            && !tried_imp_fallback
            && has_initial_imperative_verb(&tokens, &chart)
        {
            let imp_candidates: Vec<Item> = chart[0][n - 1]
                .iter()
                .filter_map(saturate_imperative_vp)
                .collect();
            readings = self.budgeted_readings(
                imp_candidates.iter().collect(),
                &classify,
                text,
                debug,
                cap,
            );
        }

        // Split into the CLOSED forest (felicitous closed `Prop`) and the OPEN forest (felicitous
        // but carrying unresolved referent holes — D64).
        let mut forest: Vec<Item> = Vec::new();
        let mut open: Vec<OpenParse> = Vec::new();
        for reading in readings {
            match reading {
                FelicitousOutcome::Closed(c) => forest.push(c),
                FelicitousOutcome::Open(o) => open.push(o),
            }
        }
        Self::subsume_duplicates(&mut forest); // D3: collapse definitionally-equal readings

        // RANK + CAP (D63 §8.7 Stage B): order each forest by ascending cost — the sum
        // of the parse's leaf `sense_rank`s — so the most-frequent-sense readings come
        // first, then cap to [`DEFAULT_FOREST_CAP`]. WordNet sense-polysemy yields
        // 100s–1000s of well-typed parses for a short sentence (the felicity gate prunes
        // none of it), so an unbounded forest is unusable; the cap bounds it without
        // silent loss — the dropped tail is logged. Stable sort + cost 0 everywhere
        // (closed-class / demo entries) ⇒ no ranking or cap effect there (order
        // preserved, sizes well under the cap), so exact-count tests are unaffected.
        forest.sort_by_key(|it| it.cost());
        if forest.len() > DEFAULT_FOREST_CAP {
            let dropped = forest.len() - DEFAULT_FOREST_CAP;
            eprintln!(
                "dcg::parse: ranked forest capped {} → {DEFAULT_FOREST_CAP} \
                 (dropped {dropped} higher-cost / rarer-sense parses)",
                forest.len(),
            );
            forest.truncate(DEFAULT_FOREST_CAP);
        }
        // The open readings stay in the budget's order, as on the packed path.
        if open.len() > DEFAULT_FOREST_CAP {
            open.truncate(DEFAULT_FOREST_CAP);
        }
        (forest, open)
    }
}
