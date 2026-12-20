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

//! **Verb senses for the verbs WordNet lacks** (D97 slice 5).
//!
//! SPECIALIST has `transfect` as a verb and names its noun, `transfection`; WordNet has no such
//! verb. The verb's sense is grounded in the class its noun denotes:
//!
//! ```text
//! axiom verbsense:vC0040669_t : lexicon:Entity -> lexicon:Entity -> Prop
//! ```
//!
//! The noun is looked up in the **committed chain, above the alignment**, so the sense is that of the
//! class the alignment settled on. `lysis` is an atom of two UMLS concepts, C0024348 and C1536403,
//! and both are merged onto WordNet's n13509528: `lyse` gets that one sense and not one per concept.
//! Emitted by the UMLS importer, from UMLS's own view, the two would be two predicates that mean the
//! same. A lookup in the chain also covers the nouns only WordNet has and the concepts HPO names,
//! with no rule for each source.
//!
//! - **Only events.** A verb says what happens, and its noun can also name a thing that shares the
//!   spelling: `synapsis` is a genus of plants, `medevac` a drug. A class grounds a verb only where
//!   it is an event ([`NounSense::event`]).
//! - **A verb WordNet has under another name.** Where the noun is a WordNet noun whose `+` pointer
//!   leads to a verb synset (`innervation` → `innervate`), `innerve` is a further lemma of that verb
//!   sense and denotes its predicate.
//! - **Syntax** is SPECIALIST's `tran=` and `intran` fields, one predicate per frame
//!   ([`FrameKind`]). An object with a PP (`ditran`) waits for slice 4 and is counted.
//! - **Curated rows** ([`Curated`]) cover the verbs whose noun no source has.

use std::collections::{BTreeMap, BTreeSet};

use eigenius_kernel::dcg::category::prep_constructor;
use eigenius_kernel::dcg::closed_class::is_closed_class_surface;
use eigenius_kernel::dcg::{verb_atom_name, verb_sense_key};
use eigenius_specialist::{Lexicon, Record, VerbComplement, VerbInflection};
use eigenius_wordnet::inflect::{gerunds, past_participles, third_singular, ExtendedStems};
use eigenius_wordnet::verb_frame::{governed, paradigm, FrameKind, Inflections};
use eigenius_wordnet::wndb::{Offset, Synset};

/// The UMLS semantic types under **Event** in the Semantic Network: every TUI whose tree number in
/// `MRSTY.RRF` begins with `B`.
pub const EVENT_TUIS: &[&str] = &[
    "T037", "T038", "T039", "T040", "T041", "T042", "T043", "T044", "T045", "T046", "T047", "T048",
    "T049", "T050", "T051", "T052", "T053", "T054", "T055", "T056", "T057", "T058", "T059", "T060",
    "T061", "T062", "T063", "T064", "T065", "T066", "T067", "T068", "T069", "T070", "T191",
];

/// WordNet's event roots: `event.n.01` (acts and happenings) and `process.n.06` (natural processes,
/// phenomena among them).
pub const EVENT_SYNSETS: &[&str] = &["00029378", "00029677"];

/// A class a noun denotes in the chain.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct NounSense {
    /// The class as a sense id: `n13509528` (WordNet), `C0040669` (UMLS), `HP0001250` (HPO). Classes
    /// the chain declares equivalent have one id.
    pub id: String,
    /// The class's `core:description`.
    pub description: String,
    /// Whether the class is an event: a subclass of one of [`EVENT_TUIS`] or [`EVENT_SYNSETS`], or
    /// the concept its entry was aligned from is.
    pub event: bool,
}

/// What the emitter asks of the committed chain.
pub trait Chain {
    /// Whether WordNet has `lemma` as a verb.
    fn has_wordnet_verb(&self, lemma: &str) -> bool;
    /// The classes the common noun `noun` denotes.
    fn noun_senses(&self, noun: &str) -> Vec<NounSense>;
    /// Whether the atom `wn:{local}` is declared.
    fn has_wordnet_atom(&self, local: &str) -> bool;
}

/// WordNet's noun and verb synsets, for the `+` pointers from a noun to its verb.
pub struct WordNet {
    pub nouns: BTreeMap<Offset, Synset>,
    pub verbs: BTreeMap<Offset, Synset>,
}

/// The curated rows (`experiments/lexicon-specialist/curated-verbs.json`).
#[derive(Debug, Default, serde::Deserialize)]
pub struct Curated {
    pub verbs: Vec<CuratedVerb>,
}

/// One curated verb: grounded in the class its `nouns` denote, or defined here under an `id`.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct CuratedVerb {
    pub lemmas: Vec<String>,
    #[serde(default)]
    pub nouns: Vec<String>,
    pub id: Option<String>,
    pub definition: Option<String>,
    /// The complements, for a verb SPECIALIST has no record of.
    pub complements: Option<Vec<String>>,
    pub why: String,
}

/// What a verb sense is grounded in.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ground {
    /// A WordNet verb synset, reached from the verb's noun.
    WordNetVerb(Offset),
    /// The class the verb's noun denotes, or a curated id.
    Class(String),
}

/// A lemma of a sense: its forms, its frames and the lexicon its entries belong to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SenseLemma {
    pub forms: Vec<Inflections>,
    pub kinds: BTreeSet<FrameKind>,
    pub lexicon: &'static str,
}

/// A verb sense to emit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VerbSense {
    /// The text after the lemma in the predicate's description.
    pub gloss: String,
    pub lemmas: BTreeMap<String, SenseLemma>,
}

/// What [`plan`] counted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts {
    /// SPECIALIST verbs none of whose spellings is a WordNet verb.
    pub new_verbs: usize,
    /// …of them, grounded in at least one sense.
    pub grounded: usize,
    /// …whose nominalization the chain does not have as a common noun.
    pub noun_unknown: usize,
    /// …that name no nominalization.
    pub no_noun: usize,
    /// …whose noun denotes only classes that are no event.
    pub not_an_event: usize,
    /// …grounded, with no frame emittable yet (object + PP, slice 4).
    pub no_frame: usize,
    /// Classes a noun denotes that were passed over as no event.
    pub classes_not_events: usize,
    /// Verbs grounded in a verb sense WordNet has under another lemma.
    pub wordnet_verb: usize,
    pub curated: usize,
}

pub type Senses = BTreeMap<Ground, VerbSense>;

const SPECIALIST_LEXICON: &str = "lexicon:specialist";
const CURATED_LEXICON: &str = "lexicon:curated";

/// The verb senses of `lexicon`'s verbs that WordNet lacks, and of the curated rows. An `Err` lists
/// the curated rows that ground nothing: a row that silently emitted no entry would leave its verb
/// missing with nothing to show for it.
pub fn plan(
    lexicon: &Lexicon,
    curated: &Curated,
    wordnet: &WordNet,
    chain: &dyn Chain,
) -> Result<(Senses, Counts), Vec<String>> {
    let by_entry: BTreeMap<&str, &Record> = lexicon
        .records()
        .iter()
        .map(|r| (r.entry.as_str(), r))
        .collect();
    let curated_lemmas: BTreeSet<String> = curated
        .verbs
        .iter()
        .flat_map(|v| v.lemmas.iter().map(|l| l.to_lowercase()))
        .collect();
    let mut senses = Senses::new();
    let mut counts = Counts::default();

    for rec in lexicon.records().iter().filter(|r| r.cat() == "verb") {
        let lemmas = spellings(rec);
        if lemmas.iter().any(|l| chain.has_wordnet_verb(l)) {
            continue;
        }
        counts.new_verbs += 1;
        if lemmas.iter().any(|l| curated_lemmas.contains(l)) {
            continue; // the curated row speaks for it
        }
        let nouns: BTreeSet<String> = rec
            .nominalizations()
            .iter()
            .filter(|n| n.cat == "noun")
            .flat_map(|n| match by_entry.get(n.entry.as_str()) {
                Some(r) => spellings(r),
                None => BTreeSet::from([n.lemma.to_lowercase()]),
            })
            .collect();
        if nouns.is_empty() {
            counts.no_noun += 1;
            continue;
        }
        let found = ground(&nouns, wordnet, chain);
        counts.classes_not_events += found.not_events;
        if found.senses.is_empty() {
            if found.not_events > 0 {
                counts.not_an_event += 1;
            } else {
                counts.noun_unknown += 1;
            }
            continue;
        }
        let kinds = frames(rec);
        if kinds.is_empty() {
            counts.no_frame += 1;
            continue;
        }
        counts.grounded += 1;
        counts.wordnet_verb += usize::from(
            found
                .senses
                .keys()
                .any(|g| matches!(g, Ground::WordNetVerb(_))),
        );
        for (ground, gloss) in found.senses {
            for lemma in &lemmas {
                add(
                    &mut senses,
                    &ground,
                    &gloss,
                    lemma,
                    SenseLemma {
                        forms: inflections(lemma, Some(rec)),
                        kinds: kinds.clone(),
                        lexicon: SPECIALIST_LEXICON,
                    },
                );
            }
        }
    }

    let mut errors = Vec::new();
    for row in &curated.verbs {
        match curated_senses(row, lexicon, wordnet, chain) {
            Ok((found, kinds)) => {
                counts.curated += 1;
                for (ground, gloss) in found {
                    for lemma in &row.lemmas {
                        let rec = lexicon.lookup(lemma, "verb").next();
                        add(
                            &mut senses,
                            &ground,
                            &gloss,
                            lemma,
                            SenseLemma {
                                forms: inflections(lemma, rec),
                                kinds: kinds.clone(),
                                lexicon: CURATED_LEXICON,
                            },
                        );
                    }
                }
            }
            Err(e) => errors.push(format!("{}: {e}", row.lemmas.join(", "))),
        }
    }
    if errors.is_empty() {
        Ok((senses, counts))
    } else {
        Err(errors)
    }
}

/// The base and the spelling variants of a record, lowercased.
fn spellings(rec: &Record) -> BTreeSet<String> {
    std::iter::once(&rec.base)
        .chain(&rec.spelling_variants)
        .map(|s| s.to_lowercase())
        .collect()
}

#[derive(Default)]
struct Grounded {
    /// Each ground with the gloss of its sense.
    senses: BTreeMap<Ground, String>,
    not_events: usize,
}

/// The senses a verb has through its `nouns`.
fn ground(nouns: &BTreeSet<String>, wordnet: &WordNet, chain: &dyn Chain) -> Grounded {
    let mut out = Grounded::default();
    let mut passed_over = BTreeSet::new();
    for noun in nouns {
        for sense in chain.noun_senses(noun) {
            if !sense.event {
                passed_over.insert(sense.id);
                continue;
            }
            let verbs = sense
                .id
                .strip_prefix('n')
                .and_then(|offset| wordnet.nouns.get(offset))
                .map(|synset| synset.derivations_of(noun, "v"))
                .unwrap_or_default();
            if verbs.is_empty() {
                out.senses.insert(
                    Ground::Class(sense.id),
                    format!("verb of «{}»", sense.description),
                );
            }
            for offset in verbs {
                let gloss = wordnet
                    .verbs
                    .get(&offset)
                    .map(|v| v.gloss.clone())
                    .unwrap_or_default();
                out.senses.insert(Ground::WordNetVerb(offset), gloss);
            }
        }
    }
    out.not_events = passed_over.len();
    out
}

/// A curated row's senses and frames.
#[allow(clippy::type_complexity)]
fn curated_senses(
    row: &CuratedVerb,
    lexicon: &Lexicon,
    wordnet: &WordNet,
    chain: &dyn Chain,
) -> Result<(BTreeMap<Ground, String>, BTreeSet<FrameKind>), String> {
    let kinds = match &row.complements {
        Some(named) => named
            .iter()
            .map(|c| match c.as_str() {
                "object" => Ok(FrameKind::Transitive),
                "intransitive" => Ok(FrameKind::Intransitive),
                "clause" => Ok(FrameKind::Clausal),
                p if prep_constructor(p).is_some() => Ok(FrameKind::PpOblique(Some(governed(p)))),
                other => Err(format!("`{other}` names no complement")),
            })
            .collect::<Result<BTreeSet<_>, _>>()?,
        None => row
            .lemmas
            .iter()
            .flat_map(|l| lexicon.lookup(l, "verb"))
            .flat_map(frames)
            .collect(),
    };
    if kinds.is_empty() {
        return Err("no `complements`, and SPECIALIST gives none".to_string());
    }
    let senses = match (&row.id, &row.definition) {
        (Some(id), Some(definition)) if row.nouns.is_empty() => {
            BTreeMap::from([(Ground::Class(id.clone()), definition.clone())])
        }
        (None, None) if !row.nouns.is_empty() => {
            let nouns = row.nouns.iter().map(|n| n.to_lowercase()).collect();
            let found = ground(&nouns, wordnet, chain).senses;
            if found.is_empty() {
                return Err(format!("no event class is named by {:?}", row.nouns));
            }
            found
        }
        _ => return Err("give either `nouns`, or an `id` with a `definition`".to_string()),
    };
    Ok((senses, kinds))
}

/// The frames a SPECIALIST verb record gives: an object, a PP with a preposition the lexicon has, a
/// finite clause, and the use with none.
fn frames(rec: &Record) -> BTreeSet<FrameKind> {
    let mut out: BTreeSet<FrameKind> = rec
        .verb_complements()
        .into_iter()
        .filter_map(|c| match c {
            VerbComplement::Object => Some(FrameKind::Transitive),
            VerbComplement::Clause => Some(FrameKind::Clausal),
            VerbComplement::Pp(p) => {
                prep_constructor(&p).map(|_| FrameKind::PpOblique(Some(governed(&p))))
            }
        })
        .collect();
    if rec.is_intransitive() {
        out.insert(FrameKind::Intransitive);
    }
    out
}

/// The inflections of `lemma`: those its SPECIALIST record writes out or the rule it names, the
/// regular ones without a record.
fn inflections(lemma: &str, rec: Option<&Record>) -> Vec<Inflections> {
    let named = rec.map(Record::verb_inflections).unwrap_or_default();
    let mut out: Vec<Inflections> = Vec::new();
    for inflection in &named {
        let forms = match inflection {
            VerbInflection::Regular => regular(lemma),
            VerbInflection::Doubling => doubling(lemma),
            VerbInflection::Irregular {
                base,
                third_singular,
                past,
                past_participle,
                gerund,
            } if base.eq_ignore_ascii_case(lemma) => Inflections {
                third_singular: third_singular.clone(),
                gerunds: vec![gerund.clone()],
                past_participles: vec![past_participle.clone()],
                pasts: vec![past.clone()],
            },
            // Another spelling's forms.
            VerbInflection::Irregular { .. } => continue,
        };
        if !out.contains(&forms) {
            out.push(forms);
        }
    }
    if out.is_empty() {
        out.push(regular(lemma));
    }
    out
}

/// SPECIALIST's `reg`, or a verb without a record: the forms spelling rules give. Here SPECIALIST,
/// not `verb.exc`, names a doubled stem, as `regd` ([`doubling`]): most of these verbs are ones
/// WordNet lacks, and `verb.exc` lists none of those.
fn regular(lemma: &str) -> Inflections {
    let none = ExtendedStems::default();
    let past = past_participles(lemma, &none);
    Inflections {
        third_singular: third_singular(lemma),
        gerunds: gerunds(lemma, &none),
        past_participles: past.clone(),
        pasts: past,
    }
}

/// `regd`: the final consonant doubles (`cotransfer`, `cotransferred`).
fn doubling(lemma: &str) -> Inflections {
    let last = lemma.chars().last().map(String::from).unwrap_or_default();
    let past = vec![format!("{lemma}{last}ed")];
    Inflections {
        third_singular: third_singular(lemma),
        gerunds: vec![format!("{lemma}{last}ing")],
        past_participles: past.clone(),
        pasts: past,
    }
}

fn add(senses: &mut Senses, ground: &Ground, gloss: &str, lemma: &str, new: SenseLemma) {
    let sense = senses.entry(ground.clone()).or_insert_with(|| VerbSense {
        gloss: gloss.to_string(),
        lemmas: BTreeMap::new(),
    });
    match sense.lemmas.get_mut(lemma) {
        // Two records of one spelling: the union of what they say.
        Some(old) => {
            old.kinds.extend(new.kinds);
            for f in new.forms {
                if !old.forms.contains(&f) {
                    old.forms.push(f);
                }
            }
        }
        None => {
            sense.lemmas.insert(lemma.to_string(), new);
        }
    }
}

/// What [`render`] wrote.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rendered {
    pub atoms: usize,
    pub entries: usize,
    /// Forms withheld because the closed class owns the surface.
    pub closed_class: usize,
}

/// The layer's header. Its glosses come from UMLS and WordNet, so it carries their notices.
pub fn header(specialist_release: &str) -> String {
    format!(
        "\
// ════════════════════════════════════════════════════════════════════
// Verb senses for the verbs WordNet lacks (D97 slice 5).
//
// The verbs, their inflections and their complements are from the SPECIALIST Lexicon
// {specialist_release} (U.S. National Library of Medicine, Lexical Systems Group). Their senses are
// the classes their nouns denote in the chain below, and the curated definitions of
// experiments/lexicon-specialist/curated-verbs.json.
//
// The glosses are quoted from the UMLS Metathesaurus, whose license every recipient needs
// (https://uts.nlm.nih.gov/uts/), and from WordNet 3.0, Copyright 2006 by Princeton University,
// under the WordNet 3.0 license.
// ════════════════════════════════════════════════════════════════════
namespace core       = \"urn:eigenius:core\";
namespace reflection = \"urn:eigenius:reflection\";
namespace epistemic  = \"urn:eigenius:reflection:epistemic\";
namespace eigentt    = \"urn:eigenius:eigentt\";
namespace lexicon    = \"urn:eigenius:lexicon\";
namespace wn         = \"urn:eigenius:wn\";
namespace verbsense  = \"urn:eigenius:verbsense\";

resource lexicon:specialist : lexicon:Lexicon {{
    lexicon:source   = \"SPECIALIST Lexicon {specialist_release}, U.S. National Library of Medicine: verbs, inflections and complements; senses from the classes their nouns denote\";
    lexicon:version  = \"{specialist_release}\";
    lexicon:language = \"en\";
    lexicon:domain   = \"biomedical\";
    lexicon:license  = \"SPECIALIST Lexicon terms and conditions (NLM); glosses under the UMLS Metathesaurus License and the WordNet 3.0 license\";
}}

resource lexicon:curated : lexicon:Lexicon {{
    lexicon:source   = \"Eigenius, experiments/lexicon-specialist/curated-verbs.json\";
    lexicon:language = \"en\";
    lexicon:domain   = \"biomedical\";
}}

"
    )
}

/// Render the senses: per sense and frame one predicate, and per lemma its inflected entries.
pub fn render(senses: &Senses, chain: &dyn Chain) -> (String, Rendered) {
    let mut buf = String::new();
    let mut rep = Rendered::default();
    for (ground, sense) in senses {
        let id = match ground {
            Ground::WordNetVerb(id) | Ground::Class(id) => id,
        };
        let kinds: BTreeSet<FrameKind> = sense
            .lemmas
            .values()
            .flat_map(|l| l.kinds.iter().copied())
            .collect();
        let label = sense.lemmas.keys().next().cloned().unwrap_or_default();
        for kind in kinds {
            let atom = verb_atom_name(id, &kind.tag());
            let declared = match ground {
                // WordNet gives its own verb sense this frame already.
                Ground::WordNetVerb(_) if chain.has_wordnet_atom(&atom) => true,
                _ => false,
            };
            let space = if declared { "wn" } else { "verbsense" };
            if !declared {
                buf.push_str(&format!(
                    "axiom verbsense:{atom} : {} desc: \"{} — {}\"\n\n",
                    kind.arrow(),
                    esc(&label),
                    esc(&sense.gloss),
                ));
                rep.atoms += 1;
            }
            for (i, (lemma, l)) in sense.lemmas.iter().enumerate() {
                if !l.kinds.contains(&kind) {
                    continue;
                }
                let key = match ground {
                    Ground::WordNetVerb(offset) => {
                        format!("wn:{}.v.{offset}", lemma.replace(' ', "_"))
                    }
                    Ground::Class(id) => verb_sense_key(lemma, id),
                };
                let mut written = BTreeSet::new();
                for (n, forms) in l.forms.iter().enumerate() {
                    for form in paradigm(lemma, kind, forms) {
                        if is_closed_class_surface(&form.surface) {
                            rep.closed_class += 1;
                            continue;
                        }
                        // A second inflection class repeats the base form.
                        if !written.insert((form.surface.clone(), form.cat.clone())) {
                            continue;
                        }
                        let class = if n == 0 {
                            String::new()
                        } else {
                            format!("_{n}")
                        };
                        buf.push_str(&format!(
                            "resource verbsense:e_{atom}_{i}{class}{suffix} : lexicon:LexicalEntry {{\n\
                             \x20   lexicon:form       = \"{surface}\";\n\
                             \x20   lexicon:cat        = type_expr( {cat} );\n\
                             \x20   lexicon:sem        = {space}:{atom};\n\
                             \x20   lexicon:sem_type   = type_expr( {arrow} );\n\
                             \x20   lexicon:sense      = \"{key}\";\n\
                             \x20   lexicon:in_lexicon = {lexicon};\n\
                             }}\n\n",
                            suffix = form.suffix,
                            surface = esc(&form.surface),
                            cat = form.cat,
                            arrow = kind.arrow(),
                            key = esc(&key),
                            lexicon = l.lexicon,
                        ));
                        rep.entries += 1;
                    }
                }
            }
        }
    }
    (buf, rep)
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\n', '\r'], " ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use eigenius_wordnet::wndb::parse_data_line;

    /// The records as provisioned (`transfect` E0061738, `lyse` E0038443), cut to the fields read.
    const LEXICON: &str = "\
{base=transfect\nentry=E0061738\n\tcat=verb\n\tvariants=reg\n\ttran=np\n\tnominalization=transfection|noun|E0061740\n}
{base=transfection\nentry=E0061740\n\tcat=noun\n\tvariants=uncount\n}
{base=lyse\nentry=E0038443\n\tcat=verb\n\tvariants=reg\n\tintran\n\ttran=np\n\tnominalization=lysis|noun|E0038447\n}
{base=lysis\nentry=E0038447\n\tcat=noun\n\tvariants=uncount\n}
{base=innerve\nentry=E1\n\tcat=verb\n\tvariants=reg\n\ttran=np\n\tnominalization=innervation|noun|E2\n}
{base=medevac\nentry=E3\n\tcat=verb\n\tvariants=reg\n\ttran=np\n\tnominalization=medevac|noun|E4\n}
{base=cotransfer\nentry=E5\n\tcat=verb\n\tvariants=regd\n\ttran=np\n\tnominalization=co-transfer|noun|E6\n}
{base=affect\nentry=E7\n\tcat=verb\n\tvariants=reg\n\ttran=np\n\tnominalization=transfection|noun|E0061740\n}
{base=counterstain\nentry=E0330369\n\tcat=verb\n\tvariants=reg\n\ttran=np\n}
";

    struct Fixture;

    fn sense(id: &str, description: &str, event: bool) -> NounSense {
        NounSense {
            id: id.into(),
            description: description.into(),
            event,
        }
    }

    impl Chain for Fixture {
        fn has_wordnet_verb(&self, lemma: &str) -> bool {
            lemma == "affect"
        }
        fn noun_senses(&self, noun: &str) -> Vec<NounSense> {
            match noun {
                "transfection" => vec![sense("C0040669", "Transfection — The uptake of DNA", true)],
                // Both UMLS concepts and WordNet's noun are one class in the aligned chain.
                "lysis" => vec![sense("n13509528", "dissolution of cells", true)],
                "innervation" => vec![sense("n05684561", "the neural supply", true)],
                "medevac" => vec![sense("C0700567", "Medevac", false)],
                "co-transfer" => vec![sense("C0000001", "Cotransfer", true)],
                _ => vec![],
            }
        }
        fn has_wordnet_atom(&self, local: &str) -> bool {
            local == "v02226706_t"
        }
    }

    fn wordnet() -> WordNet {
        let index = |lines: &[&str]| {
            lines
                .iter()
                .filter_map(|l| parse_data_line(l))
                .map(|s| (s.offset.clone(), s))
                .collect()
        };
        WordNet {
            nouns: index(&[
                "13509528 22 n 01 lysis 0 000 | dissolution of cells",
                "05684561 09 n 02 innervation 0 supply 0 001 + 02226706 v 0101 | the neural supply",
            ]),
            verbs: index(&[
                "02226706 40 v 01 innervate 0 000 01 + 11 00 | supply nerves to (some organ or body part)",
            ]),
        }
    }

    fn planned(curated: &Curated) -> (Senses, Counts) {
        plan(
            &Lexicon::parse(LEXICON).unwrap(),
            curated,
            &wordnet(),
            &Fixture,
        )
        .unwrap()
    }

    #[test]
    fn a_verb_wordnet_lacks_takes_the_class_its_noun_denotes() {
        let (senses, counts) = planned(&Curated::default());
        let transfect = &senses[&Ground::Class("C0040669".into())];
        assert_eq!(
            transfect.lemmas.keys().collect::<Vec<_>>(),
            ["transfect"],
            "`affect` names the same noun here but is a WordNet verb"
        );
        let (esl, _) = render(&senses, &Fixture);
        assert!(
            esl.contains("axiom verbsense:vC0040669_t : lexicon:Entity -> lexicon:Entity -> Prop")
        );
        assert!(esl.contains("lexicon:form       = \"transfected\";"));
        assert!(esl.contains("lexicon:sense      = \"verb:transfect.C0040669\";"));
        assert_eq!(counts.new_verbs, 6);
        assert_eq!(counts.no_noun, 1, "counterstain");
    }

    /// The alignment took both UMLS concepts of `lysis` to one WordNet class, so there is one sense,
    /// with the two frames SPECIALIST gives.
    #[test]
    fn concepts_the_alignment_merged_give_one_sense() {
        let (senses, _) = planned(&Curated::default());
        let lyse: Vec<_> = senses
            .iter()
            .filter(|(_, s)| s.lemmas.contains_key("lyse"))
            .collect();
        assert_eq!(lyse.len(), 1);
        assert_eq!(*lyse[0].0, Ground::Class("n13509528".into()));
        assert_eq!(
            lyse[0].1.lemmas["lyse"].kinds,
            BTreeSet::from([FrameKind::Intransitive, FrameKind::Transitive])
        );
    }

    /// `innervation`'s pointer leads to `innervate`: the new lemma denotes WordNet's own predicate.
    #[test]
    fn a_verb_wordnet_has_under_another_name_shares_its_sense() {
        let (senses, counts) = planned(&Curated::default());
        assert!(senses.contains_key(&Ground::WordNetVerb("02226706".into())));
        let (esl, _) = render(&senses, &Fixture);
        assert!(esl.contains("lexicon:sem        = wn:v02226706_t;"));
        assert!(esl.contains("lexicon:sense      = \"wn:innerve.v.02226706\";"));
        assert!(!esl.contains("axiom verbsense:v02226706_t"));
        assert_eq!(counts.wordnet_verb, 1);
    }

    #[test]
    fn a_thing_that_shares_the_nouns_spelling_grounds_no_verb() {
        let (senses, counts) = planned(&Curated::default());
        assert!(!senses.values().any(|s| s.lemmas.contains_key("medevac")));
        assert_eq!(counts.not_an_event, 1);
    }

    #[test]
    fn specialists_doubling_is_followed() {
        let (senses, _) = planned(&Curated::default());
        let (esl, _) = render(&senses, &Fixture);
        assert!(esl.contains("\"cotransferred\""));
        assert!(!esl.contains("\"cotransfered\""));
    }

    fn curated(json: &str) -> Curated {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn a_curated_definition_is_a_sense_with_specialists_syntax() {
        let c = curated(
            r#"{"verbs":[{"id":"S0001","lemmas":["counterstain"],"definition":"stain again","why":"w"}]}"#,
        );
        let (senses, counts) = planned(&c);
        let (esl, _) = render(&senses, &Fixture);
        assert!(esl.contains("axiom verbsense:vS0001_t : lexicon:Entity -> lexicon:Entity -> Prop desc: \"counterstain — stain again\""));
        assert!(esl.contains("lexicon:in_lexicon = lexicon:curated;"));
        assert_eq!(counts.curated, 1);
    }

    #[test]
    fn a_curated_row_that_grounds_nothing_is_an_error() {
        let c = curated(
            r#"{"verbs":[{"lemmas":["passage"],"nouns":["no such noun"],"complements":["object"],"why":"w"}]}"#,
        );
        let err = plan(&Lexicon::parse(LEXICON).unwrap(), &c, &wordnet(), &Fixture).unwrap_err();
        assert!(err[0].contains("passage"), "{err:?}");
    }

    /// The committed rows parse, and each says what it stands on.
    #[test]
    fn the_committed_rows_are_well_formed() {
        let c = curated(include_str!(
            "../../../experiments/lexicon-specialist/curated-verbs.json"
        ));
        let mut ids = BTreeSet::new();
        for v in &c.verbs {
            assert!(!v.why.is_empty());
            assert_eq!(v.id.is_some(), v.definition.is_some(), "{:?}", v.lemmas);
            assert_ne!(v.id.is_some(), !v.nouns.is_empty(), "{:?}", v.lemmas);
            if let Some(id) = &v.id {
                assert!(ids.insert(id.clone()), "{id} twice");
                let atom = verb_atom_name(id, "t");
                assert!(eigenius_kernel::dcg::VerbAtom::parse(&atom).is_some());
            }
        }
    }
}
