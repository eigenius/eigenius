# Slide Deck Outline: Formalizing and Auditing a Complete Scientific Publication

**Source Report:** [09-epistemic-reader-technical-report.md](09-epistemic-reader-technical-report.md)  
**Target Pace:** ~18 slides (30–40 min technical talk + live demo; compressible to a 12-slide 20-min talk using the fast-track cuts at the end)

> [!TIP]
> The arc moves from **why prose hides epistemic structure** (Act I) → **recomputing the quantitative spine and catching real paper discrepancies** (Act II) → **compiling 531 JATS units into EigenTT** (Act III) → **two encoding mistakes we made and how justification algebra fixed them** (Act IV) → **live reader walkthrough & lessons learned** (Act V).

---

## Narrative Arc Overview

```mermaid
flowchart LR
    A1["Act I (Slides 1-4): Prose Flattening & Epistemic Kernel"] --> A2["Act II (Slides 5-8): Empirical Recomputation, Proofs & Findings"]
    A2 --> A3["Act III (Slides 9-11): JATS XML to EigenTT Propositions"]
    A3 --> A4["Act IV (Slides 12-14): Per-Claim Grounds, Support DNF & 7-Swatch Code"]
    A4 --> A5["Act V (Slides 15-18): 25-Layer Stack, Live Demo & Takeaways"]
```

---

## Act I — The Flattening Problem & Epistemic Foundations

### Slide 1 — Title & Headline Result
- **Title:** *Formalizing and Auditing a Complete Scientific Publication: The WRN Helicase Epistemic Reader*
- **Subtitle:** Sentence-by-sentence dependent-type formalization, recomputation, and counterfactual audit of Chan et al., *Nature* 568, 551–556 (2019) (`PMC6580861`)
- **Visual:** Split hero screenshot of the Epistemic Reader (`/examples/wrn-helicase/`): 7-swatch article gutter + EigenTT/ESL inspector on the left, 6-stage Argument Map DAG on the right.
- **Headline Strip (4 callout numbers):**
  - `531` JATS discourse units → `694 / 740` (`93.8%`) kernel-checked EigenTT claims (`46` fail-closed cuts)
  - `27` SHA-256-pinned datasets + `29` in-kernel `SampleSet`s + `18` containerized R programs + `10` formal theorems
  - `25` ESL layers (`9,088` resources, `840` conclusions, `0` errors)
  - `7 / 7` ground combinations of $\{\mathit{Verified}, \mathit{Observed}, \mathit{Declared}\}$ live under counterfactual toggling

---

### Slide 2 — The Flattening Problem in Scientific Prose (§1.1)
- **Visual:** Three verbatim past-tense quotes from Chan et al. (2019) stacked identically on the left, expanding on click/arrow into three radically different epistemic structures on the right:
  1. `#body.p2.s0` (*"Projects Achilles CRISPR/Cas9 and DRIVE each independently identified WRN..."*): bundles a taxonomic claim with two genome-wide `limma` empirical-Bayes regressions across `17,634` genes and `3` matrices.
  2. `#body.p1.s4` (*"In total, 51 unique MSI and 541 unique MSS cell lines... were represented..."*): deterministic finite table count over Supplementary Table 1—no statistical model involved.
  3. `#methods/clonogenic-assay.p0.s4` (*"Cells were washed three times with deionized water for 5 min..."*): pure author protocol attestation—no public dataset can recompute it.
- **Core Message:** Scientific prose flattens raw observations, statistical models, algebraic truths, cited literature, and author assertions into one grammatical surface. As AI systems generate and review papers, **prose fluency decouples from evidentiary rigor**.

---

### Slide 3 — Three Questions an Epistemic Reader Must Answer (§1.1)
- **Visual:** Three-column card layout anchored to a single highlighted sentence in the manuscript:
  1. **Proposition (*What is claimed?*):** Typed in a shared formal vocabulary (EigenTT) rather than left as ambiguous surface text.
  2. **Grounds (*Why believe it, and who is trusted?*):** Explicit justification term distinguishing recorded data, modeling assumptions, machine-checked proofs, cited literature, and author declarations.
  3. **Counterfactual Sensitivity (*What breaks without $X$?*):** Exact provenance-polynomial ($\mathrm{PosBool}[X]$) valuation over retained justification terms when a dataset, model, control experiment, or premise is withdrawn.

---

### Slide 4 — Three Structural Invariants of the Eigenius Kernel (§1.2)
- **Visual:** Architectural triad diagram showing the firewall between `Prop`, `Grounds(P)`, and `W3C PROV`:
- **Key Points:**
  1. **Factive Proofs vs. Non-Factive Records of Grounds:**
     - Proof: $\mathrm{Judgement}(L, t, P)$ — factive ($P$ holds), portable across checkers for $L$.
     - Record of grounds: $\mathrm{Judgement}(\mathrm{kernel}, c, \mathrm{Grounds}(P))$ — Artemov's basic justification logic $\mathsf{J}$ *without* factivity. No coercion from `Grounds(P)` to `P`.
  2. **Provenance $\perp$ Warrant:**
     - Provenance (`prov:Entity`, `prov:Activity`, `prov:Agent`, `prov:used`) tracks *how an artifact came to exist*.
     - Warrant (`justification:Grounds`) tracks *the evidential structure for what a proposition says*.
  3. **Three Orthogonal Primitive Grounds (not a linear ladder):**
     - `Verified` ($\mathrm{Judgement}(L, t, P)$) · `Observed` (`prov:ObservationTrace`) · `Declared` (`prov:DeclarationTrace`).

---

## Act II — Empirical Recomputation, Formal Reductions & Audit Findings

### Slide 5 — End-to-End Pipeline Architecture (§1.2, §6.1)
- **Visual:** High-level 4-stage dataflow diagram (adapted from the report's §1.2 Mermaid diagram):
  1. **Pinned Public Artifacts:** `PMC6580861.xml` + `27` SHA-256-pinned data files + `cancerdatasci/WRN_manuscript` R/Rmd scripts.
  2. **Empirical & Proof Spine:** `29` in-kernel `SampleSet`s (`eigenius-statistics`) + `18` containerized R programs (`eigenius-r`) + `10` `eigentt:logic_kernel` theorems.
  3. **Prose Formalization:** D101 document graph → `740` CNL clauses → dependent categorial parser (`kernel/src/dcg`) + disambiguation → `694` EigenTT claims + `117` entities + `49` CiTO citations.
  4. **Synthesis & Reader:** `672` claim-bridge conclusions (`24` compression gates, `22` exemptions) → `validate-esl-chain --emit-support` → 3-tab browser workbench.

---

### Slide 6 — Content-Addressed Data Provenance & Script Reconciliation (§2.1–2.2)
- **Visual:** Inventory matrix mapping the biological modalities of Chan et al. to `ingest:PinnedExternalFile` SHA-256 digests:
  - **Genome-scale screens & multi-omics:** Achilles 18Q4 CERES (`187 MB`, `17,634` genes), Project DRIVE DEMETER2 (`59 MB`, `397` lines), `DepMap_18Q4_data.rds` (`1.60 GB`).
  - **Cell-line backbone:** Supplementary Table 1 (`1,415` cell lines × `37` columns) + CCLE Phase-2 MSI indels.
  - **Transcriptomics & single-cell/wet-lab workbooks:** GEO `GSE126464` RNA-seq + MSigDB Hallmark v6.2; all `10` *Nature* `MOESM3`–`12` Excel workbooks; `5` derived single-cell tables (`32,882` to `191,241` cells each) linked via on-chain `prov:Activity` → `prov:used`.
- **Role of Authors' R/Rmd Code:** Resolved internal Broad *Taiga* pointers to public archives and recovered exact ANOVA / linear-model formulas where Methods prose was abbreviated.

---

### Slide 7 — Three Execution Paths and Their True Epistemic Shapes (§3.1)
- **Visual:** Comparison table contrasting *Statistical Computation* (`O+D`) against *Formal Proof Reduction* (`V`, `V+O`):
  1. **In-Kernel `eigenius-statistics` (`29` `SampleSet`s):** Wilcoxon, Welch/Student *t*, Spearman, PPV/sensitivity, nested & crossed two-way ANOVAs; gated byte-for-byte and for exact `prov:used` coverage by `extract_samplesets.py --check`.
  2. **Containerized `eigenius-r` (`18` programs):** `limma`, `fgsea`, `lme4`, `emmeans` over 32k–191k single-cell rows and 1.6 GB `.rds`; gated against `08a-program-provenance.esl` so every input file is an explicit `Asserts(file)` premise and outputs match declared predicates.
     - *Crucial distinction:* Both statistical paths produce $\mathrm{App}(\mathrm{Declared}(f : I \to O), \mathrm{Observed}(\mathit{input})) \implies \{\mathit{Observed}, \mathit{Declared}\}$ (`O+D`), **never** `Verified`, because model specification $f$ is an empirical modeling commitment.
  3. **In-Kernel `eigentt:logic_kernel` Reductions (`10` theorems in `03a` & `09`):**
     - Exact rational NbE (`ontologies/rational/rational.esl`, `MAX_BITS = 4096`) + `eigentt:reduce` + `eigentt:apart`:
     - Pure `V`: rational cancellation ($\forall x\,y,\; x = y \to x - y = 0$) & catalytic-domain disjointness (`WRN E84A` aa `84` $\in [38, 236]$ vs. `K577M` aa `577` $\in [500, 859]$).
     - `V+O`: folding `680` screened cell lines (`51` MSI, `541` MSS, `3` indeterminate, `14/14` rare-MSI `MMR_loss`) and `18` Fig. 2d xenograft mice (`5, 5, 4, 4`) over `Observed` cohort snapshots.

---

### Slide 8 — Audit Findings: Why Exact Numerical Target-Checking Mattered (§3.2)
- **Visual:** 4-row findings scorecard (`Published Text` vs. `Recomputed Result` vs. `Diagnosis`; full catalog in [03-recompute-findings.md](03-recompute-findings.md)):
  - **F1 — Sample Count & Clamped *P* Error (ED Fig. 2a):** Published *"r = −0.74, n = 54, P < 2.2e-16"*; actual intersection in Supp. Table 1 is **`n = 51`** (`54` came from ED Fig. 2b) and exact permutation **`P = 1.7 × 10⁻⁹`** (R `cor.test` AS 89 clamp).
  - **F3 — Caption Panel Shift & 6-Trap Lesson (ED Fig. 10c/f):** All 6 viability & clonogenic *P* values reproduce to 2–3 s.f. (`5.74e-20`, …), exposing repeated caption letter `c` (`a, b, c, c, d, e`) and unstated `shWRN`-only restriction. *Lesson:* naive wiring gave $P \approx 7 \times 10^{-5}$—still "significant," so a loose `P < 0.05` check would have silently passed the wrong data!
  - **F4 — Unit of Replication (ED Fig. 3b):** Fixed-effects `guide` (`25 df` technical wells, `P = 2.7e-19`) vs. random biological-replicate `lme4` (`3 df` guides, `P = 5.0e-4` KM12, `P = 0.011` OVK18)—encoded as parallel `sum_l` branches on `C-VAL`.
  - **F14b — Quantification Nuance (ED Fig. 6a/d):** Pan-nuclear $\gamma\text{H2AX} \ge 12{,}000$ sentinel shift in `KM12`/`SW48` vs. countable discrete foci in `OVK18`.

---

## Act III — From JATS XML to Kernel-Checked EigenTT Propositions

### Slide 9 — Argument-Following Document Model & CNL Decomposition (§4.1–4.3)
- **Visual:** Transformation flow from a multi-clause *Nature* paragraph + `<xref>` tags into D101 `enc:DiscourseUnit`s and short CNL clauses:
  - **D101 Document Graph (`1,524` resources):** `50` sections, `81` paragraphs, `531` `enc:DiscourseUnit`s (each attributed via `prov:DeclarationTrace` to `wdoc:authors`), `49` bibliography works, `230` `<xref>` character-offset spans.
  - **Interleaved Scientific Narrative:** All `14` Figure & Extended Data Figure captions interleaved beside the body paragraphs that invoke them across the 6 scientific stages.
  - **Pre-Parse Normalization:** `53` Schwartz-Hearst glossary definitions + `38` atomic figure/panel/table designators (`wrn-doc-panels.esl`).
  - **100% Unit Decomposition:** `531 / 531` discourse units → **`740` CNL sentences** (median `11` tokens, max `25`), anchored to character spans and citations.

---

### Slide 10 — Categorial Parsing with Dependently Typed Semantics, Disambiguation & Fail-Closed Cuts (§4.4)
- **Visual:** Parse funnel (`740` CNL sentences → Dependent Categorial Grammar (DCG) forest over WordNet 3.0 + UMLS + HPO → cached contextual sense/reading selection → EigenTT kernel type-check → `694` landed claims + `46` explicit `enc:CutItem`s).
- **Key Points:**
  - Categorial chart parser (`kernel/src/dcg`, Chatzikyriakidis & Luo 2020) mapping `lexicon:Cat` categories via a Curry–Howard homomorphism ($\llbracket\cdot\rrbracket : \mathrm{Cat} \to \mathrm{EigenTT}$) into Modern Type Theory semantic trees: common nouns as types with ontological subtyping, event-free verbal polyadicity, gradable comparatives, and physical units of measure (`5 min`, `100 mg/kg`, `mm^3`).
  - Contextual sense ranking & reading selection resolves lexical polysemy (*plot*, *line*, *guide*, *screen*); cached in `ranks.json` / `selections.json.gz` for deterministic offline replay with zero network calls.
  - **Fail-Closed Discipline:** Unparseable or unfaithful candidates emit explicit `enc:CutItem`s (`46 / 740`, `6.2%`) rather than silently landing a distorted proposition (`95.1%` of discourse units land $\ge 1$ claim; Abstract `100%`).

---

### Slide 11 — Biological Entity Alignment & 100% CiTO Bibliography (§4.5)
- **Visual:** Mini knowledge-graph neighborhood around `WRN_Q14191` (`exo 38–236`, `helicase 500–859`), alleles `WRN_E84A` & `WRN_K577M`, cell line `KM12`, and Swanson et al. (2004) `[14]`:
  - **`wrn-domain-entities.esl` (`235` resources):** `117` canonical entities (`35` HGNC/Entrez genes, protein domains & alleles, `3` DDR phosphosites, `12` DepMap cell lines with `27` observed dependency scores, organoid, `18` CRISPR/shRNA reagents, `25` datasets/tools).
  - **`wrn-entity-alignment.esl` (`357` resources):** `90` kernel-checked `align:DenotesEntity` bridges + **`49 / 49` (`100%`)** CiTO-typed citations (`obtains_background_from`, `uses_data_from`, `uses_method_in`, `agrees_with`).

---

## Act IV — Evidence Algebra, Counterfactual `support`, and the 7-Swatch Code

### Slide 12 — Lesson 1: LLM-Authored Claim Grounding, Adversarial Audit & `wdoc:encoding_agent` Attribution (§5.1–5.2)
- **Visual:** Before/After diagram of a clonogenic wash sentence (`#methods/clonogenic-assay.p0.s4`; full review log in [07-prose-encoding-and-reader-review.md](07-prose-encoding-and-reader-review.md)):
  - **Why Syntactic Type-Checking Alone Could Not Police an Encoding LLM:** First LLM-authored `build_claim_bridges.py` used a section/paragraph heuristic emitting `E_thread -> P_sentence` for every sentence. Well-typed in `Prop` (`0` errors)—yet toggling off the competition ANOVA turned the *5-minute water wash* `Unsupported`, and `wdoc:authors` appeared nowhere!
  - **Proposer → Independent Read-Only LLM Reviewer (×2) → Human Boundary Rulings:**
    - Flipped `build_claim_bridges.py` to **conservative default `authors`** + audited opt-in tables (`CHAIN_READOUTS`, `CITATION_READOUTS`, `EXEMPT_LOCATORS`), checking every candidate against raw `.csv`/`.xlsx` files and R scripts, closing 8 chain/R-output gaps, and escalating 5 boundary claims to human rulings before freezing the deterministic generator:
    - **`authors` (`605` claims):** `app(declared(reading), declared(wdoc:uXXXX))` — protocols, legend prose, null controls, unmodeled numbers, and interpretations rest on `wdoc:authors` + encoder parse.
    - **`chain` (`63` claims):** exact chain certificates across `V` (`1`), `O` (`2`), `V+O` (`6`), `V+D` (`3`), `O+D` (`46`), and `V+O+D` (`5`) — **no `sum` fallback to `authors`**.
    - **`citation` (`4` claims):** imported literature warrants (`[1]`, `[14]`, `[17]`, `[20]`), plus **`22` D103 `ExemptionRecord`s** and **`24` D103 `CompressionRecord`s** (`--check-compression-gate`).
  - **Honest On-Chain Division of Trust:** The kernel mechanically checks `P_k : Prop` and every cited chain certificate `R`, while every semantic bridge (`R -> P_k`) is committed as an unproved `Declared` resource attributed via `prov:DeclarationTrace` to **`wdoc:encoding_agent`**.

---

### Slide 13 — Deriving the Counterfactual Graph from Kernel `support` (§5.3)
- **Visual:** Semiring equations on the left; concrete edge-audit examples (`L`, `P`, `A`, `N` from [08-counterfactual-edge-calls.md](08-counterfactual-edge-calls.md)) on the right:
  - **Positive Boolean Semiring Projection ($\mathrm{PosBool}[X]$, Green et al. 2007):**
    - `app(a, b)` multiplies alternatives (conjunctive: needs rule *and* premise);
    - `sum_l(a, b)` unions alternatives (disjunctive: independent lines of evidence; departs from Artemov's unilateral $+$ axiom by requiring checked certificates on **both** branches at commit);
    - Counterfactual valuation under disabled leaf-set $S \subseteq X$ holds $\iff \exists A \in \mathrm{support}(j),\; A \cap S = \emptyset$.
  - **52-Edge Counterfactual Audit:**
    - Kept **Data Lineage (`L`)** (e.g., `OBS-MSI` → sample sets & `limma`), **Premises/Positive Controls (`P`)** (WT rescue `D-ONTARGET` required for `D-HELICASE`; functional repair `D-HCR` required for `C-MMR`), and **Alternatives (`A`)** (`C-WRN` × 4, `C-VAL` × 2, `C-APOP` × 2, `C-DSB` × 2).
    - Dropped **`13` Narrative-Order-Only (`N`)** edges (e.g., *in vitro* `C-VAL` motivated *in vivo* `C-VIVO`, but `C-VIVO` stands independently).
  - **Zero Hand-Authored Viewer Edges:** `39` nodes, `40` transitively reduced edges, `145` switches + `4` locked `Verified` leaves, and `32` minimal alternatives on `C-MAIN` derived mechanically from `--emit-support`.

---

### Slide 14 — Lesson 2: Deleting Scalar Grading for the 7-Swatch Ground Algebra (§5.4)
- **Visual:** 3-set Venn / 7-swatch palette table over $\{\mathit{Verified}, \mathit{Observed}, \mathit{Declared}\}$ with live WRN claim/unit/node counts:
  - **Why 4-Tier Scalar Grading (`Declared < Derived < Recomputed < Observed`) Was a Bug:**
    1. *False hierarchy:* `Observed`, `Declared`, and `Verified` are orthogonal kinds, not ranks—and statistical plans (`O+D`) are never `Verified`.
    2. *Information erasure:* hid that model-based conclusions require *both* data and modeling declarations.
    3. *Static under counterfactuals:* disabling one `sum_l` branch could not dynamically shift ground composition.
  - **All 7 Non-Empty Ground Combinations Inhabited on WRN:**
    - `V` Emerald (`1` claim / `1` node `V-STRUCT`) · `O` Steel Blue (`2` claims / `1` node `OBS-MSI`) · `D` Purple (`609` claims / `432` units / `3` nodes)
    - `O+D` Amber (`46` claims / `27` nodes) · `V+O` Teal (`6` cohort-fold claims / `1` node `V-COHORT`) · `V+D` Olive-Lime (`3` claims / `1` node `L-SEPARABLE`)
    - `V+O+D` Indigo (`5` claims / `5` synthesis & biomarker nodes, incl. `C-MAIN`)

---

## Act V — Unified Stack, Live Workbench & Takeaways

### Slide 15 — The 25-Layer Validated ESL Stack (§6.1)
- **Visual:** Three-stratum horizontal layer stack sitting atop the 22-layer bootstrap & aligned WordNet/UMLS/HPO snapshot:
  - **Layers 1–5 (Domain & Alignment Ontologies, `104` resources):** `variant`, `structure`, `align`, D103 compression/exemption schemas.
  - **Layers 6–18 (Empirical, Proof & Argument Chain, `1,438` resources):** oncology vocabulary, `18` literature warrants, `29` file/table observations, `18` wrapped-R specs, `29` `SampleSet`s + SAPs, `698` typed cohort rows + `10` `Verified` theorems, `39`-node argument chain.
  - **Layers 19–25 (Prose, Entities & Claim Bridges, `7,546` resources):** D101 document graph, `38` panel designators, `694` EigenTT claims + `46` cuts, `117` entities, `90` alignments + `49` CiTO citations, `672` claim bridges + `24` compressions + `22` exemptions.
  - **Single-Pass Verification:** `validate-esl-chain --check-compression-gate --emit-support` → **`9,088` resources, `0` errors**.

---

### Slide 16 — Live Demo / Walkthrough: Three-Tab Epistemic Reader (§6.2)
- **Visual:** Annotated 3-panel UI tour (or live browser switch to `/examples/wrn-helicase/`):
  1. **Tab 1 — Publication Reader & Context Inspector:**
     - Click a multi-clause sentence (`#body.p2.s0` or `#body.p1.s4`): inspect per-clause CNL badges, hover WordNet/UMLS/HPO symbols in *EigenTT*, click `verified(...)` / `observed(...)` / `declared(...)` chips in *ESL Bridge*.
     - Toggle the **Findings (`5`)** lens and **Focus Mode** (`▲` premises / `▼` conclusions).
  2. **Tab 2 — 6-Stage Argument Map:**
     - Toggle off NGS `OBS-MSI` (`wrn_supplementary_table_1`): watch `C-WRN` survive via GDSC multiplex-PCR (`D-GDSC`) while NGS-only claims turn `Unsupported` (`#F43F5E`); inspect `🔒 PROOF` badges on `V-STRUCT` and `V-COHORT`.
  3. **Tab 3 — Data & Recomputations Workbench:**
     - Inspect side-by-side *Published vs. Eigenius Recomputed* cards (`F1`, `F3`, `F4`) and the `16` interactive plots computed from pinned slices.

---

### Slide 17 — Three Takeaways for Reproducible & AI-Assisted Science (§7)
- **Visual:** Three bold takeaway cards with supporting numbers:
  1. **`~81%` of a paper (`432 / 531` units) is `{Declared}` — and showing that honestly is the feature.** Visually separating author protocol/narrative scaffolding from the `51` proof- and data-backed units directs human and AI review straight to the load-bearing empirical spine.
  2. **Display Source Data without exact numerical target-matching hides wiring and replication traps.** Requiring exact reproduction of `5.7e-20` (rather than `P < 0.05`) caught shifted sheets, stripped exponents, and technical-vs-biological replication (`25 df` vs. `3 df`).
  3. **Narrative order is not evidential dependence.** Dropping `13` story-order edges and deriving the DAG mechanically from kernel `support` ensures UI counterfactuals never drift from machine-checked certificates.

---

### Slide 18 — Open Directions & Q&A (§7.4)
- **Next Fidelity Tier:**
  - **Semantic compression proofs:** Upgrading `align:CompressionRecord` from structural caveat-checklist verification to semantic/Lean 4 entailment discharge over EigenTT summary propositions.
  - **Human reading adjudication & grammar closure:** Auditing LLM-selected readings and closing the remaining `46` fail-closed `enc:CutItem`s (e.g., factive *Although* / *Because* subordinators).
  - **Experimental-design governance claims:** Promoting methodological disclosures (blinding, sample-size pre-calculation) from D103 exemptions to first-class formal metadata propositions.
- **Links / QR Codes:** Live Epistemic Reader (`/examples/wrn-helicase/`), Technical Report (`/research/papers/wrn-epistemic-reader/`), and GitHub repository (`eigenius/eigenius`).

---

## Optional 12-Slide Fast-Track (20-Minute Version)
If adapting for a shorter conference slot:
- Merge **Slides 3 & 4** (Three Questions + Three Kernel Invariants);
- Merge **Slides 5 & 6** (Pipeline + Pinned Artifacts);
- Merge **Slides 9, 10 & 11** into a two-slide *JATS-to-EigenTT & Entity Alignment* sequence;
- Merge **Slides 15 & 16** (25-Layer Stack summary banner atop the Live Demo slide);
- Merge **Slides 17 & 18** (Takeaways + Next Steps).
