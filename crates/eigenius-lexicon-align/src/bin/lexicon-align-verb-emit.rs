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

//! Emit the verb senses WordNet lacks ([`eigenius_lexicon_align::verb_senses`], D97 slice 5).
//!
//!   lexicon-align-verb-emit --snapshot <store> --out verb-senses.esl
//!
//! The chain must carry the alignment layers: a verb's sense is the class its noun denotes **after**
//! them. `scripts/build-verb-sense-snapshot.sh` runs this and loads the layer.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser;
use eigenius_kernel::bootstrap::bootstrap_persistent;
use eigenius_kernel::dcg::{is_ctor, LexicalIndex, LexicalLookup};
use eigenius_kernel::layer::Layer;
use eigenius_kernel::nbe::term::Exp;
use eigenius_kernel::ontology::{Iri, Value};
use eigenius_kernel::storage::PersistentBackend;
use eigenius_lexicon_align::verb_senses::{
    header, plan, render, Chain, Curated, NounSense, WordNet, EVENT_SYNSETS, EVENT_TUIS,
};
use eigenius_specialist::Lexicon;
use eigenius_storage_rocksdb::RocksStore;
use eigenius_wordnet::wndb::read_data_file;

#[derive(Parser, Debug)]
#[command(about = "Emit verb senses for the verbs WordNet lacks, from the committed chain (D97)")]
struct Args {
    /// A snapshot of the store, alignment layers included. **A COPY** — the reader takes RocksDB
    /// read-write and would otherwise mutate the snapshot it reads.
    #[arg(long)]
    snapshot: PathBuf,
    /// The SPECIALIST `LEXICON` (`scripts/provision-specialist.sh`).
    #[arg(long, default_value = "references/specialist/LEXICON")]
    specialist: PathBuf,
    /// The SPECIALIST release, for the lexicon's descriptor.
    #[arg(long, default_value = "2026")]
    release: String,
    /// WordNet 3.0's `dict`, for the pointers from a noun to its verb.
    #[arg(long, default_value = "references/WordNet-3.0/dict")]
    wordnet_dict: PathBuf,
    #[arg(
        long,
        default_value = "experiments/lexicon-specialist/curated-verbs.json"
    )]
    curated: PathBuf,
    #[arg(long, default_value = "experiments/lexicon-align/verb-senses.esl")]
    out: PathBuf,
}

/// The committed chain, asked for nouns.
struct Committed {
    layer: Arc<Layer>,
    lexicon: LexicalIndex,
    events: Vec<Iri>,
}

const WORDNET: &str = "urn:eigenius:wn:";
const UMLS: &str = "urn:eigenius:umlscui:";
const HPO: &str = "urn:obo:HP:";

impl Committed {
    fn new(layer: Arc<Layer>) -> Committed {
        let events = EVENT_SYNSETS
            .iter()
            .map(|o| format!("{WORDNET}n{o}"))
            .chain(
                EVENT_TUIS
                    .iter()
                    .map(|t| format!("urn:eigenius:umlssty:{t}")),
            )
            .filter_map(|i| Iri::parse(&i).ok())
            .collect();
        Committed {
            lexicon: LexicalIndex::build(Arc::clone(&layer)),
            layer,
            events,
        }
    }

    fn is_event(&self, class: &Iri) -> bool {
        self.events
            .iter()
            .any(|e| self.layer.is_subclass_of(class, e))
    }

    /// One class for a group the chain declares equivalent: WordNet's, else UMLS's, else HPO's.
    fn canonical(&self, class: &Iri) -> Iri {
        let rank = |i: &Iri| {
            [WORDNET, UMLS, HPO]
                .iter()
                .position(|p| i.as_str().starts_with(p))
                .unwrap_or(usize::MAX)
        };
        self.layer
            .class_equivalences()
            .equivalents(class)
            .chain(std::iter::once(class))
            .min_by_key(|i| (rank(i), i.as_str().to_string()))
            .cloned()
            .unwrap_or_else(|| class.clone())
    }
}

/// A class as a sense id; `None` for a class of no imported vocabulary.
fn sense_id(class: &Iri) -> Option<String> {
    let s = class.as_str();
    s.strip_prefix(WORDNET)
        .or_else(|| s.strip_prefix(UMLS))
        .map(str::to_string)
        .or_else(|| s.strip_prefix(HPO).map(|n| format!("HP{n}")))
}

impl Chain for Committed {
    fn has_wordnet_verb(&self, lemma: &str) -> bool {
        self.lexicon.entries_for(lemma).iter().any(|e| {
            e.sense
                .as_deref()
                .and_then(|s| s.strip_prefix("wn:"))
                .is_some_and(|s| s.rsplit('.').nth(1) == Some("v"))
        })
    }

    fn noun_senses(&self, noun: &str) -> Vec<NounSense> {
        let mut out: BTreeMap<String, NounSense> = BTreeMap::new();
        for entry in self.lexicon.entries_for(noun) {
            if entry.in_lexicon.is_none() || is_ctor(entry.item.cat(), "cat_n").is_none() {
                continue;
            }
            let Exp::EigonClass(denoted) = entry.item.sem() else {
                continue;
            };
            let class = self.canonical(denoted);
            let Some(id) = sense_id(&class) else { continue };
            // The alignment leaves `sense` as the importer wrote it, so it still names the concept.
            let concept = entry
                .sense
                .as_deref()
                .and_then(|s| s.strip_prefix("umls:"))
                .and_then(|cui| Iri::parse(&format!("{UMLS}{cui}")).ok());
            let event = self.is_event(denoted) || concept.is_some_and(|c| self.is_event(&c));
            let description = match self.layer.resolve(&class).as_ref().and_then(|r| {
                r.get(&Iri::parse("urn:eigenius:core:description").ok()?)
                    .cloned()
            }) {
                Some(Value::String(d)) => d,
                _ => String::new(),
            };
            out.entry(id.clone())
                .and_modify(|s| s.event |= event)
                .or_insert(NounSense {
                    id,
                    description,
                    event,
                });
        }
        out.into_values().collect()
    }

    fn has_wordnet_atom(&self, local: &str) -> bool {
        Iri::parse(&format!("{WORDNET}{local}")).is_ok_and(|iri| self.layer.resolve(&iri).is_some())
    }
}

fn run(args: &Args) -> Result<(), String> {
    let specialist = Lexicon::read(&args.specialist)
        .map_err(|e| format!("{}: {e}", args.specialist.display()))?;
    let curated: Curated = std::fs::read_to_string(&args.curated)
        .map_err(|e| e.to_string())
        .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
        .map_err(|e| format!("{}: {e}", args.curated.display()))?;
    let data = |pos: &str| {
        let path = args.wordnet_dict.join(format!("data.{pos}"));
        read_data_file(&path).map_err(|e| format!("{}: {e}", path.display()))
    };
    let wordnet = WordNet {
        nouns: data("noun")?,
        verbs: data("verb")?,
    };

    let store = RocksStore::open(&args.snapshot).map_err(|e| format!("open snapshot: {e:?}"))?;
    let backend: Arc<dyn PersistentBackend> = Arc::new(store);
    let ctx = bootstrap_persistent(backend).map_err(|e| format!("resume chain: {e:?}"))?;
    let chain = Committed::new(Arc::clone(ctx.head()));

    let (senses, counts) = plan(&specialist, &curated, &wordnet, &chain).map_err(|errors| {
        format!(
            "{} curated row(s) ground no verb:\n  {}",
            errors.len(),
            errors.join("\n  ")
        )
    })?;
    let (body, rendered) = render(&senses, &chain);
    std::fs::write(&args.out, header(&args.release) + &body)
        .map_err(|e| format!("{}: {e}", args.out.display()))?;

    eprintln!("=== VERB SENSES (D97 slice 5) ===");
    eprintln!("  verbs WordNet lacks         : {}", counts.new_verbs);
    eprintln!("  grounded by their noun      : {}", counts.grounded);
    eprintln!("    in a WordNet verb sense   : {}", counts.wordnet_verb);
    eprintln!("  noun unknown to the lexicon : {}", counts.noun_unknown);
    eprintln!("  no noun named               : {}", counts.no_noun);
    eprintln!(
        "  noun names no event         : {}   ({} classes passed over in all)",
        counts.not_an_event, counts.classes_not_events
    );
    eprintln!("  no frame yet (object + PP)  : {}", counts.no_frame);
    eprintln!("  curated                     : {}", counts.curated);
    eprintln!(
        "  → {} senses, {} predicates, {} entries ({} on closed-class surfaces withheld) → {}",
        senses.len(),
        rendered.atoms,
        rendered.entries,
        rendered.closed_class,
        args.out.display()
    );
    Ok(())
}

fn main() -> ExitCode {
    match run(&Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}
