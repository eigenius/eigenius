# Counterfactual graph: edge calls

Status: reviewed and implemented 2026-12-13. The text down to "Edges that may be missing" describes the
hand-written graph the calls were made on; [Implementation](#implementation-2026-12-13) records what was built.

The Epistemic Reader lets a reader switch evidence off and see which claims lose support. It does this on a
graph of 36 nodes (one per proof thread) and 41 "requires" edges. The nodes, their switches and their statuses
can be read off the formal encoding. The edges cannot: they are hand-written in `NODE_SPECS`
(`prose/build_reader_bundle.py`), and only the seven edges into the capstone correspond to anything in the
proof terms. This table asks for a call on each edge so the graph can be rebuilt from the encoding.

## What to do

1. For each row in Table A, read the edge as a sentence: "if **Requires** is switched off, **Node** loses its
   support". Decide whether the paper's argument works that way.
2. Write one letter in the **Call** column. The **Proposed** column is a first guess; overwrite it freely.

   | Call | Meaning | What happens to the edge |
   | --- | --- | --- |
   | **L** | Data lineage. The node's data were built from the required node's data. | Kept. The sample set gets a derived-from link to its source table. |
   | **P** | Premise or control. The node's conclusion does not follow unless the required result holds. | Kept. The premise is added to the node's rule in the chain. |
   | **A** | Alternative support. The required node is one of several independent lines of evidence for the node. | Kept as one branch of a `sum`; the node survives while any branch stands. |
   | **N** | Narrative order. The paper presents one after the other, but the node's result stands without it. | Removed from the counterfactual evaluation. The reader may still show it as reading order. |
   | **C** | Already in the proof term. | Kept as is. Listed for completeness; no call needed. |

3. For each row in Table B, decide whether the lanes of that node are independent alternatives (**A**: any one
   suffices) or jointly needed (**J**: all must stand), and write it in the **Call** column.
4. Use **Note** for anything that does not fit a letter, for example an edge that is missing from the table or
   one that points the wrong way.

A useful test for P against N: would the authors have had to withdraw the node's claim if the required result
had failed? If yes, P. If they would only have lost the motivation for doing the experiment, N.

## Table A: edges

Node and Requires give the reader's node code and the thread id.

| # | Node | Requires | Why the hand-written graph has it | Proposed | Call | Note |
| ---: | --- | --- | --- | :---: | :---: | --- |
| 1 | H1-MSI `h1_msi_vulnerability` | L-SL `lit_synthetic_lethality` | The study hypothesis is motivated by the synthetic-lethality literature [1]. The hypothesis is declared, not derived from [1]. | N | **N** | `wrn:h1` is a bare declared query motivating the screens (`#body.p1.s0`); withdrawing [1] removes clinical framing, not the hypothesis itself. |
| 2 | D-ACH `dd_achilles` | OBS-MSI `msi_classification_and_omics` | The limma contrast groups cell lines by the MSI labels of Supplementary Table 1. | L | **L** | `dd-achilles-limma` takes `wrn_supplementary_table_1.csv` (`CCLE_MSI`) in `runtime:additional_inputs`. |
| 3 | D-DRV `dd_drive` | OBS-MSI | Same, for Project DRIVE. | L | **L** | `dd-drive-limma` joins columns directly to `CCLE_MSI` in `wrn_supplementary_table_1.csv`. |
| 4 | D-GDSC `dd_gdsc_pcr` | OBS-MSI | Groups by the `GDSC_MSI` column (multiplex-PCR calls) of the same table. | L | **L** | Both GDSC `limma` programs group by `GDSC_MSI` from `wrn_supplementary_table_1.csv`. |
| 5 | D-PCR `pcr_msi_recomputed` | OBS-MSI | Sample sets split on `GDSC_MSI`. | L | **L** | `pcr_msi_{achilles,drive}_sampleset` extracted from `GDSC_MSI` × `CRISPR_WRN_CERES` / `DRIVE_WRN_D2` in Supp. Table 1. |
| 6 | C-WRN `wrn_selective_recomputed` (lane 2) | OBS-MSI | `wrn_dep_sampleset` splits WRN dependency by NGS MSI class. | L | **L** | `wrn_dep_sampleset` extracted from `avg_WRN_dep`, `CCLE_MSI`, and `common_MSI_lineage` in Supp. Table 1. |
| 7 | D-RECQ `recq_recomputed` | OBS-MSI | RecQ-family sample sets split by MSI class. | L | **L** | `wrn_recq_sampleset` joins Achilles CERES `WRN (7486)` to `CCLE_MSI` from Supp. Table 1 (the other four RecQs are covered by `recq_uniqueness_rule`). |
| 8 | D-LIN `lineage_mutator_recomputed` | OBS-MSI | Microsatellite deletion counts and lineage come from the same table. | L | **L** | `mutator_load_sampleset` extracted from `ms_deletions_normed`, `CCLE_MSI`, and `common_MSI_lineage` in Supp. Table 1. |
| 9 | D-RPL22L1 `rpl22l1_paralog_hit` | OBS-MSI | The limma ranking groups by MSI class. | L | **L** | Both `dd-rpl22l1-*` programs join to `CCLE_MSI` in Supp. Table 1. |
| 10 | R-PARALOG `paralog_recomputed` | OBS-MSI | The single-gene-loss regression uses MSI class as a covariate. | L | **L** | `paralog-ed9a` reads both `avg_WRN_dep` and `CCLE_MSI` from Supp. Table 1 alongside `DepMap_18Q4_data.rds`. |
| 11 | C-WRN (lane 1) | D-ACH `dd_achilles` | Two-screen discovery rule: WRN is the top differential dependency in Achilles. | A | **A** | Jointly required with #12 inside Lane 1 (`wrn:discovery_rule` requires orthogonal CRISPR + RNAi replication); Lane 1 is one `sum` branch of `C-WRN`. |
| 12 | C-WRN (lane 1) | D-DRV `dd_drive` | Same rule, DRIVE arm. Lane 1 needs both 11 and 12. | A | **A** | Second conjunct of Lane 1 (`wrn:discovery_rule`). |
| 13 | C-WRN (lane 3) | D-GDSC `dd_gdsc_pcr` | Replication under PCR-based MSI calls. | A | **A** | Do **not** conjoin #13 and #14 in one lane: `D-GDSC` (two-screen PCR `limma`, ED Fig. 1b) and `D-PCR` (two-screen PCR Wilcoxon on the same matrices/labels) each suffice alone; #13 is the paper's actual ED Fig. 1b analysis. |
| 14 | C-WRN (lane 3) | D-PCR `pcr_msi_recomputed` | Same lane. Lane 3 needs both 13 and 14. | A | **A** | Make a separate `sum` branch from #13 (or omit from `C-WRN` in favor of #13): disabling the Wilcoxon proxy should not break PCR replication while two-screen PCR `limma` (#13) stands. |
| 15 | D-BIOM `biomarker_recomputed` | C-WRN `wrn_selective_recomputed` | Both use `wrn_dep_sampleset`. The PPV and sensitivity are computed from the scores, not from C-WRN's conclusion. | N | **N** | Confirmed `N`: PPV `27/37 = 0.73` and sensitivity `27/27 = 1.00` at `< -0.5` establish the 37-MSI vs 91-MSS contingency separation directly without `C-WRN`'s Wilcoxon/limma. **Requires adding missing `L` edge `D-BIOM → OBS-MSI` (row 42).** |
| 16 | D-BLIN `biomarker_lineage_recomputed` | D-BIOM `biomarker_recomputed` | "Lineage scope improves the biomarker" compares against the all-lineage PPV. The proof term already cites the two D-BIOM plan declarations. | P | **P** | Nearly `C`: `concl_biomarker_lineage_recomputed` already inlines `biomarker_plan_yields_{ppv,sensitivity}` (omitting only `bridge_biomarker`). Note: `biomarker_lineage_precision_sampleset` compares `is_WRN_dep` in rare (`2/14`) vs predominant (`27/37`) MSI from Supp. Table 1, not all-lineage PPV directly; **also add `L` edge `D-BLIN → OBS-MSI` (row 43).** |
| 17 | D-LDEP `lineage_dep_recomputed` | D-LIN `lineage_mutator_recomputed` | Both compare MSI-predominant with rare lineages; presented in sequence. | N | **N** | Even if MS deletion load did not differ (`D-LIN` failed), rare-lineage MSI lines would still be empirically less WRN-dependent (`P = 1.13e-5`; `#body.p3.s6` notes *"specific lineages and/or a stronger mutator phenotype"*). **Add `L` edge `D-LDEP → OBS-MSI` (row 44).** |
| 18 | D-REFINE `refine_recomputed` | D-LIN | The correlation of dependency with deletion load follows the lineage comparison in the text. | N | **N** | Individual-level Spearman correlation (`rho = -0.741, n = 51`) stands without the between-lineage deletion comparison. **Add `L` edge `D-REFINE → OBS-MSI` (row 45).** |
| 19 | D-REFC `refine_common_recomputed` | D-LDEP `lineage_dep_recomputed` | The predominant-lineage correlation follows the lineage dependency comparison. | N | **N** | Spearman correlation *within* the 37 predominant-lineage MSI lines (`rho = -0.566`, ED Fig. 2d) is unaffected by the 14 rare-lineage lines. **Add `L` edge `D-REFC → OBS-MSI` (row 46).** |
| 20 | C-VAL `val_recomputed` | C-WRN | Wet-lab validation follows the screen result. The viability tests do not use the screen. | N | **N** | Wet-lab 10-day competition assay (`MOESM6`) stands on its own data. **Cutting #20 exposes missing `P` edge `C-MAIN → C-WRN` (row 52).** |
| 21 | D-ONTARGET `ontarget_rescue_wt` | C-VAL `val_recomputed` | The rescue is of the viability loss shown in C-VAL. The rescue experiment has its own no-cDNA arm. | N | **P** | Overturned (`N → P`), symmetric with #25: `rescue_wt_sampleset` (Fig. 2c) tests `WT cDNA` vs `GFP` under `sgWRN-EIJ` in **KM12 only** (without testing `GFP+EIJ` vs `sgCh2-2` or any other MSI/MSS line), whereas `wrn:ontarget_rule` concludes `OnTarget("WRN", "MSI_viability")` and grounds `#124` (*"the viability loss in MSI cells is attributable to WRN inactivation"*, referring to `#body.p4.s5` *"these phenotypes"*). If `C-VAL` failed, `#124` would have to be withdrawn (only `RescuesDepletion("WRN_cDNA_WT", "sgWRN_EIJ")` in KM12 would survive). |
| 22 | D-EXO `exo_dispensable_recomputed` | D-ONTARGET `ontarget_rescue_wt` | E84A rescue shows the exonuclease is dispensable only if wild-type cDNA rescues. | P | **P** | Nuance: unlike K577M (#23), E84A is a *positive* rescue (`0.41 → 0.80, P = 3.4e-6`), so it does not need WT rescue to prove construct expression; however, concluding `DispensableActivity("WRN", "exonuclease")` for MSI viability still requires `D-ONTARGET`'s on-target/specificity control (`sgWRN2` non-rescue + `C-VAL` attribution) to rule out a non-specific cDNA growth boost. |
| 23 | D-HELICASE `helicase_required` | D-ONTARGET | K577M failing to rescue is informative only if wild-type cDNA rescues. | P | **P** | Clear positive-control requirement: without WT cDNA rescuing `sgWRN-EIJ` in the same system, K577M's non-rescue (`P = 0.13`) would be uninterpretable. |
| 24 | C-VIVO `invivo_xenograft_lme4` | C-VAL | In vivo follows in vitro. The xenograft test does not use the in vitro result. | N | **N** | KM12 `shWRN1` xenograft tumor-growth impairment (`Fig. 2d`, `P = 0.0485`, slope `-29.45 mm^3/day`) stands independently of the 10-day *in vitro* assay. |
| 25 | D-C911 `invivo_seed_control` | C-VIVO `invivo_xenograft_lme4` | The seed-matched control attributes the xenograft effect to WRN; without the effect there is nothing to attribute. | P | **P** | Inert `shWRN1-C911` establishes `OnTarget("WRN", "xenograft_growth")` only given `shWRN1`'s growth impairment (`C-VIVO`). |
| 26 | C-ARREST `cellcycle_recomputed` | C-DSB `dsb_gh2ax_recomputed` | Mechanism story: breaks lead to arrest. The EdU measurement is independent of the γH2AX data. | N | **N** | EdU S-phase depletion (`ED Fig. 4b`, `#body.p7`) precedes DSBs (`#body.p9`) and proves `CausesCellCycleArrest` directly; the causal link from DSBs lives in `mech_rule` (`C-MAIN`). **Cutting #26/#27 exposes missing `P` edge `C-MAIN → C-DSB` (row 51).** |
| 27 | C-APOP `apoptosis_recomputed` (both lanes) | C-DSB | Mechanism story: breaks lead to apoptosis. | N | **N** | Same as #26: Annexin V/PI (`ED Fig. 4c, d`) proves `CausesApoptosis` independently of γH2AX/53BP1. |
| 28 | C-GSEA `gsea_rnaseq` | C-DDR `ddr_signaling_recomputed` | Transcriptional response follows ATM signalling in the text. | N | **N** | `GSE126464` Hallmark GSEA (`Fig. 3a`, `#body.p8.s0–s1`) actually *precedes* `pATM` (`#body.p9`, `ED Fig. 7`) in the paper and proves the three transcriptional enrichment claims independently. |
| 29 | C-P53 `p53_activation_and_gsea` | C-DDR | p53 activation follows ATM signalling in the text. | N | **N** | Also inverted relative to the text: `#body.p8.s2–s5` measures `p-p53(S15)`/`p21` first, and `#body.p9.s0` uses `p-p53(S15)` (an ATR *or* ATM target) to motivate testing DSBs/pATM. `ActivatesP53Response` holds even if ATR rather than ATM were the kinase. **Add `L` edge `C-P53 → OBS-MSI` (row 50).** |
| 30 | D-TP53 `p53_modulates_recomputed` | C-WRN | "TP53 modulates WRN dependence" presupposes the dependence. The test stratifies the dependency scores directly. | N | **P** | Overturned (`N → P`): `p53_dep_plan` only tests `TP53`-proficient (`n = 23`) vs `TP53`-null (`n = 13`) *within* MSI, with **no MSS comparator**. Sentence `#234` (*"p53 activity contributes to, [but is not solely responsible for] WRN dependence"*) and `bridge_p53_modulates` explicitly rely on MSI lines (both `TP53`-WT and `TP53`-null) being WRN-dependent (`C-WRN`); if `C-WRN` failed, a `P = 0.02` `TP53`-WT vs `TP53`-null shift around zero on a non-essential gene would be generic `TP53` CRISPR-arrest bias and `#234` would have to be withdrawn. **Also add `L` edge `D-TP53 → OBS-MSI` (row 47).** |
| 31 | C-DDR `ddr_signaling_recomputed` | C-DSB | Phospho-ATM is read as the response to the breaks. Measured independently. | N | **N** | `#body.p9.s4` presents `pATM(S1981)` foci (`ED Fig. 7`) as independent corroboration of `ED Fig. 6`; `ActivatesDSBResponse` (`#340`) stands on its own per-cell `pATM` contrast. **Add `L` edge `C-DDR → OBS-MSI` (row 49).** |
| 32 | R-TELO `not_telomere_fish` | C-DSB | The telomere FISH rules out one explanation of the breaks. | N | **N** | Metaphase telomere PNA-FISH (`Fig. 4d–e`, `ED Fig. 8a`) observes both diffuse chromosomal fragmentation and absence of telomeric fusion/signal loss on its own metaphase spreads without using `ED Fig. 6` IF. |
| 33 | C-MMR `mmr_restoration_recomputed` | D-HCR `hcr_recomputed` | The partial rescue is attributed to MMR only if Ch3+5 restores MMR activity. | P | **P** | `Ch3+5` transfers two whole chromosomes; attributing the rescue to *MMR restoration* (`ContributesToDependence("dMMR", "WRN")`, `#408`, `#411`, `#423`) requires `D-HCR`'s functional repair assay (`ED Fig. 10a`) alongside the `MLH1`-KO reversal. |
| 34 | C-CLONO `mmr_clonogenic_recomputed` | D-HCR | Same, for the 15-day clonogenic assay. | P | **P** | Same: `ClonogenicRestorationPartiallyRescues("dMMR", "WRN")` and `#409` (*"modest rescue of WRN dependency with MMR restoration"*) presuppose that `Ch3+5` restored MMR (`D-HCR`). |
| 35 | C-MAIN `main_synthesis` | C-VAL | The capstone proof term contains this thread's term. | C | **C** | Inlined in `wrn:concl_main`. |
| 36 | C-MAIN | C-VIVO | Same. | C | **C** | Inlined in `wrn:concl_main`. |
| 37 | C-MAIN | D-HELICASE | Same. | C | **C** | Inlined in `wrn:concl_main`. |
| 38 | C-MAIN | C-ARREST | Same. | C | **C** | Inlined via `wrn:mech_rule` in `wrn:concl_main` (note: `mech_rule`'s `CausesDSBs` premise is still plugged by bare `wrn:mech_dsb` rather than `C-DSB`; see row 51). |
| 39 | C-MAIN | C-APOP | Same. | C | **C** | Inlined via `wrn:mech_rule` in `wrn:concl_main`. |
| 40 | C-MAIN | C-MMR | Same. | C | **C** | Inlined in `wrn:concl_main`. |
| 41 | C-MAIN | R-PARALOG | Same. | C | **C** | Inlined in `wrn:concl_main`. |

## Table B: nodes with several lanes

The chain proves each of these conclusions from one lane only (marked "in term"). The other lanes' evidence is
declared in the chain but not joined to the conclusion.

| # | Node | Lanes | Proposed | Call | Note |
| ---: | --- | --- | :---: | :---: | --- |
| B1 | C-WRN `wrn_selective_recomputed` | 1: two-screen discovery rule (Achilles + DRIVE). 2: kernel Wilcoxon on NGS MSI class, ED Fig. 2a (in term). 3: replication under GDSC PCR MSI calls, ED Fig. 1b. | A | **A** | Three notes: (i) all lanes read the same two screen matrices (Achilles + DRIVE; `avg_WRN_dep` is their mean), so they are alternative analyses/MSI-callers over shared screen observations; (ii) split Lane 3 so `D-GDSC` and `D-PCR` are separate alternatives (#13/#14); (iii) sentence `#84` states Lane 2's 37-vs-91 readout specifically, so `#84`'s own term must still fail if Lane 2 is switched off even when `C-WRN` survives via Lane 1 or 3. |
| B2 | C-VAL `val_recomputed` | 1: published two-way ANOVA, guide as fixed effect, ED Fig. 3b (in term). 2: lme4 likelihood-ratio test, guide as random effect, on the same data. | A | **A** | Two statistical analysis warrants over **one shared observed dataset (`MOESM6`)** — the purpose of `sum` here is that withdrawing trust in the fixed-guide ANOVA (`F4`) lets `C-VAL` survive under the random-guide `lme4` model (and vice versa), while switching off the shared `MOESM6` observation breaks both branches. **Caveat:** Lane 2 currently runs on **KM12 only** (`ViabilityDependenceAtBiologicalUnit("WRN", "KM12")`); to serve as a valid `sum` branch for `SelectiveViabilityDependence("WRN", "MSI")` (and `#114`), Lane 2 must also include OVK18 (`P = 0.011`). |
| B3 | C-APOP `apoptosis_recomputed` | 1: CRISPR Annexin V nested ANOVAs, ED Fig. 4c (in term). 2: shRNA apoptosis, ED Fig. 4d. | A | **A** | Genuinely orthogonal perturbation modalities (CRISPR KO vs inducible shRNA KD, `F13`). Note that Lane 1 spans three MSI lines (`KM12, SW48, OVK18`, which sentence `#190` cites directly) while Lane 2 tests `KM12` (+ MSS control `SW837`). |
| B4 | C-DSB `dsb_gh2ax_recomputed` | 1: γH2AX intensity, ED Fig. 6c (in term). 2: γH2AX foci, with pan-nuclear cells at an imputed ceiling, ED Fig. 6a/d. 3: 53BP1 foci, ED Fig. 6f/h. | A | **A** | Lanes 1 (endogenous γH2AX nuclear intensity) and 3 (Apple-53BP1 discrete foci across 4 lines) are clean independent `sum` branches for `CausesDSBs("WRN", "MSI")`. **Drop Lane 2 (`gh2ax_foci`)** as a branch (or require an explicit declared ceiling-imputation premise): its `+7.3` interaction depends on our imputed saturation ceiling (`F14b`) over the same `MOESM9` γH2AX experiment as Lane 1. |

## Edges that may be missing

Three experimental nodes require nothing in the hand-written graph: D-COLOC `coloc_recomputed`, D-HCR
`hcr_recomputed` and C-DSB `dsb_gh2ax_recomputed`. D-COLOC is also required by nothing. If one of them should
depend on another node, or another node on D-COLOC, add a row.

- **`D-COLOC` (`coloc_recomputed`)**: Genuinely standalone (`0` incoming, `0` outgoing). Its data (`MOESM11` ED Fig. 8d) do not read `Supplementary Table 1`; its motivation from `R-TELO` (`#body.p11.s0`) is narrative (`N`); and its localization readout (`#365`) is a correlate in unperturbed MSI vs MSS cells that `C-MAIN` does not depend on.
- **`D-HCR` (`hcr_recomputed`)**: Genuinely a root experimental control (`MOESM12` ED Fig. 10a), required downstream by `C-MMR` (#33) and `C-CLONO` (#34) and requiring nothing upstream.
- **`C-DSB` (`dsb_gh2ax_recomputed`)**: **Not** standalone — requires `OBS-MSI` (`L`, row 48) because all three ED Fig. 6 R programs take `wrn_supplementary_table_1.csv` in `runtime:additional_inputs` to join `CCLE_MSI`, and is required downstream by `C-MAIN` (`P`, row 51) once #26 and #27 are dropped as `N`.

Removing the 13 `N` edges above also severs transitive paths that were masking direct data-lineage (`L`) and premise (`P` / `A`) dependencies. Added rows:

| # | Node | Requires | Why it is needed once `N` edges are removed | Call | Note |
| ---: | --- | --- | --- | :---: | --- |
| 42 | D-BIOM `biomarker_recomputed` | OBS-MSI `msi_classification_and_omics` | `wrn_dep_sampleset` is extracted directly from `wrn_supplementary_table_1.csv` (previously reached `OBS-MSI` only via #15 `D-BIOM → C-WRN`, now `N`). | **L** | Same `wrn_dep_sampleset` lineage as #6. |
| 43 | D-BLIN `biomarker_lineage_recomputed` | OBS-MSI | `biomarker_lineage_precision_sampleset` (`is_WRN_dep` × `common_MSI_lineage`) and `wrn_dep_sampleset` are both extracted from `wrn_supplementary_table_1.csv`. | **L** | Direct `extract_samplesets.py` recipe 12. |
| 44 | D-LDEP `lineage_dep_recomputed` | OBS-MSI | `lineage_wrn_dep_sampleset` (`avg_WRN_dep` × `common_MSI_lineage`) is extracted from `wrn_supplementary_table_1.csv` (previously transitive via #17 `D-LDEP → D-LIN`, now `N`). | **L** | Direct `extract_samplesets.py` recipe 11. |
| 45 | D-REFINE `refine_recomputed` | OBS-MSI | `wrn_corr_sampleset` (`ms_deletions_normed` × `avg_WRN_dep`) is extracted from `wrn_supplementary_table_1.csv` (previously transitive via #18 `D-REFINE → D-LIN`, now `N`). | **L** | Direct `extract_samplesets.py` recipe 2. |
| 46 | D-REFC `refine_common_recomputed` | OBS-MSI | `wrn_corr_common_sampleset` is extracted from `wrn_supplementary_table_1.csv` (previously transitive via #19 `D-REFC → D-LDEP`, now `N`). | **L** | Direct `extract_samplesets.py` recipe 13. |
| 47 | D-TP53 `p53_modulates_recomputed` | OBS-MSI | `p53_dep_sampleset` (`avg_WRN_dep` × `TP53_status` × `CCLE_MSI`) is extracted from `wrn_supplementary_table_1.csv`. | **L** | Direct `extract_samplesets.py` recipe 4. |
| 48 | C-DSB `dsb_gh2ax_recomputed` | OBS-MSI | `gh2ax-intensity`, `gh2ax-foci`, and `foci-ed6` all take `wrn_supplementary_table_1.csv` in `runtime:additional_inputs` and merge `CCLE_MSI` in R. | **L** | Same multi-input join as #2–#4, #9–#10. |
| 49 | C-DDR `ddr_signaling_recomputed` | OBS-MSI | `patm-foci-program.json` takes `wrn_supplementary_table_1.csv` in `runtime:additional_inputs` and merges `CCLE_MSI` in R (previously had no path to `OBS-MSI`). | **L** | Multi-input join on `eebd4602...`. |
| 50 | C-P53 `p53_activation_and_gsea` | OBS-MSI | `if-ed5-lsmeans-program.json` takes `wrn_supplementary_table_1.csv` in `runtime:additional_inputs` and merges `CCLE_MSI` and `TP53_status` in R. | **L** | Multi-input join on `eebd4602...`. |
| 51 | C-MAIN `main_synthesis` | C-DSB `dsb_gh2ax_recomputed` | `wrn:mech_rule` inside `wrn:concl_main` takes `CausesDSBs("WRN", "MSI")` as its first premise, currently discharged by the bare legacy `wrn:mech_dsb` stub while the hand-written DAG routed `C-DSB` into `C-MAIN` only through #26 and #27 (`C-ARREST`/`C-APOP → C-DSB`). Once #26 and #27 are dropped as `N`, switching off `C-DSB` would leave `C-MAIN` (`DSBDrivenLethality` → `SyntheticLethal`) untouched unless `concl_main` discharges `CausesDSBs` from `C-DSB`. | **P** | Replace `declared(wrn:mech_dsb)` in `concl_mech` / `concl_main` with `C-DSB`, which then becomes `C` (and removes `wrn:mech_dsb` as a bare premise leaf on `main_synthesis`). |
| 52 | C-MAIN `main_synthesis` | C-WRN `wrn_selective_recomputed` | Once #20 (`C-VAL → C-WRN`) is dropped as `N`, switching off all screening evidence (`C-WRN`) leaves `C-MAIN` valid on 2 wet-lab cell lines (`KM12`, `OVK18` in `C-VAL`), even though `R-PARALOG` (#41) is a control on the screening cohort and Abstract `#20` (grounded on `C-MAIN`) states *"The screening findings show that WRN is a synthetic-lethal vulnerability for MSI cancers."* | **P** | Add `SelectivelyEssential("WRN", "MSI")` as an antecedent of `wrn:synthesis_rule` (or narrow `#20` to cite `C-WRN` alongside `C-MAIN`). |
| 53 | C-MMR `mmr_restoration_recomputed` | C-CLONO `mmr_clonogenic_recomputed` | 7-day viability (`ED Fig. 10c`) and 15-day clonogenic staining (`ED Fig. 10f`) are two independent assay durations establishing partial MMR rescue + `MLH1`-KO reversal (`#body.p13.s2–s4` → `#body.p14.s0`). | **A** | Optional second `sum` branch into `ContributesToDependence("dMMR", "WRN")` via `mmr_rule` (was Lane 2 of `C-MMR` before `C-CLONO` became its own node). |

## Implementation (2026-12-13)

The graph is no longer written by hand. `validate-esl-chain --emit-support` exports the kernel's `support`
of every chain conclusion and the lineage of its observed leaves (`prose/grounds-support.json`), and
`prose/build_reader_bundle.py` derives nodes, lanes, switches and edges from that export. A lane is one
minimal alternative of a node's grounds term, closed over lineage. An edge B → A is drawn where a lane of A
contains a whole alternative of B; a node whose alternative sits inside another used node's alternative in
that lane is not drawn separately.

### Check against the calls

Recomputed from the regenerated bundle (36 nodes, 36 edges, 143 switches):

| Call | Rows | Result in the derived graph |
| :---: | --- | --- |
| **L** | 2–10, 42–50 (18) | Every lane of the node contains OBS-MSI's alternative (the Supplementary Table 1 CSV and the workbook it was derived from). Rows 43 and 47 hold through D-BIOM and C-WRN and have no edge of their own. |
| **P** | 16, 21–23, 25, 30, 33, 34, 51, 52 (10) | Every lane of the node contains a whole alternative of the required node. |
| **C** | 35–41 (7) | Same. Row 35 holds through D-HELICASE → D-ONTARGET → C-VAL and has no edge of its own. |
| **A** | 11–14 (4) | Each required node sits in exactly one of C-WRN's four lanes. |
| **A** | 53 | Not implemented, per the approved default: C-CLONO stays out of C-MMR. |
| **N** | 1, 15, 17–20, 24, 26–29, 31, 32 (13) | No lane of the node contains an alternative of the required node. |

Every one of the 36 edges in the bundle corresponds to a row of this document.

### How each kind of call was built

- **L, sample sets.** A sample set's `prov:ObservationTrace` names the extraction run, and the run's
  `prov:used` names the pinned file it read (`wrnact:supp_table1_sample_extraction`, `recq_sample_extraction`
  and five `sourcedata_*_extraction` runs in `chain/03` and `chain/08a`). The resource's own
  `prov:was_generated_by` still names the assay or data release. The validator follows
  `trace → run → prov:used` transitively and exports the files as the leaf's lineage, so the lineage is not
  in the grounds term and a sample-set thread stays Recomputed. `extract/extract_samplesets.py --check`
  fails when a run's `prov:used` differs from the files its recipe opens.
- **L, wrapped-R programs** (Decision 1). Each program declaration in `chain/08a-program-provenance.esl`
  takes one `Asserts(file)` antecedent per input: `program:input_type` first, then every
  `runtime:additional_inputs` entry (Supplementary Table 1, `achilles_18Q4_sample_info.csv` on the three
  Achilles limma programs, `h.all.v6.2.symbols.gmt` on the four GSEA programs). `verify_08a_matches_programs()`
  in `prose/build_program_inputs.py` and `kernel/tests/wrn_phase3.rs` both require the antecedents to equal
  `[input_type] + additional_inputs` for all 18 declarations, with no exception list.
- **L, derived slices.** The six slices computed from a workbook (`data/sources.tsv`, kind `derived`) each
  get a `prov:Activity` in `prose/wrn-program-inputs.esl` whose `prov:used` names the workbook. Lineage of 38
  observed leaves is exported; the six without lineage are raw downloads.
- **OBS-MSI** (note 1). The node's alternative is the Supplementary Table 1 CSV
  (`urn:eigenius:ingest:file:eebd4602…`) plus its workbook (`1a05d612…`). Programs cite the CSV as an
  `Asserts` leaf and sample sets reach it through lineage, so both kinds of L row meet at one IRI.
- **P.** The required conclusion's grounds term is inlined into the node's term as a premise of its rule
  (a grounds term has no constructor that cites a conclusion by IRI). Row 21: `wrn:ontarget_rule` takes
  `SelectiveViabilityDependence("WRN", "MSI")`. Rows 22, 23: the exonuclease and helicase rules take
  `OnTarget("WRN", "MSI_viability")`. Row 25: the seed-control rule takes `InVivoDependence("WRN", "MSI")`.
  Row 30: `bridge_p53_modulates` takes `SelectivelyEssential("WRN", "MSI")`. Rows 33, 34: `wrn:mmr_rule` and
  `wrn:bridge_mmr_clonogenic` take `MMRRestorationRestoresRepair("HCT116", "Ch3plus5")` (`D-HCR`). Row 16:
  `wrn:bridge_biomarker_lineage` takes `StrongBiomarker("MSI", "WRN_dependency")` (`D-BIOM`).
- **Row 51.** `concl_mech`'s first leg is the inlined `sum_l` of the γH2AX-intensity and 53BP1-foci
  programs (`C-DSB`). `wrn:mech_dsb` stays in `chain/08` (it records the Chk2(T68) western and the shRNA
  γH2AX confirmation) and no conclusion cites it.
- **Row 52.** `SelectivelyEssential("WRN", "MSI")` is the first antecedent of `wrn:synthesis_rule`;
  `concl_main` discharges it with `C-WRN`'s term. The rule has seven antecedents.
- **N.** Nothing is encoded. The 13 edges are absent because no term contains the other node's alternative.

### Table B

- **B1, C-WRN.** `concl_wrn_selective` joins four alternatives with `sum_l`: the rank-sum test on the NGS MSI
  class; the two-screen discovery rule over the Achilles and DRIVE limma programs; the two-screen limma under
  GDSC PCR calls (`D-GDSC`); the rank-sum tests under PCR calls (`D-PCR`). `D-GDSC` and `D-PCR` are separate
  alternatives. No leaf of the term is on all four; the Supplementary Table 1 CSV and workbook are on all
  four once lineage is added. Sentence #84 applies `wrn_dep_plan` itself, so it loses support when that
  plan is switched off while `C-WRN` stands.
- **B2, C-VAL.** Two alternatives: the published two-way ANOVA plans for KM12 and OVK18, or the lme4
  likelihood-ratio test for both lines. The second needed an OVK18 program (note 3):
  `programs/invivo/ovk18-competition-{input,lme4-program}.json`, `wrn:viab_OVK18_bio_lme4_yields_result` in
  `chain/08a`, `wrn:concl_viab_OVK18_biological` in `chain/06`. Both alternatives trace to the ED Fig. 3
  Source Data workbook (`506d7ac0…`), which is a switch in each lane. The OVK18 likelihood-ratio P is
  4.67e-4 by a Python reproduction of the model; the R container was not run. The reviewer's 0.011 is the
  F(1, 3) test against the guide mean square (finding F4), a different statistic.
- **B3, C-APOP.** Two alternatives: the CRISPR Annexin V plans (KM12, SW48, OVK18) or the shRNA Welch test.
- **B4, C-DSB.** Two alternatives: γH2AX intensity (ED Fig. 6c) or 53BP1 foci (ED Fig. 6f/h). The γH2AX-foci
  program is not an alternative; `wrn:concl_dsb_gh2ax_foci` keeps it as its own conclusion.
- Alternatives propagate through inlining: `D-ONTARGET`, `D-EXO` and `D-HELICASE` have two lanes (from
  `C-VAL`), `D-TP53` four (from `C-WRN`), `C-MAIN` 64 alternatives of which 32 are minimal.

### Sentences

19 sentences carry more than one alternative. #114 has two readouts of its own, joined with `sum_l`
(`readout_claim_114` over the two ANOVA plans, `readout_claim_114_alt2` over the two biological-unit
conclusions). The other 18 inline a conclusion that has alternatives: #14, #16–#20, #66, #124, #125, #147,
#163, #194, #234, #236, #296, #324, #442, #443.

### Removed from the chain

`wrn:dd_achilles` and `wrn:dd_drive` (`bench:ToolArtifact`, with their traces), `wrn:ds_achilles`,
`wrn:ds_drive`, `wrn:ds_supp1` (`bench:Dataset`), `wrnact:program_input_extraction` and
`wrnact:dd_recompute`. The limma results are the programs `dd_achilles_limma` and `dd_drive_limma` in
`chain/08a`; nothing cited the removed resources after that.

### Verification

- `validate-esl-chain` over the 24 layers: 8,315 resources, 0 errors, 0 gate violations; 831 conclusions
  exported.
- `kernel/tests/wrn_phase2.rs::wrn_conclusions_project_their_alternatives`: `C-WRN` has 4 alternatives, 13
  declared and 7 observed leaves, and survives withdrawing any one of its 20 grounds; `C-VAL` has 2
  alternatives that share no leaf.
- Headless Chromium on the built page: 36 nodes, no console errors; for 85 switch-off sets the nodes marked
  unsupported equal those recomputed from the bundle. With the ED Fig. 3 workbook off, 5 nodes and 7 units
  lose support; with the Supplementary Table 1 workbook off, 20 nodes.
