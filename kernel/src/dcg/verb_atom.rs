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

//! **How a verb sense's predicate is named** — one definition, for the importers that mint the
//! names and for the parser and verbalizer that read them.
//!
//! ```text
//! v{sense}_{frame}     v00254150_t      a WordNet verb synset, transitive
//!                      v00717358_p_to   its frame with a `to` argument
//!                      vC0040669_t      the verb sense of a UMLS concept (D97 decision 5)
//!                      vn13509528_i     the verb sense of a WordNet noun synset
//! ```
//!
//! `{sense}` is up to two letters and then digits: the id of what the sense is grounded in. Every
//! frame of one sense shares it, so `v{sense}` is the sense's key and `{frame}` says which
//! arguments the predicate takes. The frame tags are the importers' (`eigenius-wordnet`
//! `verb_frame.rs`).
//!
//! A lexical entry of such a sense has the sense key `verb:{lemma}.{sense}` ([`verb_sense_key`]) —
//! the WordNet importer's `wn:{lemma}.v.{offset}` for the verbs WordNet lacks.
//!
//! The name is read where only a term is at hand and no chain to ask — the normal form of a derived
//! modifier, the verbalizer's walk — so it has to carry that the atom is a verb.

/// A verb predicate's name, read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerbAtom<'a> {
    /// `v00254150`, `vC0040669` — the sense, with its `v`.
    pub key: &'a str,
    /// `t`, `i`, `p_to`, `as`, …
    pub frame: &'a str,
}

impl<'a> VerbAtom<'a> {
    /// Read an atom's local name; `None` if it names no verb sense.
    pub fn parse(local: &'a str) -> Option<VerbAtom<'a>> {
        let (key, frame) = local.split_once('_')?;
        let sense = key.strip_prefix('v')?;
        let digits = sense.trim_start_matches(|c: char| c.is_ascii_alphabetic());
        let letters = sense.len() - digits.len();
        (letters <= 2
            && digits.len() >= 4
            && digits.bytes().all(|b| b.is_ascii_digit())
            && !frame.is_empty())
        .then_some(VerbAtom { key, frame })
    }
}

/// The local name of the predicate for `frame` of the sense grounded in `sense` (`C0040669`,
/// `n13509528`, or a WordNet verb offset).
pub fn verb_atom_name(sense: &str, frame: &str) -> String {
    format!("v{sense}_{frame}")
}

/// The `lexicon:sense` of an entry for `lemma` in the sense grounded in `sense`:
/// `verb:transfect.C0040669`.
pub fn verb_sense_key(lemma: &str, sense: &str) -> String {
    format!("{VERB_SENSE_PREFIX}{lemma}.{sense}")
}

/// The lemma and the sense id of a [`verb_sense_key`]; `None` for any other sense key. The sense is
/// split off from the right: a lemma may hold a `.`.
pub fn parse_verb_sense_key(key: &str) -> Option<(&str, &str)> {
    key.strip_prefix(VERB_SENSE_PREFIX)?.rsplit_once('.')
}

const VERB_SENSE_PREFIX: &str = "verb:";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_verb_atom_names_its_sense_and_frame() {
        for (local, key, frame) in [
            ("v00254150_t", "v00254150", "t"),
            ("v00717358_p_to", "v00717358", "p_to"),
            ("vC0040669_t", "vC0040669", "t"),
            ("vn13509528_i", "vn13509528", "i"),
            ("vHP0001250_i", "vHP0001250", "i"),
        ] {
            assert_eq!(VerbAtom::parse(local), Some(VerbAtom { key, frame }));
        }
    }

    #[test]
    fn other_atoms_are_not_verbs() {
        for local in [
            "v00254150",           // a sense with no frame
            "n13509528",           // a noun synset
            "deg_a00740336",       // a degree
            "volume_of",           // a word
            "variant_t",           // a word with a frame-like tail
            "adv_with",            // an adverbial preposition
            "r00099527",           // an adverb
            "ni_project_achilles", // a named individual
        ] {
            assert_eq!(VerbAtom::parse(local), None, "{local}");
        }
    }

    #[test]
    fn a_minted_name_reads_back() {
        let name = verb_atom_name("C0040669", "p_with");
        let atom = VerbAtom::parse(&name).unwrap();
        assert_eq!((atom.key, atom.frame), ("vC0040669", "p_with"));
    }

    #[test]
    fn a_sense_key_reads_back() {
        let key = verb_sense_key("up-regulate", "C0041904");
        assert_eq!(key, "verb:up-regulate.C0041904");
        assert_eq!(
            parse_verb_sense_key(&key),
            Some(("up-regulate", "C0041904"))
        );
        assert_eq!(parse_verb_sense_key("wn:affect.v.00137313"), None);
        assert_eq!(parse_verb_sense_key("umls:C0041904"), None);
    }
}
