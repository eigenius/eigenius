# Formalizing and Auditing a Complete Scientific Publication: Construction of the WRN Helicase Epistemic Reader

**Eigenius Technical Report**  
*Case study: Chan et al., "WRN helicase is a synthetic lethal target in microsatellite unstable cancers", Nature 568, 551–556 (2019), PMC6580861*

---

## Abstract

A scientific paper presents heterogeneous epistemic acts—raw instrument recordings, genome-scale statistical computations, mixed-effects regression models, imported claims from prior literature, experimental protocols, and author interpretations—through a single uniform medium: declarative natural-language prose. Once flattened into prose, load-bearing assumptions, data-lineage dependencies, and the boundary between what was computed from data and what was asserted on authority become invisible to readers and automated reviewers alike.

This report describes the end-to-end engineering and formalization process used to build the **WRN Helicase Epistemic Reader** ([`/examples/wrn-helicase/`](/examples/wrn-helicase/)), a complete, sentence-by-sentence formal encoding and interactive counterfactual audit of Chan et al., *Nature* 568, 551–556 (2019) (`PMC6580861`). Starting from the PubMed Central JATS XML manuscript, 27 SHA-256-pinned public datasets and per-figure Source Data workbooks, and the authors' analysis scripts, we:

1. Recomputed the paper's quantitative claims across 29 in-kernel statistical `SampleSet`s and 18 containerized R programs (`limma`, `fgsea`, `lme4`, `emmeans`), surfacing errors in published sample counts and panel labels alongside methodological sensitivity checks;
2. Decomposed all **531** JATS discourse units (Abstract, Letter body, 14 Figure and Extended Data Figure captions, 25 Methods subsections, and availability statements) into **740** Controlled-English (CNL) sentences and parsed **694** (`93.8%`) into kernel-checked dependent-type **EigenTT** propositions (**46** failing closed as explicit cut obligations);
3. Proved deterministic rational algebraic identities, WRN catalytic-domain disjointness and allele apartness (`E84A ≠ K577M`), and exact cohort-count / biomarker folds (`eigentt:reduce`) directly inside `eigentt:logic_kernel` ([`chain/03a-verified-reductions.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/chain/03a-verified-reductions.esl));
4. Grounded every landed claim on a 25-layer, **9,088-resource** Eigenius chain using non-factive justification terms over three primitive grounds—**`Verified`**, **`Observed`**, and **`Declared`**—separating provenance (W3C PROV) from warrant and deriving the **39-node** counterfactual argument graph mechanically from the kernel's disjunctive-normal-form `support` projection; and
5. Replaced ad-hoc scalar "epistemic grading" with a live **7-swatch ground-combination color code** inhabiting all seven non-empty subsets of $\{\mathit{Verified}, \mathit{Observed}, \mathit{Declared}\}$.

---

## 1. Motivation and Epistemic Architecture

### 1.1 The Flattening Problem in Scientific Prose

Consider three sentences that appear within pages of one another in Chan et al. (2019):

- *"Projects Achilles CRISPR/Cas9 and DRIVE each independently identified WRN, encoding a RecQ DNA helicase, as the top preferential dependency in MSI compared to MSS cell lines (Q values = 4.8×10⁻²⁴ and 1.5×10⁻⁴⁵, respectively, Fig. 1c)."* (`#body.p2.s0`)
- *"In total, 51 unique MSI and 541 unique MSS cell lines (exclusive of those marked indeterminate) were represented by one or both screening datasets."* (`#body.p1.s4`)
- *"Cells were washed three times with deionized water for 5 min to remove unbound crystal violet."* (`#methods/clonogenic-assay.p0.s4`)

Grammatically, all three are declarative English sentences in the past tense. Epistemically, they have nothing in common:

- The first bundles a taxonomic background assertion (*WRN encodes a RecQ DNA helicase*) with two genome-wide empirical-Bayes moderated-*t* computations (`limma`) joining three public matrices across 17,634 genes and hundreds of cancer cell lines.
- The second states a direct cohort count verifiable byte-for-byte against a single supplementary table without running any statistical model.
- The third records a wet-lab protocol step whose sole ground in the public record is the authors' attestation that the wash was performed as described.

As AI systems increasingly draft, review, and synthesize scientific manuscripts, prose fluency ceases to correlate with evidentiary rigor. A reviewer—human or automated—needs an explicit, machine-checked representation that answers three questions for any sentence in a publication:

1. **What proposition does this sentence assert?** (Typed in a shared formal vocabulary rather than left as ambiguous surface text.)
2. **On what grounds is that proposition asserted, and who is trusted at each step?** (Distinguishing direct recordings, deterministic computations under declared plans, formal proofs, cited literature, and author declarations.)
3. **What happens to the paper's conclusions if a specific dataset, statistical model, control experiment, or assumption is withdrawn?** (Counterfactual sensitivity via provenance-polynomial evaluation over retained justification terms.)

### 1.2 Separating Proofs, Grounds, and Provenance

The WRN encoding is built on three structural invariants of the Eigenius kernel (Will, 2026a; Will, Brown, & Fuchs, 2026; Will & Kasarskis, 2026):

1. **Proofs vs. Records of Grounds.** The kernel strictly stratifies factive proofs from non-factive justification certificates (Will, 2026b):
   - A **proof** is a checked triple $\mathrm{Judgement}(L, t, P)$ witnessing that term $t$ inhabits proposition $P$ in logic $L$ (Martin-Löf, 1984; Goguen & Burstall, 1992). Proofs are factive ($P$ holds) and transportable across anyone running a checker for $L$.
   - A **record of grounds** is a certificate inhabiting $\mathrm{JustifiedBy}(j, P)$ (written `justification:Grounds(P)` in ESL), checked by the kernel as $\mathrm{Judgement}(\mathrm{kernel}, c, \mathrm{Grounds}(P))$. It implements Artemov's basic justification logic $\mathsf{J}$ without the factivity axiom (Artemov, 2008; Artemov & Fitting, 2019): checking $c$ verifies that the justification term $j$ is well-formed and type-consistent with $P$, *not* that $P$ is unconditionally true. No rewrite or coercion rule permits reducing $\mathrm{Grounds}(P)$ to $P$.
2. **Orthogonality of Provenance and Warrant.** Every resource on the chain has **provenance** (*how did this artifact come to exist?*, modeled directly in W3C PROV via `prov:Entity`, `prov:Activity`, `prov:Agent`, `prov:used`, and `prov:was_generated_by`; Lebo, Sahoo, & McGuinness, 2013). Only resources carrying a proposition have a **warrant** (*what evidence exists for what it says?*). An execution log or file lineage belongs to provenance; the deductive or empirical structure linking premises to a claim belongs to warrant.
3. **Three Primitive Grounds, Not a Linear Grade Lattice.** Every leaf of a `justification:Grounds` term comes from one of three orthogonal primitive families:
   - **`Verified`**: a machine-checked proof judgement $\mathrm{Judgement}(L, t, P)$ establishing $P$ itself.
   - **`Observed`**: a witness that a recording occurred (`prov:ObservationTrace`), asserting `core:Asserts(artifact)`.
   - **`Declared`**: an attribution (`prov:DeclarationTrace`) recording that a named agent asserted $P$; bridging from "agent $a$ asserted $P$" to relying on $P$ places trust in $a$ explicitly on the audit surface.

```mermaid
flowchart TD
    subgraph Inputs["1. Pinned Public Artifacts"]
        JATS["PMC6580861 JATS XML (531 units, 49 refs)"]
        DATA["27 SHA-256-Pinned Data Files (DepMap, DRIVE, GEO, MOESM3-12)"]
        CODE["Authors' R and Rmd Scripts (cancerdatasci/WRN_manuscript)"]
    end

    subgraph Empirical["2. Empirical Recomputation, Formal Proofs and Chain"]
        SS["29 In-Kernel SampleSets and SAPs (eigenius-statistics)"]
        RPROG["18 Containerized R Programs (limma, fgsea, lme4, emmeans)"]
        VER["10 Kernel-Verified Theorems (9 in 03a + synthesis in 09)"]
        CHAIN["Empirical and Argument Chain (layers 00-09 + 03a + 08a, 39 threads)"]
    end

    subgraph Prose["3. JATS-to-EigenTT Formalization"]
        DOC["D101 Document Model and Panels (50 sections, 81 paragraphs, 38 panels)"]
        CNL["Controlled-English Corpus (740 CNL sentences + span map)"]
        PARSE["Dependent Categorial Parser + Disambiguation (694 EigenTT claims, 46 cuts)"]
        ENT["117 Domain Entities + 49 CiTO Warrants (90 DenotesEntity bridges)"]
    end

    subgraph Synthesis["4. Bridges, Support Projection and Reader"]
        BR["Claim Bridges + D103 Gates (672 Conclusions, 24 Compressions, 22 Exemptions)"]
        SUP["validate-esl-chain --emit-support (9,088 resources, 840 DNF supports, 40 lineages)"]
        UI["Interactive Epistemic Reader (7-swatch ground sets + live counterfactuals)"]
    end

    DATA --> SS --> CHAIN
    CODE --> SS
    DATA --> RPROG --> CHAIN
    CODE --> RPROG
    DATA --> VER --> CHAIN
    JATS --> DOC --> CNL --> PARSE --> BR
    DOC --> ENT --> BR
    CHAIN --> BR --> SUP --> UI
```

---

## 2. Source Acquisition and Content-Addressed Data Provenance

Chan et al. (2019) spans genome-scale CRISPR and RNAi dependency screening, cancer genomics, transcriptomics, single-cell microscopy, *in vitro* competitive-growth and rescue assays, and *in vivo* mouse xenografts. Before writing any formal encoding, we assembled and content-addressed every public artifact behind the study in [`data/sources.tsv`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/data/sources.tsv) (documented in [`data/MANIFEST.md`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/data/MANIFEST.md)), driven by a deterministic acquisition and verification script ([`data/fetch.sh`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/data/fetch.sh)).

### 2.1 Pinned Datasets and Manuscript Sources

All 27 data artifacts are pinned by their SHA-256 digests (and upstream Figshare MD5 checksums where published) and committed to the chain as `ingest:PinnedExternalFile` resources (`urn:eigenius:ingest:file:<sha256>`), keeping multi-hundred-megabyte matrices out of Git while binding every chain derivation to exact bytes:

| Category | Pinned Artifacts | Scale & Role in Argument |
|---|---|---|
| **Manuscript Text** | `PMC6580861.xml`, `PMC6580861.txt` (via [`jats_to_text.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/extract/jats_to_text.py)) | Author-manuscript JATS XML via NCBI `efetch` (`sha256:92a908a2…`): Abstract, main Letter, 25 Methods subsections, 14 Figure / Extended Data Figure legends, availability notes, and 49 references. |
| **Genome-Scale Screens** | `achilles_18Q4_gene_effect.csv` (`187 MB`), `drive_D2_DRIVE_gene_dep_scores.csv` (`59 MB`), `achilles_18Q4_sample_info.csv` | DepMap Achilles 18Q4 CRISPR/CERES (`17,634` genes, keyed by `DepMap_ID`) and Project DRIVE RNAi/DEMETER2 (`397` cell lines across `398` CSV columns, keyed by `CCLE_name`), plus the ID-reconciliation bridge. |
| **Multi-Omics Container** | `DepMap_18Q4_data.rds` (`1.60 GB`) | Figshare `7712756.v1` R serialization bundling `CRISPR`, `DRIVE`, `GE`, `CN`, `MUT`, and `RPPA` matrices; required for the Extended Data Fig. 9a RecQ paralog co-loss regressions. |
| **Cell-Line Backbone** | `wrn_supplementary_table_1.xlsx` & `.csv` (via [`supp_table_1_to_csv.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/extract/supp_table_1_to_csv.py)), `ccle_phase2_suppl_table_7_msi.xlsx` | **1,415 cell lines × 37 columns**: NGS (`CCLE_MSI`) and multiplex-PCR (`GDSC_MSI`) calls, `CRISPR_WRN_CERES`, `DRIVE_WRN_D2`, `avg_WRN_dep`, `TP53_status`, `MMR_loss`, and `ms_deletions_normed`, plus Ghandi et al. (2019) upstream MSI indel counts. |
| **RNA-seq & Gene Sets** | `GSE126464_STAR_Gene_Counts.csv.gz`, `GSE126464_Cuff_Gene_Counts.csv.gz`, `h.all.v6.2.symbols.gmt` | GEO `GSE126464` WRN-knockout RNA-seq counts (`OVK18` and `SW48` × control/sgWRN × replicates) and era-matched MSigDB Hallmark v6.2 (`50` gene sets, July 2018). |
| **Wet-Lab Source Data** | `wrn_sourcedata_Fig2..4_MOESM3..5.xlsx`, `wrn_sourcedata_EDFig3..8,10_MOESM6..12.xlsx` | All **10** *Nature* per-figure Excel workbooks covering competition assays, cDNA rescues, KM12 xenograft tumor volumes, EdU cell-cycle, Annexin V apoptosis, immunofluorescence, PNA-FISH, and HCT116 Ch3+5 MMR restoration. |
| **Derived Single-Cell Tables** | `if_ed5_long.csv` (`175,974` cells), `foci_53bp1_long.csv` (`39,249`), `gh2ax_intensity_long.csv` (`32,882`), `gh2ax_foci_long.csv` (`94,791`), `patm_foci_long.csv` (`191,241`) | Reshaped from `MOESM8`–`MOESM10` by deterministic R extractors in [`extract/`](https://github.com/eigenius/eigenius/tree/main/experiments/publications/wrn-helicase/extract) ([`if-ed5-extract.R`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/extract/if-ed5-extract.R), [`foci-ed6-extract.R`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/extract/foci-ed6-extract.R), [`gh2ax-ed6c-extract.R`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/extract/gh2ax-ed6c-extract.R), [`gh2ax-ed6ad-extract.R`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/extract/gh2ax-ed6ad-extract.R), [`patm-ed7-extract.R`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/extract/patm-ed7-extract.R)); each derivation run is recorded on chain as a `prov:Activity` whose `prov:used` points back to its parent `.xlsx` workbook. |

### 2.2 Reference Analysis Code

We also inspected the authors' public code repository ([`cancerdatasci/WRN_manuscript`](https://github.com/cancerdatasci/WRN_manuscript), including [`WRN_stats_calcs.Rmd`](https://github.com/cancerdatasci/WRN_manuscript/blob/master/src/WRN_stats_calcs.Rmd), [`make_cell_line_info.R`](https://github.com/cancerdatasci/WRN_manuscript/blob/master/src/make_cell_line_info.R), [`process_CCLE_MSI_data.R`](https://github.com/cancerdatasci/WRN_manuscript/blob/master/src/process_CCLE_MSI_data.R), and [`in_vivo_KM12_analysis.R`](https://github.com/cancerdatasci/WRN_manuscript/blob/master/src/in_vivo_KM12_analysis.R)). Having the authors' scripts served two essential roles:

1. Where the scripts originally pulled omics matrices from the Broad Institute's internal *Taiga* server, we mapped each reference onto the public Figshare/GEO artifacts above.
2. Where the paper's prose descriptions of statistical tests were abbreviated (for instance, writing *"two-way ANOVA"* without specifying whether guide RNA was nested or crossed, or which subset of bars entered the contrast), the `.Rmd` source established the exact linear model formula so our recomputations tested the authors' actual specification rather than a guess.

---

## 3. Empirical Recomputation and Audit Findings

### 3.1 Two Execution Paths, One Epistemic Shape

Every quantitative result in the paper was recomputed through one of two deterministic mechanisms:

1. **In-Kernel Statistical Analysis Plans ([`eigenius-statistics`](https://github.com/eigenius/eigenius/tree/main/crates/eigenius-statistics), 29 `SampleSetResource`s).**  
   [`extract/extract_samplesets.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/extract/extract_samplesets.py) extracts self-contained numeric vectors and paired arrays from the pinned slices into [`chain/03-phase1-recompute-plans.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/chain/03-phase1-recompute-plans.esl). At validation and test time ([`wrn_phase1_recompute.rs`](https://github.com/eigenius/eigenius/blob/main/crates/eigenius-statistics/tests/wrn_phase1_recompute.rs)), the Rust statistics institution executes declared `StatisticalAnalysisPlan`s directly in-process: two-sample Wilcoxon rank-sum tests, Student's and Welch's *t*-tests, Spearman rank correlations, biomarker positive-predictive-value and sensitivity gates, nested two-way ANOVAs (`value ~ is_WRN + guide` for competition, cell-cycle, and apoptosis assays), and crossed two-way ANOVAs (`value ~ CL + guide` for HCT116 Ch3+5 MMR-restoration viability and clonogenic rescue).  
   Running [`extract_samplesets.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/extract/extract_samplesets.py) `--check` (also gated by [`wrn_sampleset_pin.rs`](https://github.com/eigenius/eigenius/blob/main/crates/eigenius-statistics/tests/wrn_sampleset_pin.rs)) enforces two automated gates: every inlined `SampleSet` vector and table must reproduce byte-for-byte from the pinned slices, and every extraction activity's `prov:used` list on chain must equal the exact set of SHA-256 files opened by its Python recipe.

2. **Containerized Wrapped-R Programs ([`eigenius-r`](https://github.com/eigenius/eigenius/tree/main/crates/eigenius-r), 18 programs in [`programs/`](https://github.com/eigenius/eigenius/tree/main/experiments/publications/wrn-helicase/programs)).**  
   Analyses outside the in-kernel parametric/nonparametric suite—genome-wide `limma` empirical-Bayes moderated-*t* rankings (`D-ACH`, `D-DRV`, `D-GDSC`, `D-RPL22L1`), `fgsea` Hallmark pathway enrichment (`C-GSEA`), `lme4` mixed-effects trajectories and biological-replicate models (`C-VIVO`, `C-VAL` alternative), `emmeans` / interaction linear models over 32k–191k per-cell microscopy rows (`C-P53`, `C-DSB`, `C-DDR`), and RecQ paralog co-loss regressions over the 1.6 GB `.rds` (`R-PARALOG`)—run in a pinned Docker R image ([`demo/wrn-helicase/run.sh`](https://github.com/eigenius/eigenius/blob/main/demo/wrn-helicase/run.sh); standalone audit script in [`recompute/`](https://github.com/eigenius/eigenius/tree/main/experiments/publications/wrn-helicase/recompute)).  
   To prevent drift between R code and chain declarations, [`prose/build_program_inputs.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/build_program_inputs.py) and [`kernel/tests/wrn_phase3.rs`](https://github.com/eigenius/eigenius/blob/main/kernel/tests/wrn_phase3.rs) (`wrn_08a_declarations_match_r_program_outputs`) parse every `*-program.json` and `*-input.json` specification and verify that every declaration in [`chain/08a-program-provenance.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/chain/08a-program-provenance.esl) takes one `core:Asserts(file)` antecedent per primary and additional input file and emits the exact predicate and arguments written by the R script.

Crucially, **neither statistical path claims a `Verified` formal-proof ground**. In both cases, the justification term has the *Computed* shape:

\[
\mathrm{App}\bigl(\mathrm{Declared}(f : I \to O),\; \mathrm{Observed}(\mathit{input})\bigr)
\]

whose ground set is $\{\mathit{Observed}, \mathit{Declared}\}$: the input data are observed recordings, and the assertion that plan or program $f$ faithfully operationalizes the scientific proposition $O$ from input $I$ is an explicit, inspectable declaration.

3. **In-Kernel `Verified` Formal-Proof Reductions ([`ontologies/rational/rational.esl`](https://github.com/eigenius/eigenius/blob/main/ontologies/rational/rational.esl), [`kernel/src/nbe/rat_ext.rs`](https://github.com/eigenius/eigenius/blob/main/kernel/src/nbe/rat_ext.rs), [`chain/03a-verified-reductions.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/chain/03a-verified-reductions.esl)).**  
   By contrast, deterministic algebraic identities, structural sequence-interval and allele disjointness, and exact rational cohort tallies carry no statistical modeling assumption and are proved directly inside `eigentt:logic_kernel` (`justification:proof_judgement`), minting `IsVerifiedAs` (`Verified`) witnesses:
   - **Pure `Verified` (`V`):** Universal rational subtraction cancellation (`wrn:thm_full_explanation_zero_residual`, proving $\forall m_{\mathrm{msi}}\,m_{\mathrm{mss}} : \mathbb{Q},\; m_{\mathrm{msi}} = m_{\mathrm{mss}} \to m_{\mathrm{msi}} - m_{\mathrm{mss}} = 0$ via `eigentt:J` + `eigentt:refl(0r)` for ED Fig. 9a `#392`), and WRN catalytic-domain disjointness (`wrn:thm_wrn_domains_disjoint` / `V-STRUCT`, proving `E84A` at $\mathrm{aa}\;84 \in [38, 236]$ and `K577M` at $\mathrm{aa}\;577 \in [500, 859]$ occupy strictly disjoint intervals $236 < 500$ and are distinct resources via `eigentt:J` + `eigentt:field` + `eigentt:apart`).
   - **`Verified + Observed` (`V+O`):** Typed cohort snapshots (`wrn:supp1_screened_cohort` with `680` screened lines from Supplementary Table 1, and `wrn:fig2d_xenograft_cohort` with `18` mice across the four Fig. 2d arms) are committed under `prov:ObservationTrace`s and folded via `eigentt:reduce` + `eigentt:refl(...)`, forming $\mathrm{App}(\mathrm{Verified}(\mathit{thm}), \mathrm{Observed}(\mathit{cohort}))$ conclusions for the `51` MSI / `541` MSS screened counts (`V-COHORT`, `#47`), `3` excluded indeterminates (`#48`), `14` rare-lineage MSI lines (`6` leukemia, `2` prostate, `6` singletons) with `14 / 14` carrying `MMR_loss` (`#85`, `#86`, `#90`), and xenograft arm counts `5 (4 at d15–18), 5, 4, 4` (`#694`).
   - **`Verified + Declared` (`V+D`) & `Verified + Observed + Declared` (`V+O+D`):** Pairing `V-STRUCT` with Swanson et al. (2004) `[14]` via `wrn:thm_pair_separable_dissection` yields `L-SEPARABLE` (`V+D`, `#143`, `#144`, `#550`), feeding `D-HELICASE`, `D-EXO`, and `C-MAIN` (`V+O+D`); folding exact rational biomarker PPV $27/37 \ge 0.70$ and sensitivity $27/27 = 1 \ge 0.90$ over `wrn:supp1_screened_cohort` and lifting through `wrn:bridge_biomarker_verified` gives `D-BIOM` and `D-BLIN` (`#91`) a verified exact-rational `V+O+D` branch alongside the `ClassificationAnalysisPlan` `O+D` branch.

### 3.2 Surfacing Discrepancies and Data-Mapping Traps

Recomputing every thread against the target numbers published in the paper surfaced 15 documented audit items ([`docs/03-recompute-findings.md`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/docs/03-recompute-findings.md)), five of which are highlighted interactively in the Epistemic Reader's **Findings** lens:

| Finding | Thread & Published Text | Recomputed Result | Classification |
|---|---|---|---|
| **F1** | Extended Data Fig. 2a Spearman correlation of WRN dependence vs. microsatellite deletions across all MSI cell lines: *"r = −0.74, **n = 54, P < 2.2 × 10⁻¹⁶**"* | $\rho = -0.741$ matches, but **`n = 51`** (only 51 of 55 MSI lines in Supp. Table 1 have both dependency and MS-deletion calls; `54` is ED Fig. 2b's predominant-lineage MSI count) and exact permutation **`P = 1.7 × 10⁻⁹`** (R's `cor.test` AS 89 approximation clamps below `2.2e-16`). | **Paper error** (sample size & *P* value; negative correlation holds) |
| **F3** | Extended Data Fig. 10c/f MMR-restoration 7-day viability (`P = 5.7e-20, 3.3e-12, 1.6e-16`) and 15-day clonogenic rescue (`P = 3.6e-6, 8.5e-8, 2.8e-8`) | All **6 *P* values reproduce to 2–3 s.f.** (`5.74e-20, 3.26e-12, 1.56e-16` and `3.59e-6, 8.47e-8, 2.83e-8`) under crossed ANOVA `value ~ CL + guide` restricted to `shWRN1 + shWRN2`; however, the published ED Fig. 10 caption **repeats panel letter `c`** (`a, b, c, c, d, e` for panels `a–f`) and omits the `shWRN`-only contrast restriction. | **Paper error** (caption panel letters; statistics reproduce) |
| **F4** | Extended Data Fig. 3b 10-day competition assay (`value ~ is_WRN + guide`, KM12 `P = 2.7e-19`, OVK18 `P = 1.2e-7`) | Published *P* values reproduce (`2.74e-19`, `1.20e-7`), but treating `guide` as a fixed effect tests `is_WRN` against within-guide technical well variation (`25 df`) rather than between-guide variation (`3 df`; cf. Hurlbert, 1984; Blainey, Krzywinski, & Altman, 2014; Lazic, 2016). Modeling `guide` as the random biological replicate (`F(1,3)` / `lme4`) yields **`P = 5.0 × 10⁻⁴` (KM12)** and **`P = 0.011` (OVK18)**: precision was overstated, while the MSI-selective effect still holds and is encoded as a second `sum_l` alternative on `C-VAL`. | **Methodological question** (unit of replication) |
| **F14b** | Extended Data Fig. 6a/d nuclear `γH2AX` foci in colon (`KM12`, `SW48`) and ovarian (`OVK18`) MSI lines | `MOESM9` encodes pan-nuclear saturated cells at a sentinel value $\ge 12{,}000$ (`KM12` rises from `12.6%` to `52.0%/48.1%` pan-nuclear; `SW48` from `0.7%` to `33.5%/13.5%`). Countable discrete foci rise in `OVK18` (`1.63 → 2.53`), whereas in `KM12`/`SW48` the shift is predominantly pan-nuclear staining (matching Methods). | **Wording / quantification nuance** |
| **F7** | Extended Data Fig. 5 `p-p53(S15)` and `p21` nuclear immunofluorescence across MSI vs. MSS lines | All 7 published $\log_{10}$ fold-changes and cell counts (`175,974` cells) reproduce, confirming the caption's caveat that `KM12` (`TP53`-null) shows flat `p21` (`-0.032 log10`). | **Reproduces** |

**Why target-checked recomputation mattered (`F3`).** Mapping Extended Data Fig. 10 (`MOESM12`) required resolving six compounding obstacles: the authors' R Markdown script read a non-public concatenated spreadsheet (`reformattedforstats.xlsx`) whose sheet names (`ED10b`, `ED10e`) were shifted relative to the published figure panels (`10c`, `10f`), while the published legend repeated panel letter `c`; each worksheet block contained both raw and normalized rows; an initial custom `.xlsx` reader stripped scientific-notation exponents (`9.19E-2` read as `9.19`); and testing `value ~ CL + guide` across all five hairpins diluted the rescue to $P \approx 7 \times 10^{-5}$. Because $P = 7 \times 10^{-5}$ is still "statistically significant in the expected direction," a loose verification gate would have silently accepted the wrong wiring. Enforcing numerical agreement with the published $5.7 \times 10^{-20}$ exposed each mismatch until all six viability and clonogenic *P* values reproduced identically.

---

## 4. From JATS XML to Kernel-Checked EigenTT Propositions

To connect the empirical chain to every sentence of the published article, we built a six-stage formalization pipeline in [`experiments/publications/wrn-helicase/prose/`](https://github.com/eigenius/eigenius/tree/main/experiments/publications/wrn-helicase/prose).

### 4.1 Argument-Following Document Model ([`build_document_model.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/build_document_model.py))

We parsed `PMC6580861.xml` into an on-chain D101 document graph ([`wrn-document-model.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/wrn-document-model.esl), `1,524` resources):

- **`50` `enc:Section`s** and **`81` `enc:Paragraph`s**;
- **`531` sentence-level `enc:DiscourseUnit`s** (`wdoc:u0000`–`wdoc:u0530`), each accompanied by a `prov:DeclarationTrace` attributing the published English sentence to `wdoc:authors` (Chan et al.);
- **`49` `reference:Reference` + `enc:Ref` bibliography resources** (`wdoc:work_R1`–`R49`) and **`230` `<xref>` `enc:ReferenceSpan`s** preserving exact character offsets for every in-text citation and figure callout.

Rather than relegating all 14 Figure and Extended Data Figure captions to an isolated appendix, the document model interleaves each figure caption subsection immediately beside the main-body paragraphs that invoke it across the paper's six scientific stages:

1. **Abstract** (`8` units)
2. **Stage 1 — Computational Discovery** (`body.p0`–`p3`, `Fig. 1`, `ED Figs. 1–2`; `54` units)
3. **Stage 2 — Wet-Lab Validation, Structure-Function & In Vivo Efficacy** (`body.p4`–`p6`, `ED Fig. 3`, `Fig. 2`; `49` units)
4. **Stage 3 — Mechanism: Cell Cycle, Apoptosis, p53 & Diffuse DSBs** (`body.p7`–`p11`, `Figs. 3–4`, `ED Figs. 4–8`; `134` units)
5. **Stage 4 — Paralog Exclusion & MMR Causal Dissection** (`body.p12`–`p14`, `ED Figs. 9–10`; `39` units)
6. **Stage 5 — Mechanistic Synthesis & Therapeutic Conclusion** (`body.p15`; `6` units)
7. **Methods (`25` subsections, `231` units) & Data/Code Availability (`10` units)**

### 4.2 Glossary and Atomic Panel Designators ([`build_glossary.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/build_glossary.py), [`build_doc_panels.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/build_doc_panels.py))

Scientific prose relies heavily on local abbreviations and multi-token figure panel designators (*"Extended Data Figure 6a"*, *"Supplementary Table 1"*). Before parsing:

- [`build_glossary.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/build_glossary.py) extracts `53` canonical Schwartz-Hearst `long form (SHORT)` definitions (`microsatellite instability (MSI)`, `mismatch repair (MMR)`, `double-strand breaks (DSBs)`, etc.; Schwartz & Hearst, 2003) into [`wrn-glossary.txt`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/wrn-glossary.txt) for Stage-A glossary induction.
- [`build_doc_panels.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/build_doc_panels.py) declares `38` document-local figure, panel, and table designators ([`wrn-doc-panels.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/wrn-doc-panels.esl), `76` resources typed under WordNet visual-communication/table synsets `wn:n06999647` and `wn:n08266235`; Fellbaum, 1998) so multi-word panel references parse as atomic named designators rather than spuriously decomposing into generic nouns.

### 4.3 Controlled-English Decomposition ([`build_cnl.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/build_cnl.py))

Complex multi-clause journal sentences (containing parenthetical statistics, participial modifiers, and coordinated contrasts) are decomposed into self-contained **Controlled-English (CNL)** clauses (Kuhn, 2014; Will, 2026c; [`c01_abstract_and_body.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/c01_abstract_and_body.py), [`c02_figure_legends.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/c02_figure_legends.py), [`c03_methods_and_availability.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/c03_methods_and_availability.py)):

- **100% unit coverage:** all `531 / 531` JATS `enc:DiscourseUnit`s map to **`740` CNL sentences** ([`cnl-sentences.txt`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/cnl-sentences.txt), median length `11` tokens, maximum `25` tokens).
- Every CNL sentence is anchored to its parent `enc:DiscourseUnit`, character span, and `<xref>` citations via [`doc-unit-map.tsv`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/doc-unit-map.tsv) and [`cnl-alignment.json`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/cnl-alignment.json).

### 4.4 Dependent Categorial Parsing, Contextual Disambiguation, and Fail-Closed Cuts ([`run_prose_to_esl.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/run_prose_to_esl.py))

Each CNL sentence is compiled into a dependent-type **EigenTT** proposition by [`prose-to-esl`](https://github.com/eigenius/eigenius/blob/main/crates/eigenius-encoding/src/bin/prose-to-esl.rs) running over the aligned **WordNet 3.0 + UMLS + HPO** lexicon snapshot (`wordnet-umls-hpo-aligned-2026-12-14-rational`; Fellbaum, 1998; Bodenreider, 2004; Köhler et al., 2021):

1. **Dependent Categorial Grammar (DCG) Parse Forest:** The categorial chart parser ([`kernel/src/dcg`](https://github.com/eigenius/eigenius/tree/main/kernel/src/dcg), driven by [`crates/eigenius-encoding`](https://github.com/eigenius/eigenius/tree/main/crates/eigenius-encoding)) maps categorial syntactic derivations over `lexicon:Cat` via a Curry–Howard homomorphism ($\llbracket\cdot\rrbracket : \mathrm{Cat} \to \mathrm{EigenTT}$) into kernel-checked, event-free Modern Type Theory semantic trees—interpreting common nouns as types with ontological subtyping and typing gradable comparatives, prepositional modifiers, and physical units of measure directly in EigenTT (Chatzikyriakidis & Luo, 2020; Luo, 2012; Steedman, 2000; Kennedy, 2007, 2010; Luo & Shi, 2026; Will, 2026c).
2. **Contextual LLM Sense Ranking & Reading Selection:** Because natural-language words carry multiple WordNet/UMLS senses (e.g., *plot*, *line*, *guide*, *screen*, *represented*) and prepositional/compound attachments create structural ambiguity, contextual ranking (`claude-sonnet-5-5`, recorded in [`ranks.json`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/ranks.json) and [`selections.json.gz`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/selections.json.gz) with three manual adjudication pins in [`reading-pins.tsv`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/reading-pins.tsv)) ranks candidate word senses against surrounding manuscript context and selects the faithful reading—or abstains with `NONE FAITHFUL`. All LLM draws are cached losslessly so the entire 740-sentence parse replays deterministically offline with zero network calls.
3. **In-Loop Kernel Verification & Fail-Closed Cut Discipline:** Each selected reading is type-checked immediately against the EigenTT kernel (`--land-in-loop --verify-load`, emitted to [`wrn-prose-claims.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/wrn-prose-claims.esl)). Crucially, when no candidate tree faithfully captures the sentence (or when a sentence hits an open grammar obligation such as factive *Although* / *Because* subordinators), the pipeline **fails closed**, emitting an explicit `enc:CutItem` rather than landing a distorted proposition:

| Section / Role | Discourse Units (`>= 1` Claim / Full) | CNL Claims Landed | Certification Breakdown |
|---|---:|---:|---|
| Abstract | `8 / 8` (`100.0%` / `8` full) | `21 / 21` (`100.0%`) | `21` warranted (`6` with `CompressionRecord`) |
| Main Letter Body (`body.p0`–`p15`) | `93 / 94` (`98.9%` / `82` full) | `180 / 192` (`93.8%`) | `180` warranted (`4` with `CompressionRecord`), `12` cuts |
| Figure & ED Figure Titles (`14`) | `14 / 14` (`100.0%` / `13` full) | `14 / 15` (`93.3%`) | `14` warranted (`14` with `CompressionRecord`), `1` cut |
| Figure & ED Figure Panel Legends | `164 / 174` (`94.3%` / `161` full) | `211 / 224` (`94.2%`) | `211` warranted, `13` cuts |
| Methods (`25` subsections) | `216 / 231` (`93.5%` / `211` full) | `258 / 278` (`92.8%`) | `246` warranted + `12` `ExemptionRecord`s, `20` cuts |
| Availability & Supplements | `10 / 10` (`100.0%` / `10` full) | `10 / 10` (`100.0%`) | `10` `ExemptionRecord`s |
| **Total** | **`505 / 531` (`95.1%`; `485` full)** | **`694 / 740` (`93.8%`)** | **`672` warranted + `22` exempt + `46` fail-closed cuts** |

### 4.5 Domain Entities and CiTO Bibliography Alignment ([`build_entity_alignment.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/build_entity_alignment.py))

Stage-A parsing mints document-scoped discourse referents (`doc:ni_*`, `doc:class_*`) so parsing stays modular. Post-parse alignment then binds those referents onto canonical biological entities and bibliographic records across two layers:

- **[`wrn-domain-entities.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/wrn-domain-entities.esl) (`235` resources):** `117` typed `lexicon:Entity` resources (`35` `onco:Gene`s with HGNC/Entrez cross-references, `WRN_Q14191` `structure:ProteinEntry` with exonuclease `38–236` and helicase `500–859` domains, `WRN_E84A` and `WRN_K577M` `variant:ProteinAllele`s, `3` DDR phosphosites `TP53 Ser15`, `ATM Ser1981`, `CHEK2 Thr68`, `12` `onco:CellLine`s with `27` observed DepMap `DependencyScore`s, patient-derived organoid `CCLF_CORE_0001_T`, `18` CRISPR/shRNA reagents, `6` vectors, and `25` datasets/tools).
- **[`wrn-entity-alignment.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/wrn-entity-alignment.esl) (`357` resources):** `90` kernel-checked `align:DenotesEntity(doc:*, wrn_ent:*)` bridge conclusions, `18` `SamePublishedWork` cross-walks against [`chain/02-literature.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/chain/02-literature.esl), and `31` additional Citation Typing Ontology (**CiTO**; Peroni & Shotton, 2012) `reference:Citation`s completing **`49 / 49` (`100%`)** typed bibliography coverage (`obtains_background_from`, `uses_data_from`, `uses_method_in`, `agrees_with`).

---

## 5. Evidence Algebra, Per-Claim Grounding, and Counterfactual Support

### 5.1 What an Early Encoding Got Wrong—and How We Corrected It

An instructive failure occurred in our first LLM-authored prototype of the claim-bridge generator ([`docs/07-prose-encoding-and-reader-review.md`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/docs/07-prose-encoding-and-reader-review.md)). Initially, an encoding LLM wrote [`prose/build_claim_bridges.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/build_claim_bridges.py) around a section/paragraph lookup table (`assign_thread`) that mapped each of the paper's sentences to one of 28 evidence threads and emitted a uniform encoder declaration `E_thread -> P_sentence`. Because the kernel checks type well-formedness and an arbitrary declared implication `A -> B` is syntactically well-typed for any propositions `A : Prop` and `B : Prop`, syntactic type-checking alone could not police the LLM's bridge choices: that prototype compiled with zero errors—yet it produced three severe epistemic distortions:

1. **False empirical grounding of methods and legends:** Procedural sentences (such as the 5-minute deionized-water wash in the clonogenic protocol or mouse euthanasia criteria) were "implied by" the competitive-growth ANOVA or xenograft mixed model, turning red (`Unsupported`) whenever that statistical result was toggled off.
2. **Invisible authors:** All implications were attributed to the encoder; the paper's own authors (`wdoc:authors`) appeared nowhere as an epistemic source.
3. **Over-broad thread inheritance:** Sentences stating a sub-result or a null control were grounded on a thread's final conclusion regardless of whether the underlying program tested that contrast.

### 5.2 Per-Claim Grounding: Proposer–Reviewer Adjudication and `wdoc:encoding_agent` Attribution

To correct this without relying on opaque runtime LLM calls, we used an **LLM proposer → independent read-only LLM reviewer → human boundary-ruling** workflow ([`docs/07-prose-encoding-and-reader-review.md`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/docs/07-prose-encoding-and-reader-review.md)) to author and audit explicit opt-in grounding tables in [`prose/build_claim_bridges.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/build_claim_bridges.py) ([`wrn-claim-bridges.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/wrn-claim-bridges.esl), `2,066` resources). Across two independent read-only review passes against the raw `.csv`/`.xlsx` slices, `SampleSet`s, and R programs, every sentence defaulted conservatively to `authors` and was admitted to `CHAIN_READOUTS` or `CITATION_READOUTS` only when the chain established **all** conjuncts and numbers stated by the clause (demoting null observations, unmodeled legend statistics, and method-usage citations to `authors`, closing 8 surfaced chain gaps and R-output mismatches, and resolving 5 ambiguous boundary claims via explicit human rulings before freezing the deterministic script):

1. **`authors` (`605` claims):**  
   Methods protocols, figure-legend descriptions, null observations (*"MSS cells were spared"*), un-recomputed immunoblots/organoids, and interpretive statements rest on the authors' published assertion (`wdoc:u*`, attributed to `wdoc:authors`) paired with the encoder's reading declaration:
   ```esl
   app(declared("wrn_bridge:reading_claim_k", Asserts("wdoc:uXXXX") -> P_claim_k),
       declared("wdoc:uXXXX", Asserts("wdoc:uXXXX")))
   ```
   No experimental dataset or statistical switch enters this term; trust rests transparently on the authors for the statement and on the encoder for the linguistic parse.

2. **`chain` (`63` claims across `V`, `O`, `V+O`, `V+D`, `O+D`, and `V+O+D`):**  
   Reserved strictly for claims whose mathematical, descriptive, or statistical content is established by the chain:
   - **Pure `Verified` formal proof (`1` claim, `#392`):** Cites `wrn:concl_full_explanation_zero_residual` ($\forall m_{\mathrm{msi}}\,m_{\mathrm{mss}} : \mathbb{Q},\; m_{\mathrm{msi}} = m_{\mathrm{mss}} \to m_{\mathrm{msi}} - m_{\mathrm{mss}} = 0$), carrying zero revocable trust assumptions (`V`).
   - **Direct pinned-dataset observations (`2` claims, `#259`, `#478`):** Single-row cell-line status (`KM12` `MSI` / `TP53_null`) and column presence in Supplementary Table 1 ground directly on `observed("urn:eigenius:ingest:file:<sha256>", core:Asserts(...))` (`O`).
   - **Verified cohort reductions (`6` claims, `#47`, `#48`, `#85`, `#86`, `#90`, `#694`):** Exact cohort counts over Supplementary Table 1 (`51` MSI, `541` MSS, `3` excluded indeterminates, `14` rare-lineage MSI lines partitioned `6 + 2 + 6` with `14 / 14` `MMR_loss`) and `MOESM3` Fig. 2d (`5, 5, 4, 4` xenograft tumors) ground on `app(verified(thm), observed(cohort))` (`V+O`).
   - **Verified structural disjointness + literature (`3` claims, `#143`, `#144`, `#550`):** Ground on `wrn:concl_wrn_separable_mutants` (`L-SEPARABLE`), pairing `V-STRUCT` with Swanson et al. (2004) `[14]` (`V+D`).
   - **Statistical, wrapped-R, and composite synthesis readouts (`51` claims: `46` `O+D` and `5` `V+O+D`):** [`chain_terms.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/chain_terms.py) extracts the exact `justification:Grounds` term of the chain conclusion (`concl(...)`), or applies a specific statistical plan / wrapped-R declaration to its recorded inputs (`applied(...)`), or combines independent chain analyses via `sum_l` (`one_of(...)`), with **no `sum` fallback to `authors`**—if the chain evidence fails, the prose sentence becomes `Unsupported`.

3. **`citation` (`4` claims):**  
   Background statements that restate a proposition imported from a cited reference (`#4` `[1]`, `#141` `[14]`, `#224` `[17]`, `#367` `[20]`) apply `wrn_bridge:citing_claim_k` (`L -> P_claim_k`) to the cited `wrnlit:*` literature warrant. (Sentences that merely mention a cited tool or method to say what *this* study did with it remain `authors`.)

Crucially, the chain records this **division of trust** explicitly rather than laundering LLM-authored bridges into verified truth: the kernel checks mechanically that every `P_claim_k` is a well-typed EigenTT proposition and that every cited chain premise `R` carries a valid certificate (`Verified`, `Observed`, or `Declared`), while every semantic bridge (`reading_claim_k`, `readout_claim_k`, `citing_claim_k`) is committed as an unproved `justification:Declaration` with its `prov:DeclarationTrace` attributed to **`wdoc:encoding_agent`** ([`wrn-agent.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/wrn-agent.esl)).

Alongside the `672` warranted claims:

- **`22` D103 `align:ExemptionRecord`s** explicitly place non-empirical statements (ethics/IRB/IACUC approvals, GEO/Figshare/GitHub availability links, navigational labels) outside factual warranting with a recorded reason and accountable agent.
- **`24` D103 `align:CompressionRecord`s** bind high-level summary claims (the Abstract thesis sentences, all `14 / 14` Figure and Extended Data Figure titles, and Discussion synthesis claims) to the body claims they compress and enumerate non-droppable scope qualifiers (such as predominant-vs-rare MSI lineage caveats and MSS dispensability), checked structurally by [`validate-esl-chain`](https://github.com/eigenius/eigenius/blob/main/crates/eigenius-encoding/src/bin/validate-esl-chain.rs) `--check-compression-gate`.

### 5.3 Deriving the Counterfactual Argument Graph from Kernel `support`

In justification logic with application and sum, every certificate term $j$ projects via `eigenius_kernel::justification::support` ([`kernel/src/justification/mod.rs`](https://github.com/eigenius/eigenius/blob/main/kernel/src/justification/mod.rs)) to its disjunctive normal form over the positive Boolean provenance semiring $\mathrm{PosBool}[X]$ (Green, Karvounarakis, & Tannen, 2007; Will, 2026a)—a set of minimal **alternative leaf-sets**, any one of which suffices to carry the conclusion:

\[
\begin{aligned}
\mathrm{support}(\mathrm{leaf}(g, \mathit{iri})) &= \bigl\{\,\{(g, \mathit{iri})\}\,\bigr\} \\
\mathrm{support}(\mathrm{app}(a, b)) &= \{\, s_a \cup s_b \mid s_a \in \mathrm{support}(a),\; s_b \in \mathrm{support}(b) \,\} \\
\mathrm{support}(\mathrm{sum\_l}(a, b)) &= \mathrm{support}(a) \cup \mathrm{support}(b) \\
\mathrm{support}(\mathrm{instantiate}(x, a)) &= \mathrm{support}(a)
\end{aligned}
\]

 Note two properties of this algebra:
- **`app` is conjunctive** (modus ponens requires both the rule $A \to B$ and its premise $A$, multiplying alternatives across subtrees), whereas **`sum_l` / `sum_r` is disjunctive** (packaging two independent lines of evidence for the *same* proposition; unlike Artemov's unilateral $+$ axiom $t : F \to (t + s) : F$, the kernel requires valid certificates on **both** branches at commit time so an ungrounded summand cannot fabricate a fallback).
- Evaluating this $\mathrm{PosBool}[X]$ polynomial under a withdrawn leaf-set $S \subseteq X$ (exposed for single-leaf queries in the kernel's Rust projection API as `eigenius_kernel::justification::survives_without`) holds if and only if at least one alternative leaf-set in $\mathrm{support}(j)$ is disjoint from $S$.

To eliminate hand-authored DAG edges in the viewer, we audited every candidate dependency in the paper's 6-stage argument ([`docs/08-counterfactual-edge-calls.md`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/docs/08-counterfactual-edge-calls.md)), classifying each as:
- **Data Lineage (`L`):** e.g., sample sets and `limma` runs whose grouping labels come from Supplementary Table 1 (`OBS-MSI`), recorded via `prov:ObservationTrace -> prov:was_generated_by -> prov:used`;
- **Logical Premise or Positive Control (`P`):** e.g., attributing K577M's non-rescue (`D-HELICASE`) to helicase necessity requires wild-type cDNA rescue (`D-ONTARGET`) as a positive control, and attributing HCT116 Ch3+5 rescue (`C-MMR`) to mismatch repair requires functional HCR repair (`D-HCR`);
- **Independent Alternatives (`A`):** encoded with `sum_l` across `C-WRN` (`4` alternatives: Wilcoxon over `avg_WRN_dep`, two-screen NGS `limma`, two-screen GDSC multiplex-PCR `limma`, and two-screen PCR Wilcoxon), `C-VAL` (`2` alternatives: published fixed-effects ANOVA and biological-replicate `lme4`), `C-APOP` (`2` alternatives: CRISPR Annexin V and orthogonal shRNA), and `C-DSB` (`2` alternatives: `γH2AX` nuclear intensity and `53BP1` discrete foci);
- **Narrative Order Only (`N`, 13 edges dropped):** cases where one experiment motivated the next in the story (e.g., *in vitro* competition `C-VAL` before *in vivo* xenograft `C-VIVO`), but the second result stands empirically even if the first had not been run.

Running [`validate-esl-chain`](https://github.com/eigenius/eigenius/blob/main/crates/eigenius-encoding/src/bin/validate-esl-chain.rs) `--emit-support` [`grounds-support.json`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/grounds-support.json) exports the kernel `support` of all **`840` `justification:Conclusion`s** together with transitive observation lineage (`40` observed leaves; projections verified by [`kernel/tests/wrn_phase2.rs`](https://github.com/eigenius/eigenius/blob/main/kernel/tests/wrn_phase2.rs) and [`wrn_phase5.rs`](https://github.com/eigenius/eigenius/blob/main/kernel/tests/wrn_phase5.rs)). From that export alone ([`prose/grounds_support.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/grounds_support.py)), [`build_reader_bundle.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/build_reader_bundle.py) derives all **39 argument nodes**, **145 counterfactual switches** (`84` declared rules, `8` declared premises, `53` observed inputs and source files, plus `4` locked `Verified` formal-proof leaves), **32 minimal alternatives** on the capstone synthesis `C-MAIN`, and **40 directed edges** (drawing $B \to A$ wherever a lane of $A$ contains a whole alternative of $B$, transitively reduced).

### 5.4 From Scalar Grading to a 7-Swatch Ground-Combination Color Code

An instructive design bug surfaced once per-claim grounds and counterfactual `support` were in place: our reader initially collapsed each alternative leaf-set into a 4-tier linear "grade" (`Declared < Derived < Recomputed < Observed`), picking `max` across `sum_l` alternatives and `min` across claims in a sentence—even assigning the site's `Verified` green swatch to in-kernel statistical plans.

That scalar grading violated the governing theory in three ways:
1. **False hierarchy:** `Observed`, `Declared`, and `Verified` are orthogonal kinds of grounds, not steps on a strength ladder; a direct dataset count (`{Observed}`) is not "stronger" than a formal proof (`{Verified}`), and a statistical test (`App(Declared(plan), Observed(data))`) is never `Verified` because the statistical model specification `plan : I -> O` is declared, not mathematically proved.
2. **Information erasure:** Collapsing `App(Declared, Observed)` into a single opaque tier hides the fact that the conclusion jointly rests on *both* observed data and declared modeling assumptions.
3. **Static counterfactuals:** Under a precomputed scalar grade, disabling one branch of a multi-alternative `Sum` conclusion could not dynamically update the ground composition of the remaining active branches.

We deleted scalar grading altogether ([`grounds_support.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/grounds_support.py), [`build_reader_bundle.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/build_reader_bundle.py), [`wrn-reader.ts`](https://github.com/eigenius/eigenius/blob/main/website/src/scripts/wrn-reader.ts), [`wrn-reader.css`](https://github.com/eigenius/eigenius/blob/main/website/src/styles/wrn-reader.css)) and mapped the **7 non-empty subsets of $\{\mathit{Verified}, \mathit{Observed}, \mathit{Declared}\}$** directly onto a discrete 7-swatch color code (discounting only the encoder's `wrn_bridge:readout_claim_*` linguistic translation leaf on chain readouts so direct dataset observations remain pure `{Observed}`):

| Ground Combination | Swatch | Meaning | WRN Claims (`740`) | WRN Units (`531`) | WRN DAG Nodes (`39`) |
|---|---|---|---:|---:|---:|
| **`{Verified}`** (`V`) | `#2E9D5D` (Emerald) | Machine-checked formal proof $\mathrm{Judgement}(L, t, P)$ | `1` (`#392`) | `1` (`u0252`) | `1` (`V-STRUCT`) |
| **`{Observed}`** (`O`) | `#3A7CA5` (Steel Blue) | Direct recorded observation / SHA-256-pinned dataset leaf | `2` (`#259`, `#478`) | `2` (`u0160`, `u0310`) | `1` (`OBS-MSI`) |
| **`{Declared}`** (`D`) | `#8B5CB0` (Purple) | Asserted by authors (`605`), cited literature (`4`), or hypothesis/qualitative readout | `609` | `432` | `3` (`L-SL`, `H1-MSI`, `R-TELO`) |
| **`{Observed, Declared}`** (`O+D`) | `#D98C5F` (Amber) | Empirical/computational inference applying declared plans/rules to observed data | `46` | `38` | `27` |
| **`{Verified, Observed}`** (`V+O`) | `#17A598` (Teal) | Verified `eigentt:reduce` fold applied to SHA-256-pinned observed cohort | `6` (`#47, #48, #85, #86, #90, #694`) | `3` (`u0018`, `u0044`, `u0489`) | `1` (`V-COHORT`) |
| **`{Verified, Declared}`** (`V+D`) | `#8EA83B` (Olive-Lime) | Verified structural proof combined with a declared literature premise | `3` (`#143`, `#144`, `#550`) | `2` (`u0084`, `u0370`) | `1` (`L-SEPARABLE`) |
| **`{Verified, Observed, Declared}`** (`V+O+D`) | `#5B6AD0` (Indigo) | Composite derivation spanning formal proof, observed data, and declared domain rules | `5` (`#18, #19, #20, #91, #147`) | `5` (`u0006, u0007, u0046, u0047, u0085`) | `5` (`D-BIOM, D-BLIN, D-EXO, D-HELICASE, C-MAIN`) |
| **Exempt (D103)** / **Open Cut** | `#64748B` / `#94A3B8` | Non-empirical governance/availability (`22`) or fail-closed parse cuts (`46` claims / `26` units) | `22` / `46` | `22` / `26` | — |

In the browser, `evaluateCounterfactuals()` unions ground atoms over currently standing alternatives for each claim, takes the conjunctive union across all warranted claims in a discourse unit, and recomputes every gutter bar, minimap tick, DAG node, CNL clause badge, and ESL Bridge token live as switches are toggled (transitioning to `Unsupported` `#F43F5E` when zero alternatives survive).

---

## 6. Unified 25-Layer Chain and Interactive Reader Workbench

### 6.1 The 25-Layer Validated Stack

The complete WRN encoding compiles and validates linearly atop the aligned WordNet/UMLS/HPO lexicon snapshot in a single pass of [`validate-esl-chain`](https://github.com/eigenius/eigenius/blob/main/crates/eigenius-encoding/src/bin/validate-esl-chain.rs) `--check-compression-gate --emit-support` (**`9,088` compiled resources, `0` compile errors, `0` validator errors, `0` compression-gate violations**):

| Stratum | Layers (`1`–`25`) | Resources | Contents |
|---|---|---:|---|
| **Domain & Alignment Ontologies (`1`–`5`)** | [`variant.esl`](https://github.com/eigenius/eigenius/blob/main/ontologies/variant/variant.esl) (`24`), [`structure.esl`](https://github.com/eigenius/eigenius/blob/main/ontologies/structure/structure.esl) (`35`), [`align.esl`](https://github.com/eigenius/eigenius/blob/main/ontologies/align/align.esl) (`18`), [`bench-core.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/benchmark/base-ontologies/bench-core.esl) (`17`), [`harness-ontology.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/benchmark/harness-ontology.esl) (`10`) | `104` | Protein/allele structure, post-parse entity alignment, D103 compression & exemption schemas, benchmark dataset vocabulary. |
| **Empirical, Proof & Argument Chain (`6`–`18`)** | [`00-wrn-vocabulary.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/chain/00-wrn-vocabulary.esl) (`44`), [`01-onco.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/chain/01-onco.esl) (`81`), [`02-literature.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/chain/02-literature.esl) (`60`), [`wrn-program-inputs.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/wrn-program-inputs.esl) (`59`), [`08a-program-provenance.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/chain/08a-program-provenance.esl) (`51`), [`03-phase1-recompute-plans.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/chain/03-phase1-recompute-plans.esl) (`262`), [`03a-verified-reductions.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/chain/03a-verified-reductions.esl) (`764`), [`04-phase1-recompute-conclusions.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/chain/04-phase1-recompute-conclusions.esl) (`30`), [`05-phase1-discovery.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/chain/05-phase1-discovery.esl) (`22`), [`06-phase1-biological-sap.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/chain/06-phase1-biological-sap.esl) (`6`), [`07-phase2-validation.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/chain/07-phase2-validation.esl) (`13`), [`08-phase3-invivo-mechanism.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/chain/08-phase3-invivo-mechanism.esl) (`38`), [`09-phase5-synthesis.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/chain/09-phase5-synthesis.esl) (`8`) | `1,438` | Oncology predicates, 18 literature rules, 29 pinned file/table observations & 6 derivation runs, 18 wrapped-R declarations, 29 `SampleSet`s + `StatisticalAnalysisPlan`s, 680 screened cell-line + 18 xenograft cohort rows & 10 `Verified` theorems (`9` in `03a` + `1` in `09`), and the 39-node argument chain culminating in `wrn:concl_main`. |
| **Prose, Entities & Bridges (`19`–`25`)** | [`wrn-agent.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/wrn-agent.esl) (`2`), [`wrn-document-model.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/wrn-document-model.esl) (`1,524`), [`wrn-doc-panels.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/wrn-doc-panels.esl) (`76`), [`wrn-prose-claims.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/wrn-prose-claims.esl) (`3,286`), [`wrn-domain-entities.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/wrn-domain-entities.esl) (`235`), [`wrn-entity-alignment.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/wrn-entity-alignment.esl) (`357`), [`wrn-claim-bridges.esl`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/wrn-claim-bridges.esl) (`2,066`) | `7,546` | JATS document hierarchy, 38 figure/table designators, 694 EigenTT prose claims + 46 cut records, 117 domain entities, 90 entity alignments + 49 CiTO citations, 672 claim-ground conclusions, 24 compression gates, and 22 exemptions. |
| **Total** | **25 ESL layers** | **`9,088`** | **840 `justification:Conclusion`s exported to [`grounds-support.json`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/grounds-support.json)** |

### 6.2 Three-Tab Epistemic Reader ([`/examples/wrn-helicase/`](/examples/wrn-helicase/))

[`prose/build_grounding_index.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/build_grounding_index.py) and [`prose/build_reader_bundle.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/build_reader_bundle.py) join the validated chain artifacts, lexicon glosses (`1,588` resolved WordNet 3.0, UMLS, HPO, and domain-entity symbols), and `16` empirical plot datasets computed directly from the pinned slices into a single `3.29 MiB` static bundle ([`website/public/data/wrn-epistemic-reader.json`](https://github.com/eigenius/eigenius/blob/main/website/public/data/wrn-epistemic-reader.json)) rendered by [`wrn-helicase.astro`](https://github.com/eigenius/eigenius/blob/main/website/src/pages/examples/wrn-helicase.astro), [`wrn-reader.ts`](https://github.com/eigenius/eigenius/blob/main/website/src/scripts/wrn-reader.ts), and [`wrn-reader.css`](https://github.com/eigenius/eigenius/blob/main/website/src/styles/wrn-reader.css) across three synchronized views:

1. **Tab 1 — Publication Reader & Shared Context Inspector:** Renders the complete article with 7-swatch ground-combination gutter bars, an epistemic scrollbar minimap, a **Findings (`5`)** discrepancy lens, **Focus Mode** (highlighting upstream premises and downstream conclusions of the active sentence), and a three-mode formalization inspector:
   - *CNL & Gloss:* per-clause Controlled-English decomposition, natural-language gloss, and per-clause ground-combination badge (making mixed sentences such as `#body.p2.s0` or `#body.p3.s4` immediately legible);
   - *EigenTT:* dependent-type surface proposition with interactive hover/click popovers linking every synset, UMLS CUI, HPO term, and domain entity to external databases;
   - *ESL Bridge:* the exact `justification:Conclusion` resource with interactive chips on `P_claim_*`, `grounds(...)`, `applied(...)`, `observed(...)`, `SampleSet`s, and `wrnlit:*` warrants to preview propositions, toggle switches, or jump directly to the Argument Map and Pinned Files catalog.
2. **Tab 2 — 6-Stage Argument Map:** Displays the 39-node scientific argument DAG across six horizontal stages with live SVG dependency wires (`▲` upstream premises, `▼` downstream conclusions, dashed red broken wires) and an interactive counterfactual switchboard grouped into shared vs. per-alternative leaves, rendering revocable `observed` and `declared` leaves as live switches and `verified` formal-proof leaves with non-toggleable `🔒 PROOF` badges.
3. **Tab 3 — Data & Recomputations Workbench:** Provides a filterable audit catalog over all `39` Argument Nodes, `5` Recomputation Findings (side-by-side *Published Manuscript* vs. *Eigenius Recomputed* diffs), `29` in-kernel `SampleSet`s, `12` DepMap cell-line profiles, and `27` SHA-256-pinned source files with interactive volcano, scatter, box, trajectory, and single-cell summary plots.

---

## 7. Lessons Learned and Open Directions

1. **Most of a scientific paper is `Declared`, and showing that honestly is a feature, not a deficit.**  
   Out of `531` discourse units in Chan et al. (2019), `432` (`81.4%`) rest on `{Declared}` grounds (`428` author statements across Methods protocols, figure-caption descriptions, null observations, and interpretations, plus `4` pure literature-citation units), while `51` units carry `Verified` and/or `Observed` evidence across the other six swatches of $\{\mathit{Verified}, \mathit{Observed}, \mathit{Declared}\}$. Making the `~81%` author-declared scaffolding visually distinct from the `51` proof- and data-backed units focuses audit attention immediately on the load-bearing empirical spine—and prevents protocol text from masquerading as statistically verified truth.

2. **Display Source Data alone rarely suffices for faithful wet-lab recomputation.**  
   As Finding `F3` (`MOESM12`) and Finding `F4` (`MOESM6`) showed, per-figure Excel Source Data workbooks omit model formulas, error-term nesting, normalization choices, and subset filters, and often exhibit panel-letter drift relative to analysis scripts. Requiring recomputations to match published test statistics numerically—rather than merely confirming qualitative direction (`P < 0.05`)—was essential to catching mis-wired sheets and identifying genuine sample-count (`F1`) and replication-unit (`F4`) findings.

3. **Narrative order is not evidential dependence.**  
   Auditing the initial 41-edge argument graph removed 13 narrative-order edges (`N`) while uncovering missing data-lineage (`L`) links to Supplementary Table 1 and positive-control (`P`) premises (`D-ONTARGET` for `D-HELICASE`, `D-HCR` for `C-MMR`). Computing the graph from the kernel's `support` export guarantees that visual edges and counterfactual switches can never drift apart from the checked certificates on chain.

4. **Remaining Roadmap.**  
   Three open items documented in [`docs/07-prose-encoding-and-reader-review.md`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/docs/07-prose-encoding-and-reader-review.md) define the next fidelity tier:
   - *Semantic compression verification:* `align:CompressionRecord` currently verifies structurally that required caveats are listed as discharged; checking semantically (or via Lean 4 proof discharge; de Moura & Ullrich, 2021) that the summary EigenTT proposition entails or retains those qualifiers is a separate proof obligation.
   - *Human reading adjudication & grammar gap closure:* Adjudicating the `claude-sonnet-5-5`-selected EigenTT parses (including passive-prepositional identity artefacts) and closing the remaining `46` fail-closed `enc:CutItem`s.
   - *Methodological governance claims:* Promoting methodological disclosures currently under D103 exemptions (such as absence of blinding and sample-size pre-calculation) to first-class formal metadata claims about experimental design.

---

## Appendix A. Key Scientific References

### A.1 Eigenius Theoretical, System, and Case-Study Foundations

1. **Will, H.-M. (2026a).** *Typed Knowledge over Constructive Institutions* (Eigenius, Vol. I: Theory). Zenodo. DOI: [`10.5281/zenodo.23884679`](https://doi.org/10.5281/zenodo.23884679) (version record [`10.5281/zenodo.23964990`](https://doi.org/10.5281/zenodo.23964990)); Lean 4 mechanization: [`eigenius/theory`](https://github.com/eigenius/theory).  
   *Develops the proof-relevant dependent type theory (EigenTT), non-factive justification logic, constructive institutions, and typed knowledge-graph semantics implemented in the kernel.*
2. **Will, H.-M., Brown, Jr., A. L., & Fuchs, M. (2026).** *Eigenius: A Typed Knowledge-Graph DBMS with Epistemic Stratification and Institution-Mediated Reasoning*. arXiv:[`2608.04457`](https://arxiv.org/abs/2608.04457) `[cs.DB]`, DOI: [`10.48550/arXiv.2608.04457`](https://doi.org/10.48550/arXiv.2608.04457).  
   *Specifies the content-addressed layered store, commit-time epistemic stratification, and institution-mediated integration boundaries ([`eigenius-statistics`](https://github.com/eigenius/eigenius/tree/main/crates/eigenius-statistics), [`eigenius-r`](https://github.com/eigenius/eigenius/tree/main/crates/eigenius-r)).*
3. **Will, H.-M. & Kasarskis, A. (2026).** *Machine-Checked Formalization of a Functional Genomics Study: End-to-End Verification of WRN Synthetic Lethality in Microsatellite-Unstable Cancers*. The Eigenius Project / Zenodo. DOI: [`10.5281/zenodo.24125277`](https://doi.org/10.5281/zenodo.24125277).  
   *Companion case-study report detailing the empirical recomputation and chain verification of Chan et al. (2019).*
4. **Will, H.-M. (2026b).** *Proofs, Provenance, and Types for Scientific Knowledge: A Primer on the Eigenius Type Theory*. Zenodo. DOI: [`10.5281/zenodo.24211920`](https://doi.org/10.5281/zenodo.24211920).  
   *Introduces the separation between factive formal proofs, non-factive records of grounds, and W3C PROV lineage.*
5. **Will, H.-M. (2026c).** *From Scientific Prose to Typed Propositions*. Zenodo. DOI: [`10.5281/zenodo.24524140`](https://doi.org/10.5281/zenodo.24524140) (version record [`10.5281/zenodo.24524141`](https://doi.org/10.5281/zenodo.24524141)).  
   *Specifies the Controlled-English grammar, aligned WordNet/UMLS/HPO lexicon, physical quantity typing, and fail-closed [`prose-to-esl`](https://github.com/eigenius/eigenius/blob/main/crates/eigenius-encoding/src/bin/prose-to-esl.rs) formalization pipeline.*

### A.2 Target Study, Cancer Dependency Compendia, and On-Chain WRN Warrants

6. **Chan, E. M., Shibue, T., McFarland, J. M., Gaeta, B., Ghandi, M., Dumont, N., Gonzalez, A., McPartlan, J. S., Li, T., Zhang, Y., Liu, J. B., Lazaro, J.-B., Gu, P., Piett, C. G., Apffel, A., Ali, S. O., Deasy, R., Keskula, P., Ng, R. W. S., Roberts, E. A., Reznichenko, E., Leung, L., Alimova, M., Schenone, M., Islam, M., Maruvka, Y. E., Liu, Y., Roper, J., Raghavan, S., Giannakis, M., Tseng, Y.-Y., Nagel, Z. D., D'Andrea, A., Root, D. E., Boehm, J. S., Getz, G., Chang, S., Golub, T. R., Tsherniak, A., Vazquez, F., & Bass, A. J. (2019).** *WRN helicase is a synthetic lethal target in microsatellite unstable cancers*. *Nature*, 568(7753):551–556. DOI: [`10.1038/s41586-019-1102-x`](https://doi.org/10.1038/s41586-019-1102-x), PMID: [`30971823`](https://pubmed.ncbi.nlm.nih.gov/30971823/), PMCID: [`PMC6580861`](https://pmc.ncbi.nlm.nih.gov/articles/PMC6580861/).  
   *Primary publication formalized sentence-by-sentence (`wdoc:article`, 531 discourse units, 49 references) and recomputed across all 36 argument nodes.*
7. **Behan, F. M., Iorio, F., Picco, G., Gonçalves, E., Beaver, C. M., Migliardi, G., et al., & Garnett, M. J. (2019).** *Prioritization of cancer therapeutic targets using CRISPR–Cas9 screens*. *Nature*, 568(7753):511–516. DOI: [`10.1038/s41586-019-1103-9`](https://doi.org/10.1038/s41586-019-1103-9), PMID: [`30971826`](https://pubmed.ncbi.nlm.nih.gov/30971826/).  
   *Companion Wellcome Sanger Institute study (`[29]`) independently identifying WRN synthetic lethality in MSI cancer models.*
8. **Chan, D. A. & Giaccia, A. J. (2011).** *Harnessing synthetic lethal interactions in anticancer drug discovery*. *Nature Reviews Drug Discovery*, 10(5):351–364. DOI: [`10.1038/nrd3374`](https://doi.org/10.1038/nrd3374), PMID: [`21532565`](https://pubmed.ncbi.nlm.nih.gov/21532565/).  
   *WRN ref. `[1]`; on-chain background literature warrant `wrnlit:lit_synthetic_lethality` (`L-SL`).*
9. **Tsherniak, A., Vazquez, F., Montgomery, P. G., Weir, B. A., Kryukov, G., Cowley, G. S., et al., & Hahn, W. C. (2017).** *Defining a Cancer Dependency Map*. *Cell*, 170(3):564–576. DOI: [`10.1016/j.cell.2017.06.010`](https://doi.org/10.1016/j.cell.2017.06.010), PMID: [`28753430`](https://pubmed.ncbi.nlm.nih.gov/28753430/).  
   *WRN ref. `[30]`; establishes the Cancer Dependency Map (DepMap) framework queried in Stage 1.*
10. **Meyers, R. M., Bryan, J. G., McFarland, J. M., Weir, B. A., Sizemore, A. E., Xu, H., et al., & Tsherniak, A. (2017).** *Computational correction of copy number effect improves specificity of CRISPR-Cas9 essentiality screens in cancer cells*. *Nature Genetics*, 49(12):1779–1784. DOI: [`10.1038/ng.3984`](https://doi.org/10.1038/ng.3984), PMID: [`29083409`](https://pubmed.ncbi.nlm.nih.gov/29083409/).  
    *WRN ref. `[10]`; CERES copy-number correction algorithm underlying the DepMap Achilles 18Q4 CRISPR gene-effect matrix (`wrnlit:lit_ceres_method`, `D-ACH`).*
11. **McDonald, E. R. III, de Weck, A., Schlabach, M. R., Billy, E., Mavrakis, K. J., Hoffman, G. R., et al., & Sellers, W. R. (2017).** *Project DRIVE: a compendium of cancer dependencies and synthetic lethal relationships uncovered by large-scale, deep RNAi screening*. *Cell*, 170(3):577–592. DOI: [`10.1016/j.cell.2017.07.005`](https://doi.org/10.1016/j.cell.2017.07.005), PMID: [`28753431`](https://pubmed.ncbi.nlm.nih.gov/28753431/).  
    *WRN ref. `[11]`; deep-RNAi cancer dependency screen (`wrnlit:lit_drive_data`, `D-DRV`), reprocessed with DEMETER2 in **McFarland, J. M. et al. (2018)**, Nature Communications 9:4610, DOI: [`10.1038/s41467-018-06916-5`](https://doi.org/10.1038/s41467-018-06916-5) (`[32]`).*
12. **Barretina, J., Caponigro, G., Stransky, N., Venkatesan, K., Margolin, A. A., Kim, S., et al., & Garraway, L. A. (2012)** (*Nature*, 483:603–607, DOI: [`10.1038/nature11003`](https://doi.org/10.1038/nature11003), `[12]`) and **Ghandi, M., Huang, F. W., Jané-Valbuena, J., Kryukov, G. V., Lo, C. C., McDonald, E. R. III, et al., & Sellers, W. R. (2019)** (*Next-generation characterization of the Cancer Cell Line Encyclopedia*, *Nature*, 569:503–508, DOI: [`10.1038/s41586-019-1186-3`](https://doi.org/10.1038/s41586-019-1186-3), PMCID: [`PMC6697103`](https://pmc.ncbi.nlm.nih.gov/articles/PMC6697103/)).  
    *Cancer Cell Line Encyclopedia genomics backbone and Phase-2 NGS microsatellite-indel calls (`ccle_phase2_suppl_table_7_msi.xlsx`) feeding Supplementary Table 1 (`OBS-MSI`).*
13. **Iorio, F., Knijnenburg, T. A., Vis, D. J., Bignell, G. R., Menden, M. P., Schubert, M., et al., & Garnett, M. J. (2016).** *A landscape of pharmacogenomic interactions in cancer*. *Cell*, 166(3):740–754. DOI: [`10.1016/j.cell.2016.06.017`](https://doi.org/10.1016/j.cell.2016.06.017), PMID: [`27397505`](https://pubmed.ncbi.nlm.nih.gov/27397505/).  
    *WRN ref. `[13]`; Genomics of Drug Sensitivity in Cancer (GDSC) multiplex-PCR MSI phenotyping used in orthogonal validation `D-GDSC`.*
14. **Swanson, C., Saintigny, Y., Emond, M. J., & Monnat, R. J., Jr. (2004).** *The Werner syndrome protein has separable recombination and survival functions*. *DNA Repair*, 3(5):475–482. DOI: [`10.1016/j.dnarep.2004.01.002`](https://doi.org/10.1016/j.dnarep.2004.01.002), PMID: [`15084309`](https://pubmed.ncbi.nlm.nih.gov/15084309/).  
    *WRN ref. `[14]`; load-bearing chain premise `wrnlit:lit_wrn_separable` establishing enzymatic separability of exonuclease-dead `WRN E84A` (`D-EXO`) and helicase-dead `WRN K577M` (`D-HELICASE`).*
15. **Buehler, E., Chen, Y.-C., & Martin, S. (2012).** *C911: a bench-level control for sequence specific siRNA off-target effects*. *PLOS ONE*, 7(12):e51942. DOI: [`10.1371/journal.pone.0051942`](https://doi.org/10.1371/journal.pone.0051942), PMID: [`23251657`](https://pubmed.ncbi.nlm.nih.gov/23251657/).  
    *WRN ref. `[16]`; load-bearing chain premise `wrnlit:lit_c911_design` for seed-matched shRNA off-target exclusion (`D-C911`, `C-VIVO`).*
16. **Loughery, J., Cox, M., Smith, L. M., & Meek, D. W. (2014).** *Critical role for p53-serine 15 phosphorylation in stimulating transactivation at p53-responsive promoters*. *Nucleic Acids Research*, 42(12):7666–7680. DOI: [`10.1093/nar/gku501`](https://doi.org/10.1093/nar/gku501), PMID: [`24928858`](https://pubmed.ncbi.nlm.nih.gov/24928858/).  
    *WRN ref. `[17]`; literature warrant `wrnlit:lit_ps15_readout` linking ATR/ATM-mediated p53-Ser15 phosphorylation to p53 activation (`C-P53`).*
17. **Bendtsen, K. M., Jensen, M. B., May, A., Rasmussen, L. J., Trusina, A., Bohr, V. A., & Jensen, M. H. (2014).** *Dynamics of the DNA repair proteins WRN and BLM in the nucleoplasm and nucleoli*. *European Biophysics Journal*, 43(10–11):509–516. DOI: [`10.1007/s00249-014-0981-x`](https://doi.org/10.1007/s00249-014-0981-x), PMID: [`25119658`](https://pubmed.ncbi.nlm.nih.gov/25119658/).  
    *WRN ref. `[20]`; literature warrant `wrnlit:lit_wrn_nucleolar` for DNA-damage-induced nucleolar-to-nucleoplasmic WRN relocalization (`D-RECRUIT`).*
18. **Haugen, A. C., Goel, A., Yamada, K., Marra, G., Nguyen, T.-P., Nagasaka, T., et al., & Koi, M. (2008).** *Genetic instability caused by loss of MutS homologue 3 in human colorectal cancer*. *Cancer Research*, 68(20):8465–8472. DOI: [`10.1158/0008-5472.CAN-08-0002`](https://doi.org/10.1158/0008-5472.CAN-08-0002), PMID: [`18922920`](https://pubmed.ncbi.nlm.nih.gov/18922920/).  
    *WRN ref. `[22]`; establishes the `HCT116 + Ch3+5` chromosome-transfer MLH1/MSH3 restoration model (`wrnlit:lit_msh3_instability`, `C-MMR`).*

### A.3 Experimental Design, Replication, and Statistical Bioinformatics

19. **Ritchie, M. E., Phipson, B., Wu, D., Hu, Y., Law, C. W., Shi, W., & Smyth, G. K. (2015).** *limma powers differential expression analyses for RNA-sequencing and microarray studies*. *Nucleic Acids Research*, 43(7):e47. DOI: [`10.1093/nar/gkv007`](https://doi.org/10.1093/nar/gkv007), PMID: [`25605792`](https://pubmed.ncbi.nlm.nih.gov/25605792/).  
    *WRN ref. `[36]`; empirical-Bayes moderated-*t* linear modeling used in `dd_achilles`, `dd_drive`, `dd_gdsc`, `dd_rpl22l1`, and differential RNA-seq (`wrnlit:lit_limma_method`).*
20. **Law, C. W., Chen, Y., Shi, W., & Smyth, G. K. (2014).** *voom: precision weights unlock linear model analysis tools for RNA-seq read counts*. *Genome Biology*, 15(2):R29. DOI: [`10.1186/gb-2014-15-2-r29`](https://doi.org/10.1186/gb-2014-15-2-r29), PMID: [`24485249`](https://pubmed.ncbi.nlm.nih.gov/24485249/).  
    *WRN ref. `[40]`; mean-variance precision weighting applied to `GSE126464` STAR gene counts (`wrnlit:lit_voom_method`).*
21. **Liberzon, A., Birger, C., Thorvaldsdóttir, H., Ghandi, M., Mesirov, J. P., & Tamayo, P. (2015).** *The Molecular Signatures Database hallmark gene set collection*. *Cell Systems*, 1(6):417–425. DOI: [`10.1016/j.cels.2015.12.004`](https://doi.org/10.1016/j.cels.2015.12.004), PMID: [`26771021`](https://pubmed.ncbi.nlm.nih.gov/26771021/).  
    *WRN ref. `[43]`; MSigDB Hallmark gene-set collection (`h.all.v6.2`) for `E2F_TARGETS`, `G2M_CHECKPOINT`, and `P53_PATHWAY` enrichment (`C-GSEA`).*
22. **Hurlbert, S. H. (1984).** *Pseudoreplication and the design of ecological field experiments*. *Ecological Monographs*, 54(2):187–211. DOI: [`10.2307/1942661`](https://doi.org/10.2307/1942661).  
    *Foundational analysis of testing treatment effects against technical subsamples vs. independent experimental units, motivating Finding `F4` (`25 df` technical wells vs. `3 df` guides).*
23. **Blainey, P., Krzywinski, M., & Altman, N. (2014).** *Points of significance: Replication*. *Nature Methods*, 11(9):879–880. DOI: [`10.1038/nmeth.3091`](https://doi.org/10.1038/nmeth.3091).  
    *Clarifies biological vs. technical replication hierarchies in multi-well laboratory assays (`F4`).*
24. **Lazic, S. E. (2016).** *Experimental Design for Laboratory Biologists: Maximising Information and Improving Reproducibility*. Cambridge University Press. DOI: [`10.1017/CBO9781139696647`](https://doi.org/10.1017/CBO9781139696647).  
    *Mixed-effects modeling of nested laboratory designs (`guide` as random biological replicate in `C-VAL`'s `lme4` alternative).*

### A.4 Type Theory, Justification Logic, Institutions, and Provenance

25. **Martin-Löf, P. (1984).** *Intuitionistic Type Theory* (Notes by Giovanni Sambin). Studies in Proof Theory, Bibliopolis.  
    *Foundational dependent type theory underlying EigenTT's judgemental framework.*
26. **Coquand, T., Kinoshita, Y., Nordström, B., & Takeyama, M. (2009).** *A simple type-theoretic language: Mini-TT*. In *From Semantics to Computer Science: Essays in Honour of Gilles Kahn*, pp. 139–164, Cambridge University Press. DOI: [`10.1017/CBO9780511770524.007`](https://doi.org/10.1017/CBO9780511770524.007).  
    *Minimal bidirectional dependent type-checking blueprint informing the trusted kernel checker.*
27. **de Moura, L. & Ullrich, S. (2021).** *The Lean 4 theorem prover and programming language*. In *Automated Deduction — CADE 28*, LNCS 12699, pp. 625–635, Springer. DOI: [`10.1007/978-3-030-79876-5_37`](https://doi.org/10.1007/978-3-030-79876-5_37).  
    *Proof assistant hosting the [`EigeniusTheory`](https://github.com/eigenius/theory) metatheory mechanization and external `Verified` proof discharge.*
28. **Artemov, S. (2008).** *The Logic of Justification*. *The Review of Symbolic Logic*, 1(4):477–513. DOI: [`10.1017/S1755020308090060`](https://doi.org/10.1017/S1755020308090060).  
    *Replaces implicit epistemic modalities with explicit justification terms closed under application ($\cdot$) and sum ($+$).*
29. **Artemov, S. & Fitting, M. (2019).** *Justification Logic: Reasoning with Reasons*. Cambridge Tracts in Mathematics 216, Cambridge University Press. DOI: [`10.1017/9781108348034`](https://doi.org/10.1017/9781108348034).  
    *Reference treatment of justification calculi, including non-factive basic justification logic $\mathsf{J}$ realized on chain by `justification:Grounds`.*
30. **Goguen, J. A. & Burstall, R. M. (1992).** *Institutions: Abstract model theory for specification and programming*. *Journal of the ACM*, 39(1):95–146. DOI: [`10.1145/147508.147524`](https://doi.org/10.1145/147508.147524).  
    *Defines signatures, theory morphisms, and satisfaction invariance governing Eigenius layers and domain institutions (`Meseguer, 1989`, *Logic Colloquium '87*, pp. 275–329; `Diaconescu, 2002`, *Applied Categorical Structures* 10(4):383–402).*
31. **Green, T. J., Karvounarakis, G., & Tannen, V. (2007).** *Provenance Semirings*. In *Proceedings of the 26th ACM SIGMOD-SIGACT-SIGART Symposium on Principles of Database Systems (PODS '07)*, pp. 31–40, ACM. DOI: [`10.1145/1265530.1265535`](https://doi.org/10.1145/1265530.1265535).  
    *Positive Boolean provenance polynomials (`PosBool[X]`) corresponding directly to the kernel's DNF `support` projection and counterfactual provenance valuation (`eigenius_kernel::justification::survives_without`).*
32. **Lebo, T., Sahoo, S., & McGuinness, D. (eds.) (2013).** *PROV-O: The PROV Ontology*, W3C Recommendation (`https://www.w3.org/TR/prov-o/`), and **Groth, P. & Moreau, L. (eds.) (2013)**, *PROV-Overview*, W3C Working Group Note (`https://www.w3.org/TR/prov-overview/`).  
    *Standard entity–activity–agent provenance model embedded natively in the bootstrap `prov` ontology (`prov:used`, `prov:was_generated_by`, `prov:was_attributed_to`).*
33. **Brown, Jr., A. L. (2008).** *Enforcing the Scientific Method*. In *Provenance and Annotation of Data and Processes (IPAW 2008)*, LNCS 5272, p. 2, Springer. DOI: [`10.1007/978-3-540-89965-5_2`](https://doi.org/10.1007/978-3-540-89965-5_2).  
    *Presents Pharos, the direct architectural precursor unifying audited workflow provenance with formal inference over life-science investigations.*

### A.5 Controlled Natural Language, Formal Semantics, Document Standards, and Biomedical Ontologies

34. **Kuhn, T. (2014).** *A survey and classification of controlled natural languages*. *Computational Linguistics*, 40(1):121–170. DOI: [`10.1162/COLI_a_00168`](https://doi.org/10.1162/COLI_a_00168).  
    *Classification framework situating Controlled-English scientific decomposition between unrestricted prose and deterministic formal parsing.*
35. **Chatzikyriakidis, S. & Luo, Z. (2020).** *Formal Semantics in Modern Type Theories*, ISTE Ltd / John Wiley & Sons (DOI: [`10.1002/9781119489252`](https://doi.org/10.1002/9781119489252)), together with **Luo, Z. (2012)**, *Common Nouns as Types*, in *LACL 2012*, LNCS 7351, pp. 173–185, Springer (DOI: [`10.1007/978-3-642-31262-5_12`](https://doi.org/10.1007/978-3-642-31262-5_12)) and *Formal Semantics in Modern Type Theories with Coercive Subtyping*, *Linguistics and Philosophy*, 35(6):491–513 (DOI: [`10.1007/s10988-013-9126-4`](https://doi.org/10.1007/s10988-013-9126-4)).  
    *Dependent categorial grammars (DCGs, Ch. 7.3), common-nouns-as-types, and coercive subtyping implemented in [`kernel/src/dcg`](https://github.com/eigenius/eigenius/tree/main/kernel/src/dcg); complements the categorial syntax–semantics tradition of **Steedman, M. (2000)**, *The Syntactic Process*, MIT Press, and **Montague, R. (1973)**, *The proper treatment of quantification in ordinary English*, Reidel (DOI: [`10.1007/978-94-010-2506-5_10`](https://doi.org/10.1007/978-94-010-2506-5_10)).*
36. **Luo, Z. & Shi, Y. (2026).** *Variable polyadicity without events: a type-theoretic analysis of event semantics*. *Mathematical Structures in Computer Science*, 36:e11, pp. 1–23. DOI: [`10.1017/S0960129526100504`](https://doi.org/10.1017/S0960129526100504).  
    *Modern Type Theory account of verbal polyadicity and modifier-drop entailments adopted for VP-adjunct prepositions and adverbs in [`prose-to-esl`](https://github.com/eigenius/eigenius/blob/main/crates/eigenius-encoding/src/bin/prose-to-esl.rs).*
37. **Kennedy, C. (2007).** *Vagueness and grammar: the semantics of relative and absolute gradable adjectives*, *Linguistics and Philosophy*, 30(1):1–45 (DOI: [`10.1007/s10988-006-9008-0`](https://doi.org/10.1007/s10988-006-9008-0)), and **Kennedy, A. (2010)**, *Types for Units-of-Measure: Theory and Practice*, LNCS 6299, pp. 268–305, Springer (DOI: [`10.1007/978-3-642-17685-2_8`](https://doi.org/10.1007/978-3-642-17685-2_8)).  
    *Degree semantics for comparative predicates and Abelian-group dimensional unit typing for physical quantities (`5 min`, `100 mg/kg`, `mm^3`).*
38. **Ranta, A. (2011; 2026).** *Grammatical Framework: Programming with Multilingual Grammars*, CSLI Publications (2011); and *Symbolic Informalization: Fluent, Productive, Multilingual*, arXiv:[`2606.16893`](https://arxiv.org/abs/2606.16893) `[cs.AI]` (2026).  
    *Typed abstract/concrete grammars and symbolic back-translation informing deterministic gloss rendering; cf. **Ospanov, A., Farnia, F., & Yousefzadeh, R. (2025)**, arXiv:[`2511.03108`](https://arxiv.org/abs/2511.03108), on LLM-judge autoformalization bias.*
39. **Fellbaum, C. (ed.) (1998).** *WordNet: An Electronic Lexical Database*, MIT Press; **Bodenreider, O. (2004)**, *The Unified Medical Language System (UMLS): integrating biomedical terminology*, *Nucleic Acids Research*, 32(suppl_1):D267–D270 (DOI: [`10.1093/nar/gkh061`](https://doi.org/10.1093/nar/gkh061)); and **Köhler, S. et al. (2021)**, *The Human Phenotype Ontology in 2021*, *Nucleic Acids Research*, 49(D1):D1207–D1217 (DOI: [`10.1093/nar/gkaa1043`](https://doi.org/10.1093/nar/gkaa1043)).  
    *The three lexical and ontological vocabularies unified in the `wordnet-umls-hpo-aligned` lexicon snapshot (`1,588` symbols resolved in the WRN reader).*
40. **den Dunnen, J. T., Dalgleish, R., Maglott, D. R., Hart, R. K., Greenblatt, M. S., McGowan-Jordan, J., et al., & Taschner, P. E. M. (2016).** *HGVS Recommendations for the Description of Sequence Variants: 2016 Update*. *Human Mutation*, 37(6):564–569. DOI: [`10.1002/humu.22981`](https://doi.org/10.1002/humu.22981).  
    *Sequence-variant nomenclature reflected in [`ontologies/variant/variant.esl`](https://github.com/eigenius/eigenius/blob/main/ontologies/variant/variant.esl) (`WRN E84A` and `WRN K577M` `variant:ProteinAllele`s).*
41. **Schwartz, A. S. & Hearst, M. A. (2003).** *A simple algorithm for identifying abbreviation definitions in biomedical text*. *Pacific Symposium on Biocomputing*, 8:451–462. PMID: [`12603049`](https://pubmed.ncbi.nlm.nih.gov/12603049/).  
    *Abbreviation-definition extraction algorithm used in [`build_glossary.py`](https://github.com/eigenius/eigenius/blob/main/experiments/publications/wrn-helicase/prose/build_glossary.py) (`53` manuscript glossary entries).*
42. **ANSI/NISO (2021).** *Journal Article Tag Suite (JATS) Version 1.3*, ANSI/NISO Z39.96-2021 (`https://jats.nlm.nih.gov/`), and **Wilde, E. & Duerst, M. (2008)**, *URI Fragment Identifiers for the `text/plain` Media Type*, IETF RFC 5147 (`https://www.rfc-editor.org/rfc/rfc5147`).  
    *Source manuscript XML standard (`PMC6580861.xml`) and character-offset fragment addressing (`@char=start,end`) for `enc:DiscourseUnit` and `enc:ReferenceSpan`.*
43. **Peroni, S. & Shotton, D. (2012).** *FaBiO and CiTO: Ontologies for describing bibliographic resources and citations*. *Web Semantics: Science, Services and Agents on the World Wide Web*, 17:33–43. DOI: [`10.1016/j.websem.2012.08.001`](https://doi.org/10.1016/j.websem.2012.08.001).  
    *Distinguishes global bibliographic works (`reference:Reference`) from citing-document citation acts (`reference:Citation`) typed by CiTO functions across all `49 / 49` references in Chan et al. (2019).*
