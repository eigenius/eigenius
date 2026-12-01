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
   - Maps `531 / 531` (`100%`) JATS `enc:DiscourseUnit`s to `740` Controlled-English sentences (`cnl-sentences.txt`, median `11` tokens, max `25` tokens) anchored via `doc-unit-map.tsv` and indexed with character spans and `<xref>`s in `cnl-alignment.json`.
4. **EigenTT Claims Layer (`run_prose_to_esl.py` → `wrn-prose-claims.esl`, `reading-adjudications.tsv`):**
   - Parsed over `wordnet-umls-hpo-aligned-2026-11-07-systematic` (`--cost-first --recency --land-in-loop --partial --verify-load`) on the D103 parse-chain (`ontologies/encoding/encoding.esl`, `ontologies/encoding/claim-kind-alignment.esl`, `wrn-document-model.esl`, `wrn-agent.esl`).

### Phase 2 — Domain Entities, Post-Parse Alignment & Chain Grounding (D103)

5. **Program-Input ESL Companion (`build_program_inputs.py` → `wrn-program-inputs.esl`):**
   - Decompiles all `16` wrapped-R input definitions (`../programs/**/*-{files,input}.json`) and SHA-256-pinned source files (`../data/sources.tsv`) into `58` ESL resources (`7` `ingest:DatasetSchema`s, `28` `ingest:PinnedExternalFile` / table inputs, `23` `prov:ObservationTrace`s) so the entire `../chain/00..09-*.esl` recomputation stack compiles and validates offline.
6. **Domain Entities & Per-Cell-Line DepMap Profiles (`build_entity_alignment.py` → `wrn-domain-entities.esl`):**
   - Instantiates `235` typed domain resources (`117` `lexicon:Entity` domain entities + DepMap observations/declarations): `35` `onco:Gene`s, `structure:ProteinEntry` (`WRN_Q14191`, `1432 aa`), `2` `structure:ProteinDomain`s (exonuclease `38–236`, helicase `500–859`), `2` `variant:ProteinAllele`s (`WRN_E84A` `NP_000544.2:p.Glu84Ala`, `WRN_K577M` `NP_000544.2:p.Lys577Met`), `3` DDR phosphosite `variant:Location`s (`TP53 Ser15`, `ATM Ser1981`, `CHEK2 Thr68`), `12` `onco:CellLine`s with `27` observed `onco:DependencyScore`s and Supplementary Table 1 MSI/MSS/MMR/TP53 declarations, patient-derived organoid `CCLF_CORE_0001_T`, `18` CRISPR/shRNA reagents, `6` vectors, and `25` screening datasets/tools/instruments.
7. **Post-Parse Stage-A & CiTO Bibliography Alignment (`build_entity_alignment.py` → `wrn-entity-alignment.esl`):**
   - Emits `357` resources: `90` D103 §6.1 `align:DenotesEntity(doc:..., wrn_ent:...)` declarations + kernel-checked `justification:Conclusion`s, `18` `wrn_align:SamePublishedWork(wdoc:work_R*, lit:*)` cross-walks (`18 / 18` exact PMID/DOI concordance with `../chain/02-literature.esl`), and `31` additional CiTO `reference:Citation`s completing **`49 / 49` (`100%`)** JATS bibliography coverage.
8. **Claim-to-Evidence Bridges, Compression Gate & Grounding Index (`build_claim_bridges.py` → `wrn-claim-bridges.esl`; `build_grounding_index.py` → `grounding-index.json`):**
   - Emits `2,183` resources connecting all `734 / 734` (`100.0%`) landed prose claims across `28` chain evidence threads:
     - **`712` kernel-checked `justification:Conclusion`s (`wrn_bridge:concl_claim_*`)** proving `justification:Grounds(P_prose)` from chain statistical recomputations (`SampleSet` + `StatisticalAnalysisPlan`), wrapped-R per-cell/xenograft derivations (`PinnedExternalFile` / `XenograftTable`), and CiTO literature warrants (`litclaim:*`).
     - **`24` D103 `align:CompressionRecord`s (`wrn_bridge:comp_*`)** covering the Abstract empirical thesis sentences, all `14` Figure / Extended Data Figure titles, and the Discussion synthesis conclusions, with explicit `align:required_qualifiers` / `align:discharged_qualifiers` verified by `--check-compression-gate` (`0` violations).
     - **`22` D103 `align:ExemptionRecord`s (`wrn_bridge:exempt_*`)** for IRB/IACUC compliance statements, repository/portal availability notes, and supplementary material navigation labels.
   - Exports `grounding-index.json` (`2.04 MiB`) joining the full 50-section / 531-unit document tree, 740 CNL sentences, EigenTT surface terms and glosses, post-parse resolved entities, 49 CiTO references, cell-line DepMap profiles, and SHA-256-pinned data leaves for interactive exploration.

### Phase 3 — Interactive Epistemic Reader (`./website` → `/examples/wrn-helicase/`)

9. **Reader & Counterfactual Data Bundle (`build_reader_bundle.py` → `../../../../website/public/data/wrn-epistemic-reader.json`):**
   - Joins `grounding-index.json`, the 28-node / 6-stage Argument DAG (`33` directed edges, `51` toggleable atomic warrants, including multi-lane redundancy on `C-WRN`, `C-VAL`, `C-APOP`, and `C-DSB`), `5` machine-checked recomputation audit findings (`F1`, `F4`, `F7`, `F14b`, `F3`) from `../docs/03-recompute-findings.md`, `14` real interactive plot datasets computed directly from the SHA-256-pinned CSV slices (`achilles_18Q4_gene_effect.csv`, `drive_D2_DRIVE_gene_dep_scores.csv`, `wrn_supplementary_table_1.csv`, `if_ed5_long.csv`, `gh2ax_intensity_long.csv`, `foci_53bp1_long.csv`, `patm_foci_long.csv`), `21` in-kernel `SampleSet`s, `12` cell-line profiles, `49` CiTO bibliography entries, and `47` SHA-256-pinned files into a single `1.50 MiB` static JSON bundle.
10. **3-Tab Interactive Epistemic Reader (`website/src/pages/examples/wrn-helicase.astro`, `website/src/scripts/wrn-reader.ts`, `website/src/styles/wrn-reader.css`):**
    - **Tab 1 (`1. Publication`)**: Split-view journal reader (`~58%`) with `3px` warrant gutter bars, scrollbar minimap tick track, compact Section Jump dropdown, Discrepancy Lens (`5` audit findings), D103 Compression Gate inspector, and shared Context Inspector (`~42%`) with `CNL & Gloss` / `EigenTT` / `ESL Bridge` view modes and embedded SVG evidence plots.
    - **Tab 2 (`2. Argument Map`)**: 6-stage horizontal/vertical swimlane Argument DAG (`~58%`) with live SVG dependency wires, multi-lane `survives_without` counterfactual propagation, and shared Context Inspector (`~42%`).
    - **Tab 3 (`3. Data & Recomputations`)**: Filterable catalog (`~35%`) across `28` Warrants, `5` Audit Findings, `21` `SampleSet`s, `12` Cell Lines, and `47` SHA-256-pinned files paired with a full interactive SVG plot & provenance workbench (`~65%`).

## Phase 1 & Phase 2 Metrics

| Section / Role | Source Units (Fully Encoded) | CNL Sentences Landed (`enc:EncodedClaim`) | D103 Certification Status |
|---|---:|---:|---|
| Abstract | `8 / 8` (`100.0%`) | `21 / 21` (`100.0%`) | `21` warranted (`6` with `CompressionRecord`) |
| Main Letter Body (`body.p0`–`p15`) | `90 / 94` (`95.7%`) | `188 / 192` (`97.9%`) | `188` warranted (`3` with `CompressionRecord`, `4` D62 cuts) |
| Figure & ED Figure Titles (`14` figures) | `14 / 14` (`100.0%`) | `15 / 15` (`100.0%`) | `15` warranted (`15` with `CompressionRecord`) |
| Figure & ED Figure Panel Legends | `173 / 174` (`99.4%`) | `223 / 224` (`99.6%`) | `223` warranted (`1` `cut_grammar` at `[237]`) |
| Methods (`25` subsections) | `230 / 231` (`99.6%`) | `277 / 278` (`99.6%`) | `265` warranted + `12` IRB/IACUC/repo `ExemptionRecord`s (`1` D62 cut) |
| Code/Data Availability + Supplements | `10 / 10` (`100.0%`) | `10 / 10` (`100.0%`) | `10` availability/supplement `ExemptionRecord`s |
| **Total** | **`525 / 531` (`98.9%` full; `528 / 531` = `99.4%` `>= 1` claim)** | **`734 / 740` (`99.2%`)** | **`712` warranted + `22` exempt = `734 / 734` (`100.0%` landed)** |

- **Unified 23-layer stack (`validate-esl-chain --snapshot ... --check-compression-gate`):** **`7,816` resources, `0` compile errors, `0` `Validator` errors, `0` compression-gate violations**.
- **Breakdown of the `6` `enc:CutItem`s:**
  - `5` D62 factive `Although` / `Because` clauses (`[32]` `#body.p0.s4`, `[231]` `#body.p8.s7`, `[361]` `#body.p11.s0`, `[444]` `#body.p15.s1`, `[486]` `#methods/mmr-status.p0.s5`) — parsed cleanly to `OPEN` terms carrying hypothetical proof-obligation holes (`logic:Because` / `logic:Although`) as designed in `docs/method/controlled-english-style-guide.md` §14 (`3` of those `5` units also carry a landed, warranted sibling clause).
  - `1` remaining `cut_grammar` item (`[237]` `#fig3.p1.s0`).

## Reproducing

```bash
# Phase 1: JATS document model, glossary, CNL corpus, and EigenTT prose parse
python3 experiments/publications/wrn-helicase/prose/build_document_model.py
python3 experiments/publications/wrn-helicase/prose/build_glossary.py
python3 experiments/publications/wrn-helicase/prose/build_cnl.py
python3 experiments/publications/wrn-helicase/prose/run_prose_to_esl.py

# Phase 2: Program inputs, domain entities, Stage-A/CiTO alignment, claim bridges, and grounding index
python3 experiments/publications/wrn-helicase/prose/build_program_inputs.py
python3 experiments/publications/wrn-helicase/prose/build_entity_alignment.py
python3 experiments/publications/wrn-helicase/prose/build_claim_bridges.py
python3 experiments/publications/wrn-helicase/prose/build_grounding_index.py

# Validate all 23 unified layers + D103 non-droppable-qualifier compression gate
./target/release/validate-esl-chain \
  --snapshot /home/hm/src/eigenius/db-snapshot/wordnet-umls-hpo-aligned-2026-11-07-systematic \
  --check-compression-gate \
  ontologies/variant/variant.esl \
  ontologies/structure/structure.esl \
  ontologies/align/align.esl \
  experiments/benchmark/base-ontologies/bench-core.esl \
  experiments/benchmark/harness-ontology.esl \
  experiments/publications/wrn-helicase/chain/00-wrn-vocabulary.esl \
  experiments/publications/wrn-helicase/chain/01-onco.esl \
  experiments/publications/wrn-helicase/chain/02-literature.esl \
  experiments/publications/wrn-helicase/chain/03-phase1-recompute-plans.esl \
  experiments/publications/wrn-helicase/chain/04-phase1-recompute-conclusions.esl \
  experiments/publications/wrn-helicase/chain/05-phase1-discovery.esl \
  experiments/publications/wrn-helicase/prose/wrn-program-inputs.esl \
  experiments/publications/wrn-helicase/chain/08a-program-provenance.esl \
  experiments/publications/wrn-helicase/chain/06-phase1-biological-sap.esl \
  experiments/publications/wrn-helicase/chain/07-phase2-validation.esl \
  experiments/publications/wrn-helicase/chain/08-phase3-invivo-mechanism.esl \
  experiments/publications/wrn-helicase/chain/09-phase5-synthesis.esl \
  experiments/publications/wrn-helicase/prose/wrn-agent.esl \
  experiments/publications/wrn-helicase/prose/wrn-document-model.esl \
  experiments/publications/wrn-helicase/prose/wrn-prose-claims.esl \
  experiments/publications/wrn-helicase/prose/wrn-domain-entities.esl \
  experiments/publications/wrn-helicase/prose/wrn-entity-alignment.esl \
  experiments/publications/wrn-helicase/prose/wrn-claim-bridges.esl

# Live statistical recomputations over pinned SampleSets
cargo test -p eigenius-statistics --test wrn_phase1_recompute

# Phase 3: Regenerate Epistemic Reader bundle & build website (/examples/wrn-helicase/)
python3 experiments/publications/wrn-helicase/prose/build_reader_bundle.py
npm --prefix website run build
npm --prefix website run audit-links
```
