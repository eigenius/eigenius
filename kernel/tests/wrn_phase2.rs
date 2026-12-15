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

//! WRN Phase-2 wet-lab validation chain — the Declared experimental-design
//! reasoning (the rescue / control logic), kernel-type-checked.
//!
//! Builds core → reflection → prov → reasoning → statistics → reference →
//! bench-core → harness → `00-wrn-vocabulary` → `01-onco` → `02-literature` →
//! `wrn-program-inputs` → `08a-program-provenance` → `03` → `04` → `05` → `07`.
//!
//! `wrn_phase2_validation_chain_validates` asserts that the three Declared
//! experimental-design conclusions type-check:
//! - D-ONTARGET `OnTarget(WRN, MSI_viability)` (sgWRN-EIJ rescue logic)
//! - D-HELICASE `RequiresActivity(WRN, helicase)` (K577M fails to rescue)
//! - D-HELICASE `DispensableActivity(WRN, exonuclease)` (E84A rescues)
//!
//! `wrn_conclusions_project_their_alternatives` decodes the grounds terms of
//! C-WRN and C-VAL as the chain stores them and asserts the projections
//! `docs/guides/epistemic-stack.md` §7 and the Epistemic Reader report.

use std::sync::Arc;

use eigenius_kernel::context::{ExecutionContext, ExecutionMode};
use eigenius_kernel::esl;
use eigenius_kernel::justification::{
    cited_iris, is_fully_verified, leaves_of, support, survives_without, Ground,
};
use eigenius_kernel::layer::{Layer, LayerBuilder, LayerStorage};
use eigenius_kernel::nbe::term::Exp;
use eigenius_kernel::ontology::eigon_json;
use eigenius_kernel::ontology::iri::Iri;
use eigenius_kernel::program::eigentt_type_mirror::decode_judgement;

/// The kernel-recomputed (statistics-institution) conclusions: their
/// plan declarations and input observations are committed by the statistics institution's
/// AutoOnLoad, which this reasoning-only harness does not run, so they cannot
/// validate in-process. They are validated for real in
/// `eigenius-statistics/tests/wrn_phase1_recompute.rs`. Listed `pending` here so
/// the gate tolerates them while still enforcing every other conclusion.
const STATS_RECOMPUTED: &[&str] = &[
    "urn:eigenius:pub:wrn:concl_wrn_selective_recomputed",
    "urn:eigenius:pub:wrn:concl_refine_recomputed",
    "urn:eigenius:pub:wrn:concl_lineage_mutator_recomputed",
    "urn:eigenius:pub:wrn:concl_coloc_recomputed",
    "urn:eigenius:pub:wrn:concl_apop_shrna_recomputed",
    "urn:eigenius:pub:wrn:concl_hcr_recomputed",
    "urn:eigenius:pub:wrn:concl_recq_recomputed",
    "urn:eigenius:pub:wrn:concl_biomarker_recomputed",
    "urn:eigenius:pub:wrn:concl_p53_modulates",
    "urn:eigenius:pub:wrn:concl_val_recomputed",
    "urn:eigenius:pub:wrn:concl_cellcycle_recomputed",
    "urn:eigenius:pub:wrn:concl_apoptosis_recomputed",
    "urn:eigenius:pub:wrn:concl_mmr_restoration_recomputed",
    "urn:eigenius:pub:wrn:concl_rescue_wt_recomputed",
    "urn:eigenius:pub:wrn:concl_rescue_e84a_recomputed",
    "urn:eigenius:pub:wrn:concl_pcr_msi_recomputed",
    "urn:eigenius:pub:wrn:concl_lineage_dep_recomputed",
    "urn:eigenius:pub:wrn:concl_biomarker_lineage_recomputed",
    "urn:eigenius:pub:wrn:concl_refine_common_recomputed",
    "urn:eigenius:pub:wrn:concl_mmr_clonogenic_recomputed",
];

fn esl_against(source: &str, parent: &Arc<Layer>, name: &str) -> Arc<Layer> {
    esl_against_pending(source, parent, name, &[])
}

/// Build a layer from ESL, then replicate the live commit pipeline's AutoOnLoad
/// gate: every `justification:Conclusion` this layer adds MUST validate to
/// `Holds`, else the live loader would reject the layer (so a downstream lemma
/// citation of it would be unsound). Panics on a non-`Holds` sentence unless its
/// IRI is in `pending` — the documented exceptions whose witnesses are produced
/// out of band (the R runtime, or the statistics institution's AutoOnLoad, which
/// this in-process reasoning harness does not run). Without this gate a layer
/// could commit a never-validated conclusion (e.g. one whose rule references an
/// unloaded ontology) and a later sentence would trust it by IRI — the gap that
/// let wrn_phase5 pass without wrn-literature.
fn esl_against_pending(
    source: &str,
    parent: &Arc<Layer>,
    name: &str,
    pending: &[&str],
) -> Arc<Layer> {
    let resources = esl::compile(source, parent).unwrap_or_else(|errs| {
        panic!(
            "{name} failed to compile:\n{}",
            errs.into_iter()
                .map(|e| format!("  - {e:?}"))
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    let mut b = LayerBuilder::new(name, Some(parent.clone()));
    for r in &resources {
        b.add_resource(r.clone()).unwrap();
    }
    let layer = Arc::new(b.build(LayerStorage::in_memory()));

    // STRUCTURAL validation, which `LayerBuilder::build` does not run and
    // `esl::compile_against_layer` does not either — it compiles, it does not
    // validate. Without it the chain is checked only for its conclusions'
    // certificates, so a resource-typed property naming something nothing
    // resolves, a required property left off, or a deleted class all commit
    // clean here and fail on a real load. `00-wrn-vocabulary.esl`'s header
    // records that costing two months.
    let structural = eigenius_kernel::validation::Validator::new(layer.clone()).validate();
    assert!(
        structural.is_empty(),
        "{name}: the layer must validate structurally — the live loader runs this and \
         these tests did not, which is how the chain silently stopped loading once before. \
         {} error(s): {:#?}",
        structural.len(),
        structural.iter().take(10).collect::<Vec<_>>()
    );

    // Every conclusion's judgement must type-check. This ran `do_validate_justification` and
    // read a `Verdict`; the check it was reading moved to commit at P2, so it now reads the
    // errors Rule 21 produces — same check, taken from where it lives. The `pending` skip is
    // preserved exactly: those conclusions' witnesses arrive out of band.
    let sentence_class = "urn:eigenius:justification:Conclusion";
    let all_errors = eigenius_kernel::validation::Validator::new(layer.clone()).validate();
    for r in &resources {
        if !r.is_a().iter().any(|c| c.as_str() == sentence_class) {
            continue;
        }
        let iri = r.id().map(|i| i.as_str().to_string()).unwrap_or_default();
        let diag = all_errors
            .iter()
            .filter(|e| e.resource_id.as_ref().is_some_and(|i| i.as_str() == iri))
            .map(|e| e.message.clone())
            .collect::<Vec<_>>()
            .join("\n");
        if !diag.is_empty() && !pending.iter().any(|p| *p == iri) {
            panic!(
                "esl_against({name}): conclusion `{iri}` did not type-check — the live \
                 AutoOnLoad gate would reject this layer, so a downstream lemma citation of it \
                 would be unsound. diagnostic: {diag}\n  If its witness is produced out of band \
                 (R runtime / statistics institution AutoOnLoad, not run in this harness), add \
                 its IRI to `pending`."
            );
        }
        // The VerificationTrace assertion that stood here is retired with the reasoning
        // institution. It pinned P3's narrowing — a trace is minted only alongside a
        // `justification:proof_judgement`, so a certificate-only conclusion owes none — against the
        // handler that minted them. That minter goes with the crate, and the Lean
        // institution becomes the producer of `Verified` witnesses, so the
        // property this asserted now holds vacuously here; the Lean path to the verified grade
        // re-pins it.
    }
    layer
}

/// The conclusion's judgement type-checks — no validation error names it.
///
/// Read a `Verdict` off `do_validate_justification` until P7. The check moved to commit at
/// P2, so this reads Rule 21's errors instead: it decodes the judgement, checks its `type` is
/// a type, and checks its `term` against it.
fn assert_holds(ctx: &ExecutionContext, iri: &str) {
    ctx.resolve(&Iri::parse(iri).expect("sentence IRI"))
        .unwrap_or_else(|| panic!("sentence `{iri}` should be on the chain"));
    let diagnostic = eigenius_kernel::validation::Validator::new(ctx.head().clone())
        .validate()
        .into_iter()
        .filter(|e| e.resource_id.as_ref().is_some_and(|i| i.as_str() == iri))
        .map(|e| e.message)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        diagnostic.is_empty(),
        "expected `{iri}` to type-check; got: {diagnostic}"
    );
}

/// The WRN chain through the Phase-2 layer, every layer structurally validated.
fn phase2_stack() -> Arc<Layer> {
    let core = {
        let mut b = LayerBuilder::new("core", None);
        for r in
            eigon_json::parse_document(include_str!("../../ontologies/core/core-ontology.json"))
                .unwrap()
        {
            b.add_resource(r).unwrap();
        }
        Arc::new(b.build(LayerStorage::in_memory()))
    };
    let reflection = {
        let mut b = LayerBuilder::new("reflection", Some(core));
        for src in [
            include_str!("../../ontologies/program/program-traces.json"),
            include_str!("../../ontologies/institution/institution-ontology.json"),
            include_str!("../../ontologies/ingest/ingest-ontology.json"),
        ] {
            for r in eigon_json::parse_document(src).unwrap() {
                b.add_resource(r).unwrap();
            }
        }
        Arc::new(b.build(LayerStorage::in_memory()))
    };
    // `prov` — the provenance axis, above reflection and below everything that
    // names an agent, a trace or an attribution.
    let prov = {
        let mut b = LayerBuilder::new("prov", Some(Arc::clone(&reflection)));
        for r in esl::compile(include_str!("../../ontologies/prov/prov.esl"), &reflection).unwrap()
        {
            b.add_resource(r).unwrap();
        }
        Arc::new(b.build(LayerStorage::in_memory()))
    };
    let reasoning = {
        let mut b = LayerBuilder::new("reasoning", Some(Arc::clone(&prov)));
        for r in esl::compile(
            include_str!("../../ontologies/justification/justification.esl"),
            &prov,
        )
        .expect("reasoning.esl compiles")
        {
            b.add_resource(r).unwrap();
        }
        Arc::new(b.build(LayerStorage::in_memory()))
    };
    let statistics = esl_against(
        include_str!("../../ontologies/statistics/statistics.esl"),
        &reasoning,
        "statistics",
    );
    // `reference` — the literature layer uses reference:Citation, and this chain
    // never carried the ontology declaring it. Nothing noticed because the layers
    // were built without structural validation.
    let reference = esl_against(
        include_str!("../../ontologies/reference/reference.esl"),
        &statistics,
        "reference",
    );
    let rational = esl_against(
        include_str!("../../ontologies/rational/rational.esl"),
        &reference,
        "rational",
    );
    let logic = esl_against(
        include_str!("../../ontologies/logic/logic.esl"),
        &rational,
        "logic",
    );
    let bench_core = esl_against(
        include_str!("../../experiments/benchmark/base-ontologies/bench-core.esl"),
        &logic,
        "bench-core",
    );
    let harness = esl_against(
        include_str!("../../experiments/benchmark/harness-ontology.esl"),
        &bench_core,
        "harness",
    );
    let vocab = esl_against(
        include_str!("../../experiments/publications/wrn-helicase/chain/00-wrn-vocabulary.esl"),
        &harness,
        "wrn-vocabulary",
    );
    let onco = esl_against(
        include_str!("../../experiments/publications/wrn-helicase/chain/01-onco.esl"),
        &vocab,
        "onco",
    );
    // Literature layer: references + imported-claim warrants (reference:Citation).
    // Loaded before the chain so phase2/phase3 rules can compose the literature
    // warrants (e.g. WRNActivitiesSeparable [14]) as premises.
    let literature = esl_against(
        include_str!("../../experiments/publications/wrn-helicase/chain/02-literature.esl"),
        &onco,
        "wrn-literature",
    );
    // The programs' pinned inputs and their reproducibility declarations come before the
    // sample sets: `03` records which pinned files each sample set was extracted from
    // (`prov:used`), and `04`/`05` conclusions cite wrapped-R results as alternatives.
    let program_inputs = esl_against(
        include_str!("../../experiments/publications/wrn-helicase/prose/wrn-program-inputs.esl"),
        &literature,
        "wrn-program-inputs",
    );
    let provenance = esl_against(
        include_str!(
            "../../experiments/publications/wrn-helicase/chain/08a-program-provenance.esl"
        ),
        &program_inputs,
        "wrn-08a",
    );
    // D54 two-phase load: plans (emitters) before conclusions (consumers).
    let recompute_plans = esl_against(
        include_str!(
            "../../experiments/publications/wrn-helicase/chain/03-phase1-recompute-plans.esl"
        ),
        &provenance,
        "wrn-recompute-plans",
    );
    let verified_reductions = esl_against(
        include_str!(
            "../../experiments/publications/wrn-helicase/chain/03a-verified-reductions.esl"
        ),
        &recompute_plans,
        "wrn-verified-reductions",
    );
    let recompute = esl_against_pending(
        include_str!(
            "../../experiments/publications/wrn-helicase/chain/04-phase1-recompute-conclusions.esl"
        ),
        &verified_reductions,
        "wrn-recompute-conclusions",
        STATS_RECOMPUTED,
    );
    let phase1 = esl_against(
        include_str!("../../experiments/publications/wrn-helicase/chain/05-phase1-discovery.esl"),
        &recompute,
        "wrn-phase1",
    );
    esl_against(
        include_str!("../../experiments/publications/wrn-helicase/chain/07-phase2-validation.esl"),
        &phase1,
        "wrn-phase2",
    )
}

/// The grounds term of a conclusion, decoded from the judgement the chain stores.
fn grounds_term(head: &Arc<Layer>, iri: &str) -> Exp {
    let conclusion = head
        .resolve(&Iri::parse(iri).expect("conclusion IRI"))
        .unwrap_or_else(|| panic!("conclusion `{iri}` should be on the chain"));
    let stored = conclusion
        .properties()
        .get(&Iri::parse("urn:eigenius:justification:grounds_judgement").expect("static IRI"))
        .unwrap_or_else(|| panic!("`{iri}` should store a grounds judgement"));
    decode_judgement(stored, head)
        .unwrap_or_else(|e| panic!("`{iri}`: judgement does not decode: {e:?}"))
        .term
}

fn wrn(local: &str) -> String {
    format!("urn:eigenius:pub:wrn:{local}")
}

#[test]
fn wrn_phase2_validation_chain_validates() {
    let ctx = ExecutionContext::new(
        phase2_stack(),
        "wrn-phase2",
        ExecutionMode::ReadOnly,
        LayerStorage::in_memory(),
    );

    // C-VAL is now kernel-recomputed (concl_val_recomputed, statistics layer);
    // the linked-external concl_val it replaced is retired. The Declared
    // experimental-design conclusions remain here:
    assert_holds(&ctx, "urn:eigenius:pub:wrn:concl_ontarget");
    assert_holds(&ctx, "urn:eigenius:pub:wrn:concl_helicase_required");
    assert_holds(&ctx, "urn:eigenius:pub:wrn:concl_exo_dispensable");
}

/// The projections of two conclusions, read off the terms the chain stores.
///
/// `kernel/tests/justification_projection.rs` asks the same questions of terms it builds by
/// hand. These are the chain's own: a conclusion that gains an alternative changes the answers
/// here, and a transcription would keep reporting the old ones.
#[test]
fn wrn_conclusions_project_their_alternatives() {
    let head = phase2_stack();

    // C-WRN, "WRN is selectively essential in MSI": four analyses joined by `sum_l` — the
    // kernel Wilcoxon on NGS MSI class, the two-screen discovery rule over the limma
    // conclusions, the two-screen limma under GDSC PCR calls, the Wilcoxon under PCR calls.
    let c_wrn = grounds_term(&head, &wrn("concl_wrn_selective"));
    assert_eq!(support(&c_wrn).expect("projects").len(), 4);

    let declared = leaves_of(&c_wrn, Ground::Declared).expect("projects");
    let observed = leaves_of(&c_wrn, Ground::Observed).expect("projects");
    assert_eq!(declared.len(), 13, "plans, programs and bridges");
    assert_eq!(observed.len(), 7, "three sample sets and four pinned files");
    assert!(declared.iter().any(|l| l.iri == wrn("discovery_rule")));
    assert!(observed.iter().any(|l| l.iri == wrn("wrn_dep_sampleset")));
    assert!(leaves_of(&c_wrn, Ground::Verified)
        .expect("projects")
        .is_empty());
    assert!(!is_fully_verified(&c_wrn).expect("projects"));

    // No ground is on all four alternatives, so withdrawing any single one leaves it standing.
    let cited = cited_iris(&c_wrn).expect("projects");
    assert_eq!(cited.len(), 20);
    for iri in &cited {
        assert!(
            survives_without(&c_wrn, iri).expect("projects"),
            "C-WRN should survive withdrawing {iri}"
        );
    }

    // C-VAL, "WRN loss selectively impairs MSI viability": the published two-way ANOVA with
    // guide as a fixed effect, or the lme4 likelihood-ratio test with guide as a random effect.
    let c_val = grounds_term(&head, &wrn("concl_val_recomputed"));
    let alternatives = support(&c_val).expect("projects");
    assert_eq!(alternatives.len(), 2);
    for iri in [
        wrn("viab_KM12_plan_yields_main_effect"),
        wrn("viab_KM12_bio_lme4_yields_result"),
        wrn("viab_KM12_sampleset"),
        wrn("viab_KM12_competition_table"),
    ] {
        assert!(
            survives_without(&c_val, &iri).expect("projects"),
            "C-VAL should survive withdrawing {iri}"
        );
    }
    // The two analyses read one workbook. That is provenance (`prov:used` of the extraction
    // run both inputs name), so the term's alternatives share no leaf; the lineage table of
    // `validate-esl-chain --emit-support` is where the shared source shows.
    let shared: Vec<_> = alternatives[0]
        .iter()
        .filter(|leaf| alternatives[1].contains(leaf))
        .collect();
    assert!(shared.is_empty(), "shared leaves: {shared:?}");

    // V, V+O, V+D, and V+O+D projections from `03a-verified-reductions.esl`:
    //   - `V`     : `concl_wrn_catalytic_disjoint` & `concl_full_explanation_zero_residual`
    //   - `V+O`   : `concl_obs_screened_counts` (51 MSI / 541 MSS fold over 680-line cohort)
    //   - `V+D`   : `concl_wrn_separable_mutants` (V-STRUCT paired with Swanson 2004 [14])
    //   - `V+O+D` : `concl_helicase_required` & `concl_biomarker_recomputed`
    let v_struct = grounds_term(&head, &wrn("concl_wrn_catalytic_disjoint"));
    assert!(is_fully_verified(&v_struct).expect("projects"));
    assert_eq!(leaves_of(&v_struct, Ground::Verified).unwrap().len(), 1);

    let v_zero = grounds_term(&head, &wrn("concl_full_explanation_zero_residual"));
    assert!(is_fully_verified(&v_zero).expect("projects"));

    let vo_cohort = grounds_term(&head, &wrn("concl_obs_screened_counts"));
    assert!(!is_fully_verified(&vo_cohort).expect("projects"));
    assert_eq!(leaves_of(&vo_cohort, Ground::Verified).unwrap().len(), 1);
    assert_eq!(leaves_of(&vo_cohort, Ground::Observed).unwrap().len(), 1);
    assert!(leaves_of(&vo_cohort, Ground::Declared).unwrap().is_empty());

    let vd_sep = grounds_term(&head, &wrn("concl_wrn_separable_mutants"));
    assert_eq!(leaves_of(&vd_sep, Ground::Verified).unwrap().len(), 2);
    assert!(leaves_of(&vd_sep, Ground::Observed).unwrap().is_empty());
    assert_eq!(leaves_of(&vd_sep, Ground::Declared).unwrap().len(), 1);

    let vod_hel = grounds_term(&head, &wrn("concl_helicase_required"));
    assert_eq!(leaves_of(&vod_hel, Ground::Verified).unwrap().len(), 2);
    assert!(!leaves_of(&vod_hel, Ground::Observed).unwrap().is_empty());
    assert!(!leaves_of(&vod_hel, Ground::Declared).unwrap().is_empty());

    let vod_bm = grounds_term(&head, &wrn("concl_biomarker_recomputed"));
    assert_eq!(support(&vod_bm).unwrap().len(), 2);
    assert_eq!(leaves_of(&vod_bm, Ground::Verified).unwrap().len(), 1);
    assert_eq!(leaves_of(&vod_bm, Ground::Observed).unwrap().len(), 2);
    assert_eq!(leaves_of(&vod_bm, Ground::Declared).unwrap().len(), 4);
}
