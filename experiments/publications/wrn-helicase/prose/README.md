# WRN Publication Prose-to-EigenTT Encoding (`PMC6580861`)

Full-publication Controlled-English (CNL) and kernel-validated EigenTT encoding of Chan et al., *Nature* 568, 551–556 (2019), *"WRN helicase is a synthetic lethal target in microsatellite unstable cancers"* (`DOI: 10.1038/s41586-019-1102-x`, `PMC6580861`, `PMID: 30971823`).

Unlike XIAP, Chan et al. (2019) is open-access JATS XML (`../data/slices/PMC6580861.xml`), so all generated ESL and alignment artifacts in this directory are tracked in Git.

## Architecture & Argument-Following Document Order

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
   - Maps `531 / 531` (`100%`) JATS `enc:DiscourseUnit`s to `740` Controlled-English sentences (`cnl-sentences.txt`, median `11` tokens, max `25` tokens) anchored via `doc-unit-map.tsv` and indexed with character spans and `<xref>`s in `cnl-alignment.json` for downstream linking to `../chain/00..09-*.esl` and interactive exploration.
4. **EigenTT Claims Layer (`run_prose_to_esl.py` → `wrn-prose-claims.esl`, `reading-adjudications.tsv`):**
   - Parsed over `wordnet-umls-hpo-aligned-2026-11-07-systematic` (`--cost-first --recency --land-in-loop --partial --verify-load`) on the D103 parse-chain (`ontologies/encoding/encoding.esl`, `ontologies/encoding/claim-kind-alignment.esl`, `wrn-document-model.esl`, `wrn-agent.esl`).

## Phase 1 Encoding Metrics

| Section / Role | Source Units (Fully Encoded) | CNL Sentences Landed (`enc:EncodedClaim`) |
|---|---:|---:|
| Abstract | `8 / 8` (`100.0%`) | `21 / 21` (`100.0%`) |
| Main Letter Body (`body.p0`–`p15`) | `90 / 94` (`95.7%`) | `188 / 192` (`97.9%`) |
| Figure & ED Figure Titles (`14` figures) | `14 / 14` (`100.0%`) | `15 / 15` (`100.0%`) |
| Figure & ED Figure Panel Legends | `173 / 174` (`99.4%`) | `223 / 224` (`99.6%`) |
| Methods (`25` subsections) | `230 / 231` (`99.6%`) | `277 / 278` (`99.6%`) |
| Code/Data Availability + Supplements | `10 / 10` (`100.0%`) | `10 / 10` (`100.0%`) |
| **Total** | **`525 / 531` (`98.9%` full; `528 / 531` = `99.4%` `>= 1` claim)** | **`734 / 740` (`99.2%`)** |

- **Emitted resources in `wrn-prose-claims.esl`:** `3,402` resources (`734` `enc:EncodedClaim`s, `734` `enc:ScopedUnit`s, `734` `prov:DeclarationTrace`s, `734` `enc:DecisionPoint`s, `6` `enc:AnaphorBinding`s, `6` `enc:CutItem`s, `451` Stage-A glossary resources including `299` `lexicon:LexicalEntry`s and `79` `ni_*` named entities, and `3` run-level provenance/reasoning resources), **`0` kernel `Validator` errors**.
- **Adjudication ledger (`reading-adjudications.tsv`):** `711` unique `(sentence, sem)` rows.
- **`D69` presentation collisions (`cut_ambiguous`):** **`0`**.
- **Out-of-vocabulary tokens (`missing-lexeme`):** **`0`**.
- **Breakdown of the `6` `enc:CutItem`s (up from `694 / 734` = `94.6%` baseline after closing all `35` original surface cuts):**
  - `5` D62 factive `Although` / `Because` clauses (`[32]` `#body.p0.s4`, `[231]` `#body.p8.s7`, `[361]` `#body.p11.s0`, `[444]` `#body.p15.s1`, `[486]` `#methods/mmr-status.p0.s5`) — parsed cleanly to `OPEN` terms carrying hypothetical proof-obligation holes (`logic:Because` / `logic:Although`) as designed in `docs/method/controlled-english-style-guide.md` §14.
  - `1` remaining `cut_grammar` item (`[237]` `#fig3.p1.s0`, introduced when replacing `"Panel a"` with `"Figure 3a"` in the GSEA enrichment plot caption).

## Reproducing

```bash
python3 experiments/publications/wrn-helicase/prose/build_document_model.py
python3 experiments/publications/wrn-helicase/prose/build_glossary.py
python3 experiments/publications/wrn-helicase/prose/build_cnl.py
python3 experiments/publications/wrn-helicase/prose/run_prose_to_esl.py
```

