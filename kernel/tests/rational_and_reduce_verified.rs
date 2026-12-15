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

//! End-to-end verification and soundness regressions for `ontologies/rational/rational.esl`,
//! `eigentt:field` over `core:rational` / `core:resource` / `core:resource_array`,
//! `eigentt:reduce` / `eigentt:map`, and `Verified` witness admission & invalidation.

use std::sync::{Arc, OnceLock};

use eigenius_kernel::esl;
use eigenius_kernel::justification::{is_fully_verified, leaves_of, support, Ground};
use eigenius_kernel::layer::{Layer, LayerBuilder, LayerStorage};
use eigenius_kernel::ontology::iri::Iri;
use eigenius_kernel::ontology::resource::{Resource, Value};
use eigenius_kernel::ontology::well_known as wk;
use eigenius_kernel::program::eigentt_type_mirror::decode_judgement;
use eigenius_kernel::validation::{ValidationError, ValidationRule, Validator};

fn boot_layer() -> Arc<Layer> {
    static BOOT: OnceLock<Arc<Layer>> = OnceLock::new();
    Arc::clone(BOOT.get_or_init(|| {
        Arc::clone(
            eigenius_kernel::bootstrap::bootstrap()
                .expect("bootstrap")
                .head(),
        )
    }))
}

fn try_build_layer(
    name: &str,
    src: &str,
    parent: Arc<Layer>,
) -> Result<(Arc<Layer>, Vec<ValidationError>), Vec<String>> {
    let resources = esl::compile(src, &parent)
        .map_err(|errs| errs.iter().map(|e| format!("{e}")).collect::<Vec<_>>())?;
    let mut b = LayerBuilder::new(name, Some(parent));
    for r in resources {
        b.add_resource(r).expect("add resource");
    }
    let layer = Arc::new(b.build(LayerStorage::in_memory()));
    let errs: Vec<_> = Validator::new(Arc::clone(&layer)).validate();
    Ok((layer, errs))
}

fn build_layer(name: &str, src: &str, parent: Arc<Layer>) -> Arc<Layer> {
    let (layer, errs) = try_build_layer(name, src, parent)
        .unwrap_or_else(|e| panic!("{name} failed to compile: {}", e.join("; ")));
    assert!(errs.is_empty(), "{name} failed validation: {errs:?}");
    layer
}

fn assert_rejected(name: &str, src: &str, parent: Arc<Layer>) {
    match try_build_layer(name, src, parent) {
        Err(_compile_errs) => {}
        Ok((_layer, val_errs)) => assert!(
            !val_errs.is_empty(),
            "{name} unexpectedly passed both compilation and validation!"
        ),
    }
}

fn shared_rat_fixture() -> Arc<Layer> {
    static FIXTURE: OnceLock<Arc<Layer>> = OnceLock::new();
    Arc::clone(FIXTURE.get_or_init(|| {
        let src = r#"
namespace core          = "urn:eigenius:core";
namespace lexicon       = "urn:eigenius:lexicon";
namespace eigentt       = "urn:eigenius:eigentt";
namespace rat           = "urn:eigenius:rational";
namespace justification = "urn:eigenius:justification";
namespace prov          = "urn:eigenius:prov";
namespace fx            = "urn:eigenius:test:rat";

resource fx:author : prov:Organization {
    core:description = "Test author.";
    core:short_name = "author";
}

resource fx:extract_run : prov:Activity {
    core:description = "Deterministic table extraction.";
    core:short_name = "extract_run";
}

class fx:Row : lexicon:Entity {
    description = "One cohort row with MSI label, integer index, and score.";
    requires fx:status, fx:idx, fx:score;
}

property fx:status : core:string {
    description = "MSI or MSS call.";
    domain fx:Row;
}

property fx:idx : core:integer {
    description = "1-based row index.";
    domain fx:Row;
}

property fx:score : core:rational {
    description = "Exact rational dependency score.";
    domain fx:Row;
}

class fx:Cohort : lexicon:Entity {
    description = "Observed cohort snapshot.";
    requires fx:lead_row, fx:rows;
}

property fx:lead_row : core:resource {
    description = "First row reference.";
    class_types fx:Row;
    domain fx:Cohort;
}

property fx:rows : core:resource_array {
    description = "Rows of the cohort.";
    class_types fx:Row;
    domain fx:Cohort;
}

resource fx:r1 : fx:Row { fx:status = "MSI"; fx:idx = 1; fx:score = -0.85r; }
resource fx:r2 : fx:Row { fx:status = "MSI"; fx:idx = 2; fx:score = -0.72r; }
resource fx:r3 : fx:Row { fx:status = "MSS"; fx:idx = 3; fx:score = -0.05r; }

resource fx:cohort1 : fx:Cohort {
    core:description = "3-cell-line mini cohort.";
    fx:lead_row = fx:r1;
    fx:rows = [fx:r1, fx:r2, fx:r3];
}

data fx:RecordedCohort : fx:Cohort -> Prop { }

resource fx:obs_cohort1 : justification:Declaration {
    core:description = "Observed mini cohort.";
    prov:was_attributed_to = fx:author;
    eigentt:proposition = type_expr(fx:RecordedCohort(fx:cohort1));
}

resource fx:obs_cohort1_trace : prov:ObservationTrace {
    prov:resource = fx:obs_cohort1;
    prov:was_generated_by = fx:extract_run;
    prov:timestamp = "2026-12-14";
}

def fx:count_strong_msi(c : fx:Cohort) : core:rational =
    eigentt:reduce(
        fun (acc : core:rational, r : fx:Row) =>
            rat:add(
                acc,
                rat:ite(
                    core:rational,
                    rat:bool_and(
                        rat:str_eq_b(eigentt:field(r, fx:status), "MSI"),
                        rat:lt_b(eigentt:field(r, fx:score), -0.5r)),
                    1r,
                    0r)),
        0r,
        eigentt:field(c, fx:rows));

def fx:abs_scores(c : fx:Cohort) : core:List(core:rational) =
    eigentt:map(
        fun (r : fx:Row) => rat:abs(eigentt:field(r, fx:score)),
        eigentt:field(c, fx:rows));

data fx:StrongMSICount : fx:Cohort -> core:rational -> Prop {
    mk_strong_msi_count :
        forall (c : fx:Cohort, n : core:rational) =>
        fx:RecordedCohort(c) ->
        eigentt:Eq(core:rational, fx:count_strong_msi(c), n) ->
        fx:StrongMSICount(c, n),
}

// Pure Verified theorem: PPV 28/31 exceeds 0.90.
resource fx:thm_ppv_gt_90 : justification:Declaration {
    core:description = "28/31 > 0.90 holds by exact rational comparison.";
    prov:was_attributed_to = fx:author;
    eigentt:proposition = type_expr(rat:Lt(0.90r, rat:div(28r, 31r)));
    justification:proof_judgement =
        holds( eigentt:logic_kernel,
               type_expr(eigentt:refl(true)),
               type_expr(rat:Lt(0.90r, rat:div(28r, 31r))) );
}

// Exercises rat:mul, rat:neg, rat:abs, rat:of_int, rat:eq_b, rat:int_eq_b, rat:bool_or.
def fx:all_ops_ok : core:boolean =
    rat:bool_and(
        rat:eq_b(
            rat:mul(rat:neg(-1.5r), rat:of_int(2)),
            rat:abs(-3r)),
        rat:bool_or(
            rat:int_eq_b(1, 2),
            rat:int_eq_b(7, 7)));

resource fx:thm_all_ops : justification:Declaration {
    core:description = "Exercises mul, neg, abs, of_int, eq_b, int_eq_b, bool_or.";
    prov:was_attributed_to = fx:author;
    eigentt:proposition = type_expr(eigentt:Eq(core:boolean, fx:all_ops_ok, true));
    justification:proof_judgement =
        holds( eigentt:logic_kernel,
               type_expr(eigentt:refl(true)),
               type_expr(eigentt:Eq(core:boolean, fx:all_ops_ok, true)) );
}

// Exercises eigentt:map AND a proposition whose normal form contains a core:List value (Item 12),
// plus direct vs referenced resource convertibility (Item 15).
resource fx:thm_mapped_list_and_ref_eq : justification:Declaration {
    core:description = "Mapped absolute scores normalize to a core:List citable in grounds, and lead_row equals fx:r1.";
    prov:was_attributed_to = fx:author;
    eigentt:proposition = type_expr(
        eigentt:Eq(
            core:List(core:rational),
            fx:abs_scores(fx:cohort1),
            fx:abs_scores(fx:cohort1)));
    justification:proof_judgement =
        holds( eigentt:logic_kernel,
               type_expr(eigentt:refl(fx:abs_scores(fx:cohort1))),
               type_expr(
                   eigentt:Eq(
                       core:List(core:rational),
                       fx:abs_scores(fx:cohort1),
                       fx:abs_scores(fx:cohort1))) );
}

resource fx:thm_ref_equals_direct : justification:Declaration {
    core:description = "Resource reached via core:resource reference is convertible with the named resource (Item 15).";
    prov:was_attributed_to = fx:author;
    eigentt:proposition = type_expr(
        eigentt:Eq(fx:Row, eigentt:field(fx:cohort1, fx:lead_row), fx:r1));
    justification:proof_judgement =
        holds( eigentt:logic_kernel,
               type_expr(eigentt:refl(fx:r1)),
               type_expr(eigentt:Eq(fx:Row, eigentt:field(fx:cohort1, fx:lead_row), fx:r1)) );
}

// Pure Verified reduction implication over fx:cohort1: RecordedCohort(cohort1) -> StrongMSICount(cohort1, 2r).
resource fx:thm_cohort1_count : justification:Declaration {
    core:description = "Folding fx:cohort1 yields 2 strong MSI cell lines.";
    prov:was_attributed_to = fx:author;
    eigentt:proposition = type_expr(
        fx:RecordedCohort(fx:cohort1) -> fx:StrongMSICount(fx:cohort1, 2r));
    justification:proof_judgement =
        holds( eigentt:logic_kernel,
               type_expr(
                   fun (obs : fx:RecordedCohort(fx:cohort1)) =>
                       mk_strong_msi_count(fx:cohort1, 2r, obs, eigentt:refl(2r))
               ),
               type_expr(
                   fx:RecordedCohort(fx:cohort1) -> fx:StrongMSICount(fx:cohort1, 2r)) );
}
"#;
        build_layer("rat-fixture", src, boot_layer())
    }))
}

#[test]
fn rational_arithmetic_and_reduce_admit_verified_and_vo_conclusions() {
    let layer1 = shared_rat_fixture();

    let layer2_src = r#"
namespace core          = "urn:eigenius:core";
namespace eigentt       = "urn:eigenius:eigentt";
namespace rat           = "urn:eigenius:rational";
namespace justification = "urn:eigenius:justification";
namespace fx            = "urn:eigenius:test:rat";

resource fx:concl_ppv : justification:Conclusion {
    justification:grounds_judgement =
        holds( eigentt:logic_kernel,
               type_expr(verified(
                   "urn:eigenius:test:rat:thm_ppv_gt_90",
                   rat:Lt(0.90r, rat:div(28r, 31r)))),
               type_expr(justification:Grounds(rat:Lt(0.90r, rat:div(28r, 31r)))) );
}

resource fx:concl_mapped_list : justification:Conclusion {
    justification:grounds_judgement =
        holds( eigentt:logic_kernel,
               type_expr(verified(
                   "urn:eigenius:test:rat:thm_mapped_list_and_ref_eq",
                   eigentt:Eq(
                       core:List(core:rational),
                       fx:abs_scores(fx:cohort1),
                       fx:abs_scores(fx:cohort1)))),
               type_expr(justification:Grounds(
                   eigentt:Eq(
                       core:List(core:rational),
                       fx:abs_scores(fx:cohort1),
                       fx:abs_scores(fx:cohort1)))) );
}

resource fx:concl_count_vo : justification:Conclusion {
    justification:grounds_judgement =
        holds( eigentt:logic_kernel,
               type_expr(app(
                   verified(
                       "urn:eigenius:test:rat:thm_cohort1_count",
                       fx:RecordedCohort(fx:cohort1) -> fx:StrongMSICount(fx:cohort1, 2r)),
                   observed(
                       "urn:eigenius:test:rat:obs_cohort1",
                       fx:RecordedCohort(fx:cohort1)))),
               type_expr(justification:Grounds(fx:StrongMSICount(fx:cohort1, 2r))) );
}
"#;

    let layer2 = build_layer("rat-conclusions", layer2_src, layer1);

    let judgement_iri = Iri::parse("urn:eigenius:justification:grounds_judgement").unwrap();

    let concl_ppv = layer2
        .resolve(&Iri::parse("urn:eigenius:test:rat:concl_ppv").unwrap())
        .unwrap();
    let j_ppv = decode_judgement(concl_ppv.get(&judgement_iri).unwrap(), &layer2).unwrap();
    assert!(is_fully_verified(&j_ppv.term).unwrap());

    let concl_list = layer2
        .resolve(&Iri::parse("urn:eigenius:test:rat:concl_mapped_list").unwrap())
        .unwrap();
    let j_list = decode_judgement(concl_list.get(&judgement_iri).unwrap(), &layer2).unwrap();
    assert!(is_fully_verified(&j_list.term).unwrap());

    let concl_vo = layer2
        .resolve(&Iri::parse("urn:eigenius:test:rat:concl_count_vo").unwrap())
        .unwrap();
    let j_vo = decode_judgement(concl_vo.get(&judgement_iri).unwrap(), &layer2).unwrap();
    let alts = support(&j_vo.term).unwrap();
    assert_eq!(alts.len(), 1);
    assert_eq!(leaves_of(&j_vo.term, Ground::Verified).unwrap().len(), 1);
    assert_eq!(leaves_of(&j_vo.term, Ground::Observed).unwrap().len(), 1);
    assert_eq!(leaves_of(&j_vo.term, Ground::Declared).unwrap().len(), 0);
}

#[test]
fn false_rational_and_fold_statements_are_rejected() {
    let layer1 = shared_rat_fixture();

    // 1r + 1r != 3r
    assert_rejected(
        "bad-add",
        r#"
namespace core          = "urn:eigenius:core";
namespace eigentt       = "urn:eigenius:eigentt";
namespace rat           = "urn:eigenius:rational";
namespace justification = "urn:eigenius:justification";
namespace prov          = "urn:eigenius:prov";
namespace fx            = "urn:eigenius:test:rat";

resource fx:bad_add : justification:Declaration {
    prov:was_attributed_to = fx:author;
    eigentt:proposition = type_expr(eigentt:Eq(core:rational, rat:add(1r, 1r), 3r));
    justification:proof_judgement =
        holds( eigentt:logic_kernel,
               type_expr(eigentt:refl(3r)),
               type_expr(eigentt:Eq(core:rational, rat:add(1r, 1r), 3r)) );
}
"#,
        Arc::clone(&layer1),
    );

    // 28/31 = 0.9032... is NOT > 0.95r
    assert_rejected(
        "bad-lt",
        r#"
namespace eigentt       = "urn:eigenius:eigentt";
namespace rat           = "urn:eigenius:rational";
namespace justification = "urn:eigenius:justification";
namespace prov          = "urn:eigenius:prov";
namespace fx            = "urn:eigenius:test:rat";

resource fx:bad_lt : justification:Declaration {
    prov:was_attributed_to = fx:author;
    eigentt:proposition = type_expr(rat:Lt(0.95r, rat:div(28r, 31r)));
    justification:proof_judgement =
        holds( eigentt:logic_kernel,
               type_expr(eigentt:refl(true)),
               type_expr(rat:Lt(0.95r, rat:div(28r, 31r))) );
}
"#,
        Arc::clone(&layer1),
    );

    // Division by zero stays neutral and cannot reduce to 0r
    assert_rejected(
        "bad-div-zero",
        r#"
namespace core          = "urn:eigenius:core";
namespace eigentt       = "urn:eigenius:eigentt";
namespace rat           = "urn:eigenius:rational";
namespace justification = "urn:eigenius:justification";
namespace prov          = "urn:eigenius:prov";
namespace fx            = "urn:eigenius:test:rat";

resource fx:bad_div0 : justification:Declaration {
    prov:was_attributed_to = fx:author;
    eigentt:proposition = type_expr(eigentt:Eq(core:rational, rat:div(1r, 0r), 0r));
    justification:proof_judgement =
        holds( eigentt:logic_kernel,
               type_expr(eigentt:refl(0r)),
               type_expr(eigentt:Eq(core:rational, rat:div(1r, 0r), 0r)) );
}
"#,
        Arc::clone(&layer1),
    );

    // Wrong fold count (3r instead of 2r) is rejected
    assert_rejected(
        "bad-fold-count",
        r#"
namespace eigentt       = "urn:eigenius:eigentt";
namespace justification = "urn:eigenius:justification";
namespace prov          = "urn:eigenius:prov";
namespace fx            = "urn:eigenius:test:rat";

resource fx:bad_fold : justification:Declaration {
    prov:was_attributed_to = fx:author;
    eigentt:proposition = type_expr(
        fx:RecordedCohort(fx:cohort1) -> fx:StrongMSICount(fx:cohort1, 3r));
    justification:proof_judgement =
        holds( eigentt:logic_kernel,
               type_expr(
                   fun (obs : fx:RecordedCohort(fx:cohort1)) =>
                       mk_strong_msi_count(fx:cohort1, 3r, obs, eigentt:refl(3r))
               ),
               type_expr(
                   fx:RecordedCohort(fx:cohort1) -> fx:StrongMSICount(fx:cohort1, 3r)) );
}
"#,
        layer1,
    );
}

#[test]
fn projection_through_reference_under_binder_cannot_collapse_to_unit() {
    // Regression for Item 2: under a binder, `eigentt:field(eigentt:field(cohort, lead_row), idx)`
    // must retain the chain layer in `Clos` rather than collapsing to `Val::Unit` during readback.
    let layer1 = shared_rat_fixture();

    // Positive: under a binder, projecting `fx:idx` through `fx:lead_row` evaluates to `1`.
    let _ok = build_layer(
        "binder-proj-ok",
        r#"
namespace core          = "urn:eigenius:core";
namespace eigentt       = "urn:eigenius:eigentt";
namespace justification = "urn:eigenius:justification";
namespace prov          = "urn:eigenius:prov";
namespace fx            = "urn:eigenius:test:rat";

resource fx:thm_binder_proj : justification:Declaration {
    prov:was_attributed_to = fx:author;
    eigentt:proposition = type_expr(
        eigentt:Eq(
            core:integer -> core:integer,
            fun (u : core:integer) => eigentt:field(eigentt:field(fx:cohort1, fx:lead_row), fx:idx),
            fun (u : core:integer) => 1));
    justification:proof_judgement =
        holds( eigentt:logic_kernel,
               type_expr(eigentt:refl(fun (u : core:integer) => 1)),
               type_expr(
                   eigentt:Eq(
                       core:integer -> core:integer,
                       fun (u : core:integer) => eigentt:field(eigentt:field(fx:cohort1, fx:lead_row), fx:idx),
                       fun (u : core:integer) => 1)) );
}
"#,
        Arc::clone(&layer1),
    );

    // Negative: under a binder, `lead_row.idx` (1) cannot equate to `2` via Unit collapse!
    assert_rejected(
        "binder-proj-sound",
        r#"
namespace core          = "urn:eigenius:core";
namespace eigentt       = "urn:eigenius:eigentt";
namespace justification = "urn:eigenius:justification";
namespace prov          = "urn:eigenius:prov";
namespace fx            = "urn:eigenius:test:rat";

resource fx:bad_binder_proj : justification:Declaration {
    prov:was_attributed_to = fx:author;
    eigentt:proposition = type_expr(
        eigentt:Eq(
            core:integer -> core:integer,
            fun (u : core:integer) => eigentt:field(eigentt:field(fx:cohort1, fx:lead_row), fx:idx),
            fun (u : core:integer) => 2));
    justification:proof_judgement =
        holds( eigentt:logic_kernel,
               type_expr(eigentt:refl(fun (u : core:integer) => 2)),
               type_expr(
                   eigentt:Eq(
                       core:integer -> core:integer,
                       fun (u : core:integer) => eigentt:field(eigentt:field(fx:cohort1, fx:lead_row), fx:idx),
                       fun (u : core:integer) => 2)) );
}
"#,
        layer1,
    );
}

#[test]
fn forged_local_list_inductive_is_rejected_by_map_and_reduce() {
    // Regression for Item 3: an inductive named `fx:List` (local name `List`, IRI != `core:List`)
    // must be rejected by `eigentt:reduce` and `eigentt:map`.
    let layer1 = shared_rat_fixture();
    assert_rejected(
        "forged-fx-list-reduce",
        r#"
namespace core    = "urn:eigenius:core";
namespace eigentt = "urn:eigenius:eigentt";
namespace rat     = "urn:eigenius:rational";
namespace fx      = "urn:eigenius:test:rat";

data fx:List (A : Set) : Set {
    cons : core:integer -> fx:List(A),
}

def fx:bad_reduce(xs : fx:List(core:rational)) : core:rational =
    eigentt:reduce(fun (acc : core:rational, x : core:rational) => rat:add(acc, x), 0r, xs);
"#,
        Arc::clone(&layer1),
    );

    assert_rejected(
        "forged-fx-list-map",
        r#"
namespace core    = "urn:eigenius:core";
namespace eigentt = "urn:eigenius:eigentt";
namespace fx      = "urn:eigenius:test:rat";

data fx:List (A : Set) : Set {
    cons : core:integer -> fx:List(A),
}

def fx:bad_map(xs : fx:List(core:rational)) : core:List(core:rational) =
    eigentt:map(fun (x : core:rational) => x, xs);
"#,
        layer1,
    );
}

#[test]
fn redefining_folded_row_in_child_layer_invalidates_verified_credit() {
    // Regression for Item 4: `fx:thm_cohort1_count` folded over `fx:cohort1`, whose
    // `core:resource_array` `fx:rows` points to `[fx:r1, fx:r2, fx:r3]`. If a child layer
    // redefines `fx:r1` so it is `"MSS"` instead of `"MSI"`, citing `verified(thm_cohort1_count)`
    // must be rejected!
    let layer1 = shared_rat_fixture();
    assert_rejected(
        "redefined-row-drops-verified-credit",
        r#"
namespace eigentt       = "urn:eigenius:eigentt";
namespace justification = "urn:eigenius:justification";
namespace fx            = "urn:eigenius:test:rat";

resource fx:r1 : fx:Row { fx:status = "MSS"; fx:idx = 1; fx:score = -0.85r; }

resource fx:concl_stale_credit : justification:Conclusion {
    justification:grounds_judgement =
        holds( eigentt:logic_kernel,
               type_expr(app(
                   verified(
                       "urn:eigenius:test:rat:thm_cohort1_count",
                       fx:RecordedCohort(fx:cohort1) -> fx:StrongMSICount(fx:cohort1, 2r)),
                   observed(
                       "urn:eigenius:test:rat:obs_cohort1",
                       fx:RecordedCohort(fx:cohort1)))),
               type_expr(justification:Grounds(fx:StrongMSICount(fx:cohort1, 2r))) );
}
"#,
        layer1,
    );
}

#[test]
fn generic_polymorphic_reduce_and_map_definitions_validate() {
    // Regression for Item 10: `eigentt:reduce` and `eigentt:map` over open type variables A, B.
    let layer1 = shared_rat_fixture();
    let _ok = build_layer(
        "poly-reduce-map",
        r#"
namespace core          = "urn:eigenius:core";
namespace eigentt       = "urn:eigenius:eigentt";
namespace rat           = "urn:eigenius:rational";
namespace justification = "urn:eigenius:justification";
namespace prov          = "urn:eigenius:prov";
namespace fx            = "urn:eigenius:test:rat";

def fx:poly_fold(A : Set, B : Set, step : B -> A -> B, init : B, xs : core:List(A)) : B =
    eigentt:reduce(step, init, xs);

def fx:poly_fold_eta(A : Set, B : Set, step : B -> A -> B, init : B, xs : core:List(A)) : B =
    eigentt:reduce(fun (acc : B, x : A) => step(acc, x), init, xs);

def fx:poly_map(A : Set, B : Set, f : A -> B, xs : core:List(A)) : core:List(B) =
    eigentt:map(f, xs);

def fx:poly_map_eta(A : Set, B : Set, f : A -> B, xs : core:List(A)) : core:List(B) =
    eigentt:map(fun (x : A) => f(x), xs);

resource fx:thm_poly_fold_works : justification:Declaration {
    prov:was_attributed_to = fx:author;
    eigentt:proposition = type_expr(
        eigentt:Eq(
            core:rational,
            fx:poly_fold_eta(
                core:rational,
                core:rational,
                rat:add,
                0r,
                fx:poly_map(fx:Row, core:rational, fun (r : fx:Row) => rat:abs(eigentt:field(r, fx:score)), eigentt:field(fx:cohort1, fx:rows))),
            1.62r));
    justification:proof_judgement =
        holds( eigentt:logic_kernel,
               type_expr(eigentt:refl(1.62r)),
               type_expr(
                   eigentt:Eq(
                       core:rational,
                       fx:poly_fold_eta(
                           core:rational,
                           core:rational,
                           rat:add,
                           0r,
                           fx:poly_map(fx:Row, core:rational, fun (r : fx:Row) => rat:abs(eigentt:field(r, fx:score)), eigentt:field(fx:cohort1, fx:rows))),
                       1.62r)) );
}
"#,
        layer1,
    );
}

#[test]
fn definition_application_with_swapped_binder_names_validates() {
    // Regression for Item 11: `forall (x, y) => rat:Lt(x, y) -> rat:Lt(y, x) -> logic:False`
    // where `rat:Lt` itself binds `(x, y)`.
    let layer1 = shared_rat_fixture();
    let _ok = build_layer(
        "swapped-binder-lt",
        r#"
namespace core          = "urn:eigenius:core";
namespace logic         = "urn:eigenius:logic";
namespace eigentt       = "urn:eigenius:eigentt";
namespace rat           = "urn:eigenius:rational";
namespace justification = "urn:eigenius:justification";
namespace prov          = "urn:eigenius:prov";
namespace fx            = "urn:eigenius:test:rat";

resource fx:decl_lt_asym_stmt : justification:Declaration {
    prov:was_attributed_to = fx:author;
    eigentt:proposition = type_expr(
        forall (x : core:rational, y : core:rational) =>
            rat:Lt(x, y) -> rat:Lt(y, x) -> logic:False);
}
"#,
        layer1,
    );
}

#[test]
fn rational_overflow_under_binder_errors_without_panic_and_gcd_sum_succeeds() {
    // Regression for Item 9:
    // 1. Adding two 3000-bit-denominator fractions with identical denominator (`1 / 2^3000 + 1 / 2^3000 = 1 / 2^2999`)
    //    stays within 4096 bits and succeeds via GCD-first addition.
    // 2. Multiplying `2^3000 * 2^3000 = 2^6000` (> 4096 bits) under a binder fails validation
    //    cleanly instead of panicking inside `readback_val`.
    let layer1 = shared_rat_fixture();
    let pow2_3000 = num_bigint::BigInt::from(1u8) << 3000usize;
    let pow2_2999 = num_bigint::BigInt::from(1u8) << 2999usize;

    let ok_src = format!(
        r#"
namespace core          = "urn:eigenius:core";
namespace eigentt       = "urn:eigenius:eigentt";
namespace rat           = "urn:eigenius:rational";
namespace justification = "urn:eigenius:justification";
namespace prov          = "urn:eigenius:prov";
namespace fx            = "urn:eigenius:test:rat";

def fx:tiny : core:rational = rat:div(1r, {pow2_3000}r);
def fx:twice_tiny : core:rational = rat:div(1r, {pow2_2999}r);

resource fx:thm_gcd_sum : justification:Declaration {{
    prov:was_attributed_to = fx:author;
    eigentt:proposition = type_expr(eigentt:Eq(core:rational, rat:add(fx:tiny, fx:tiny), fx:twice_tiny));
    justification:proof_judgement =
        holds( eigentt:logic_kernel,
               type_expr(eigentt:refl(fx:twice_tiny)),
               type_expr(eigentt:Eq(core:rational, rat:add(fx:tiny, fx:tiny), fx:twice_tiny)) );
}}
"#
    );
    let _ok = build_layer("gcd-sum-3000bit", &ok_src, Arc::clone(&layer1));

    let overflow_src = format!(
        r#"
namespace core          = "urn:eigenius:core";
namespace eigentt       = "urn:eigenius:eigentt";
namespace rat           = "urn:eigenius:rational";
namespace justification = "urn:eigenius:justification";
namespace prov          = "urn:eigenius:prov";
namespace fx            = "urn:eigenius:test:rat";

resource fx:thm_overflow_under_binder : justification:Declaration {{
    prov:was_attributed_to = fx:author;
    eigentt:proposition = type_expr(
        forall (u : core:integer) =>
            eigentt:Eq(core:rational, rat:mul({pow2_3000}r, {pow2_3000}r), 0r));
    justification:proof_judgement =
        holds( eigentt:logic_kernel,
               type_expr(fun (u : core:integer) => eigentt:refl(0r)),
               type_expr(
                   forall (u : core:integer) =>
                       eigentt:Eq(core:rational, rat:mul({pow2_3000}r, {pow2_3000}r), 0r)) );
}}
"#
    );
    assert_rejected("overflow-under-binder-no-panic", &overflow_src, layer1);
}

#[test]
fn shadowed_binder_uses_innermost_type_and_cannot_forge_false() {
    // Regression for Item 13: `fun (x : logic:False) => (fun (x : core:integer) => x)(0)` has type
    // `logic:False -> core:integer`, NOT `logic:False -> logic:False`.
    let layer1 = shared_rat_fixture();
    assert_rejected(
        "shadowed-binder-soundness",
        r#"
namespace core          = "urn:eigenius:core";
namespace logic         = "urn:eigenius:logic";
namespace eigentt       = "urn:eigenius:eigentt";
namespace justification = "urn:eigenius:justification";
namespace prov          = "urn:eigenius:prov";
namespace fx            = "urn:eigenius:test:rat";

def fx:inner_id(x : core:integer) : core:integer = x;

resource fx:bad_shadow : justification:Declaration {
    prov:was_attributed_to = fx:author;
    eigentt:proposition = type_expr(logic:False -> logic:False);
    justification:proof_judgement =
        holds( eigentt:logic_kernel,
               type_expr(fun (x : logic:False) => (fun (x : core:integer) => x)(0)),
               type_expr(logic:False -> logic:False) );
}
"#,
        layer1,
    );
}

#[test]
fn value_array_checks_element_type() {
    // Regression for Item 14: `core:value_array` must check each element against `core:element_type`.
    let layer1 = build_layer(
        "value-array-schema",
        r#"
namespace core = "urn:eigenius:core";
namespace fx   = "urn:eigenius:test:va";

class fx:Bucket {
    description = "Holds an integer value_array.";
    requires fx:nums;
}

property fx:nums : core:value_array {
    description = "Homogeneous integer array.";
    element_type = core:integer;
    domain fx:Bucket;
}
"#,
        boot_layer(),
    );

    let mut bad = Resource::new(Iri::parse("urn:eigenius:test:va:bad_bucket").unwrap());
    bad.set(
        Iri::parse(wk::IS_A).unwrap(),
        Value::Array(vec![Value::String(
            "urn:eigenius:test:va:Bucket".to_string(),
        )]),
    );
    bad.set(
        Iri::parse("urn:eigenius:test:va:nums").unwrap(),
        Value::Array(vec![
            Value::Integer(1),
            Value::String("not-an-integer".to_string()),
        ]),
    );
    let mut b = LayerBuilder::new("bad-value-array", Some(layer1));
    b.add_resource(bad).unwrap();
    let layer2 = Arc::new(b.build(LayerStorage::in_memory()));
    let errs: Vec<_> = Validator::new(layer2).validate();
    assert!(
        errs.iter().any(|e| e.rule == ValidationRule::TypeMismatch),
        "expected TypeMismatch on inhomogeneous core:value_array, got {errs:?}"
    );
}

#[test]
fn axiom_env_cache_does_not_leak_layer_arc_cycle() {
    let weak = {
        let child = build_layer(
            "axiom-env-drop",
            r#"
namespace fx = "urn:eigenius:test:axdrop";

axiom fx:dep_id : forall (A : Type 0) => A -> A
"#,
            boot_layer(),
        );
        let env = child.axiom_env();
        assert!(env
            .get(&Iri::parse("urn:eigenius:test:axdrop:dep_id").unwrap())
            .is_some());
        drop(env);
        Arc::downgrade(&child)
    };
    assert!(
        weak.upgrade().is_none(),
        "Layer::axiom_env must downgrade closure layer refs so Layer drops cleanly"
    );
}
