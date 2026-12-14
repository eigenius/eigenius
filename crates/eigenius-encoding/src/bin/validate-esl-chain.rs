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

//! Compile and validate an ordered stack of ESL layers on top of the immutable bootstrap chain.
//!
//! Each `.esl` path passed on the command line is compiled against the cumulative parent chain
//! and validated with `eigenius_kernel::validation::Validator::validate()`. Exits non-zero if
//! any layer fails to compile or reports any validation error.
//!
//! `--emit-support <path>` writes three tables for a consumer answering "does this still stand
//! without X", and the size of the stack they were read from.
//!
//! - `support`: for every `justification:Conclusion` in the layers given, the support of its
//!   grounds term (`eigenius_kernel::justification::support`) — the alternative leaf-sets, any
//!   one of which carries the conclusion.
//! - `lineage`: for every observed leaf, the resources it was built from, read off provenance
//!   (`prov:ObservationTrace` -> `prov:was_generated_by` -> `prov:used`, transitively). Lineage
//!   stays out of the term: a sample set is what the kernel recomputes over, and the file it
//!   was extracted from is a fact about its origin.
//! - `declared`: for every declared leaf, whether its proposition is an implication (`rule`: a
//!   function the term applies to something) or not (`premise`: taken on the declarer's word).
//! - `stack`: the number of layers given and of resources they hold, so a consumer reports the
//!   counts of the run it reads instead of restating them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser;
use eigenius_kernel::esl;
use eigenius_kernel::justification::support;
use eigenius_kernel::layer::{Layer, LayerBuilder, LayerStorage};
use eigenius_kernel::nbe::term::Exp;
use eigenius_kernel::ontology::Iri;
use eigenius_kernel::program::eigentt_type_mirror::{decode_judgement, decode_type};
use eigenius_kernel::validation::Validator;

const COMPRESSION_RECORD_CLASS: &str = "urn:eigenius:align:CompressionRecord";
const REQUIRED_QUALIFIERS_PROP: &str = "urn:eigenius:align:required_qualifiers";
const DISCHARGED_QUALIFIERS_PROP: &str = "urn:eigenius:align:discharged_qualifiers";
const CONCLUSION_CLASS: &str = "urn:eigenius:justification:Conclusion";
const GROUNDS_JUDGEMENT_PROP: &str = "urn:eigenius:justification:grounds_judgement";
const OBSERVATION_TRACE_CLASS: &str = "urn:eigenius:prov:ObservationTrace";
const ACTIVITY_CLASS: &str = "urn:eigenius:prov:Activity";
const TRACE_RESOURCE_PROP: &str = "urn:eigenius:prov:resource";
const GENERATED_BY_PROP: &str = "urn:eigenius:prov:was_generated_by";
const USED_PROP: &str = "urn:eigenius:prov:used";
const PROPOSITION_PROP: &str = "urn:eigenius:eigentt:proposition";

#[derive(Parser)]
#[command(
    about = "Compile and validate an ordered stack of ESL layers over bootstrap or a lexicon snapshot"
)]
struct Args {
    /// Optional RocksDB lexicon snapshot to stack on top of (instead of bare bootstrap).
    #[arg(long)]
    snapshot: Option<PathBuf>,
    /// Enforce the D103 §7.2 non-droppable-qualifier structural gate on align:CompressionRecord resources.
    #[arg(long)]
    check_compression_gate: bool,
    /// Write the support of every justification:Conclusion in the given layers to this JSON file.
    #[arg(long)]
    emit_support: Option<PathBuf>,
    /// Ordered ESL layer files to compile and validate.
    #[arg(required = true)]
    layers: Vec<PathBuf>,
    /// Maximum validation errors to display per layer before truncating.
    #[arg(long, default_value_t = 25)]
    max_errors: usize,
}

fn check_compression_gate(layer: &Layer) -> Vec<String> {
    let cls_iri = Iri::parse(COMPRESSION_RECORD_CLASS).expect("valid class IRI");
    let req_iri = Iri::parse(REQUIRED_QUALIFIERS_PROP).expect("valid required_qualifiers IRI");
    let dis_iri = Iri::parse(DISCHARGED_QUALIFIERS_PROP).expect("valid discharged_qualifiers IRI");
    let mut violations = Vec::new();
    for (id, res) in layer.iter_resources() {
        if !res.is_instance_of(&cls_iri) {
            continue;
        }
        let required: Vec<Iri> = res
            .properties()
            .get(&req_iri)
            .map(|v| v.as_iri_array())
            .unwrap_or_default();
        let discharged: BTreeSet<Iri> = res
            .properties()
            .get(&dis_iri)
            .map(|v| v.as_iri_array().into_iter().collect())
            .unwrap_or_default();
        let missing: Vec<String> = required
            .into_iter()
            .filter(|q| !discharged.contains(q))
            .map(|q| q.as_str().to_string())
            .collect();
        if !missing.is_empty() {
            violations.push(format!(
                "{}: dropped required qualifier(s): [{}]",
                id.as_str(),
                missing.join(", ")
            ));
        }
    }
    violations
}

/// Conclusion IRI -> alternatives -> leaves, each leaf `{ "ground": ..., "iri": ... }`.
type SupportTable = BTreeMap<String, Vec<Vec<BTreeMap<&'static str, String>>>>;

/// The support of every `justification:Conclusion` this layer adds.
///
/// A conclusion the validator admitted has a decodable judgement and a projectable term, so a
/// failure here is reported as an error rather than skipped.
fn conclusion_supports(layer: &Layer, out: &mut SupportTable) -> Result<(), String> {
    let cls_iri = Iri::parse(CONCLUSION_CLASS).expect("valid class IRI");
    let judgement_iri = Iri::parse(GROUNDS_JUDGEMENT_PROP).expect("valid property IRI");
    for (id, res) in layer.iter_resources() {
        if !res.is_instance_of(&cls_iri) {
            continue;
        }
        let stored = res
            .properties()
            .get(&judgement_iri)
            .ok_or_else(|| format!("{}: conclusion without a grounds judgement", id.as_str()))?;
        let judgement = decode_judgement(stored, layer)
            .map_err(|e| format!("{}: judgement does not decode: {e:?}", id.as_str()))?;
        let alternatives = support(&judgement.term)
            .map_err(|e| format!("{}: term does not project: {e:?}", id.as_str()))?;
        let rows = alternatives
            .into_iter()
            .map(|alt| {
                alt.into_iter()
                    .map(|leaf| {
                        BTreeMap::from([
                            ("ground", leaf.ground.ctor_name().to_string()),
                            ("iri", leaf.iri),
                        ])
                    })
                    .collect()
            })
            .collect();
        out.insert(id.as_str().to_string(), rows);
    }
    Ok(())
}

/// Is the declared resource's proposition an implication?
///
/// A declaration without a stored proposition asserts `core:Asserts(iri)`, which is not one.
/// `forall` binders are looked through: a universally quantified rule is still a rule.
fn declares_rule(head: &Layer, iri: &str) -> Result<bool, String> {
    let prop_iri = Iri::parse(PROPOSITION_PROP).expect("valid property IRI");
    let Some(res) = Iri::parse(iri).ok().and_then(|i| head.resolve(&i)) else {
        return Err(format!("declared leaf {iri} does not resolve"));
    };
    let Some(stored) = res.properties().get(&prop_iri) else {
        return Ok(false);
    };
    let prop = decode_type(stored, head)
        .map_err(|e| format!("{iri}: proposition does not decode: {e:?}"))?;
    Ok(matches!(prop, Exp::Pi(..)))
}

/// What provenance records about where observed resources came from.
#[derive(Default)]
struct Provenance {
    /// Observed resource -> the activities its observation traces name.
    generated_by: BTreeMap<String, BTreeSet<String>>,
    /// Activity -> the resources it consumed.
    used: BTreeMap<String, BTreeSet<String>>,
}

impl Provenance {
    /// Record this layer's observation traces and activities.
    fn collect(&mut self, layer: &Layer) {
        let trace_cls = Iri::parse(OBSERVATION_TRACE_CLASS).expect("valid class IRI");
        let activity_cls = Iri::parse(ACTIVITY_CLASS).expect("valid class IRI");
        let resource_prop = Iri::parse(TRACE_RESOURCE_PROP).expect("valid property IRI");
        let generated_prop = Iri::parse(GENERATED_BY_PROP).expect("valid property IRI");
        let used_prop = Iri::parse(USED_PROP).expect("valid property IRI");
        for (id, res) in layer.iter_resources() {
            let props = res.properties();
            if res.is_instance_of(&trace_cls) {
                let target = props.get(&resource_prop).and_then(|v| v.as_str());
                let activity = props.get(&generated_prop).and_then(|v| v.as_str());
                if let (Some(target), Some(activity)) = (target, activity) {
                    self.generated_by
                        .entry(target.to_string())
                        .or_default()
                        .insert(activity.to_string());
                }
            }
            if res.is_instance_of(&activity_cls) {
                if let Some(used) = props.get(&used_prop) {
                    self.used
                        .entry(id.as_str().to_string())
                        .or_default()
                        .extend(
                            used.as_iri_array()
                                .into_iter()
                                .map(|i| i.as_str().to_string()),
                        );
                }
            }
        }
    }

    /// Every resource `iri` was built from, transitively. Empty for a resource whose
    /// generating activity records no input.
    fn sources_of(&self, iri: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut pending = vec![iri.to_string()];
        while let Some(next) = pending.pop() {
            for activity in self.generated_by.get(&next).into_iter().flatten() {
                for source in self.used.get(activity).into_iter().flatten() {
                    if source != iri && out.insert(source.clone()) {
                        pending.push(source.clone());
                    }
                }
            }
        }
        out
    }
}

fn main() -> ExitCode {
    let args = Args::parse();
    let mut head: Arc<Layer> = match &args.snapshot {
        Some(snap) => match eigenius_encoding::snapshot::open_head(snap) {
            Ok(h) => h,
            Err(e) => {
                eprintln!("snapshot open failed: {e}");
                return ExitCode::FAILURE;
            }
        },
        None => match eigenius_kernel::bootstrap::bootstrap() {
            Ok(b) => Arc::clone(b.head()),
            Err(e) => {
                eprintln!("bootstrap failed: {e:?}");
                return ExitCode::FAILURE;
            }
        },
    };
    let mut total_resources: usize = 0;
    let mut supports = SupportTable::new();
    let mut provenance = Provenance::default();

    for path in &args.layers {
        let src = match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("read {}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        };
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("layer")
            .to_string();
        let compiled = match esl::compile(&src, &head) {
            Ok(rs) => rs,
            Err(errs) => {
                eprintln!(
                    "COMPILE ERROR in {} ({} error(s)):",
                    path.display(),
                    errs.len()
                );
                for err in errs.iter().take(args.max_errors) {
                    eprintln!("  - {err}");
                }
                return ExitCode::FAILURE;
            }
        };
        let count = compiled.len();
        let mut builder = LayerBuilder::new(&name, Some(Arc::clone(&head)));
        for r in compiled {
            if let Err(e) = builder.add_resource(r) {
                eprintln!("LayerBuilder error in {}: {e:?}", path.display());
                return ExitCode::FAILURE;
            }
        }
        let layer = Arc::new(builder.build(LayerStorage::in_memory()));
        let errors = Validator::new(Arc::clone(&layer)).validate();
        if !errors.is_empty() {
            eprintln!(
                "VALIDATION ERROR in {} ({} error(s) across {count} resource(s)):",
                path.display(),
                errors.len()
            );
            for err in errors.iter().take(args.max_errors) {
                eprintln!("  - {err:?}");
            }
            return ExitCode::FAILURE;
        }
        if args.check_compression_gate {
            let gate_errors = check_compression_gate(&layer);
            if !gate_errors.is_empty() {
                eprintln!(
                    "COMPRESSION GATE ERROR in {} ({} violation(s)):",
                    path.display(),
                    gate_errors.len()
                );
                for err in gate_errors.iter().take(args.max_errors) {
                    eprintln!("  - {err}");
                }
                return ExitCode::FAILURE;
            }
        }
        if args.emit_support.is_some() {
            provenance.collect(&layer);
            if let Err(e) = conclusion_supports(&layer, &mut supports) {
                eprintln!("SUPPORT ERROR in {}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        }
        println!("OK  {:5} resource(s)  {}", count, path.display());
        total_resources += count;
        head = layer;
    }

    if let Some(path) = &args.emit_support {
        let observed: BTreeSet<&str> = supports
            .values()
            .flatten()
            .flatten()
            .filter(|leaf| leaf["ground"] == "observed")
            .map(|leaf| leaf["iri"].as_str())
            .collect();
        let lineage: BTreeMap<&str, BTreeSet<String>> = observed
            .into_iter()
            .map(|iri| (iri, provenance.sources_of(iri)))
            .filter(|(_, sources)| !sources.is_empty())
            .collect();
        let declared_iris: BTreeSet<&str> = supports
            .values()
            .flatten()
            .flatten()
            .filter(|leaf| leaf["ground"] == "declared")
            .map(|leaf| leaf["iri"].as_str())
            .collect();
        let mut declared: BTreeMap<&str, &'static str> = BTreeMap::new();
        for iri in declared_iris {
            match declares_rule(&head, iri) {
                Ok(true) => declared.insert(iri, "rule"),
                Ok(false) => declared.insert(iri, "premise"),
                Err(e) => {
                    eprintln!("SUPPORT ERROR: {e}");
                    return ExitCode::FAILURE;
                }
            };
        }
        let table = serde_json::json!({
            "support": supports,
            "lineage": lineage,
            "declared": declared,
            "stack": { "layers": args.layers.len(), "resources": total_resources },
        });
        let json = serde_json::to_string_pretty(&table).expect("support table serialises");
        if let Err(e) = std::fs::write(path, json + "\n") {
            eprintln!("write {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
        println!(
            "Wrote support of {} conclusion(s) and lineage of {} observed leaf/leaves to {}",
            supports.len(),
            lineage.len(),
            path.display()
        );
    }

    println!(
        "\nALL {} layer(s) valid: {} total resource(s), 0 errors.",
        args.layers.len(),
        total_resources
    );
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::Provenance;
    use std::collections::BTreeSet;

    /// `traces`: (observed resource, the run its trace names). `runs`: (run, what it used).
    fn provenance(traces: &[(&str, &str)], runs: &[(&str, &[&str])]) -> Provenance {
        let mut p = Provenance::default();
        for (resource, run) in traces {
            p.generated_by
                .entry(resource.to_string())
                .or_default()
                .insert(run.to_string());
        }
        for (run, used) in runs {
            p.used
                .entry(run.to_string())
                .or_default()
                .extend(used.iter().map(|u| u.to_string()));
        }
        p
    }

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|i| i.to_string()).collect()
    }

    #[test]
    fn lineage_reaches_the_file_a_slice_was_derived_from() {
        // A sample set extracted from a tidy slice that was itself derived from a workbook.
        let p = provenance(
            &[
                ("sampleset", "extraction"),
                ("slice", "derivation"),
                ("workbook", "release"),
            ],
            &[("extraction", &["slice"]), ("derivation", &["workbook"])],
        );
        assert_eq!(p.sources_of("sampleset"), set(&["slice", "workbook"]));
        assert_eq!(p.sources_of("slice"), set(&["workbook"]));
        // A release names no input, so a downloaded file has no lineage.
        assert!(p.sources_of("workbook").is_empty());
        // Nor does a resource no trace is about.
        assert!(p.sources_of("unobserved").is_empty());
    }

    #[test]
    fn two_inputs_of_one_extraction_run_share_its_sources() {
        // Two analyses of one workbook: a sample set and a per-row table, one extraction run.
        let p = provenance(
            &[("sampleset", "extraction"), ("table", "extraction")],
            &[("extraction", &["workbook"])],
        );
        assert_eq!(p.sources_of("sampleset"), p.sources_of("table"));
        assert_eq!(p.sources_of("table"), set(&["workbook"]));
    }

    #[test]
    fn a_run_that_reads_several_files_lists_all_of_them() {
        let p = provenance(
            &[("sampleset", "join")],
            &[("join", &["matrix", "sample_info", "labels"])],
        );
        assert_eq!(
            p.sources_of("sampleset"),
            set(&["labels", "matrix", "sample_info"])
        );
    }

    #[test]
    fn a_provenance_cycle_terminates_without_listing_the_resource_itself() {
        let p = provenance(
            &[("a", "make_a"), ("b", "make_b")],
            &[("make_a", &["b"]), ("make_b", &["a"])],
        );
        assert_eq!(p.sources_of("a"), set(&["b"]));
    }
}
