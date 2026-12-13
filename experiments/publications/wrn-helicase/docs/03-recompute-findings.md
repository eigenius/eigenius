# WRN encoding — recompute findings log

Discrepancies surfaced by recomputing the paper's claims against the pinned public-data
snapshot ([data/MANIFEST.md](../data/MANIFEST.md)). Each is the discipline working: a gap
between the published number and what the data re-yields. Per [encoding-plan §5.1](01-encoding-plan.md),
a divergence is a recorded finding, not a silent pass.

| # | Claim (paper) | Recomputed | Class | Verdict |
|---|---|---|---|---|
| F1 | Spearman WRN-dep ~ #MS-deletions, all MSI: rho = −0.74, **n = 54, P < 2.2e-16** | rho = **−0.741** (matches), **n = 51**, exact perm. **P = 1.7e-9** | B (effect) ✓ / **A (count & P) ✗** | **Paper error — conclusion unchanged (`54` is ED Fig 2b's common-MSI count; `cor.test` AS 89 clamps to 0)** |
| F2 | Biomarker (common-MSI lineages): PPV = 0.73 (27/37), sensitivity = 1.00 (27/27) | PPV = **0.73 (27/37)**, sensitivity = **1.00 (27/27)** | A ✓ | **Confirms paper — `"NA"`/`"NaN"` sentinel explains `54` (`37` screened + `17` unscreened)** |
| F3 | ED Fig 10c/f MMR-restoration (C-MMR): 7d viability P = 5.7e-20 / 3.3e-12 / 1.6e-16; 15d clonogenic P = 3.6e-6 / 8.5e-8 / 2.8e-8 | **5.74e-20 / 3.26e-12 / 1.56e-16** (`10c`) and **3.59e-6 / 8.47e-8 / 2.83e-8** (`10f`) | A ✓ / **legend letters** | **All 6 P values reproduce; legend repeats letter `c` (`a, b, c, c, d, e`) and omits shWRN-only subset** |
| F4 | C-VAL competition assays (ED Fig 3b): two-way ANOVA `value ~ is_WRN + guide` (KM12 P = 2.7e-19; OVK18 P = 1.2e-7) | **2.74e-19 & 1.2e-7 reproduce** (wells residual, 25 df); guide random effect `F(1, 3)` gives **5.0e-4** (KM12) and **0.011** (OVK18) | Methodology (error term) | **All 4 lines reproduce; tests against within-guide rather than between-guide variation; effect holds** |
| F5 | **D-DIFF (Achilles, DRIVE, GDSC PCR): WRN #1, Q = 4.8e-24 / 1.5e-45** | **WRN rank 1, Q = 4.81e-24 (Achilles), 1.46e-45 (DRIVE), 4.66e-20 & 3.66e-28 (GDSC PCR)** | A ✓ | **Reproduces paper across screens & MSI callers — run live through the substrate (D53 + D56)** |
| F6 | **C-MECH (Fig 3a GSEA): WRN-KO depletes proliferation, enriches p53 & apoptosis** | **G2M −3.53 / E2F −3.44 (padj 2.5e-49) down; P53 +2.89 (padj 9.9e-21) / apoptosis +1.78 (padj 6.0e-4) up** | A ✓ | **Reproduces Fig 3a — 4 gated Hallmark programs run live through the substrate (D53 + D56)** |
| F7 | **C-MECH (ED Fig 5 IF): WRN-KO raises p-p53(S15)/p21 in MSI cells** | **All 7 legend log10 fold-changes and per-guide cell counts reproduce**; KM12 p21 **−0.032 log10 (−0.074 ln)** matches legend's `"KM12 is a p53-impaired MSI cell line"` | A ✓ | **Reproduces paper — no discrepancy** |
| F8 | **C-MECH (ED Fig 6f/6h): WRN-KO induces 53BP1 DSB foci MSI-selectively** | **MSI lines ×2.08, MSS lines ×1.04** foci on WRN-KO; condition×MSI interaction **+1.82, p≈2.6e-142** (wrapped-R lm over 39,249 cells) | A ✓ | **Reproduces MSI-selective discrete 53BP1 foci rise — run live through the substrate** |
| F9 | **ED Fig 9a: WRN's MSI-dependence is not explained by paralogue co-loss** | MSI β **−0.667 (p=4.4e-60)** baseline; stays **−0.67..−0.70 (worst p≈1e-58)** controlling for each RECQ paralogue's loss (wrapped-R lm over the 1.6 GB DepMap rds) | A ✓ | **Reproduces the rejected-alternative test — run live over the large multi-schema D53 rds container** |
| F10 | **ED Fig 2b: common MSI lineages carry a higher mutator load than uncommon** | Wilcoxon rank-sum **P = 1.68e-9** (uncommon n=45 vs common n=54, ms_deletions) | A ✓ | **Reproduces paper — D52-native (legend says "signed-rank" where code runs rank-sum)** |
| F11 | **ED Fig 8d: WRN is delocalized from the nucleolus in MSI** | WRN–fibrillarin coloc MSI 0.36 < MSS 0.69, t **p = 3.2e-8** (n=15 vs 10) | A ✓ | **Reproduces paper — D52-native t-test** |
| F12 | **ED Fig 10a: restoring MMR restores mismatch repair** | host-cell reactivation parental 1.9 → Ch3+5 35.8, Welch t **p = 2.3e-3** | A ✓ | **Reproduces paper — D52-native t-test (legend says Student's where code runs Welch's)** |
| F13 | **ED Fig 4d: WRN-KD raises apoptosis in MSI (shRNA, orthogonal to CRISPR)** | KM12 (MSI) control 12.3 → shWRN 35.1; MSS SW837 spared (12 → 8.6) | A ✓ | **Reproduces paper — D52-native; on-target confirmation (not a Cas9 artifact)** |
| F14 | **ED Fig 6c: WRN-KO raises γH2AX intensity MSI-selectively** | log10 FC **0.055 ES2 / 0.147 OVK18** (per-guide mean; **0.144** pooled), MSI-vs-MSS contrast **P ≈ 2.7e-39 < 2×10⁻¹⁶** | A ✓ | **Reproduces paper — no discrepancy** |
| F14b | **ED Fig 6a/6d: γH2AX response in KM12/SW48 is pan-nuclear staining, not more discrete foci** | MOESM9 marks pan-nuclear cells at `≥ 12,000` (KM12 **12.6%→52.0%/48.1%**, SW48 **0.7%→33.5%/13.5%**); discrete foci rise in OVK18 (**1.63→2.53/2.30**), not KM12/SW48 | Wording question | **Workbook matches Methods; `+7.3` interaction depends on our ceiling imputation** |
| F15 | **ED Fig 7b/7d: WRN-KO activates pATM(S1981) DDR signaling MSI-selectively** | foci **×1.74 MSI vs ×1.11 MSS**, interaction **p≈0** (wrapped-R lm → `ActivatesDSBResponse`) | A ✓ | **Reproduces the DSB→p53 ATM-signaling bridge — run live through the substrate** |

## F3 — ED Fig 10c MMR-restoration: model identified from authors' code, reproduced exactly from public data

**Where:** `data/WRN_manuscript/src/WRN_stats_calcs.Rmd:228-323` (the authors' own analysis code,
vendored). The C-MMR MMR-restoration viability contrasts (ED Fig 10c — the Ch2-vs-Ch3+5 rescue
and the two sgMLH1-KO re-sensitization controls) are each a **crossed additive two-way ANOVA**
`lm(value ~ CL + guide)` over a *pair* of conditions, testing the `CL` (MMR-context) main effect
controlling for `guide`. This is the **same formula family** as C-VAL's `value ~ is_WRN + guide`
— *not* the pooled interaction-contrast model first assumed. The distinction from the nested
dispatch (increment 8): here `guide` is **crossed** (the same shRNAs appear in both `CL` levels),
so the residual is `N − #CL − #guide + 1` with any CL×guide interaction pooled into it — a
different SS decomposition than the nested `N − n_subgroups`.

**The exact recipe (reproduces the paper to 2 s.f.).** Source: `wrn_sourcedata_EDFig10_MOESM12.xlsx`,
sheet **"ED Fig 10c"** (relative viability, **n = 6 biological replicates**) — four HCT116
derivative blocks: Ch2 (∗), Ch3+5+sgCh2-2 (†), Ch3+5+sgMLH1-1 (‡), Ch3+5+sgMLH1-2 (§), each with
guides {shRFP, shPSMD2, shRPL6, shWRN1, shWRN2} × 6 reps. Use the **normalized** (relative-viability)
values, filter to the **shWRN guides** (shWRN1+shWRN2 — the bars the ∗†‡§ symbols mark), and run
`lm(value ~ CL + guide)` on each pair, testing the CL main effect:

| Contrast | Conditions | Paper P | Recomputed |
|---|---|---|---|
| ∗ vs † | Ch2 → Ch3+5 (restore MMR) | 5.7e-20 | **5.74e-20** |
| † vs ‡ | Ch3+5 → +sgMLH1-1 (re-sensitize) | 3.3e-12 | **3.26e-12** |
| † vs § | Ch3+5 → +sgMLH1-2 (re-sensitize) | 1.6e-16 | **1.56e-16** |

**Correction of an earlier mis-call (and sheet `"ED Fig 10f"` follow-up).** A first pass reported
ED Fig 10c as "blocked — public data ≠ analysis data," for two wrong reasons: (1) it read sheet
`"ED Fig 10f"` (the **15-day clonogenic colony-staining** panel, n = 3) with a cell parser that
dropped scientific-notation exponents (`9.19E-2` read as `9.19`), rather than the n = 6 7-day
viability sheet `"ED Fig 10c"`; (2) it tested the CL main effect over **all** guides (≈7e-5),
diluting the shWRN-specific rescue with the shRFP/pan-essential bars. With the right sheet +
shWRN-only contrast, `"ED Fig 10c"` reproduces the three 7-day viability P-values (`5.74e-20`,
`3.26e-12`, `1.56e-16`), and with scientific notation parsed properly, `"ED Fig 10f"` **also
reproduces all three published 15-day clonogenic P-values** (`3.59e-6`, `8.47e-8`, `2.83e-8` vs
published `3.6e-6`, `8.5e-8`, `2.8e-8`; now kernel-recomputed via
`wrn:mmr_clono_rescue/resens1/resens2_plan` → `wrn:concl_mmr_clonogenic_recomputed`). Note also
that the published ED Fig 10 legend repeats panel letter `c` (`a, b, c, c, d, e` where the figure
and Source Data workbook use `a–f`). The non-public `reformattedforstats.xlsx` is merely a relabeled
concatenation of these same published display numbers — not a different (cleaner) dataset.

**Status — LIFTED (increment 10).** C-MMR's `mmr_restoration` is now **kernel-recomputed**. A new
`stats:CrossedAnovaAnalysisPlan` dispatch (`numerics::crossed_two_way_anova`, group = 2-level
CL/MMR-context, crossed blocking factor = guide; distinct from the increment-8 nested dispatch)
recomputes the three contrasts; `chain/03-phase1-recompute-plans.esl` carries the three Tier-1-pinned
SampleSets + plans + `bridge_mmr_restoration` → `concl_mmr_restoration_recomputed`
(`RestorationPartiallyRescues(dMMR, WRN)`). The linked-external `wrn:mmr_restoration` ToolArtifact
is retired; `concl_mmr` (phase 5) discharges its antecedent by D54 lemma citation. The unit test
`crossed_two_way_anova_reproduces_wrn_ed10c_rescue` pins F(1,21)=1187.5 / P=5.74e-20.

### F3 — the data-mapping difficulty (why this took several wrong turns)

This was, by a wide margin, the **hardest mapping** in the whole encoding — not because the
statistics were exotic (it is an ordinary two-way ANOVA) but because *nothing about the published
artifacts told us how to wire it*, and several plausible-but-wrong wirings each produced a
confident, wrong number. Recorded here because future wet-lab recomputes will hit the same wall,
and because "the p-value reproduced" hides how much detective work the binding actually took.

The obstacle chain, in the order it bit:
1. **Display data ≠ analysis data, with no signpost.** The authors' code reads a non-public
   `NatureDataSpreadsheet_..._reformattedforstats.xlsx`; what Nature hosts is the per-figure
   *display* Source Data (MOESM12). Whether the two even contain the same numbers was unknowable
   up front — it took reproducing the result to confirm the reformatted file is just a relabeled
   concatenation, not a cleaned superset. The first conclusion ("blocked — data not public") was
   wrong, but *defensibly* wrong given the evidence then in hand.
2. **Panel-letter drift between analysis and publication.** The authors' code analyzes sheets it
   labels ED10a / **ED10b** / **ED10e**; the published figure + MOESM12 sheets are labeled ED10a /
   **ED10c** / ED10f. The reported viability p-values live in published **10c** (= the code's
   "10b"), while the sheet literally named "ED Fig 10f" is a *different*, n=3 panel. Matching by
   panel letter sends you to the wrong sheet.
3. **Two assays + a scientific-notation parser trap.** Sheet `"ED Fig 10f"` (n = 3) is the **15-day
   clonogenic colony-staining** assay (published legend letter `e`, figure panel `f`), not the 7-day
   viability assay (`"ED Fig 10c"`, n = 6). An earlier custom XLSX cell reader stripped exponents
   from scientific-notation strings (`9.19E-2` → `9.19`), making `"ED Fig 10f"` look corrupted
   (`0.80 / 0.082 / 0.011`) when in fact `"ED Fig 10f"` is clean and reproduces the paper's three
   clonogenic P-values (`3.59e-6`, `8.47e-8`, `2.83e-8`) under the exact same `lm(value ~ CL + guide)`
   shWRN1+shWRN2 model. Both assays (`10c` 7-day viability and `10f` 15-day clonogenic staining) are
   now kernel-recomputed on the chain.
4. **Layout quirks in MOESM12.** All four blocks are titled with their condition (`HCT116 Ch2`,
   `HCT116 Ch3+5 + sgCh2-2`, `HCT116 Ch3+5 + sgMLH1-1`, `HCT116 Ch3+5 + sgMLH1-2`), corresponding to
   the figure's ∗ † ‡ § symbols, though in the third viability block (`HCT116 Ch3+5 + sgMLH1-1`) the
   column-B row labels (`value 1`, `value 2`, …) sit two rows above their numeric data, and MOESM12
   labels the third shRNA `shRPL6` where the paper writes `shRPS6`.
5. **Which rows: raw vs normalized.** Each block carries *both* raw counts and "value N normalized"
   rows; the analysis is on the normalized relative viability. Using raw values gives the wrong p.
6. **Which bars: the shWRN-only contrast.** The decisive step. The legend says "two-way ANOVA" and
   the code says `lm(value ~ CL + guide)`, which *reads* like "test CL across all guides" — but
   that dilutes the shWRN rescue with shRFP/pan-essential bars and gives ≈7e-5 (`7.2e-5`, `3.5e-4`,
   `2.6e-8` across all five shRNAs). The figure's brackets show the **shWRN** subset (`shWRN1` +
   `shWRN2`), though the legend text does not state that subset restriction. With sheet `10c` (or
   `10f`) + normalized + shWRN-only, `value ~ CL + guide` reproduces all six published P-values.

**The lesson for the audit chain.** Each wrong turn produced a *plausible* number (0.80; 7e-5),
not an error — so without the published target p-value to check against, any of them could have
been silently encoded as "the recompute." The binding discipline (encoding-plan §5.1: a recompute
must preserve the published claim *and* land within the quantity-class tolerance) is exactly what
rejected the wrong wirings: a one-sided rescue at p≈7e-5 "supports the claim" but misses the
reported 5.7e-20 by 15 orders of magnitude, flagging that the mapping was not yet right. Faithful
recomputation of published wet-lab statistics is therefore **gated on having both the analysis-grade
data and the exact model+subset**, and neither is reliably recoverable from a paper's display
Source Data alone — the authors' analysis code was indispensable, and even with it the
display↔analysis data mapping required reproducing the target number to confirm.

## F4 — ED Fig 3b competition assay: `guide` as fixed vs random effect (within-guide vs between-guide error term)

**Where:** `data/WRN_manuscript/src/WRN_stats_calcs.Rmd:35,59,83,107,…` — the authors run
`lm(value ~ is_WRN + guide) %>% anova()`, filtered to `term == 'is_WRN'`, for *every*
competition-assay figure (Fig 2b/2d/3a/3b; the crossed `value ~ CL + guide` sibling backs ED Fig
10c/10f, see F3). `is_WRN = factor(grepl('WRN', guide))`, so **`guide` is nested in `is_WRN`** — each
shRNA/sgRNA reagent is either WRN-targeting or control. All four ED Fig 3b P-values (`0.37` ES2,
`1.2e-7` OVK18, `0.23` SW620, `2.7e-19` KM12) reproduce from MOESM6 under this model.

**The methodological question.** The ED Fig 3b legend states `"n = 6 biological replicates"` (Methods:
transduction in sextuplicate; experiment performed thrice). With the five guides entered as fixed
effects, the `anova()` residual (`25 df` for `N = 30` wells across 3 `sgWRN` + 2 `sgCh2` guides) is
the **well-to-well variation within a guide**, rather than the **guide-to-guide variation** (`3 df`)
relevant to generalizing across WRN-targeting guides.

**Quantified across models (recomputed on KM12 & OVK18 from MOESM6):**

| Model | Denominator / reference | KM12 P (`is_WRN`) | OVK18 P (`is_WRN`) |
|---|---|---|---|
| `lm(value ~ is_WRN + guide)` — authors' | within-guide well residual (25 df) | **2.74e-19** (paper: 2.7e-19) | **1.20e-7** (paper: 1.2e-7) |
| Guide as random effect, `F(1, 3)` (= pooled t-test on 5 guide means) | between-guide mean square (`F(1, 3)` = 264.8 in KM12) | **5.0e-4** | **0.011** |
| Welch t-test on the 5 guide means | between-guide Welch df | **2.3e-3** | — |
| `lmer(value ~ is_WRN + (1\|guide))` ML LRT | asymptotic $\chi^2_1$ (anticonservative with 5 guides) | **2.15e-6** | — |

The MSI viability effect holds under **every** model (`ES2` and `SW620` remain non-significant at
`0.54` and `0.45` under `F(1, 3)`), while testing against the within-guide residual (or using an
asymptotic $\chi^2_1$ LRT on 5 guides) overstates the precision relative to `F(1, 3)`.

**Internal inconsistency in the paper.** The authors *do* use the correct mixed-effects approach
elsewhere: the in-vivo xenograft (`in_vivo_KM12_analysis.R`) is analyzed with
`lmer(Volume ~ Day + (0+Day|Mouse))` — mouse as the biological random effect — yet the in-vitro
competition assays use the fixed-effects two-way ANOVA against the technical residual. The
replication-stratification choice is inconsistent across the paper's own analyses.

**Standard methodology (textbook).** Biological vs technical replicates must be stratified so
inference lands at the biological unit; pooling technical reps as independent is the textbook
definition of pseudoreplication:
- Lazic, S. E. *Experimental Design for Laboratory Biologists: Maximising Information and Improving
  Reproducibility.* Cambridge Univ. Press, 2016 — chapters on replication & nested designs.
- Blainey, P., Krzywinski, M. & Altman, N. "Points of Significance: Replication." *Nat. Methods*
  11, 879–880 (2014).
- Hurlbert, S. H. "Pseudoreplication and the design of ecological field experiments." *Ecol.
  Monogr.* 54, 187–211 (1984) — origin of the term.
- (CLSI EP05-A3 — already D52's reference for variance-component stratification.)

**How the chain models it (decision).** Represent **both**, not one:
1. **Faithful reproduction** — the authors' *declared* SAP: a `StatisticalAnalysisPlan` over the
   competition-assay `SampleSet` reproducing `lm(value ~ is_WRN + guide)` (`nested_group_anova`,
   P = 2.74e-19). This is "what the paper claimed," recomputed exactly.
2. **Alternative (preferred) SAP** — the biological-level analysis: `guide` as the biological
   replicate unit, the mixed model `lmer(value ~ is_WRN + (1|guide))` LRT (P ≈ 2.15e-6). This is
   **lifted through the R language runtime** (D55/D56), *not* reimplemented as statistics-institution
   numerics: a mixed-effects LRT (REML/optimizer-dependent) is exactly the runtime-dependent
   computation D26 §2.2 says belongs in the substrate (operationally reproducible, not
   mathematically re-checkable in-kernel) — and it is the *same* model and *same* mechanism the
   paper's own in-vivo arm uses (`concl_vivo`, the xenograft `lmer` LRT). Using it here also resolves
   the paper's internal inconsistency (mixed model in vivo, fixed-effects ANOVA in vitro): when *we*
   do the in-vitro analysis correctly, we use the same tool.

**Implemented (this is now on the chain, not a follow-up).** The R program
[`programs/invivo/km12-competition-lme4-program.json`](../programs/invivo/km12-competition-lme4-program.json) runs the
LRT on [`programs/invivo/km12-competition-input.json`](../programs/invivo/km12-competition-input.json) (the ED Fig 3b
KM12 data) and commits `wrn:viab_KM12_bio_lme4:result` carrying an `IsDerivedAs` witness over
`onco:ViabilityDependenceAtBiologicalUnit("WRN","KM12")`. [`chain/06-phase1-biological-sap.esl`](../chain/06-phase1-biological-sap.esl)
holds `concl_viab_KM12_biological` (the D54 reasoning sentence that discharges that witness) and
`wrn:viab_KM12_dual_sap` (a declared resource recording F4 itself: the technical-stratum warrant
`wrn:viab_KM12_plan` at 2.74e-19 vs the biological-stratum warrant at ≈2.15e-6, conclusion robust).
Like `concl_vivo`, the witness exists only after the R program runs, so the warrant is exercised by
the live demo ([`demo/wrn-helicase/run.sh`](../../../../demo/wrn-helicase/run.sh) Step 3b), not the
in-process recompute tests.

The two SAPs are linked on the chain: the alternative **refines / annotates** the published claim, so
both the reproduced number *and* the methodological caveat are first-class, queryable facts — the
"audit chain surfaces what prose hides" demonstration, here on the *model* rather than the data
(cf. F1, which did it on a sample size).

> *Design note.* An earlier attempt lifted this as a deterministic between-guide nested ANOVA
> (`nested_group_anova`'s `F(1, k−2)` sibling, `P = 5.0e-4` on KM12 — equal to the pooled t-test on
> the 5 guide means, whereas `2.3e-3` is Welch's t-test) inside the statistics institution. The
> chain currently carries the R-runtime `lme4` ML LRT (`2.15e-6`, noting that its $\chi^2_1$
> reference is anticonservative with five guides relative to `F(1, 3)`).

## F1 — Spearman sample size & P value (ED Fig 2c): paper says n=54, P < 2.2e-16; data give n=51, exact P = 1.7e-9

**Where:** main text (Extended Data Fig. 2c); `generate_figs.Rmd:329`
`with(comb_data %>% filter(MSI), print_spearman_corr(ms_deletions_normed, avg_WRN_dep))`.

**Forensics (against the pinned snapshot):**
- The `MSI` flag is `CCLE_MSI == 'MSI'` (`generate_figs.Rmd:54`) — **99** MSI lines (`54` from MSI-predominant lineages + `45` from infrequent-MSI lineages, matching the ED Fig. 2b legend split).
- `avg_WRN_dep` is finite for **51** of those 99 lines (`37` MSI-predominant + `14` infrequent-MSI, which the main text itself states: *"51 unique MSI … represented by one or both screening datasets"*). The 48 unscreened MSI lines are coded `avg_WRN_dep = "NaN"` (while `CRISPR_WRN_CERES` / `DRIVE_WRN_D2` use `"NA"`). → Spearman **n = 51**, **rho = −0.741** (reproducing `−0.74`).
- Independent cross-check against the **raw** published matrices: WRN values exist for **32** MSI lines in Achilles (CERES) and **34** in DRIVE (DEMETER2); **union = 51**, matching Supplementary Table 1 (`0` lines dropped in curation).
- **Origin of `n = 54`:** `54` equals the ED Fig. 2b count of all MSI lines from MSI-predominant lineages (`37` screened + `17` unscreened with `avg_WRN_dep = "NaN"`, see F2) — not an unrelated coincidence.
- **Origin of `P < 2.2e-16`:** R's `cor.test(..., method = "spearman")` returns `p.value = 0` (`< 2.2e-16`) because Algorithm AS 89's Edgeworth expansion turns negative beyond `rho ≈ −0.735` at `n = 51` and R clamps negative probabilities to `0`. The exact permutation P-value is **1.7e-9** (importance sampling; *t*-approximation `5.0e-10`).
- **Companion ED Fig. 2b notes:** ED Fig. 2b's deletion-load comparison (`54` common-MSI vs `45` infrequent-MSI) reproduces `P = 1.68e-9` (`1.7e-9`) using the unpaired Wilcoxon **rank-sum** test in `generate_figs.Rmd`, whereas the published legend misnames it a `"Wilcoxon signed-rank test"`. Its legend also prints `MSS (n = 541)` (the screened MSS count), while `generate_figs.Rmd:316` applies no screening filter (`1,218` MSS lines, drawn as a point-free violin).

**Significance:** conclusion unchanged (`rho = −0.741`, `P = 1.7e-9`), with both the `n = 54` count slip and R's AS 89 `P < 2.2e-16` clamp traced directly to the deposited table and R code.

## F2 — the dual `NA`/`NaN` sentinel, and the "measured cohort" definition

**Not a paper discrepancy** — the paper's biomarker numbers reproduce exactly (PPV = 27/37 =
0.73, sensitivity = 27/27 = 1.00). This entry records a **data-hygiene gotcha** that surfaced
while recomputing D-BIOM and momentarily produced a wrong intermediate count (54 instead of
37). It is logged so anyone re-deriving from these slices avoids the same trap.

**The gotcha.** `wrn_supplementary_table_1.csv` uses **two** missing-data spellings:
- `"NA"` — R's default, throughout the table;
- `"NaN"` — specifically in the *computed float* columns (`avg_WRN_dep`, `ms_deletions_normed`),
  written by R when a derived value had no inputs.

A null filter that strips only `""`/`"NA"` (the obvious one) silently treats `"NaN"` cells as
*present*, inflating any cohort defined by "has a value."

**Where it bit.** Counting MSI lines in common-MSI lineages "with a WRN dependency value":
- naive (`NA` only) → **54** (includes 17 lines whose `avg_WRN_dep = "NaN"`);
- correct (`NA` + `NaN`) → **37**.

The 17 inflation cases (OC316, TGBC11TKB, SNU520, SNUC5, RL952, HEC108, COLO684, SNU1040,
SNU175, OC314, COLO704, IGROV1, JHUEM2, DOV13, SNUC2B, GP5D, HEC1) are MSI cell lines that were
**never in either screen** (`avg_WRN_dep="NaN"`, `CRISPR_WRN_CERES=NA`, `DRIVE_WRN_D2=NA`). They
have no dependency value and must drop out of any dependency analysis.

**The cohort definition (use this).** The analyzable MSI cohort = lines with **≥1 screen
measurement**, equivalently any of (all yield 37 / 91 MSS):
- `is_WRN_dep != NA`;
- `CRISPR_WRN_CERES` present `OR` `DRIVE_WRN_D2` present;
- `avg_WRN_dep` parses as a real number (rejects both `NA` and `NaN`).

This is the cohort the validated `wrn_dep_sampleset` (37 MSI / 91 MSS) already uses, so C-WRN
and D-BIOM are both correct as encoded.

**Relation to F1.** The `54` above (`37` screened + `17` unscreened `"NaN"` MSI lines in
MSI-predominant lineages) is the exact ED Fig. 2b common-MSI cohort size (`54` common + `45`
infrequent = `99` MSI lines in Supplementary Table 1), which explains where F1's published `n = 54`
came from (an earlier note here mistakenly called the two `54`s a coincidence).

**Robustness note.** The `wrn_recq_sampleset` (32 MSI / 413 MSS) is immune by construction — it
reads the Achilles gene-effect *matrix* directly and parses each cell with `float()`, which
rejects `NA` and `NaN` identically.

## F5 — D-DIFF (Achilles): WRN is the top differential dependency, reproduced live through the substrate

**Where:** `programs/differential-dependency/dd-achilles-limma-program.json` (the wrapped-R D56 warrant) over the pinned
`achilles_18Q4_gene_effect.csv` (D53 `PinnedExternalFile`, sha256 `2186669d…2eb68b`, matches
`MANIFEST.md`), joined to MSI labels across two more pinned files via the multi-input path
(matrix `DepMap_ID` → `sample_info` `CCLE_name` → Supp Table 1 `CCLE_MSI`).

**The recipe (reproduces the paper exactly).** limma `lmFit`/`eBayes` moderated-*t* of CERES
gene-effect, MSI vs MSS (445 lines: 32 MSI / 413 MSS), over 17,634 genes; rank the
MSI-preferential genes (logFC < 0, more essential in MSI) by P. **WRN comes out rank 1 of 10,507,
adj.P (Q) = 4.81e-24** — the paper's reported **Q = 4.8e-24**.

**Why this is a D56 wrapped-R warrant, not native (the methodological point).** A crude Welch
*t*-test on the same join ranks WRN **8th** (q ≈ 0.004) — WRN has the *largest* effect size
(meanDiff −0.368) but a noisier per-gene variance. limma's empirical-Bayes variance shrinkage,
which borrows strength across genes, is exactly what rewards WRN's large, consistent effect and
lifts it to rank 1 with the headline Q. Re-implementing eBayes natively (D52) would be
re-deriving a non-trivial statistical method; instead we **wrap the pinned tool** (D53 §6) and
make the warrant re-checkable by the `content_hash` of the inputs + the image digest.

**End-to-end through Eigenius.** `eig run` dispatches the program; the kernel resolves the two
auxiliary inputs from `runtime:additional_inputs`; the substrate materializes + content-verifies
all three; a DooD-spawned R worker reads them via `r_eigon_materialized_path` and runs limma; the
result commits as `wrn:dd_achilles:result` (Q = 4.81e-24, rank 1,
`canonical_proposition = TopDifferentialDependency("WRN","Achilles_MSI")`) under a ProgramTrace →
IsDerivedAs witness. This lifts D-DIFF from **linked-external** to **reproduced-external**.

**D-DIFF family (the same warrant across screens + MSI callers), all run live through the substrate:**
- **DRIVE (RNAi/DEMETER2, ED Fig 1b)** — `programs/differential-dependency/dd-drive-limma-program.json` over the 59 MB
  `drive_D2_DRIVE_gene_dep_scores.csv` (genes × cell-lines; columns ARE CCLE_IDs, so the MSI join is
  direct to Supp Table 1 — no sample_info bridge). **WRN rank 1 of 4,591, Q = 1.46e-45** — the
  paper's **1.5e-45**. WRN is #1 in *both* the CRISPR (Achilles) and RNAi (DRIVE) screens; commits
  `wrn:dd_drive:result` → `TopDifferentialDependency("WRN","DRIVE_MSI")`.
- **GDSC PCR-MSI robustness across both screens (ED Fig 1b)** —
  `programs/differential-dependency/dd-gdsc-limma-program.json` (Achilles CERES) and
  `programs/differential-dependency/dd-gdsc-drive-limma-program.json` (DRIVE DEMETER2), re-running
  D-DIFF grouped by the orthogonal GDSC multiplex-PCR panel (`GDSC_MSI`: `MSI-H` vs `MSS/MSI-L`)
  instead of the NGS `CCLE_MSI` calls. **WRN ranks #1 genome-wide in both screens under PCR calls**:
  Achilles **rank 1 of 9,714, Q = 4.66e-20** (`19` MSI-H vs `292` MSS/MSI-L; `wrn:dd_gdsc:result` →
  `TopDifferentialDependency("WRN","Achilles_GDSC_MSI")`) and DRIVE **rank 1, Q = 3.66e-28** (`23`
  MSI-H vs `253` MSS/MSI-L; `wrn:dd_gdsc_drive:result` →
  `TopDifferentialDependency("WRN","DRIVE_GDSC_MSI")`), composed in `wrn:concl_dd_gdsc_two_screen`
  (and corroborated in-kernel by `wrn:pcr_msi_achilles_plan` + `wrn:pcr_msi_drive_plan`).
  *Caption count note:* `Supplementary Table 1.csv` and the authors' own `src/generate_figs.Rmd:68-71`
  (`table(GDSC_MSI)` after `!is.na(CRISPR_WRN_CERES)` / `!is.na(DRIVE_WRN_D2)`) yield **19 MSI-H vs
  292 MSS/MSI-L** in Achilles and **23 MSI-H vs 253 MSS/MSI-L** in DRIVE; the published ED Fig. 1b
  caption prints `291` and `252` MSS/MSI-L, a `-1` count slip in both screens.
- **RPL22L1 rank #2 across both screens (Fig 1c)** —
  `programs/differential-dependency/dd-rpl22l1-achilles-program.json` (**rank 2, Q = 4.50e-12**) and
  `programs/differential-dependency/dd-rpl22l1-drive-program.json` (**rank 2, Q = 1.48e-26**),
  verifying `rnk == 2 && q < 0.05` and composing into `wrn:concl_rpl22l1_two_screen`.

## F6 — C-MECH (Fig 3a GSEA): WRN-KO transcriptional arrest signature, reproduced live through the substrate

**Where:** `programs/mechanism/gsea-mech-program.json` (the wrapped-R D56 warrant) over two pinned D53
`PinnedExternalFile`s — the WRN-KO RNA-seq counts `GSE126464_STAR_Gene_Counts.csv.gz`
(genes × 12 samples, gzipped; sha256 `e66c70f3…876daa5`, primary input) and the MSigDB Hallmark
v6.2 gene-set file `h.all.v6.2.symbols.gmt` (sha256 `0ee07a4a…22146b`, carried as
`runtime:additional_inputs`). The `.gmt` is pinned under the D53 **Collection** layout profile
(`hallmark_gmt_schema`): ragged rows, each a named gene set over `onco:Gene`.

**The recipe (reproduces Fig 3a).** limma-voom moderated-*t* of the STAR counts, WRN-KO vs control
across both lines (`~ cell + cond`, last coef = the KO effect; filter `rowSums(M >= 10) >= 6`);
rank genes by *t*; `fgsea` against the 50 Hallmark sets (minSize 15, maxSize 500, seed 1).
**G2M_CHECKPOINT NES −3.53, E2F_TARGETS NES −3.44 (padj 2.5e-49)** depleted; **P53_PATHWAY
NES +2.89 (padj 9.9e-21)** and **APOPTOSIS NES +1.78** activated — the transcriptional signature of
cell-cycle arrest the paper reports in Fig 3a.

**Why wrapped-R, not native.** voom precision weights + empirical-Bayes moderation + the fgsea
enrichment statistic are a multi-stage pipeline; re-deriving them natively (D52) would be
re-implementing two established methods. We **wrap the pinned tools** (D53 §6) and make the warrant
re-checkable by the `content_hash` of both inputs + the image digest.

**End-to-end through Eigenius.** `eig run` dispatches the program family; the kernel resolves the `.gmt`
from `runtime:additional_inputs`; the substrate materializes + content-verifies both files; a
DooD-spawned R worker reads them via `r_eigon_materialized_path` and runs limma-voom → fgsea.
All four Hallmark gates check `padj < 0.05` (`G2M_CHECKPOINT` `padj = 2.50e-49`, `E2F_TARGETS`
`padj = 2.50e-49`, `P53_PATHWAY` `padj = 9.87e-21`, `APOPTOSIS` `padj = 6.00e-4`). Because each
`DerivedResource` carries a single `canonical_proposition`, four companion D56 programs emit the
exact propositions declared in `08a-program-provenance.esl` (enforced by automated tests in
`prose/build_program_inputs.py` and `kernel/tests/wrn_phase3.rs`): `gsea-mech-program.json`
(`CausesCellCycleArrest`), `gsea-proliferation-program.json` (`DepletesProliferationSignatures`),
`gsea-apoptosis-program.json` (`UpregulatesApoptosisSignatures`), and `gsea-p53-program.json`
(`EnrichesP53PathwaySignature`), composed in `wrn:concl_gsea_transcriptional`. This lifts
C-MECH/GSEA from **linked-external** to **reproduced-external**.

## F7 — C-MECH (ED Fig 5 IF): WRN-KO activates the p53 response, p53-status-gated, reproduced live through the substrate

**Where:** `programs/mechanism/if-ed5-lsmeans-program.json` (the wrapped-R D56 `emmeans` warrant) over the tidy
per-cell immunofluorescence slice `if_ed5_long.csv` (175,974 cells; a D53 file-backed `PinnedExternalFile`
with a `LongTable` schema, sha256 `8d26fbb8…c86c519`), derived from the authors' ED Fig 5 source workbook
`wrn_sourcedata_EDFig5_MOESM8.xlsx` (panels 5b/5d/5f) by the vendored `extract/if-ed5-extract.R`.
Genotype (CCLE_MSI + TP53_status) is joined from Supp Table 1 (the additional input).

**The recipe.** Per readout, the WRN-KO vs control least-squares-means contrast on log-intensity,
adjusting for `cell_line`, computed over the **MSI + TP53-proficient** stratum. **phospho-p53(S15) rises
logFC = +0.155 (t = 17.7, p = 7.1e-69); p21 rises logFC = +0.310 (p ≈ 0)** — WRN loss activates the p53
DNA-damage response, MSI-selectively, exactly as the paper reports.

**No discrepancy — every legend value reproduces.** Per-cell `log10` nuclear intensity from MOESM8
reproduces all seven published mean log fold-changes (`p-p53(S15)`: `+0.059` OVK18, `−0.037` ES2;
`p21`: `+0.13` SW48, `−0.016` SW620, `−0.032` KM12, `+0.157` OVK18, `−0.010` ES2) and every
per-guide cell count in panels 5b, 5d, and 5f. The `if-ed5-lsmeans` program records natural-log
contrasts, so KM12's `p21_null_logfc = −0.074` is the exact natural-log equivalent of the legend's
`log10` value `−0.032` (`−0.032 × ln 10 = −0.074`), and the ED Fig. 5 legend itself explicitly notes
`"KM12 is a p53-impaired MSI cell line"`.

**End-to-end through Eigenius.** `eig run` dispatches `if-ed5-lsmeans-program.json`; the kernel
resolves Supp Table 1 from `runtime:additional_inputs`; the substrate materializes +
content-verifies both files; a DooD-spawned R worker runs the `emmeans` contrasts and commits
`wrn:if_ed5:result` (`canonical_proposition = onco:RaisesP53DamageMarkers("WRN","MSI")`, set when
both p-p53 and p21 rise significantly in the MSI + TP53-proficient stratum) under a `ProgramTrace`
→ `IsDerivedAs` witness. `wrn:p53_activation_rule` + `wrn:lit:lit_ps15_readout` (Loughery 2014 [17])
lift that measured marker rise to `onco:ActivatesP53Response("WRN","MSI")` in
`wrn:concl_p53_activation` (`chain/08-phase3-invivo-mechanism.esl`).

## F8 — C-MECH (ED Fig 6f/6h): WRN-KO induces 53BP1 DSB foci MSI-selectively, reproduced live through the substrate

**Where:** `programs/mechanism/foci-ed6-program.json` (the wrapped-R D56 warrant) over the tidy per-cell foci slice
`foci_53bp1_long.csv` (39,249 cells; a D53 file-backed `PinnedExternalFile` with a `LongTable` schema,
sha256 `1ba6dc6f…4e9b83`), derived from the authors' ED Fig 6 source workbook
`wrn_sourcedata_EDFig6_MOESM9.xlsx` (panels 6f/6h — Apple-53BP1-trunc foci) by the vendored
`extract/foci-ed6-extract.R`. MSI genotype is joined from Supp Table 1 (the additional input).

**The recipe.** Panels 6f (SW620 MSS, KM12 MSI) and 6h (ES2 MSS, OVK18 MSI) together span both MSI
strata, so MSI-selectivity is a single interaction model: `foci ~ cell_line + condition*MSI`. The
**condition×MSI interaction** is the MSI-selective extra DSB induction on WRN loss — **+1.82 foci,
t = 25.5, p ≈ 2.6e-142**. Descriptively, WRN-KO multiplies mean foci by **2.08× in MSI lines** vs only
**1.04× in MSS lines** — WRN loss induces DSBs selectively in the MSI background, exactly the paper's claim.

**Why wrapped-R, not the native institution.** The claim is the *MSI-selectivity*, which is an
interaction (condition×MSI) over per-cell counts — not the additive `value ~ is_WRN + guide` two-way
ANOVA the statistics institution dispatches (used for the cell-cycle/apoptosis recomputes). The
interaction model is the faithful shape, so this rides the same proven D53 file-backed SampleSet +
wrapped-R path as the p53 IF warrant (F7).

**End-to-end through Eigenius.** `eig run` dispatches the program; the substrate materializes +
content-verifies the foci slice + Supp Table 1; a DooD-spawned R worker fits the interaction lm; the
result commits as `wrn:foci_dsb:result` (the interaction estimate/p + per-stratum fold-changes,
`canonical_proposition = CausesDSBs("WRN","MSI")`, set when the interaction is positive and significant)
under a ProgramTrace → IsDerivedAs witness. The `concl_dsb_foci` justification:Conclusion (chain/08-phase3-invivo-mechanism.esl)
discharges it — a reproduced-external corroboration of `concl_dsb` alongside `concl_dsb_gh2ax` (F14) and `concl_ddr_signaling` (F15; only the Chk2(T68) western blot in ED Fig 7e lacks per-cell numeric source data).

## F9 — ED Fig 9a: WRN's MSI-dependence is intrinsic, not a paralogue-co-loss confound, reproduced live over the 1.6 GB DepMap rds

**Where:** `programs/specificity/paralog-ed9a-program.json` (the wrapped-R D56 warrant) over the authors' 1.6 GB
DepMap 18Q4 omics bundle `DepMap_18Q4_data.rds` (D53 `PinnedExternalFile`, sha256 `14e82c39…9c85ed`,
read in-worker via `readRDS` — the **large multi-schema container** path: a named list of cell-line×gene
matrices DRIVE/CRISPR/GE/CN/MUT_*/RPPA). `avg_WRN_dep` + `CCLE_MSI` come from Supp Table 1 (the
additional input).

**The recipe (the authors' ED Fig 9a alternative-hypothesis test).** A gene is "lost" in a line if it
carries a damaging mutation (`MUT_DAM`), or `CN < −1` (log2 relative copy number), or `GE < 1` (log2 TPM)
— the authors' thresholds. For each RECQ paralogue, fit `lm(avg_WRN_dep ~ MSI + gene_loss)` and read the
MSI coefficient. **Baseline `lm(avg_WRN_dep ~ MSI)`: MSI β = −0.667, p = 4.4e-60.** Controlling for each
paralogue's co-loss the MSI coefficient barely moves and stays overwhelmingly significant:

| Control for loss of | MSI β | MSI p |
|---|---|---|
| RECQL | −0.670 | 1.0e-58 |
| BLM | −0.678 | 2.0e-61 |
| RECQL4 | −0.694 | 6.3e-64 |
| RECQL5 | −0.703 | 3.3e-64 |

WRN's MSI-selective dependence is **intrinsic to MSI**, not a confound of paralogue co-deletion — the
explicitly tested-and-rejected alternative.

**Why this is the large-container D53 path.** The rds is 1.6 GB and cannot inline; it is content-addressed
+ materialized + verified like the CSV matrices, but consumed *member-wise* (`readRDS` then index the
DRIVE/CRISPR/GE/CN/MUT matrices) rather than as one tabular layout — the `depmap_rds_schema` documents the
container's members with an `Other` layout. The worker `readRDS` of the full bundle completes in ~5 s.

**End-to-end through Eigenius.** `eig run` dispatches; the substrate materializes + content-verifies the
1.6 GB rds + Supp Table 1; a DooD-spawned R worker reads the rds and fits the models; the result commits as
`wrn:paralog_ctrl:result` (baseline + controlled MSI β/p, `canonical_proposition =
NotExplainedByParalogLoss("WRN","MSI")`, set when the MSI coefficient stays significant + same-signed
across all paralogue controls) under a ProgramTrace → IsDerivedAs witness, discharged by `concl_paralog`
(chain/08-phase3-invivo-mechanism.esl). This closes the omics-analysis frontier: every analysis class in the paper — native
recompute, mixed models (lme4), large-matrix limma, GSEA (fgsea), per-cell IF/foci (emmeans/interaction
lm), and now the large multi-schema rds container — runs live through the platform.

## F14 — ED Fig 6c: WRN-KO raises γH2AX nuclear intensity MSI-selectively, reproduced live

γH2AX is named *before* 53BP1 in the mechanism text; ED 6c is its **published intensity quantification** —
nuclear γH2AX staining **intensity** per cell. The tidy slice `gh2ax_intensity_long.csv` (32,882 cells,
ES2 MSS + OVK18 MSI; ED 6c via `extract/gh2ax-ed6c-extract.R`) runs through a D56 wrapped-R `emmeans`
interaction on **log10** intensity (`programs/mechanism/gh2ax-intensity-program.json`). No discrepancy:
the paper's reported OVK18 mean `log10` fold-change **0.147** (`0.1468`) is the mean of the two per-guide
means minus control, while pooling all knockout cells gives **0.144** (`ES2` gives **0.055** either way;
note also that the ED Fig 6c legend prints `6,429` ES2 `sgCh2-2` cells where MOESM9 counts `6,426`), and
the OVK18-vs-ES2 contrast-of-LSM gives **P ≈ 2.7e-39 < 2×10⁻¹⁶** (paper: `P < 2×10⁻¹⁶`). Commits
`wrn:gh2ax:result` (`canonical_proposition = CausesDSBs("WRN","MSI")`, set on a positive, significant
MSI-vs-MSS interaction), discharged by `concl_dsb_gh2ax`.

## F14b — ED Fig 6a/6d: γH2AX rises in KM12 and SW48 as pan-nuclear staining rather than more discrete foci

ED 6a (colon) and ED 6d (ovarian) record per-cell γH2AX staining in MOESM9, explicitly marking
pan-nuclear cells at the Methods' mean-intensity threshold (`≥ 12,000`) and plotting them as a separate
category (`"Pan-nuclear"`). In KM12 and SW48, the WRN-KO γH2AX response is a jump in the **pan-nuclear
cell fraction** (KM12 **12.6% → 52.0% / 48.1%**; SW48 **0.7% → 33.5% / 13.5%**), whereas discrete foci
per non-pan-nuclear cell do not rise (KM12 `3.93 → 3.07 / 3.43`; SW48 `2.89 → 2.85 / 2.72`). Discrete
γH2AX foci do rise in OVK18 (`1.63 → 2.53 / 2.30`), and discrete Apple-53BP1 foci rise in both KM12
(`2.68 → 5.09 / 4.95`) and OVK18 (`1.67 → 3.46 / 3.14`, F8). Assigning pan-nuclear cells an imputed
saturation ceiling (`extract/gh2ax-ed6ad-extract.R` → `programs/mechanism/gh2ax-foci-program.json`,
interaction **+7.3**) summarizes total damage on a single numeric scale, but that `+7.3` depends on our
own ceiling imputation rather than discrete-foci counts — which is why prose sentence `#287` (*"increased
γH2AX and 53BP1 foci"*) is classified as `Authors` rather than `Chain`, and why `dsb_gh2ax_recomputed`
grounds `CausesDSBs` on the unimputed ED 6c nuclear intensity contrast (F14).

## F15 — ED Fig 7b/7d: WRN-KO activates pATM(S1981) DDR signaling MSI-selectively (the bridge to p53)

pATM(S1981) autophosphorylation reports activation of the apical ATM DSB-response kinase — the signaling
step the paper uses to connect DSBs to p53 ("DSB responses known to activate p53"). Unlike γH2AX, pATM
forms **discrete** foci even at high damage (94–100% countable, pan-nuclear rare), so foci is the valid,
unbiased readout. The slice `patm_foci_long.csv` (191,241 cells, colon SW620/KM12/SW48 + ovarian
ES2/OVK18; ED 7b/7d via `extract/patm-ed7-extract.R`) runs through a wrapped-R interaction lm
(`programs/mechanism/patm-foci-program.json`): foci **×1.74 MSI vs ×1.11 MSS**, interaction **p≈0**.
Commits `wrn:patm:result` → the **new** `onco:ActivatesDSBResponse("WRN","MSI")` (`concl_ddr_signaling`) —
a mechanism proposition previously absent from the chain. The companion Chk2(T68) readout (ED 7e) is a
western blot with no per-cell numeric source data, so it stays linked in `mech_dsb`.
