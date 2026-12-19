# WRN Publication Prose-to-EigenTT Encoding & Chain Grounding (`PMC6580861`)

Full-publication Controlled-English (CNL), kernel-validated EigenTT encoding, post-parse domain entity alignment, and recomputation-chain grounding of Chan et al., *Nature* 568, 551–556 (2019), *"WRN helicase is a synthetic lethal target in microsatellite unstable cancers"* (`DOI: 10.1038/s41586-019-1102-x`, `PMC6580861`, `PMID: 30971823`).

Unlike XIAP, Chan et al. (2019) is open-access JATS XML (`../data/slices/PMC6580861.xml`), so all generated ESL, Python, TSV, and JSON artifacts in this directory are tracked in Git.

## Architecture & Argument-Following Document Order

### Phase 1 — Document Model, Controlled English & EigenTT Prose Claims

1. **D101 JATS Document Model (`build_document_model.py` → `wrn-document-model.esl`, `wrn-document-model.json`):**
   - Parses `../data/slices/PMC6580861.xml` into `50` `enc:Section`s, `81` `enc:Paragraph`s, `531` sentence-level `enc:DiscourseUnit`s (`wdoc:u0000`–`wdoc:u0530`), `49` bibliography `reference:Reference` + `enc:Ref` entries (`wdoc:work_R1`–`R49`), and `230` native `<xref>` `enc:ReferenceSpan`s (`993` total resources, `0` kernel `Validator` errors).
   - Interleaves each `Figure` (`F1`–`F4`) and `Extended Data Figure` (`F5`–`F14`) caption subsection immediately alongside the main-body paragraphs that invoke it across the paper's 6-stage scientific argument:
     - `wdoc:sec_abstract` — Abstract (`8` units)
     - `wdoc:sec_stage1_discovery` — Computational Discovery (`body.p0`–`p3`, `Fig. 1`, `ED Figs. 1–2`; `54` units)
     - `wdoc:sec_stage2_validation_invivo` — Wet-Lab Validation, Helicase Structure-Function & In Vivo Efficacy (`body.p4`–`p6`, `ED Fig. 3`, `Fig. 2`; `49` units)
     - `wdoc:sec_stage3_mechanism` — Cell Cycle, Apoptosis, p53 & Diffuse DSBs (`body.p7`–`p11`, `Figs. 3–4`, `ED Figs. 4–8`; `134` units)
     - `wdoc:sec_stage4_mmr_dissection` — Paralog Exclusion & MMR Causal Dissection (`body.p12`–`p14`, `ED Figs. 9–10`; `39` units)
     - `wdoc:sec_stage5_synthesis` — Mechanistic Synthesis & Therapeutic Conclusion (`body.p15`; `6` units)
     - `wdoc:sec_methods` — All `25` Methods subsections (`231` units)
     - `wdoc:sec_data_availability` — Code/Data Availability & Supplementary Material (`10` units)
2. **Stage-A Glossary Source (`build_glossary.py` → `wrn-glossary.txt`):**
   - Supplies `53` canonical Schwartz-Hearst `long form (SHORT)` definitions plus ASCII-normalized source paragraphs for `prose-to-esl --full-glossary --glossary-source`.
3. **Anchored Controlled-English Corpus (`c01_abstract_and_body.py`, `c02_figure_legends.py`, `c03_methods_and_availability.py`, `build_cnl.py`):**
   - Maps `531 / 531` (`100%`) JATS `enc:DiscourseUnit`s to `740` Controlled-English sentences (`cnl-sentences.txt`, median `12` tokens, max `27` tokens) anchored via `doc-unit-map.tsv` and indexed with character spans and `<xref>`s in `cnl-alignment.json`.
4. **Document Panel Designators & EigenTT Claims Layer (`build_doc_panels.py` → `wrn-doc-panels.esl`; `run_prose_to_esl.py` → `ranks.json`, `selections.json.gz`, `wrn-prose-claims.esl`, `reading-adjudications.tsv`):**
   - Declares `79` document-local figure, panel, and table designators (`Figure 1a`–`Figure 4f`, `Extended Data Figure 1a`–`Extended Data Figure 10f`, `Supplementary Table 1`; `158` resources typed under WordNet `wn:n06999647` / `wn:n08266235`) so multiword panel spans stay atomic. The CNL names every panel with its figure (`Figure 1b`, not the legend's `panel b`), so each panel designator denotes one panel.
   - Parsed over `wordnet-umls-hpo-aligned-2026-12-14-rational` with contextual Anthropic LLM sense ranking (`--ranks ranks.json --sense-model claude-sonnet-5-5`) and reading selection (`--selections selections.json --select-model claude-sonnet-5-5 --recency --land-in-loop --partial --verify-load`) on the D103 parse-chain (`ontologies/encoding/encoding.esl`, `ontologies/encoding/claim-kind-alignment.esl`, `wrn-document-model.esl`, `wrn-doc-panels.esl`, `wrn-agent.esl`). `selections.json` is tracked losslessly as `selections.json.gz` (`12.7 MiB`) and unpacked automatically by `run_prose_to_esl.py` for deterministic offline replay with `0` LLM calls.

### Phase 2 — Domain Entities, Post-Parse Alignment & Chain Grounding (D103)

5. **Program-Input ESL Companion (`build_program_inputs.py` → `wrn-program-inputs.esl`):**
   - Decompiles all wrapped-R input definitions (`../programs/**/*-{files,input}.json`) and SHA-256-pinned source files (`../data/sources.tsv`) into `59` ESL resources (`7` `ingest:DatasetSchema`s, `29` `ingest:PinnedExternalFile` / table inputs, `6` `prov:Activity` derivation runs whose `prov:used` names the workbook each derived slice was computed from, `17` `prov:ObservationTrace`s complementing `../chain/08a-program-provenance.esl`) so the entire `../chain/00..09-*.esl` recomputation stack compiles and validates offline. The layer loads after `02` and before `08a` and `03`; it fails if an `08a` trace of a derived file names a run other than its derivation.
6. **Domain Entities & Per-Cell-Line DepMap Profiles (`build_entity_alignment.py` → `wrn-domain-entities.esl`):**
   - Instantiates `235` typed domain resources (`117` `lexicon:Entity` domain entities + DepMap observations/declarations): `35` `onco:Gene`s, `structure:ProteinEntry` (`WRN_Q14191`, `1432 aa`), `2` `structure:ProteinDomain`s (exonuclease `38–236`, helicase `500–859`), `2` `variant:ProteinAllele`s (`WRN_E84A` `NP_000544.2:p.Glu84Ala`, `WRN_K577M` `NP_000544.2:p.Lys577Met`), `3` DDR phosphosite `variant:Location`s (`TP53 Ser15`, `ATM Ser1981`, `CHEK2 Thr68`), `12` `onco:CellLine`s with `27` observed `onco:DependencyScore`s and Supplementary Table 1 MSI/MSS/MMR/TP53 declarations, patient-derived organoid `CCLF_CORE_0001_T`, `18` CRISPR/shRNA reagents, `6` vectors, and `25` screening datasets/tools/instruments.
7. **Post-Parse Stage-A & CiTO Bibliography Alignment (`build_entity_alignment.py` → `wrn-entity-alignment.esl`):**
   - Emits `357` resources: `90` D103 §6.1 `align:DenotesEntity(doc:..., wrn_ent:...)` declarations + kernel-checked `justification:Conclusion`s, `18` `wrn_align:SamePublishedWork(wdoc:work_R*, lit:*)` cross-walks (`18 / 18` exact PMID/DOI concordance with `../chain/02-literature.esl`), and `31` additional CiTO `reference:Citation`s completing **`49 / 49` (`100%`)** JATS bibliography coverage.
8. **Claim-to-Evidence Bridges, Compression Gate, Support Export & Grounding Index (`build_claim_bridges.py` → `wrn-claim-bridges.esl`; `validate-esl-chain --emit-support` → `grounds-support.json`; `build_grounding_index.py` → `grounding-index.json`):**
   - Emits `2,066` resources connecting all `694 / 694` (`100.0%`) landed prose claims across `39` chain evidence threads:
     - **`672` kernel-checked `justification:Conclusion`s (`wrn_bridge:concl_claim_*`)** proving `justification:Grounds(P_prose)` (`63` `chain` grounds — spanning pure `Verified` proofs, direct `Observed` dataset rows, `Verified + Observed` `eigentt:reduce` cohort folds, `Verified + Declared` structural/literature pairs, and `Observed + Declared` / `Verified + Observed + Declared` statistical and wrapped-R derivations — `4` `citation` grounds from CiTO literature warrants, and `605` `authors` statement grounds).
     - **`24` D103 `align:CompressionRecord`s (`wrn_bridge:comp_*`)** covering the Abstract empirical thesis sentences, all `14 / 14` Figure / Extended Data Figure titles, and the Discussion synthesis conclusions, with explicit `align:required_qualifiers` / `align:discharged_qualifiers` verified by `--check-compression-gate` (`0` violations).
     - **`22` D103 `align:ExemptionRecord`s (`wrn_bridge:exempt_*`)** for IRB/IACUC compliance statements, repository/portal availability notes, and supplementary material navigation labels.
   - A sentence that states a chain result takes its grounds term from the chain: `chain_terms.py` reads the conclusion's term out of `../chain/*.esl` and the bridge inlines it, alternatives included (a grounds term has no constructor that cites a conclusion by IRI).
   - `validate-esl-chain --emit-support` writes `grounds-support.json` (`1.21 MiB`) from the validated stack: the kernel's `support` of each of the `840` `justification:Conclusion`s (its alternative leaf sets), the lineage of `40` observed leaves (the pinned files each was extracted or derived from, followed through the `prov:used` of the run its `prov:ObservationTrace` names), the declared rules and premises, and the stack size. `grounds_support.py` is the only reader: ground-set combinations (all 7 non-empty subsets of `{verified, observed, declared}`), the reader's switches, and the argument-graph edges all come from it without scalar grading.
   - Exports `grounding-index.json` (`2.29 MiB`) joining the full 50-section / 531-unit document tree, 740 CNL sentences, EigenTT surface terms and glosses, post-parse resolved entities, 49 CiTO references, cell-line DepMap profiles, and SHA-256-pinned data leaves for interactive exploration.

### Phase 3 — Interactive Epistemic Reader (`./website` → `/examples/wrn-helicase/`)

9. **Reader & Counterfactual Data Bundle (`build_reader_bundle.py` → `../../../../website/public/data/wrn-epistemic-reader.json`):**
   - Joins `grounding-index.json`, the 39-node / 6-stage Argument DAG derived from `grounds-support.json` (`40` directed edges; `145` counterfactual switches: `84` declared rules, `8` declared premises, `53` observed inputs and source files, plus `4` locked `Verified` proof leaves; several alternatives on `C-WRN` (`4`), `D-BIOM`, `D-BLIN`, `C-VAL`, `D-ONTARGET`, `D-EXO`, `D-HELICASE`, `C-APOP`, `C-DSB` (`2` each), `D-TP53` (`4`) and `C-MAIN` (`32`)), `5` machine-checked recomputation audit findings (`F1`, `F4`, `F7`, `F14b`, `F3`) from `../docs/03-recompute-findings.md`, `16` real interactive plot datasets computed directly from the SHA-256-pinned slices (`achilles_18Q4_gene_effect.csv`, `drive_D2_DRIVE_gene_dep_scores.csv`, `wrn_supplementary_table_1.csv`, `GSE126464_STAR_Gene_Counts.csv.gz`, `wrn_sourcedata_EDFig10_MOESM12.xlsx`, `if_ed5_long.csv`, `gh2ax_intensity_long.csv`, `foci_53bp1_long.csv`, `patm_foci_long.csv`), `29` in-kernel `SampleSet`s, `12` cell-line profiles, `49` CiTO bibliography entries, and `27` SHA-256-pinned files into a single `3.33 MiB` static JSON bundle. A node is a thread's chain conclusion, a lane is one minimal alternative of its grounds term closed over lineage, and an edge B → A is drawn where a lane of A contains a whole alternative of B; `NODE_SPECS` in the builder supplies titles, stages and metrics only.
10. **3-Tab Interactive Epistemic Reader (`website/src/pages/examples/wrn-helicase.astro`, `website/src/scripts/wrn-reader.ts`, `website/src/styles/wrn-reader.css`):**
    - **Tab 1 (`1. Publication`)**: Split-view journal reader (`~58%`) with `3px` 7-swatch ground-combination gutter bars (encoding non-empty subsets of `{Verified, Observed, Declared}`), scrollbar minimap tick track, compact Section Jump dropdown, Discrepancy Lens (`5` audit findings), D103 Compression Gate inspector, and shared Context Inspector (`~42%`) with `CNL & Gloss` (including per-claim ground-combination pills) / `EigenTT` / `ESL Bridge` view modes and embedded SVG evidence plots.
    - **Tab 2 (`2. Argument Map`)**: 6-stage horizontal/vertical swimlane Argument DAG (`~58%`) with live SVG dependency wires, `survives_without` counterfactuals (a node stands while every switch of at least one alternative is on, and both node and sentence ground-combination colors recompute live from currently standing alternatives), and shared Context Inspector (`~42%`).
    - **Tab 3 (`3. Data & Recomputations`)**: Filterable catalog (`~35%`) across `36` Warrants, `5` Audit Findings, `29` `SampleSet`s, `12` Cell Lines, and `27` SHA-256-pinned files paired with a full interactive SVG plot & provenance workbench (`~65%`).

## Phase 1 & Phase 2 Metrics

| Section / Role | Source Units (`>= 1` Claim / Full) | CNL Sentences Landed (`enc:EncodedClaim`) | D103 Certification Status |
|---|---:|---:|---|
| Abstract | `8 / 8` (`100.0%` / `8` full) | `21 / 21` (`100.0%`) | `21` warranted (`6` with `CompressionRecord`) |
| Main Letter Body (`body.p0`–`p15`) | `93 / 94` (`98.9%` / `82` full) | `180 / 192` (`93.8%`) | `180` warranted (`4` with `CompressionRecord`, `12` cuts) |
| Figure & ED Figure Titles (`14` figures) | `14 / 14` (`100.0%` / `13` full) | `14 / 15` (`93.3%`) | `14` warranted (`14` with `CompressionRecord`, `1` cut) |
| Figure & ED Figure Panel Legends | `164 / 174` (`94.3%` / `161` full) | `211 / 224` (`94.2%`) | `211` warranted (`13` cuts) |
| Methods (`25` subsections) | `216 / 231` (`93.5%` / `211` full) | `258 / 278` (`92.8%`) | `246` warranted + `12` IRB/IACUC/repo `ExemptionRecord`s (`20` cuts) |
| Code/Data Availability + Supplements | `10 / 10` (`100.0%` / `10` full) | `10 / 10` (`100.0%`) | `10` availability/supplement `ExemptionRecord`s |
| **Total** | **`505 / 531` (`95.1%`; `485 / 531` = `91.3%` full)** | **`694 / 740` (`93.8%`)** | **`672` warranted + `22` exempt = `694 / 694` (`100.0%` landed)** |

- **Unified 25-layer stack (`validate-esl-chain --snapshot ... --check-compression-gate`):** **`9,088` resources, `0` compile errors, `0` `Validator` errors, `0` compression-gate violations**.
- **Breakdown of the `46` fail-closed `enc:CutItem`s:**
  - Calibrated `claude-sonnet-5-5` `NONE FAITHFUL` reading-ranker abstentions (rejecting parse forests where compound/PP attachment truncated the faithful reading rather than emitting a corrupted sense/structure) plus the `5` D62 factive `Although` / `Because` open proof-obligation clauses (`[32]`, `[231]`, `[361]`, `[444]`, `[486]`).

## Reproducing

```bash
# Phase 1: JATS document model, glossary, panel designators, CNL corpus, and EigenTT prose parse
python3 experiments/publications/wrn-helicase/prose/build_document_model.py
python3 experiments/publications/wrn-helicase/prose/build_glossary.py
python3 experiments/publications/wrn-helicase/prose/build_cnl.py
python3 experiments/publications/wrn-helicase/prose/build_doc_panels.py
python3 experiments/publications/wrn-helicase/prose/run_prose_to_esl.py

# Phase 2: Program inputs, domain entities, Stage-A/CiTO alignment, and claim bridges
python3 experiments/publications/wrn-helicase/prose/build_program_inputs.py
python3 experiments/publications/wrn-helicase/prose/build_entity_alignment.py
python3 experiments/publications/wrn-helicase/prose/build_claim_bridges.py

# Validate all 25 unified layers + D103 non-droppable-qualifier compression gate,
# and export the support and lineage the grounding index and the reader are built from
./target/release/validate-esl-chain \
  --snapshot /home/hm/src/eigenius/db-snapshot/wordnet-umls-hpo-aligned-2026-12-14-rational \
  --check-compression-gate \
  --emit-support experiments/publications/wrn-helicase/prose/grounds-support.json \
  ontologies/variant/variant.esl \
  ontologies/structure/structure.esl \
  ontologies/align/align.esl \
  experiments/benchmark/base-ontologies/bench-core.esl \
  experiments/benchmark/harness-ontology.esl \
  experiments/publications/wrn-helicase/chain/00-wrn-vocabulary.esl \
  experiments/publications/wrn-helicase/chain/01-onco.esl \
  experiments/publications/wrn-helicase/chain/02-literature.esl \
  experiments/publications/wrn-helicase/prose/wrn-program-inputs.esl \
  experiments/publications/wrn-helicase/chain/08a-program-provenance.esl \
  experiments/publications/wrn-helicase/chain/03-phase1-recompute-plans.esl \
  experiments/publications/wrn-helicase/chain/03a-verified-reductions.esl \
  experiments/publications/wrn-helicase/chain/04-phase1-recompute-conclusions.esl \
  experiments/publications/wrn-helicase/chain/05-phase1-discovery.esl \
  experiments/publications/wrn-helicase/chain/06-phase1-biological-sap.esl \
  experiments/publications/wrn-helicase/chain/07-phase2-validation.esl \
  experiments/publications/wrn-helicase/chain/08-phase3-invivo-mechanism.esl \
  experiments/publications/wrn-helicase/chain/09-phase5-synthesis.esl \
  experiments/publications/wrn-helicase/prose/wrn-agent.esl \
  experiments/publications/wrn-helicase/prose/wrn-document-model.esl \
  experiments/publications/wrn-helicase/prose/wrn-doc-panels.esl \
  experiments/publications/wrn-helicase/prose/wrn-prose-claims.esl \
  experiments/publications/wrn-helicase/prose/wrn-domain-entities.esl \
  experiments/publications/wrn-helicase/prose/wrn-entity-alignment.esl \
  experiments/publications/wrn-helicase/prose/wrn-claim-bridges.esl

# Grounding index (reads grounds-support.json)
python3 experiments/publications/wrn-helicase/prose/build_grounding_index.py

# Live statistical recomputations over pinned SampleSets, and the projections of C-WRN and C-VAL
cargo test -p eigenius-statistics --test wrn_phase1_recompute
cargo test -p eigenius-kernel --test wrn_phase2 --test wrn_phase3 --test wrn_phase5

# Inlined sample sets and program-input tables against the pinned slices: values, and that each
# extraction run's prov:used names the files its recipe opens (needs the gitignored data slices)
python3 experiments/publications/wrn-helicase/extract/extract_samplesets.py --check

# Phase 3: Regenerate Epistemic Reader bundle & build website (/examples/wrn-helicase/)
python3 experiments/publications/wrn-helicase/prose/build_reader_bundle.py
npm --prefix website run build
npm --prefix website run audit-links
```
