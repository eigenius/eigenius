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

//! **The apposition miner proposes; the ranker decides.** A `<kind> <Name>` apposition proposes the
//! name as an individual of each sense of the kind that carries names, as one more sense of the name.
//! Snapshot-free: the fixture declares the two WordNet synsets and the UMLS semantic type the
//! proposer's kind table names.

use std::sync::Arc;

use eigenius_kernel::dcg::{
    name_proposals, named_entity_augmentation, LexicalIndex, NameVerdict, SegmentedDocument,
};
use eigenius_kernel::esl;
use eigenius_kernel::layer::{Layer, LayerBuilder, LayerStorage};
use eigenius_kernel::ontology::Iri;

const FIXTURE: &str = r#"
namespace lexicon = "urn:eigenius:lexicon";
namespace fixture = "urn:eigenius:fixture";
namespace wn      = "urn:eigenius:wn";
namespace umlssty = "urn:eigenius:umlssty";

class wn:n00004475 : lexicon:Entity { }
class wn:n00007846 : wn:n00004475 { }
class wn:n00795720 : lexicon:Entity { }
class umlssty:T025 : lexicon:Entity { }
class umlssty:T028 : lexicon:Entity { }

class fixture:Formation : lexicon:Entity { }
class fixture:CellLine : umlssty:T025 { }
class fixture:Guide : wn:n00007846 { }
class fixture:Project : wn:n00795720 { }
class fixture:Rna : lexicon:Entity { }
class fixture:Hero : wn:n00007846 { }

resource fixture:achilles : fixture:Hero { }

resource fixture:line_sg : lexicon:LexicalEntry {
    lexicon:form     = "line";
    lexicon:cat      = type_expr( lexicon:cat_n(fixture:Formation, lexicon:num_any) );
    lexicon:sem      = fixture:Formation;
    lexicon:sem_type = type_expr( Set );
    lexicon:sense    = "fixture_line";
}
resource fixture:cell_line_sg : lexicon:LexicalEntry {
    lexicon:form     = "cell line";
    lexicon:cat      = type_expr( lexicon:cat_n(fixture:CellLine, lexicon:num_any) );
    lexicon:sem      = fixture:CellLine;
    lexicon:sem_type = type_expr( Set );
    lexicon:sense    = "fixture_cell_line";
}
resource fixture:guide_sg : lexicon:LexicalEntry {
    lexicon:form     = "guide";
    lexicon:cat      = type_expr( lexicon:cat_n(fixture:Guide, lexicon:num_any) );
    lexicon:sem      = fixture:Guide;
    lexicon:sem_type = type_expr( Set );
    lexicon:sense    = "fixture_guide";
}
resource fixture:project_sg : lexicon:LexicalEntry {
    lexicon:form     = "project";
    lexicon:cat      = type_expr( lexicon:cat_n(fixture:Project, lexicon:num_any) );
    lexicon:sem      = fixture:Project;
    lexicon:sem_type = type_expr( Set );
    lexicon:sense    = "fixture_project";
}
resource fixture:rna_sg : lexicon:LexicalEntry {
    lexicon:form     = "RNA";
    lexicon:cat      = type_expr( lexicon:cat_n(fixture:Rna, lexicon:num_any) );
    lexicon:sem      = fixture:Rna;
    lexicon:sem_type = type_expr( Set );
    lexicon:sense    = "fixture_rna";
}
class fixture:Organoid : umlssty:T025 { }
class fixture:CivilRightsGroup : lexicon:Entity { }
resource fixture:organoid_sg : lexicon:LexicalEntry {
    lexicon:form     = "organoid";
    lexicon:cat      = type_expr( lexicon:cat_n(fixture:Organoid, lexicon:num_any) );
    lexicon:sem      = fixture:Organoid;
    lexicon:sem_type = type_expr( Set );
    lexicon:sense    = "fixture_organoid";
}
resource fixture:core_sg : lexicon:LexicalEntry {
    lexicon:form     = "CORE";
    lexicon:cat      = type_expr( lexicon:cat_n(fixture:CivilRightsGroup, lexicon:num_any) );
    lexicon:sem      = fixture:CivilRightsGroup;
    lexicon:sem_type = type_expr( Set );
    lexicon:sense    = "fixture_core";
}
class fixture:Khat : wn:n00004475 { }
class fixture:Felid : wn:n00004475 { }
class fixture:CatGene : umlssty:T028 { }
resource fixture:nat_sg : lexicon:LexicalEntry {
    lexicon:form     = "nat";
    lexicon:cat      = type_expr( lexicon:cat_n(fixture:Khat, lexicon:num_any) );
    lexicon:sem      = fixture:Khat;
    lexicon:sem_type = type_expr( Set );
    lexicon:sense    = "fixture_nat";
}
resource fixture:cat_sg : lexicon:LexicalEntry {
    lexicon:form     = "cat";
    lexicon:cat      = type_expr( lexicon:cat_n(fixture:Felid, lexicon:num_any) );
    lexicon:sem      = fixture:Felid;
    lexicon:sem_type = type_expr( Set );
    lexicon:sense    = "fixture_cat";
}
resource fixture:cat_gene_sg : lexicon:LexicalEntry {
    lexicon:form     = "CAT";
    lexicon:cat      = type_expr( lexicon:cat_n(fixture:CatGene, lexicon:num_any) );
    lexicon:sem      = fixture:CatGene;
    lexicon:sem_type = type_expr( Set );
    lexicon:sense    = "fixture_cat_gene";
}
resource fixture:achilles_np : lexicon:LexicalEntry {
    lexicon:form     = "Achilles";
    lexicon:cat      = type_expr( lexicon:cat_np(fixture:Hero, lexicon:sg) );
    lexicon:sem      = fixture:achilles;
    lexicon:sem_type = type_expr( fixture:Hero );
    lexicon:sense    = "fixture_achilles";
}
"#;

fn layer() -> Arc<Layer> {
    let ctx = eigenius_kernel::testing::bootstrap_context();
    let mut b = LayerBuilder::new("apposition-fixture", Some(Arc::clone(ctx.head())));
    for r in esl::compile(FIXTURE, ctx.head()).expect("source compiles") {
        b.add_resource(r).expect("add resource");
    }
    Arc::new(b.build(LayerStorage::in_memory()))
}

const TEXT: [&str; 16] = [
    "The cell line KM12 grew.",
    "Cas9-expressing cell line KM12 grew.",
    "The guide RNA bound.",
    "The guide RNA bound.",
    "The guide Zorro spoke.",
    "The guide Zorro spoke.",
    "Project Achilles screened genes.",
    "We ran project Achilles.",
    "The organoid CCLF-CORE-0001-T grew.",
    "The organoid CCLF-CORE-0001-T grew.",
    "The organoid PNA-CORE grew.",
    "The organoid PNA-CORE grew.",
    "Smith J. Base editing. Nat Commun 2025.",
    "Jones K. Prime editing. Nat Commun 2024.",
    "A CAT PAM implies a relaxed enzyme.",
    "The site was a CAT PAM.",
];

fn iri(s: &str) -> Iri {
    Iri::parse(s).unwrap()
}

#[test]
fn an_apposition_proposes_the_name_under_each_kind_that_carries_names() {
    let layer = layer();
    let lex = LexicalIndex::build(Arc::clone(&layer));
    let units: Vec<String> = TEXT.iter().map(|s| s.to_string()).collect();
    let text = units.join(" ");
    let doc = SegmentedDocument::new(&text, units.clone());
    let decisions: Vec<(String, NameVerdict)> = name_proposals(&layer, &lex, &doc)
        .into_iter()
        .map(|d| (d.entity.surface, d.verdict))
        .collect();
    assert_eq!(
        decisions,
        vec![
            // The kind is "cell line", not "line": a formation carries no names.
            (
                "cell line KM12".to_string(),
                NameVerdict::Proposed(vec![iri("urn:eigenius:fixture:CellLine")])
            ),
            // "RNA" is an ordinary acronym.
            (
                "guide RNA".to_string(),
                NameVerdict::NotAName("RNA".to_string())
            ),
            // A person is never proposed.
            ("guide Zorro".to_string(), NameVerdict::NoNameBearingSense),
            // A name the lexicon has as a name stays eligible: the hero and the project are both
            // senses, and the ranker chooses.
            (
                "Project Achilles".to_string(),
                NameVerdict::Proposed(vec![iri("urn:eigenius:fixture:Project")])
            ),
            // A code with a numeric part is an identifier: `CORE` in it is no word.
            (
                "organoid CCLF-CORE-0001-T".to_string(),
                NameVerdict::Proposed(vec![iri("urn:eigenius:fixture:Organoid")])
            ),
            // Without one, the name is built from words, and `CORE` is a common noun.
            (
                "organoid PNA-CORE".to_string(),
                NameVerdict::NotAName("CORE".to_string())
            ),
            // "Nat Commun", only ever written capitalized, is a journal, not khat named Commun.
            // An acronym kind reaches only the senses spelled as that acronym: no felid `cat`.
            (
                "CAT PAM".to_string(),
                NameVerdict::Proposed(vec![iri("urn:eigenius:fixture:CatGene")])
            ),
        ]
    );

    let aug = named_entity_augmentation(&layer, &lex, &doc);
    let forms: Vec<String> = aug
        .added
        .iter()
        .map(|b| b.provenance.surface.clone())
        .collect();
    assert_eq!(
        forms,
        vec![
            "KM12".to_string(),
            "Achilles".to_string(),
            "CCLF-CORE-0001-T".to_string(),
            "PAM".to_string()
        ]
    );
    let individuals: Vec<&str> = aug
        .supporting
        .iter()
        .filter_map(|r| r.id().map(|i| i.as_str()))
        .collect();
    assert_eq!(
        individuals,
        vec![
            "urn:eigenius:doc:ni_km12_cellline",
            "urn:eigenius:doc:ni_achilles_project",
            "urn:eigenius:doc:ni_cclf_core_0001_t_organoid",
            "urn:eigenius:doc:ni_pam_catgene"
        ]
    );
}
