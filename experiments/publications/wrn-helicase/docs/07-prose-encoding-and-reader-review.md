# WRN study — review of the prose encoding, claim bridges and Epistemic Reader

Review of `prose/`, `website/src/pages/examples/wrn-helicase.astro` (with `website/src/scripts/wrn-reader.ts`
and `public/data/wrn-epistemic-reader.json`), and the five "audit discrepancies" the reader shows. Reviewed
2026-12-09 at `ab696d46`.

The mechanical claims hold. The grounding and certification claims do not: the 660 "warranted" prose
claims rest on per-sentence implications asserted by a locator table, the compression gate cannot fail,
the reader labels computed results "Verified", and three of the five published "discrepancies" are errors
of ours. Nothing below is fixed yet; [§4](#4-dependencies-between-the-fixes) orders the work.

## 1. What holds

- `validate-esl-chain --snapshot … --check-compression-gate` over the 24 README layers (release binary
  rebuilt at `ab696d46`): 7,582 resources, 0 errors, 0 gate violations, 2 min.
- Layer counts match the README: 660 `justification:Conclusion`, 24 `align:CompressionRecord`,
  22 `align:ExemptionRecord`, 58 `encoding:CutItem`.
- `wrn-reader.ts` passes `tsc --strict --skipLibCheck`.
- `cargo test -p eigenius-statistics --test wrn_phase1_recompute` passes. It asserts only that each plan's
  verdict is `Holds`, no p-value.

## 2. Issues — prose encoding (`prose/`)

### 2.1 Claim bridges are assigned by section, not by content

- `assign_thread()` ([build_claim_bridges.py:782](../prose/build_claim_bridges.py)) maps each sentence to
  one of 28 evidence threads by locator (section/paragraph/sentence id) plus 31 per-ordinal overrides.
- Each claim gets `bridge_claim_N : justification:Declaration` asserting `E_thread → P_sentence`,
  attributed to `wdoc:encoding_agent`, and `concl_claim_N` = `app(declared(bridge_claim_N), E_thread)`.
  The kernel checks that the term is well-typed; the evidential content is the declared implication.
- Examples from `wrn-claim-bridges.esl`:

  | CNL # | Sentence | Antecedent (thread) |
  |---|---|---|
  | 663 | Cells were washed three times with deionized water for 5 min to remove unbound crystal violet. | `SelectiveViabilityDependence("WRN","MSI")` (competitive-growth ANOVA) |
  | 695 | One untreated control mouse was euthanized before day 15 due to tumor ulceration. | xenograft lme4 LRT |
  | 450 | Results from the companion study also support the design of WRN helicase inhibitors for MSI cancers. | this paper's capstone synthesis |
  | 1 | Synthetic lethality is an interaction between two genetic events. | `SyntheticLethalityExploitable("anticancer_therapy")` |

- Threads by count: competitive-growth ANOVA 69, γH2AX/53BP1 83, p-p53 emmeans 58, xenograft LRT 44,
  telomere FISH 37, … (full tally: `grep -oE 'grounded via [^(]*' prose/wrn-claim-bridges.esl | sort | uniq -c`).
- `justification.esl` allows declared vocabulary bridges, and says a quantified bridge plus `instantiate`
  lets one bridge serve many claims. The generator instead writes 660 unquantified per-sentence bridges.
  Protocol and methods sentences are the authors' assertions; their ground is `declared` by `wdoc:authors`.

- Fixed 2026-12-12 (`build_claim_bridges.py`, "GROUND KINDS"). The locator bridge is gone; `assign_thread`
  only files a sentence under a topic. Each of the 672 warranted sentences has one of three grounds
  (current counts after the chain-gap closures and two reviews below; initial 660-claim pass was 609 / 42 / 9):

  | Kind | n | Grounds |
  |---|---:|---|
  | `authors` | 606 | `app(declared(reading_claim_k, Asserts(unit) -> P), declared(unit, Asserts(unit)))`; unit trace attributed to `wdoc:authors` in `wrn-document-model.esl` |
  | `chain` | 59 | `app(declared(readout_claim_k, R -> P), <thread grounds of R>)`, listed in `CHAIN_READOUTS` (`51` statistical/wrapped-R results + `8` byte-checked direct dataset observations); no sum with the authors ground, so the sentence is unsupported without the thread |
  | `citation` | 7 | `app(declared(citing_claim_k, L -> P), declared(warrant, L))`, listed in `CITATION_READOUTS` |

  24 layers validate, 8,301 resources, 0 errors; a copy whose ground cites an undeclared resource fails
  with `TermIllTyped`. Null results ("spared", "no significant increase") are `authors`.
- Independent review, 2026-12-12 (fresh agent, read-only; 71 chain, 19 citation and 333 authors sentences
  examined). Applied after checking each against the data slices and `chain/08a`: 23 chain → authors
  (nulls #53, #148, #354, #355, #384; interpretation #369; MSS contrasts the ED Fig. 5 program does not fit
  #225, #228, #229; all 15 legend values, six of them from Fig. 3c / 4c data no program reads); 7 citation →
  authors (#1–3 definition; #454, #488, #508, #513 say what this study did with a cited method); #84
  authors → chain; premises widened for #14, #163, #236, #442; #287 re-grounded on the 53BP1 foci program;
  `leaves` now read off each grounds term.
- Second opinion, 2026-12-12, applied: the doubtful sentences #47, #55, #88, #161, #289, #387 and
  #39, #278, #279 → authors; #96 names both results (mutator load and WRN dependency); #18 and #367 kept.
  A unit resting on several threads now takes the weakest status (declared < derived < verified <
  observed; was the first thread's), so #14 and #236 read Derived. In the Publication tab the inspector
  shows a thread's plot and switches only for a sentence that rests on it; an authors sentence gets a
  "Topic" card. Declared badges carry the basis: Authors, Citation [n], Deduction.
- Chain gaps the review found (result stated, no thread): #52 PCR-based MSI classification, #89 and #91
  lineage comparisons, #95 Spearman in MSI-predominant lineages, #220 and #222 GSEA, #382 RPL22L1 rank,
  #409 clonogenic rescue. `dd_achilles` and `dd_drive` carry tier `reproduced_external_r` but their cert is
  a bare declaration. #153 and #223, the direct statements of the xenograft and p-p53 results, are cut.
- Chain gaps closed, 2026-12-12:
  - Added 8 SHA-256-checked `SampleSetResource`s + `StatisticalAnalysisPlan`s (`29` total) and 5 kernel-recomputed
    `justification:Conclusion`s (`20` total) in `03-phase1-recompute-plans.esl` / `04-phase1-recompute-conclusions.esl`
    for PCR-based MSI in Achilles & DRIVE (#52), predominant- vs. rare-lineage WRN dependency (#89), lineage
    biomarker precision (#91), Spearman within MSI-predominant lineages (#95), and 15-day clonogenic MMR rescue
    & MLH1-KO reversal (#409, #410).
  - Added wrapped-R provenance & conclusions in `08a-program-provenance.esl` / `08-phase3-invivo-mechanism.esl`
    for `dd_achilles` (#50), `dd_drive` (#51), `RPL22L1` rank #2 in Achilles & DRIVE (#382, #58), and `gsea_mech`
    G2-M/E2F depletion (#220) & p53 pathway enrichment (#222), upgrading `dd_achilles` and `dd_drive` from
    `Declared` to `Derived`.
  - Added `prose/reading-pins.tsv` (#153, #154, #410), rewrote garden-pathed #223, and reran `run_prose_to_esl.py`
    with `wrn-agent.esl` loaded ahead of the document model (`694 / 740` landed, `46` cuts; `672` warranted:
    `54` `chain`, `9` `citation`, `609` `authors`; `24` layers, `8,280` resources, `0` errors).
- Open: the one-leaf authors ground (re-attribute `wrn_prose:claim_k` to `wdoc:authors`) as a comparison;
  null results.

- Second independent review, 2026-12-12, after the chain gaps were closed (672 sentences landed; 24 layers,
  8,280 resources, 0 errors). Now 614 `authors`, 51 `chain`, 7 `citation`; units Recomputed 22, Derived 18,
  Declared 443 (437 Authors, 5 Citation, 1 Deduction), cut 26, exempt 22. Applied:
  - `chain` → `authors`: #220, #222 (`gsea_mech_yields_g2m_e2f` and `gsea_mech_yields_p53` in `chain/08a`
    declare `DepletesProliferationSignatures` / `EnrichesP53PathwaySignature`; `programs/mechanism/gsea-mech.R`
    emits only `CausesCellCycleArrest` and records E2F without a gate), #287 (states γH2AX and 53BP1 foci;
    only the 53BP1 program supports it). `citation` → `authors`: #152, #455.
  - Status, leaves and thread dependencies are read off each sentence's own grounds term (`term_shape`,
    `shape_status`, `depends_on`); the hand-set `depends` lists and the `tier` test are gone. A term is
    Recomputed only if every observed leaf is a sample set and it has no bare declared premise, so
    `exo_dispensable_recomputed` (bare literature premise) reads Derived. #52, #89, #95, #382, #409, #410
    rest on evidence no thread node carries: they depend on no node and no reader switch affects them.
- Open from that review: fix `gsea-mech.R` to emit the two declared propositions (then #220, #222, and #221
  with an apoptosis gate, can be `chain`); thread nodes for the eight new conclusions; a check that a
  wrapped-R declaration matches what its program emits; `xenograft-lme4` gates on P without the sign (#153);
  ED Fig. 1b MSS counts 292 / 253 vs the legend's 291 / 252 (#52); the two `dd-rpl22l1-*-program.json` are
  untracked and absent from `demo/wrn-helicase/run.sh`; thread labels and the hand-set `leaves` in
  `PROOF_THREADS` name evidence ten certs do not use; `docs/03` still calls sheet "ED Fig 10f" a decoy.
  Doubtful, kept: #52, #153, #189, #191, #410; #146 needs a ruling (null, or the E84A rescue).
- Rulings and remaining chain/reader items closed, 2026-12-12 (`24` layers, `8,301` resources, `0` errors):
  - Rulings applied: `#146` kept `authors`; `#189`, `#191`, `#410` → `authors`; `#52` upgraded to two-screen
    GDSC multiplex-PCR `limma` (`dd-gdsc-limma-program.json` + `dd-gdsc-drive-limma-program.json` →
    `wrn:concl_dd_gdsc_two_screen`, `Derived`).
  - GSEA programs fixed: `gsea-mech.R` / `gsea-mech-program.json` now gate `E2F_TARGETS` (`padj = 2.50e-49`)
    and `APOPTOSIS` (`padj = 6.00e-4`) on `padj < 0.05`, paired with single-proposition D56 wrappers
    `gsea-{proliferation,apoptosis,p53}-program.json` → `wrn:concl_gsea_transcriptional`; `#220`, `#221`,
    and `#222` promoted to `chain` (`Derived`).
  - Automated `08a` ↔ R-program check added in `prose/build_program_inputs.py` and
    `kernel/tests/wrn_phase3.rs` (`wrn_08a_declarations_match_r_program_outputs`), enforcing that all 17
    wrapped-R declarations in `08a-program-provenance.esl` match an existing `*-program.json`'s
    `r_eigon_set_proposition` predicate/arguments and that all `r_eigon_set_f64` keys are declared in
    `00-wrn-vocabulary.esl`.
  - `xenograft-lme4-program.json` now sets `Dox` levels `c("N", "Y")`, records `wrn:vivo_dox_slope`
    (`-29.45 mm^3/day`), and gates on `pval < 0.05 && slope_dox < 0` (#153).
  - All 8 new conclusions added as first-class threads in `PROOF_THREADS` and `NODE_SPECS` (`36` nodes,
    `43` edges, `16` empirical plots, `0` orphan `chain` sentences), hand-set `leaves` deleted from
    `PROOF_THREADS`, all stale thread/node labels trimmed to match their certificates, dynamic Tab 3 badge
    counts wired in `wrn-reader.ts`, all new programs wired into `demo/wrn-helicase/run.sh`, and
    `docs/03-recompute-findings.md` corrected across all §5 items (`F1`–`F4`, `F7`, `F8`, `F14`, `F14b`,
    plus `F5` ED Fig. 1b `292 / 253` vs caption `291 / 252`).
  - Final tally: `614` `authors`, `51` `chain`, `7` `citation`; units Recomputed `21`, Derived `21`,
    Declared `441` (`435` Authors, `5` Citation, `1` Deduction), Open cut `26`, Exempt `22`.
- Counterfactual pass, 2026-12-13 (§3.2; `24` layers, `8,315` resources, `0` errors). Current tally, read
  from the regenerated bundle:
  - Grounds unchanged: `614` `authors`, `51` `chain`, `7` `citation`.
  - Units: Recomputed `21`, Derived `22`, Declared `440` (`435` Authors, `5` Citation, `0` Deduction),
    Open cut `26`, Exempt `22`. One unit moved: `wdoc:u0006` Declared (Deduction) → Derived.
  - Nodes: Recomputed `18`, Derived `14`, Declared `3` (`L-SL`, `H1-MSI`, `R-TELO`), Observed `1` (`OBS-MSI`).
    Two moved: `D-HELICASE` and `D-C911` Declared → Derived; each now inlines a recomputed premise
    (`C-VAL`, `C-VIVO`).
  - A `chain` sentence takes its term from the chain (`chain_terms.py`): `concl("name")` inlines a
    conclusion's grounds term with its alternatives, `applied("name")` one plan or program declaration
    applied to its recorded inputs, `one_of(a, b)` joins two readouts with `sum_l`. #114 has two readouts
    (the ANOVA plans, or the two biological-unit conclusions).
  - Status is read from the support export per alternative (no observed leaf → Declared; observed data alone after discounting the prose claim's `wrn_bridge:readout_claim_*` linguistic bridge → Observed; a bare declared premise or an observed leaf that is not a sample set → Derived; otherwise Recomputed); a conclusion takes its strongest alternative, a unit the weakest of its `chain` sentences. `shape_status`, `term_shape` and `depends_on` are gone. Source files reached through lineage are switches and do not change a status.
- Direct pinned-dataset observation pass, 2026-12-13 (`24` layers, `8,315` resources, `0` errors):
  - Audited all `435` `Declared · Authors` units against the bytes of the pinned data slices. Promoted `8` CNL claims (`#47`, `#48` in `wdoc:u0018`; `#85`, `#86` in `wdoc:u0044`; `#90` in `wdoc:u0046`; `#259` in `wdoc:u0160`; `#478` in `wdoc:u0310`; `#694` in `wdoc:u0489`) to `observed_dataset(...)` readouts over `OBS-MSI` (`wrn_supplementary_table_1.csv`) and `MOESM3` (`wrn_sourcedata_Fig2_MOESM3.xlsx` sheet `Fig 2d`), backed by completeness-and-provenance byte checks in `extract/extract_samplesets.py --check`.
  - Tally at that step: grounds `606` `authors`, `59` `chain`, `7` `citation`.
- Ground-combination color code pass, 2026-12-13 (§3.1, §3.2):
  - Removed scalar status grading (`STATUS_ORDER`, `Recomputed` vs `Derived`, and `Deduction`) in `grounds_support.py`, `build_reader_bundle.py`, and `wrn-reader.ts`, replacing it with a discrete 7-swatch color code over the non-empty subsets of `{Verified, Observed, Declared}` (discounting encoder `wrn_bridge:readout_claim_*` linguistic alignment declarations so direct dataset readouts remain pure `{Observed}`), recomputed live across currently standing alternatives when counterfactual switches toggle.
  - Current tally:
    - Claims (`740`): `{Observed}` `8`, `{Observed, Declared}` `51`, `{Declared}` `613` (`606` Authors, `7` Citation), Exempt `22`, Open cut `46`.
    - Units (`531`): `{Observed}` `5`, `{Observed, Declared}` `43`, `{Declared}` `435` (`430` Authors, `5` Citation), Exempt `22`, Open cut `26`.
    - Argument nodes (`36`): `{Observed}` `1` (`OBS-MSI`), `{Observed, Declared}` `32`, `{Declared}` `3` (`L-SL`, `H1-MSI`, `R-TELO`); `{Verified}` combinations `0` (the WRN chain contains no `verified(...)` proof leaves).

### 2.2 The compression gate cannot fail

- In all 24 records `align:required_qualifiers` = `align:discharged_qualifiers`; `build_claim_bridges.py`
  writes both lists.
- `check_compression_gate` ([validate-esl-chain.rs:55](../../../../crates/eigenius-encoding/src/bin/validate-esl-chain.rs))
  checks required ⊆ discharged within the record. It does not read the summary claim. The
  `align:discharged_qualifiers` description in `ontologies/align/align.esl` has the same shape.
- A real drop it should catch: abstract claim 14 ("WRN was selectively essential in MSI models in vitro and
  in vivo") omits claim 89 ("The rare-lineage MSI cell lines were less dependent on WRN than typical-lineage
  MSI models"). `comp_abstract_14` marks 89 discharged.
- All 24 records are attributed to `wdoc:authors` (Chan et al.); the script wrote them.
- The fix is in `align.esl` and the validator: a discharge must be a separate attributed resource, or the
  gate must check the summary proposition.

### 2.3 Readings are unreviewed and a measurable share is wrong

- `reading-adjudications.tsv`: 665 rows, all `uncertain`; the run used `--partial` (58 cuts). The D103 §3.2
  Phase-3 exit gate (0 `uncertain`, 0 cuts, human `prov:Agent`) is not met; Phase-4 certification is built
  on it anyway.
- Random sample of 20 landed readings: 5 wrong.
  - "DNA repair processes are attractive synthetic-lethal targets" → `kind_of(A) = kind_of(B)`.
  - "All experiments in Extended Data Figure 6 were performed twice" → `the_count(ni_data_figure, 6)`
    although `panel_ed_fig_6` is declared. Same for ED Fig. 7 (number lost) and 10 (`the_count(…, 10)`);
    the designator is used only in subject position ("Extended Data Figure 6 shows …").
  - "Delayed onset of Werner syndrome suggests that …" → intransitive `suggests` ∧ `Possible(…)`.
  - "… across five planes with a 0.08 μm step size" → step size dropped.
  - "Academic collaborators provided cell line HCT116 and its chromosome-transfer derivatives" →
    coordination nested inside a compound.
- False identity in 13 of the 81 "was/were V-ed + preposition" sentences, e.g. "Fractionated proteins were
  transferred to PVDF membranes" → proteins = membranes; "Xenograft tumors were harvested at scheduled time
  points" → tumors = harvest. This is the predicative-`is_a` family. `claude-sonnet-5-5` selected these
  readings rather than returning `NONE FAITHFUL`.
- Lexicon: UMLS `C4224854` "React" (Organic Chemical) appears in 14 claims that mention no such substance
  (e.g. for "deionized", "euthanized", "maximum-intensity"). Those words are absent from the `ranks.json` word
  lists, so the sense ranker never chose it; the defect is in the snapshot.

### 2.4 Provenance

- `wdoc:encoding_agent` describes itself as a "Deterministic … pipeline" (`wrn-agent.esl`); the readings were
  selected by `claude-sonnet-5-5`. All 682 claim traces are attributed to it.
- `wrn:bridge_viability` ([chain/03-phase1-recompute-plans.esl:860](../chain/03-phase1-recompute-plans.esl)),
  attributed to `wrn:authors`: the rationale requires MSS lines to be spared; the proposition's antecedents are
  only the KM12 and OVK18 `mean_diff < 0` results. 69 prose claims ground through it.

### 2.5 Exemptions

`exempt_u0492` (no blinding) and `exempt_u0493` (no sample-size calculation) are exempted as non-empirical.
They are methodological facts about the evidence and should be encoded as claims.

### 2.6 Repository growth

Each regeneration commits a new 13 MB `selections.json.gz` plus diffs of 10⁵ lines in `wrn-prose-claims.esl`
(6.4 MB), `wrn-claim-bridges.esl` (5.2 MB), `ranks.json` (5.6 MB) and `grounding-index.json` (2.5 MB).

## 3. Issues — Epistemic Reader (`website/`, `prose/build_reader_bundle.py`)

### 3.1 Status labels are hand-set and contradict the governing paper

- 16 argument nodes and 231 units show "Verified" (green). The label comes from `warrant_category` in
  `NODE_SPECS` ([build_reader_bundle.py:499](../prose/build_reader_bundle.py)).
- The chain's grounds for those nodes have the shape `app(declared(bridge), app(declared(plan_yields), observed(sampleset)))`
  — `Computed` per `justification.esl`, which "never yields a Verified ground". The chain contains no
  `verified(` term outside comments.
- `judgements-and-warrants.tex` §Deprecated lists "grades assigned … by the importer that wrote the resource".
- The reader shows CNL #663 (the wash step) as Verified next to its own gloss "cell is a React water".
- *Interim, 2026-12-12:* the display label is now "Recomputed" (reader legend, status chips, site copy). The
  label is still hand-set per node and inherited by every sentence on its thread; CNL #663 now reads "Recomputed".

- Fixed 2026-12-12: `shape_status` in `build_claim_bridges.py` reads each sentence's and thread's status off
  its grounds term (no observed leaf → Declared; declared functions over SampleSets with no bare declared
  premise → Recomputed; external program over a pinned file/table or mixed synthesis with a bare declared
  premise → Derived), and a unit takes the weakest status across the `chain` sentences it carries, else
  Declared. `NODE_SPECS` no longer carries `warrant_category`. Changes: `helicase_required` Recomputed →
  Declared, `not_telomere_fish` Derived → Declared, `exo_dispensable_recomputed` and `main_synthesis`
  Recomputed → Derived (`dd_achilles` and `dd_drive` Derived once grounded on pinned CERES/DEMETER2 matrices
  via `08a-program-provenance.esl`). Unit tally on 2026-12-12: Recomputed 21, Derived 21, Observed 0,
  Declared 441 (435 Authors, 5 Citation, 1 Deduction), Open cut 26, Exempt 22.
- Updated 2026-12-13 (earlier pass): statuses read from the kernel's support export (`Recomputed` 21, `Derived` 22, `Observed` 5, `Declared` 435).
- Closed 2026-12-13: retired scalar status grading altogether in favor of a discrete 7-swatch color code over the non-empty subsets of `{Verified, Observed, Declared}` (`grounds_support.py`, `build_reader_bundle.py`, `wrn-reader.ts`, `wrn-reader.css`), matching `judgements-and-warrants.tex` §6 directly (`Computed` = `{Observed, Declared}`, `Sampled` = `{Observed}`, `0` `Verified` leaves in WRN). Every statistical plan and wrapped-R thread now carries `{Observed, Declared}` (`32` nodes, `43` units); `OBS-MSI` and `5` direct dataset-readout units carry `{Observed}`; `3` non-empirical/literature nodes and `435` prose units (`430` Authors, `5` Citation) carry `{Declared}`.

### 3.2 Counterfactuals run on a hand-written graph

- `survives_without` is evaluated in the browser ([wrn-reader.ts:395](../../../../website/src/scripts/wrn-reader.ts))
  over `NODE_SPECS` lanes. Four nodes have multiple lanes; the chain has 0 `sum_l`/`sum_r`.
- Disabling both competitive-growth lanes marks 139 units unsupported, including "The medium was supplemented
  with 10% FBS", "Calipers measured tumors twice weekly" and CNL #663 — §2.1 made visible.
- Fixed 2026-12-13. The graph is derived from the chain:
  - `validate-esl-chain --emit-support` writes `prose/grounds-support.json`: the kernel's `support` of each
    of the 831 conclusions, the lineage of 38 observed leaves, the declared rules and premises, the stack
    size. Lineage follows `prov:ObservationTrace → prov:was_generated_by → prov:used`: a trace names the run
    that put the observation on chain (extraction or slice derivation) and the run names the pinned files
    it read; the resource's own `prov:was_generated_by` still names the assay or data release.
  - `build_reader_bundle.py` reads nodes, lanes, switches and edges from that export (`grounds_support.py`).
    A node is a thread's chain conclusion; a lane is one minimal alternative closed over lineage; a node
    stands while every switch of one lane is on; an edge B → A is drawn where a lane of A contains a whole
    alternative of B. `NODE_SPECS` carries titles, stages and metrics only.
  - The chain has `sum_l` where a result has several analyses: `C-WRN` 4 alternatives, `C-VAL` 2, `C-APOP` 2,
    `C-DSB` 2, `D-TP53` 4; `D-ONTARGET`, `D-EXO` and `D-HELICASE` inherit `C-VAL`'s two; `C-MAIN` has 64
    alternatives, 32 minimal. 36 nodes, 36 edges (was 43), 143 switches (83 declared rules, 8 declared
    premises, 52 observed inputs and source files).
  - Switching off the ED Fig. 3 Source Data workbook, which both `C-VAL` analyses read, breaks 5 nodes
    (`C-VAL`, `D-ONTARGET`, `D-EXO`, `D-HELICASE`, `C-MAIN`) and marks 7 units unsupported (was 139 for the
    two competitive-growth lanes). Switching off the published ANOVA plan alone breaks nothing: the lme4
    alternative carries `C-VAL`.
  - Checked in a headless browser on the built page: 36 nodes render, no console errors, and for 85
    switch-off sets (each of `C-MAIN`'s 81 switches alone, plus four on `C-VAL` and `C-WRN`) the nodes the
    page marks unsupported equal those recomputed from the bundle. 38 of `C-MAIN`'s 81 switches break it
    alone.
  - `kernel/tests/wrn_phase2.rs` (`wrn_conclusions_project_their_alternatives`) asserts the projections of
    `C-WRN` and `C-VAL` on the terms decoded from the chain; `extract/extract_samplesets.py --check` fails
    when an extraction run's `prov:used` differs from the files its recipe opens.
  - The reviewer's edge calls and how each was implemented: [08-counterfactual-edge-calls.md](08-counterfactual-edge-calls.md).
  - Closed 2026-12-13: each alternative of every node, claim, and ESL Bridge target carries its `{Verified, Observed, Declared}` ground subset in the bundle, and `evaluateCounterfactuals()` / `evaluateEslTarget()` recompute the active ground-combination color live over the currently standing alternatives (or mark the item `Unsupported` when zero alternatives stand).

### 3.3 Volcano plots mix two statistics on one axis

WRN's y is hardcoded from limma (`23.32`, `44.84`); every other gene uses a normal-approximation Welch
statistic, capped at 21.5 / 28.0 (no gene reaches the cap). Same statistic for WRN, from the builder's own code:

| Screen | WRN plotted | WRN, same statistic | Runner-up (RPL22L1) |
|---|---:|---:|---:|
| Achilles | 23.32 | 8.0 | 6.0 |
| DRIVE | 44.84 | 9.3 | 8.66 |

Plots show ~1 in 220 (Achilles) / 1 in 110 (DRIVE) genes plus highlights, undisclosed; y label
`-log10(P / Q)`. The Achilles subtitle says 517 lines; the plot uses 32 MSI + 413 MSS = 445. A code comment
says "every 350th"; the code takes every 220th.

*Fixed 2026-12-12:* every gene, WRN included, is plotted with the Welch statistic (WRN 8.0 / 9.3, uncapped). The
subtitle states the statistic, the group sizes (32 vs 413; 34 vs 327), the sampling, and the paper's limma Q;
the "#1" label and the 517/398 line counts are gone.

### 3.4 Help text and site copy state things that are false

- Compression card: the gate "verifies that every required scope caveat … is preserved" (§2.2).
- Formalization card: the bridge is "the justification:Conclusion proving this prose claim from the evidence chain" (§2.1).
- "Machine-Checked Audit Finding": the five findings and every node p-value are string literals in
  `build_reader_bundle.py` (`DISCREPANCIES`, `NODE_SPECS`); nothing ties them to a computation.
  *Fixed 2026-12-09:* the card is now "Recomputation Finding" and its help text says the text is written by hand
  from `recompute/` output. The node p-values are still literals.
- Homepage CTA "Explore a verified Nature paper"; `examples.astro` "497 / 531 sentences grounded".
- *Fixed 2026-12-12:* the compression and formalization help texts say what the gate and the bridge do; the CTA
  reads "Explore a recomputed Nature paper"; "grounded" → "linked to evidence"; "machine-checked", "verified
  publication" and "proof threads" removed from the reader and its page.

### 3.5 Three of the five displayed discrepancies are ours

See §5. The reader shows F4, F7, F14b and F3 with the errors listed there, publicly, as machine-checked.
*Fixed 2026-12-09:* `DISCREPANCIES` rewritten from §5. Each finding carries a `status` (`paper_error`: F1, F3;
`question`: F4, F14b; `reproduces`: F7) that sets its icon (⚠ / ? / ✓). The F4, F7 and F14b node metrics, lane
labels and plot subtitles no longer repeat the old claims. `docs/03-recompute-findings.md` corrected 2026-12-12 per §5.

## 4. Dependencies between the fixes

1. Reclassify the prose grounds (§2.1): authors' assertions → `declared` by `wdoc:authors`; claims whose
   proposition states a computed readout → bridge from that readout (quantified, `instantiate`d);
   cited background → CiTO warrant. Drop the locator table.
2. Reshape `CompressionRecord` discharge and the gate (§2.2) — Rust + `align.esl`.
3. Human adjudication of readings (D103 §3.2) before any certification claim (§2.3); fix the passive-PP
   false identity and the designator-after-preposition gap in the grammar; remove `C4224854` from the snapshot.
4. Derive reader statuses and counterfactuals from the chain's grounds terms (a `support` walk), not from
   `NODE_SPECS` (§3.1–3.2). Depends on 1. Done 2026-12-13.
5. Volcano: one statistic for all genes (§3.3). Independent.
6. Correct `DISCREPANCIES` and `docs/03-recompute-findings.md` per §5. Independent; do before the author sees the site.
   `DISCREPANCIES` done 2026-12-09; `docs/03-recompute-findings.md` done 2026-12-12.
7. Site copy ("verified") after 1–4.

## 5. Corrections to the recompute findings (`docs/03-recompute-findings.md`) and the reader's discrepancy lens

Re-derived on 2026-12-09 from the pinned slices; scripts in [`recompute/`](../recompute/) (`bash recompute/run.sh`).
A note for the paper's first author covering the same five points was written from these results.
Where the authors' code reads the undeposited `NatureDataSpreadsheet_190218_reformattedforstats.xlsx` (`WRN_stats_calcs.Rmd`), `recompute/prepare.py` rebuilds the input from the Source Data; a rebuild counts only once it reproduces the published P value.

| Finding | Recorded | Re-derived |
|---|---|---|
| F1 (ED 2c) | n = 54 vs 51; "stale count"; F2's NA/NaN 54 "a coincidence" | n = 51 holds. The 48 never-screened MSI lines are all coded `avg_WRN_dep = "NaN"` (screen columns use "NA"); keeping them gives 99 pairs for all MSI and 54 for MSI-predominant lineages. The ED Fig. 2b legend gives the same split, which needs no dependency value: 54 MSI-predominant + 45 infrequent-lineage = 99. The paper's 54 therefore equals its own ED 2b count; doc 03's "the two 54s are a coincidence" missed this. ED 2b's P = 1.7×10⁻⁹ reproduces on those 54 vs 45 lines (1.68×10⁻⁹; screened only, 37 vs 14: 2.7×10⁻⁷). Its MSS n = 541 is the screened count while the plot code (`generate_figs.Rmd:316`) applies no screening filter and would draw all 1,218 MSS lines (the figure shows MSS as a violin without points, so the plotted n cannot be read off it), and its "signed-rank" test is the code's unpaired rank-sum. The main text also says "51 unique MSI … represented by one or both screening datasets" and counts 37 + 14 MSI lines. The paper's P < 2.2×10⁻¹⁶ is `cor.test` returning 0: AS 89's Edgeworth series turns negative beyond rho ≈ −0.735 and R clamps it. The exact permutation P is 1.7×10⁻⁹ (importance sampling, `recompute.R`; t approximation 5.0×10⁻¹⁰). |
| F4 (ED 3b) | 6 reps are "technical"; pseudoreplication; guide-mean t-test P = 2.3×10⁻³ | The legend says "n = 6 biological replicates". The point is guide as fixed vs random effect: tested against the guide mean square, F(1, 3) = 264.8, P = 5.0×10⁻⁴ (= pooled t-test on the 5 guide means; 2.3×10⁻³ is Welch). The ML LRT (2.15×10⁻⁶) is anticonservative with five groups. All four lines reproduce from MOESM6; OVK18 goes from 1.2×10⁻⁷ to 0.011 with guide as a random effect. |
| F7 (ED 5) | p21 "fails" in KM12 (−0.074); paper only "characterizes" | Not a discrepancy. The legend states "KM12 is a p53-impaired MSI cell line" and KM12 p21 = −0.032; −0.074 is the same value in ln. All ED 5 log10 fold-changes and cell counts reproduce exactly. |
| F14b (ED 6a/d) | dropping pan-nuclear cells inverts the sign; +7.3 | Not a discrepancy. The workbook labels pan-nuclear cells exactly per Methods (intensity ≥ 12,000). +7.3 depends on our own ceiling imputation. In KM12/SW48 the γH2AX response is the pan-nuclear fraction (12.6% → 52.0%/48.1%; 0.7% → 33.5%/13.5%), not discrete foci. Apple-53BP1 discrete foci do rise (KM12 2.68 → 5.09/4.95; OVK18 1.67 → 3.46/3.14). |
| F14 (ED 6c) | OVK18 log10 fold-change 0.144 vs the paper's 0.147, "essentially exactly" | Not a discrepancy. 0.147 is the mean of the two per-guide means minus control (0.1468); 0.144 pools the knockout cells. ES2 gives 0.055 either way. |
| F3 (ED 10) | sheet "ED Fig 10f" is a corrupted decoy (`0.10, 9.19, 9.19`); blocks unlabelled | Our parse dropped the exponent: the cells are 0.1049, 9.19E-2, 9.19E-2. "ED Fig 10f" is the clonogenic staining data (legend's "e") and reproduces its P values exactly (3.59×10⁻⁶, 8.47×10⁻⁸, 2.83×10⁻⁸). All blocks are titled with their condition. Real issues: legend letters run a, b, c, c, d, e while the figure, main text and Methods use a–f (viability c, staining f); the legend does not state the shWRN-only subset (the figure brackets show it); in the third viability block the column-B labels sit two rows above their data. |
