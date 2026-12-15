# Plan: Closing the `Verified` Grounds Gap in the WRN Epistemic Reader

**Status:** Implemented (`25` layers, `9,088` resources, `0` errors; all `7 / 7` ground combinations inhabited across claims, discourse units, and Argument Map nodes)  
**Scope:** Kernel rational/collection reductions, WRN chain `Verified` proof judgements, and Epistemic Reader surfacing across `V`, `V+O`, `V+D`, and `V+O+D`

---

## 1. Motivation and Current Baseline

The Epistemic Reader now renders a discrete **7-swatch ground-combination color code** over the non-empty subsets of $\{\mathit{Verified}, \mathit{Observed}, \mathit{Declared}\}$. On the current WRN chain (`24` layers, `8,315` resources), only three of the seven combinations are inhabited (`O`, `D`, and `O+D`), while the four combinations containing `Verified` (`V`, `V+O`, `V+D`, `V+O+D`) have count `0`.

Auditing the kernel and ontologies shows that **almost all of the machinery required to inhabit those four combinations is already built and tested**:

1. **`Verified` witness synthesis and type-checking are live** (`ontologies/justification/justification.esl`, `kernel/src/layer/witness_admission.rs`):
   - **In-kernel proofs (`eigentt:logic_kernel`):** Any proposition-bearing resource carrying `justification:proof_judgement = holds(eigentt:logic_kernel, type_expr(t), type_expr(P))` is type-checked during `Validator::validate()` and mints `witness:IsVerifiedAs(iri, P)` for downstream `verified(iri, P)` leaves (already used in `experiments/pmi-registry/06-syn-26-002.esl` and `07-syn-26-002-conclusions.esl`).
   - **External Lean 4 proofs (`eigenius-lean`):** `crates/eigenius-lean` externalizes EigenTT propositions to `nanoda` expressions, checks `.olean` exports, and commits `prov:VerificationTrace` judgements (tested end-to-end, including a `V+O+D` mixed certificate, in `crates/eigenius-lean/tests/notebook_fixture_test.rs`).
   - **Factivity firewall:** `emit_from_proof_judgement` and `emit_from_trace` explicitly refuse certificate judgements (`Grounds(P)`), making it impossible to launder a `Declared`-backed conclusion into a `Verified` leaf.
2. **Exact bounded rationals and axiom-head NbE reduction are live** (`kernel/src/numeric.rs`, `kernel/src/nbe/unit_ext.rs`, `kernel/src/nbe/val.rs`):
   - `numeric::Rational` (`BigRational`) is canonical on construction (`gcd == 1`, `den > 0`), structural under `Eq` and `Ord`, exact on decimal literals (`0.05r` $\mapsto$ `1/20`), and bounded at **`MAX_BITS = 4096`** before and after construction so no term can request unbounded bignum work.
   - `Exp::LitRat`, `Val::LitRat`, `core:bigint <: core:rational`, D47 wire serialization, and `eigentt:apart(core:rational, x, y)` are already wired end-to-end.
   - `Val::app_impl` (`kernel/src/nbe/val.rs:475`) already hosts `try_reduce_unit(&n)` using `nanoda`'s axiom-head reduction pattern: operators are ordinary declared ESL `axiom`s recognized by IRI when applied to closed literals, requiring **zero new `Exp` AST variants and zero D47 wire-format changes**.
3. **Collection evaluation and support/UI projection are live**:
   - `RVal::Array` already marshals to `Val::List` (`kernel/src/nbe/eval/marshal.rs:91`), and `Exp::Map` / `Exp::Reduce` already type-check and fold `Val::List` in NbE (`kernel/src/nbe/eval/mapreduce.rs`).
   - `validate-esl-chain --emit-support`, `prose/grounds_support.py`, `website/src/scripts/wrn-reader.ts`, and `website/src/styles/wrn-reader.css` already project and style all seven combinations.

---

## 2. How Big Is the Remaining Arithmetic Gap Really?

Because `numeric::Rational`, `MAX_BITS`, `Val::LitRat`, `eigentt:Eq` / `refl` / `J` / `apart` / `field`, `Val::List`, `Exp::Map` / `Exp::Reduce`, and the `Val::app_impl` axiom-reduction hook already exist, **closing deterministic rational arithmetic, threshold inequality checks, and finite cohort/vector reductions in-kernel is a ~250–350 LoC delta in `kernel/src/`—with no external Lean 4 daemon or build step required.**

### 2.1 Exact Kernel Delta (Three Small Slices)

| Slice | Files Touched | Est. Size | What It Adds |
|---|---|---:|---|
| **K1. Closed Rational Arithmetic & Order Reduction** | `kernel/src/nbe/rat_ext.rs` (new), `kernel/src/nbe/val.rs`, `kernel/src/ontology/well_known.rs`, `ontologies/units/units.esl` (or bootstrap `rational.esl`) | `~130 LoC` | Recognizes axiom heads in `Val::app_impl` beside `try_reduce_unit`:<br>• **Field ops** (`core:rational -> core:rational -> core:rational`): `add`, `sub`, `mul`, `div` (plus unary `neg`, `abs`). Built via `Rational::new(...)`, inheriting the `MAX_BITS = 4096` overflow refusal automatically; `div(x, 0r)` stays neutral (`None`) rather than manufacturing a value.<br>• **Decidable comparisons** (`... -> core:boolean`): `lt_b`, `le_b`, `eq_b` on `Val::LitRat` (plus `str_eq_b`, `bool_and`, `bool_or`, `bool_not`, `cond` for filter predicates), reducing on closed literals to `Val::LitBool`.<br>• **Quantity order bridge** (closing D95 slice 6 noted at `ontologies/units/units.esl:64`): boolean/definitional bridge for `units:Quantity(u)` comparisons when $\pi$-exponents match (`factor_pi == 0`), so `Lt(x, y)` defined as `eigentt:Eq(core:boolean, lt_b(x, y), true)` is proved by `eigentt:refl(true)` and refuted by `eigentt:apart(core:boolean, false, true)`. |
| **K2. `PropAccess` Marshalling for `core:rational` & `core:unit`** | `kernel/src/nbe/eval/marshal.rs`, `kernel/src/nbe/eval/mod.rs` | `~25 LoC` | `Rational` and `Unit` serialize on resources as canonical strings (`RVal::String`), and `string_role_of` currently maps every non-IRI string property to `Val::LitString`. Extending `string_role_of` (`field_encoding_of`) to inspect `core:data_type` for `core:rational` ($\mapsto$ `Val::LitRat`) and `core:unit` ($\mapsto$ `Val::LitUnit`) makes `eigentt:field(res, prop)` return first-class numbers/units. |
| **K3. Surface & D47 Codec Wiring for `Map` / `Reduce` (or Inductive Lists)** | `kernel/src/esl/compile.rs`, `kernel/src/esl/print.rs`, `kernel/src/program/eigentt_type_mirror.rs`, `ontologies/core/core-ontology.json` | `~120 LoC` | `Exp::Map` and `Exp::Reduce` already exist in `Exp`, `check_infer`, `eval` (`mapreduce.rs`), `subst`, `positivity`, and `readback`, but lack ESL surface spellings (`eigentt:map`, `eigentt:reduce`) and D47 `eigentt:Term` constructors. Exposing them lets NbE fold a `Val::List` array (e.g., 1,415 cell-line records or a `SampleSet` numeric vector) in milliseconds without building 1,415-deep nested cons trees. |

### 2.2 Division of Labor: In-Kernel NbE vs. Lean 4 (`eigenius-lean`)

With K1–K3 in place, the boundary between the native EigenTT checker and Lean 4 becomes clean and principled:

- **In-Kernel (`eigentt:logic_kernel`):** Deterministic closed rational arithmetic (`37 + 14 = 51`, `28 / 31 = 0.9032…`, fold-changes, means/medians over finite vectors), threshold inequalities (`PPV > 0.90r`, `P < 0.05r`), finite table filtering and cohort counting (`Reduce`), resource-field disequality (`WRN_E84A` pos `84 != 577` `WRN_K577M`), and higher-order intuitionistic logic combinators (conjunction/modus-ponens synthesis, universal instantiation, contraposition). Checked directly by `validate-esl-chain` with zero external tooling.
- **Lean 4 (`eigenius-lean` via `nanoda`):** Universal theorems over unbounded domains ($\forall n$, arbitrary sample sizes), real/transcendental analysis ($p$-value tail bounds, log-likelihood properties), linear algebra, and mechanized statistical meta-theorems. When we later add such theorems to WRN, `validate-esl-chain` gains an optional `--lean-exports <path>` flag invoking `eigenius_lean::checker` (pure Rust `nanoda_lib`, no `lean` binary required at check time) to verify `prov:VerificationTrace` payloads offline.

---

## 3. Epistemic Design Pattern: Keeping `V+O` Genuinely Dependent on `Observed`

A subtle type-theoretic pitfall must be avoided when proving cohort counts or summary statistics over observed datasets:

- **The pitfall (accidental pure `V`):** If a chain resource `wrn:supp1_snapshot` stores all 1,415 rows in a public property and `eigentt:field(wrn:supp1_snapshot, rows)` unfolds definitionally in the global environment without requiring an observation premise, then `refl(51r)` proves `Eq(count_msi(field(wrn:supp1_snapshot, rows)), 51r)` as a pure `{Verified}` theorem about the *resource definition itself*. No `observed(...)` leaf appears in the certificate, so toggling off `OBS-MSI` (`wrn_supplementary_table_1`) in Tab 2 would fail to invalidate the sentence!
- **The sound pattern (`App(Verified, Observed)` $\mapsto$ `V+O`):**
  1. **Typed observation predicate:** Define `wrn:HasCohortRows(dataset : ingest:PinnedExternalFile, rows : List(wrn:CohortRow)) : Prop` (or `stats:HasSampleValues(ss, vec)`).
  2. **`Observed` leaf:** The ingest/extraction step commits an observed resource `wrn:obs_supp1_cohort` carrying `eigentt:proposition = type_expr(wrn:HasCohortRows(wrn:ds_supp1, <concrete_rows>))`, witnessed by a `prov:ObservationTrace` whose `prov:was_generated_by -> prov:used` links to `wrn:ds_supp1` (and is gated byte-for-byte against `wrn_supplementary_table_1.csv` by `extract_samplesets.py --check`).
  3. **`Verified` reduction theorem:** Define the domain claim as `def wrn:ScreenedMSICount(ds, n) : Prop = exists rows, HasCohortRows(ds, rows) /\ Eq(core:rational, count_screened_msi(rows), n)` (using impredicative/constructive pair or `Sig`/inductive existential), and prove in `eigentt:logic_kernel`:
     ```esl
     // Kernel evaluates count_screened_msi(<concrete_rows>) == 51r during type-checking
     // so eigentt:refl(51r) discharges the arithmetic obligation with zero Declared axioms.
     thm_supp1_msi_51 :
         wrn:HasCohortRows(wrn:ds_supp1, <concrete_rows>) -> wrn:ScreenedMSICount(wrn:ds_supp1, 51r)
     ```
  4. **Composed conclusion:**
     ```esl
     app(verified("urn:eigenius:pub:wrn:thm_supp1_msi_51", ...),
         observed("urn:eigenius:pub:wrn:obs_supp1_cohort", ...))
     ```
     This term has support **`{Verified(thm_supp1_msi_51), Observed(obs_supp1_cohort)}`** (`V+O`), relies on **zero `Declared` statistical or modeling assumptions**, and automatically turns `Unsupported` when `OBS-MSI` is switched off.

---

## 4. Concrete WRN Targets Across All Seven Ground Combinations

To exercise the full 7-swatch algebra honestly—without fabricating artificial claims—we keep existing pure observations (`O`), declarations (`D`), and model-based statistical inferences (`O+D`) intact while upgrading the specific WRN claims whose logic or arithmetic is genuinely deterministic:

| Swatch | Ground Set | Concrete WRN Claims & Nodes | Certificate Structure |
|---|---|---|---|
| **`V`** | `{Verified}` | **Structural & allelic distinctness lemmas** used in Stage 2/4: e.g., `wrn:thm_e84a_ne_k577m` (`WRN_E84A` position `84` $\neq$ `WRN_K577M` position `577` and exonuclease `[38, 236]` disjoint from helicase `[500, 859]` via `eigentt:field` + `eigentt:apart` + `rat:lt_b`), and RecQ paralog HGNC ID distinctness (`WRN != BLM, RECQL, RECQL4, RECQL5`). Also applicable to pure definitional/taxonomic prose claims whose reading bridge is a `readout_claim_*` over a proved structural lemma. | `verified(thm, P)` |
| **`O`** | `{Observed}` | **Direct single-record cell-line annotation lookups** requiring no aggregation: e.g., claim `#259` (`KM12` is MSI and `TP53_null` in Supplementary Table 1). | `observed(obs_km12_row, P)` *(with linguistic `readout_claim_*` discounted as today)* |
| **`D`** | `{Declared}` | **606 `authors` claims** (Methods protocols, legend descriptions, null observations, interpretations), **7 `citation` claims**, and pure literature/hypothesis nodes (`L-SL`, `H1-MSI`, `R-TELO`). | `app(declared(reading), declared(wdoc:uXXXX))` or `declared(wrnlit:*)` |
| **`O+D`** | `{Observed, Declared}` | **Parametric, mixed-effects, and empirical-Bayes statistical inferences** (`limma`, `fgsea`, `lme4`, `emmeans`, two-way ANOVA) where the model specification $f : I \to O$ is an empirical modeling commitment rather than a mathematical tautology. | `app(declared(plan_or_prog), observed(input))` |
| **`V+O`** | `{Verified, Observed}` | **Deterministic cohort-count and partition reductions** over pinned tables:<br>• `#47`: `51` unique MSI (`37` predominant + `14` rare) and `541` unique MSS screened cell lines in Supp. Table 1;<br>• `#48`: `3` indeterminate cell lines excluded;<br>• `#85–#86`: `14` rare-lineage MSI lines = `6` leukemia + `2` prostate + `6` singletons;<br>• `#90`: `14 / 14` rare-lineage MSI lines carry `MMR_loss == "1"`;<br>• `#694`: KM12 xenograft per-arm animal counts (`5, 5, 4, 4` across `18` mice in `MOESM3`). | `app(verified(count_reduction_thm), observed(pinned_table_rows))` |
| **`V+D`** | `{Verified, Declared}` | **Deductive inference over declared literature/domain premises** with no dataset leaf: e.g., deriving specific enzymatic mutant test obligations from `wrnlit:lit_wrn_separable` (`Swanson et al. 2004`, `Declared`) combined with the proved allelic/domain disjointness theorem `wrn:thm_e84a_ne_k577m` (`Verified`), or proved logical contraposition/elimination lemmas applied to `L-SL`. | `app(app(verified(deduction_lemma), declared(lit_warrant)), verified(allele_distinct))` |
| **`V+O+D`** | `{Verified, Observed, Declared}` | **Two organic sites on the main argument DAG:**<br>1. **Biomarker classification (`D-BM`, ED Fig. 1d/e):** Exact rational PPV / sensitivity calculation over the observed `SampleSet` threshold (`28 / 31 = 90.3%` at `avg_WRN_dep < -0.5r`, proved via `V+O`) composed with the `Declared` clinical-biomarker comparative bridge (`D`).<br>2. **Deductive multi-premise synthesis (`C-MAIN` / structure-function elimination):** Replacing pure conjunction/modus-ponens glue declarations (where the rule merely packages $A \to B \to C \to A \land B \land C$) with a `Verified` logical synthesis lemma applied to empirical `O+D` sub-conclusions (and/or `V+O` cohort premises). | `app(declared(bio_bridge), app(verified(ppv_thm), observed(sampleset)))` |

---

## 5. WRN Pipeline and Epistemic Reader Plumbing

Once Slices K1–K3 land in the kernel, only four small downstream updates (`~80–100 LoC` total) are required in the WRN build and UI:

1. **Deterministic extractor gate (`experiments/publications/wrn-helicase/extract/extract_samplesets.py`):**
   - Emit the typed cohort-row / vector observation layer (e.g., `chain/03a-typed-observations.esl`) from the SHA-256-pinned `wrn_supplementary_table_1.csv` and `wrn_sourcedata_Fig2_MOESM3.xlsx` slices, and verify byte-for-byte reproducibility under `extract_samplesets.py --check` and `wrn_sampleset_pin.rs`.
2. **Term extractor (`experiments/publications/wrn-helicase/prose/chain_terms.py` & `build_claim_bridges.py`):**
   - `chain_terms.block()` already copies `verified(...)` subtrees verbatim. Update `chain_terms.applied()` (`~8 LoC`) to recognize theorem resources carrying `justification:proof_judgement` and emit `verified(iri, prop)` instead of `declared(iri, prop)`.
3. **Validator support metadata (`crates/eigenius-encoding/src/bin/validate-esl-chain.rs`):**
   - `--emit-support` already outputs `"ground": "verified"` leaves. Optionally add a `"verified"` metadata map in `grounds-support.json` recording the proof's logic IRI (`eigentt:logic_kernel` vs. `lean:logic_lean4`) so the reader can display *which* checker verified each theorem leaf.
4. **Epistemic Reader UI (`website/src/scripts/wrn-reader.ts`):**
   - **ESL Bridge inspector:** Highlight `verified("...", ...)` tokens as interactive emerald chips with hover popovers showing the theorem description, proposition, and checking logic (`eigentt:logic_kernel`), matching `declared(...)` and `observed(...)`.
   - **Tab 2 Counterfactual Switchboard:** Render `Verified` leaves in a dedicated *"Machine-Checked Proofs (`Verified`)"* group with a lock badge (`🔒 Verified by kernel`) rather than a revocable trust toggle by default (with an optional *"Allow suppressing formal proofs"* toggle if a user wants to test branch redundancy across `sum_l` alternatives).

---

## 6. Execution Phases and Decisions

### Phased Rollout

- **Phase 1 — Zero-Kernel-Change Prototype (`V`, `V+D`, `V+O+D`):**
  - Using *existing* `eigentt:Eq`, `refl`, `J`, `field`, `apart`, and lambda proof terms in `eigentt:logic_kernel` (matching `experiments/pmi-registry/06-syn-26-002.esl`), author allelic/paralog disequality proofs (`V`), literature+disequality deductions (`V+D`), and a verified conjunction/elimination synthesis step (`V+O+D`), plus the `chain_terms.py` and `wrn-reader.ts` `verified(...)` popover support.
- **Phase 2 — Kernel Rational & Fold Reduction (`K1`–`K3`) + Cohort & Biomarker Proofs (`V+O`, `D-BM` `V+O+D`):**
  - Land `rat_ext.rs` (`add`, `sub`, `mul`, `div`, `lt_b`, `le_b`, `eq_b`), `marshal.rs` (`core:rational` / `core:unit` `PropAccess`), and ESL `eigentt:map` / `eigentt:reduce`.
  - Generate the checked `03a-typed-observations.esl` cohort/biomarker slice and prove the Supplementary Table 1 (`#47`, `#48`, `#85`, `#86`, `#90`), xenograft (`#694`), and biomarker PPV/sensitivity (`D-BM`) reductions, lighting up all **7 / 7** ground-combination swatches simultaneously.
- **Phase 3 — Optional Offline Lean 4 Verifier Hook (`--lean-exports`):**
  - Wire `eigenius_lean::checker` (`nanoda_lib`) into `validate-esl-chain` for universal statistical theorems (e.g., exact Wilcoxon rank-sum / Spearman $\rho$ arithmetic over `SampleSet` arrays).

### Resolved Design Decisions

1. **Website incorporation:** Publish [09-epistemic-reader-technical-report.md](file:///home/hm/src/eigenius/eigenius/experiments/publications/wrn-helicase/docs/09-epistemic-reader-technical-report.md) as a Starlight page under `/research/papers/wrn-epistemic-reader/` and link to it from `/research/` and `/examples/wrn-helicase/`.
2. **Rational axiom namespace (Slice K1):** Dedicated bootstrap `ontologies/rational/rational.esl` layer (`namespace rat = "urn:eigenius:rational"`) loaded immediately before `ontologies/units/units.esl` in `BOOTSTRAP_CHAIN`.
3. **Collection folding surface (Slice K3):** Expose the existing `Exp::Map` and `Exp::Reduce` AST nodes in ESL (`eigentt:map`, `eigentt:reduce`) and the D47 `eigentt:Term` codec (`Map`, `Reduce` constructors in `ontologies/core/core-ontology.json`). *(Note: because editing `BOOTSTRAP_CHAIN` and `core-ontology.json` advances `bootstrap::current_manifest()`, we also reseed a fresh aligned lexicon snapshot via `scripts/reseed-chain.sh` for `--snapshot` validation.)*
4. **Tab 2 switchboard behavior for `Verified` leaves:** Non-toggleable locked badge by default (since a machine-checked formal proof carries no revocable trust assumption).
