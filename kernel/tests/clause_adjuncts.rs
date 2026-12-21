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

//! **Adjuncts of a VP** that the closed class gained for the WRN methods: `according to` over an
//! NP, and `while` over a gerund VP that shares the main clause's subject. Snapshot-free.

use std::sync::Arc;

use eigenius_kernel::dcg::{pretty_term, Identity, Parser};
use eigenius_kernel::esl;
use eigenius_kernel::layer::{LayerBuilder, LayerStorage};

const FIXTURE: &str = r#"
namespace lexicon = "urn:eigenius:lexicon";
namespace fixture = "urn:eigenius:fixture";

class fixture:Assay : lexicon:Entity { }
class fixture:Gene : lexicon:Entity { }
class fixture:Effect : lexicon:Entity { }
class fixture:Protocol : lexicon:Entity { }

axiom fixture:test  : lexicon:Entity -> lexicon:Entity -> Prop
axiom fixture:model : lexicon:Entity -> lexicon:Entity -> Prop

resource fixture:assay_sg : lexicon:LexicalEntry {
    lexicon:form     = "assay";
    lexicon:cat      = type_expr( lexicon:cat_n(fixture:Assay, lexicon:sg) );
    lexicon:sem      = fixture:Assay;
    lexicon:sem_type = type_expr( Set );
    lexicon:sense    = "fixture_assay";
}
resource fixture:gene_sg : lexicon:LexicalEntry {
    lexicon:form     = "gene";
    lexicon:cat      = type_expr( lexicon:cat_n(fixture:Gene, lexicon:sg) );
    lexicon:sem      = fixture:Gene;
    lexicon:sem_type = type_expr( Set );
    lexicon:sense    = "fixture_gene";
}
resource fixture:effect_sg : lexicon:LexicalEntry {
    lexicon:form     = "effect";
    lexicon:cat      = type_expr( lexicon:cat_n(fixture:Effect, lexicon:sg) );
    lexicon:sem      = fixture:Effect;
    lexicon:sem_type = type_expr( Set );
    lexicon:sense    = "fixture_effect";
}
resource fixture:protocol_sg : lexicon:LexicalEntry {
    lexicon:form     = "protocol";
    lexicon:cat      = type_expr( lexicon:cat_n(fixture:Protocol, lexicon:sg) );
    lexicon:sem      = fixture:Protocol;
    lexicon:sem_type = type_expr( Set );
    lexicon:sense    = "fixture_protocol";
}
resource fixture:tested_fin : lexicon:LexicalEntry {
    lexicon:form     = "tested";
    lexicon:cat      = type_expr( lexicon:fwd(lexicon:m_all, lexicon:bwd(lexicon:m_all, lexicon:cat_s(lexicon:dcl, lexicon:fin), lexicon:cat_np(lexicon:Entity, lexicon:num_any)), lexicon:cat_np(lexicon:Entity, lexicon:num_any)) );
    lexicon:sem      = fixture:test;
    lexicon:sem_type = type_expr( lexicon:Entity -> lexicon:Entity -> Prop );
    lexicon:sense    = "fixture_test";
}
resource fixture:modeling_ger : lexicon:LexicalEntry {
    lexicon:form     = "modeling";
    lexicon:cat      = type_expr( lexicon:fwd(lexicon:m_all, lexicon:bwd(lexicon:m_all, lexicon:cat_s(lexicon:dcl, lexicon:ger), lexicon:cat_np(lexicon:Entity, lexicon:num_any)), lexicon:cat_np(lexicon:Entity, lexicon:num_any)) );
    lexicon:sem      = fixture:model;
    lexicon:sem_type = type_expr( lexicon:Entity -> lexicon:Entity -> Prop );
    lexicon:sense    = "fixture_model";
}
"#;

fn parser() -> Parser {
    let ctx = eigenius_kernel::testing::bootstrap_context();
    let mut b = LayerBuilder::new("clause-adjuncts-fixture", Some(Arc::clone(ctx.head())));
    for r in esl::compile(FIXTURE, ctx.head()).expect("source compiles") {
        b.add_resource(r).expect("add resource");
    }
    Parser::build(Arc::new(b.build(LayerStorage::in_memory())))
}

fn readings(text: &str) -> Vec<String> {
    parser()
        .parse(text, &Identity)
        .iter()
        .map(|it| pretty_term(it.sem()))
        .collect()
}

/// An ungoverned `according to` modifies the predication: «Lentivirus was transduced into HEK293T
/// cells according to Broad Institute protocols» had no reading, because the closed class gave
/// `according to` only the argument-marker entry a governing word selects.
#[test]
fn according_to_modifies_a_vp() {
    let readings = readings("The assay tested the gene according to the protocol.");
    assert!(
        readings.iter().any(|r| r.contains("adv_according_to")
            && r.contains("Protocol")
            && r.contains("test")),
        "expected the VP adjunct; got {readings:#?}"
    );
}

/// `while` takes a gerund VP whose subject is the main clause's: «Two-way ANOVA tested differences
/// … while modeling individual guide effects» had a forced cut before `while`, which took only a
/// finite clause. `While` is factive, so the reading closes one obligation per clause at its root —
/// the same as the finite subordinator's.
#[test]
fn while_takes_a_gerund_vp_sharing_the_subject() {
    use eigenius_kernel::nbe::term::{Exp, Patt};
    let (closed, open) = parser().parse_open(
        "The assay tested the gene while modeling the effect.",
        &Identity,
    );
    assert!(open.is_empty(), "no obligation is left a hole");
    let reading = closed
        .iter()
        .find(|it| {
            let sem = pretty_term(it.sem());
            sem.contains("While") && sem.contains("test") && sem.contains("model")
        })
        .unwrap_or_else(|| {
            panic!(
                "expected `while` over the gerund VP; got {:#?}",
                closed
                    .iter()
                    .map(|it| pretty_term(it.sem()))
                    .collect::<Vec<_>>()
            )
        });
    let sem = pretty_term(reading.sem());
    assert!(
        sem.contains("model(the(Effect), the(Assay))"),
        "the gerund's subject is the main clause's: {sem}"
    );
    let mut proofs = 0;
    let mut cur = reading.sem();
    while let Exp::Sig(Patt::Var(_), _, body) = cur {
        proofs += 1;
        cur = body;
    }
    assert_eq!(proofs, 2, "one obligation per clause: {sem}");
}
