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
//! **Where a packed forest's structures come from** (`EIGENIUS_TRACE_AMBIGUITY`).
//!
//! The extractor takes at most [`CLASSIFY_BUDGET`](super::super::parse::CLASSIFY_BUDGET) readings, one
//! per structure first; when the top nodes hold more structures than that, the rest are never seen.
//! This instrument counts the structures and names the rules that multiply them.
//!
//! **Count.** A node's structures: one for its leaves (the sense variants of one category), plus, for
//! each other edge, the product of its children's. It counts derivations, not skeletons: two edges that
//! build one skeleton count twice, so the figure bounds the skeleton count from above.
//!
//! **Attribution.** Every non-leaf edge belongs to a rule: the combinator or grammar-rule table row a
//! `Combine` matched ([`combine_rule_name`]), a token-keyed rule's name, or a unary shift's kind. For
//! each rule the forest is recounted without that rule's edges. A rule whose removal leaves no parse is
//! load-bearing; one whose removal leaves `w` of `t` structures multiplies the count by `t / w`.
//!
//! **Cores.** The smallest spans whose own nodes hold at least the threshold of structures: where the
//! ambiguity sits in the sentence.
//!
//! Output, one tab-separated record per line, every line tagged with the sentence:
//!
//! ```text
//! AMBIG       <text>  <structures>  <nodes>
//! AMBIG_RULE  <text>  <rule>        <structures without the rule>
//! AMBIG_CORE  <text>  <i>..<j>      <structures in the span>  <span words>
//! ```

use std::collections::{BTreeMap, BTreeSet};

use super::super::grammar::Grammar;
use super::super::preprocess::{join_surfaces, Token};
use super::super::rules::combinators::combine_rule_name;
use super::forest::{Edge, Forest, NodeId};

/// The default core threshold, when `EIGENIUS_TRACE_AMBIGUITY` carries no number.
pub(crate) const DEFAULT_CORE_THRESHOLD: f64 = 64.0;

/// The rule an edge belongs to; `None` for a leaf.
fn edge_rule(grammar: &Grammar, forest: &Forest, edge: &Edge) -> Option<String> {
    match edge {
        Edge::Leaf(_) => None,
        Edge::Unary { kind, .. } => Some(format!("{kind:?}")),
        Edge::Binary { rule, .. } => Some(Grammar::bin_rule_name(*rule).to_string()),
        Edge::Combine { left, right } => Some(
            combine_rule_name(
                &forest.nodes[*left].rep,
                &forest.nodes[*right].rep,
                &grammar.layer,
            )
            .unwrap_or("group")
            .to_string(),
        ),
    }
}

/// Structure counts per node, with the edges of `without` left out.
struct Counter<'f> {
    forest: &'f Forest,
    rules: &'f [Vec<Option<String>>],
    without: Option<&'f str>,
    memo: Vec<Option<f64>>,
    open: Vec<bool>,
}

impl Counter<'_> {
    fn count(&mut self, node: NodeId) -> f64 {
        if let Some(c) = self.memo[node] {
            return c;
        }
        // A unary cycle contributes nothing: a derivation does not pass through a node twice.
        if self.open[node] {
            return 0.0;
        }
        self.open[node] = true;
        let mut total = 0.0;
        let mut leaf = false;
        for (e, edge) in self.forest.nodes[node].edges.iter().enumerate() {
            if self.without.is_some() && self.rules[node][e].as_deref() == self.without {
                continue;
            }
            total += match edge {
                Edge::Leaf(_) => {
                    leaf = true;
                    0.0
                }
                Edge::Unary { child, .. } => self.count(*child),
                Edge::Combine { left, right } | Edge::Binary { left, right, .. } => {
                    self.count(*left) * self.count(*right)
                }
            };
        }
        if leaf {
            total += 1.0;
        }
        self.open[node] = false;
        self.memo[node] = Some(total);
        total
    }
}

/// The profile of `forest` for `text`, `top` its clause roots, as tab-separated records (module doc).
/// `core_threshold` is the structure count a span must reach to be reported as a core.
pub(crate) fn ambiguity_profile(
    grammar: &Grammar,
    forest: &Forest,
    tokens: &[Token],
    top: &[NodeId],
    text: &str,
    core_threshold: f64,
) -> String {
    let rules: Vec<Vec<Option<String>>> = forest
        .nodes
        .iter()
        .map(|n| {
            n.edges
                .iter()
                .map(|e| edge_rule(grammar, forest, e))
                .collect()
        })
        .collect();
    let counter = |without: Option<&str>| {
        let mut c = Counter {
            forest,
            rules: &rules,
            without,
            memo: vec![None; forest.nodes.len()],
            open: vec![false; forest.nodes.len()],
        };
        let roots: f64 = top.iter().map(|&t| c.count(t)).sum();
        (roots, c.memo)
    };
    let (total, memo) = counter(None);
    let text = text.replace(['\t', '\n'], " ");
    let mut out = format!("AMBIG\t{text}\t{total:.0}\t{}\n", forest.nodes.len());

    // Only the rules a reading can use: those on edges below the roots.
    let mut reachable: BTreeSet<&str> = BTreeSet::new();
    let mut seen = vec![false; forest.nodes.len()];
    let mut stack: Vec<NodeId> = top.to_vec();
    while let Some(n) = stack.pop() {
        if std::mem::replace(&mut seen[n], true) {
            continue;
        }
        for (e, edge) in forest.nodes[n].edges.iter().enumerate() {
            if let Some(rule) = rules[n][e].as_deref() {
                reachable.insert(rule);
            }
            match edge {
                Edge::Leaf(_) => {}
                Edge::Unary { child, .. } => stack.push(*child),
                Edge::Combine { left, right } | Edge::Binary { left, right, .. } => {
                    stack.extend([*left, *right]);
                }
            }
        }
    }
    for rule in reachable {
        let (without, _) = counter(Some(rule));
        out.push_str(&format!("AMBIG_RULE\t{text}\t{rule}\t{without:.0}\n"));
    }

    // Per span, the structures its nodes hold; a core reaches the threshold and neither one-token-
    // shorter span inside it does.
    let mut span_count: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    for (i, row) in forest.cells.iter().enumerate() {
        for (j, cell) in row.iter().enumerate() {
            let c: f64 = cell.values().map(|&n| memo[n].unwrap_or(0.0)).sum();
            if c > 0.0 {
                span_count.insert((i, j), c);
            }
        }
    }
    let at = |i: usize, j: usize| span_count.get(&(i, j)).copied().unwrap_or(0.0);
    for (&(i, j), &c) in &span_count {
        let inner_below = (i == j)
            || (at(i + 1, j) < core_threshold && at(i, j.saturating_sub(1)) < core_threshold);
        if c >= core_threshold && inner_below {
            let words = tokens.get(i..=j).map(join_surfaces).unwrap_or_default();
            out.push_str(&format!("AMBIG_CORE\t{text}\t{i}..{j}\t{c:.0}\t{words}\n"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::super::skeleton::skeleton_of;
    use super::super::extract::tests::{exhaustive, parser, SENTENCES};
    use super::*;

    /// The records of one profile: the total, and each rule's count without it.
    fn parse_profile(profile: &str) -> (f64, BTreeMap<String, f64>) {
        let mut total = None;
        let mut rules = BTreeMap::new();
        for line in profile.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            match f[0] {
                "AMBIG" => total = Some(f[2].parse().unwrap()),
                "AMBIG_RULE" => {
                    rules.insert(f[2].to_string(), f[3].parse().unwrap());
                }
                _ => {}
            }
        }
        (total.expect("an AMBIG record"), rules)
    }

    /// The count bounds the forest's skeletons from above, a rule's removal never adds a structure,
    /// and the nominal sentences owe structures to a nominal rule.
    #[test]
    fn the_count_bounds_the_skeletons_and_removal_only_lowers_it() {
        let parser = parser();
        for text in SENTENCES {
            let (grammar, forest, roots) = parser.forest_of(text);
            let tokens = parser.tokenize(text);
            let profile = ambiguity_profile(grammar, &forest, &tokens, &roots, text, 4.0);
            let (total, rules) = parse_profile(&profile);
            let mut memo = BTreeMap::new();
            let skeletons: BTreeSet<String> = roots
                .iter()
                .flat_map(|&root| exhaustive(grammar, &forest, root, &mut memo))
                .map(|it| skeleton_of(it.sem()))
                .collect();
            assert!(
                total >= skeletons.len() as f64,
                "{text:?}: {total} < {} skeletons\n{profile}",
                skeletons.len()
            );
            assert!(!rules.is_empty(), "{text:?}\n{profile}");
            for (rule, without) in &rules {
                assert!(*without <= total, "{text:?}: without {rule}\n{profile}");
            }
            if text.contains("blick zob") {
                assert!(
                    rules.values().any(|&w| w > 0.0 && w < total),
                    "{text:?}: some rule multiplies the count\n{profile}"
                );
            }
        }
    }
}
