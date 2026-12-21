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
//! **Lazy extraction from the packed forest** — Huang & Chiang (2005) Algorithm 3, run at two levels.
//!
//! The felicity budget is spent one reading per STRUCTURE before it buys a second sense variant of any
//! one ([`super::super::skeleton::spread_over_keys`] says why a cost prefix is wrong). So a node does
//! not enumerate items; it enumerates **structures**, cheapest first, and each structure enumerates its
//! **members**, cheapest first. Both lists grow only when something above asks for an entry:
//!
//! - A structure of a node is reached from an edge and one structure of each child. The edge's
//!   structure pairs form a grid, explored outward from the cheapest corner.
//! - A member of a structure is reached from one member of each child structure — the same grid, one
//!   level down ([`Stream`]).
//!
//! Costs add up along a derivation, so a grid entry's children give a lower bound on its cost, and an
//! entry is built only when its bound is the cheapest left.
//!
//! A structure is the skeleton of the category and of the sem's normal form: the sem evaluated and read
//! back, as the felicity gate reads it. Derivations that reach one meaning by different routes, such as
//! a type-raised subject applied forward and the plain subject applied backward, have one structure,
//! and their streams are merged under its key. A member is new only if its category and normal form
//! are, so the routes give one member and a parent combines each meaning once. Keyed by the printed
//! term instead, the extractions over the 740 WRN sentences read 1,085,029 root structures whose
//! readings fell under 117,147 structures, and 943,905 of the 1,117,830 felicity checks spent on them
//! returned a reading already found (2026-12-20). Keyed by normal form, the extractions find 202,446
//! structures against 117,142, with 669,753 checks against 1,931,687, and 23 of them reach a cap
//! against 261.
//!
//! The binary rules whose decision reads the sem test only whether it is a coordination (the rule
//! registry's `escape_hatch_matches_sig` holds them to that), and that test is part of the forest's
//! packing signature ([`super::forest::node_sig`]), so a node's members pass it alike. What a rule
//! builds can still depend on the term: [`conjoin_canonical`] sorts restrictors by a partial β-normal
//! form, so two terms of one meaning can give their conjuncts in two orders, and one member keeps one
//! order. On the 740 sentences that drops 4 readings of one sentence, each present in the other order.
//!
//! [`conjoin_canonical`]: super::super::rules::combinators::conjoin_canonical
//!
//! At the root a structure is the reading's, not the derivation's. [`Extractor::best`] hands each root
//! item to a reading function — the parser's felicity gate, which normalizes the sem — and spends the
//! budget per structure of what that returns ([`Reading`]). Derivations whose terms differ but
//! normalize to one meaning share one share. Every root structure's first member is read before any
//! structure's second, so a refused member passes its structure on to the next member only after the
//! structures not yet read.
//!
//! [`Extractor::best`] takes `k` readings at the root, and that demand bounds the work below it — as
//! long as rules take most of what they are offered. A rule can refuse every structure of a node that
//! the forest let it combine with: the forest decided on the node's representative, and how a noun is
//! refined depends on modifiers whose own nodes do not record it. Finding the few that fit, several
//! such rules deep, would enumerate the forest, so the work at one node is capped
//! ([`MAX_ATTEMPTS`]). Reaching the cap is reported.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};
use std::fmt::Write;
use std::sync::Arc;

use sha2::{Digest, Sha256};

use super::super::derivation::Step;
use super::super::grammar::Grammar;
use super::super::item::{Cost, Item};
use super::super::parse::DEFAULT_FOREST_CAP;
use super::super::rules::combinators::apply;
use super::super::rules::registry::{unary_shifts, UnaryKind};
use super::super::skeleton::skeleton_of;
use super::derived_combine;
use super::forest::{node_shape, Edge, Forest, NodeId};
use crate::nbe::env::Rho;
use crate::nbe::env_global::Env;
use crate::nbe::eval::eval_env;
use crate::nbe::readback::try_readback_val;
use crate::nbe::subst::free_vars;
use crate::nbe::term::{Exp, Patt};
use crate::nbe::val::{Neut, Val};

/// How many member pairs in a row a rule may refuse before a [`Stream`] is given up.
///
/// Whether two constituents combine is nearly always settled by their structures. The exceptions read a
/// sense: coordination needs a class both conjuncts fall under, and a verb may select for one. So a
/// refused stream goes on to its next pair; but one that will refuse every pair would go through the
/// product of its children's senses. Over the WRN first page only coordinations accepted a pair after a
/// refusal, at most four refusals later.
const MAX_REFUSALS: usize = 1024;

/// How many combinations are attempted at one node. Over the 740 WRN sentences 30 nodes reach it
/// (2026-12-20): 26 roots of 20 sentences and 4 nodes below a root. At the four roots of the two
/// sentences "The screening findings show that WRN is …" the rule refuses more than 3,700 of the 4,096
/// pairs; at most other roots the attempts build members of structures already found.
const MAX_ATTEMPTS: usize = 2 * DEFAULT_FOREST_CAP;

/// How many root items one [`Extractor::best`] may hand its reading function. Each is a felicity
/// check — an evaluation, a readback and a type check — and the check can refuse most of what a
/// sentence's roots hold: 11,091 of 11,902 for "The Avana dataset contains gene dependencies estimated
/// for each gene and cell line with the algorithm CERES." (2026-12-20). So the budget alone does not
/// bound the checks.
pub(crate) const MAX_READING_TRIES: usize = 8 * DEFAULT_FOREST_CAP;

/// What [`Extractor::best`] needs of a reading: its cost, the structure it takes its share of the
/// budget under, and its identity, which counts two derivations of it once.
pub(crate) trait Reading {
    fn cost(&self) -> Cost;
    fn structure(&self) -> String;
    fn identity(&self) -> Key;
}

/// A root item taken as it is: its structure is the skeleton of its sem.
impl Reading for Item {
    fn cost(&self) -> Cost {
        Item::cost(self)
    }
    fn structure(&self) -> String {
        skeleton_of(self.sem())
    }
    fn identity(&self) -> Key {
        key(format_args!("{:?}", self.sem()))
    }
}

/// What [`Extractor::best`] took from the forest.
pub(crate) struct Extraction<R> {
    /// The readings, one per structure before a second of any, each round cheapest structure first.
    pub items: Vec<R>,
    /// How many structures they cover.
    pub structures: usize,
    /// Whether the forest holds readings beyond these.
    pub more: bool,
    /// How many searches stopped at [`MAX_REFUSALS`], [`MAX_ATTEMPTS`] or [`MAX_READING_TRIES`].
    pub stopped: usize,
    /// How many root items the reading function was given.
    pub tried: usize,
}

/// The lazily grown structure and member lists of every node of one forest.
pub(crate) struct Extractor<'a> {
    grammar: &'a Grammar,
    forest: &'a Forest,
    env: Env,
    nodes: Vec<NodeState>,
    stopped: usize,
}

/// One node's structures, as far as they have been asked for.
#[derive(Default)]
struct NodeState {
    opened: bool,
    structures: Vec<Structure>,
    /// Structure key → index in `structures`.
    by_key: BTreeMap<Key, usize>,
    /// Streams whose structure is not known yet, cheapest first.
    frontier: BinaryHeap<Reverse<Queued>>,
    /// Structure pairs already queued.
    queued: BTreeSet<Pair>,
    /// The pair whose grid neighbours are queued at the next request, and its cost, which bounds
    /// theirs — not queued before, because that asks the children for a further structure.
    expand: Option<(Cost, Pair)>,
    next_seq: usize,
    attempts: usize,
}

/// The readings of one node that share a structure, as far as they have been asked for.
#[derive(Default)]
struct Structure {
    members: Vec<Arc<Item>>,
    /// `(category, normal form)` of every member, so that two derivations of one reading count once.
    seen: BTreeSet<Key>,
    /// The streams that feed this structure, each with its next item built.
    heads: BinaryHeap<Reverse<Queued>>,
    /// Streams whose next item is built at the next request.
    resting: Vec<Stream>,
}

/// An edge of a node and one structure of each child: a source of readings that all have the same
/// structure. For a [`Edge::Unary`] edge `right` is which of the shift's results it takes; for a
/// [`Edge::Leaf`] both are 0.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Pair {
    edge: usize,
    left: usize,
    right: usize,
}

/// The readings of one [`Pair`], cheapest first: the grid of its children's members.
struct Stream {
    pair: Pair,
    /// `(lower bound, left member, right member)`.
    grid: BinaryHeap<Reverse<(Cost, usize, usize)>>,
    seen: BTreeSet<(usize, usize)>,
    /// The grid entry whose neighbours are added at the next request.
    expand: Option<(usize, usize)>,
    started: bool,
    /// Refusals since the last item built.
    refusals: usize,
}

/// A stream waiting in a queue. `cost` is the cost of `head`, or a lower bound while `head` is unbuilt.
/// Ordered by cost, then by arrival, which makes extraction deterministic.
struct Queued {
    cost: Cost,
    seq: usize,
    stream: Stream,
    head: Option<Box<Head>>,
}

/// A built item and the normal form of its sem. The normal form decides the item's structure and
/// whether it is a new member of it, so two derivations of one meaning are one member.
struct Head {
    item: Item,
    normal: Exp,
}

impl PartialEq for Queued {
    fn eq(&self, o: &Self) -> bool {
        (self.cost, self.seq) == (o.cost, o.seq)
    }
}
impl Eq for Queued {}
impl PartialOrd for Queued {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Queued {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        (self.cost, self.seq).cmp(&(o.cost, o.seq))
    }
}

/// The identity of a term, hashed. The text of a long sentence's readings is far larger than the
/// readings themselves, whose subterms are shared.
pub(crate) type Key = [u8; 32];

pub(crate) fn key(text: std::fmt::Arguments) -> Key {
    struct Hashed(Sha256);
    impl Write for Hashed {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            self.0.update(s);
            Ok(())
        }
    }
    let mut hashed = Hashed(Sha256::new());
    hashed.write_fmt(text).expect("hashing cannot fail");
    hashed.0.finalize().into()
}

/// One attempt at a grid entry.
enum Built {
    Item(Box<Head>),
    /// The rule does not combine these two members.
    Refused,
    /// The grid is used up, or the search has stopped.
    End,
}

impl<'a> Extractor<'a> {
    pub(crate) fn new(grammar: &'a Grammar, forest: &'a Forest) -> Self {
        Extractor {
            grammar,
            forest,
            env: grammar.env(),
            nodes: forest.nodes.iter().map(|_| NodeState::default()).collect(),
            stopped: 0,
        }
    }

    /// The `k` readings to spend the felicity budget on, over all of `roots`: the cheapest reading of
    /// each structure, then the second of each, and so on. `finish` turns a root's item into a
    /// reading, or refuses it; structures and readings are told apart by what it returns
    /// ([`Reading`]), and nothing above a root consults the item's category.
    ///
    /// A root structure of the forest belongs to the structure of its cheapest reading; a later
    /// member whose reading has another structure is given in its root structure's turn (96
    /// readings over the 740 WRN sentences, 2026-12-19).
    ///
    /// Root structures are read cheapest first, each one's first member before any one's second: a
    /// refused member hands its structure on to the next member only after every root structure has
    /// been read once. On the 740 sentences, with structures keyed by the printed term (2026-12-19),
    /// the function took 1,075,085 of 1,085,029 first members and none of the 32,801 later members of
    /// refused structures. Read in cost order, those retries came before structures not yet read and
    /// spent the root's [`MAX_ATTEMPTS`] on them: "The Avana dataset contains gene dependencies
    /// estimated for each gene and cell line with the algorithm CERES." gave 26 structures for 14,337
    /// tries, and 414 for 14,221 in this order.
    pub(crate) fn best<R: Reading>(
        &mut self,
        roots: &[NodeId],
        k: usize,
        finish: impl Fn(&Item) -> Option<R>,
    ) -> Extraction<R> {
        /// A root structure of the forest: its next member, and that member's reading once read.
        struct Source<R> {
            node: NodeId,
            structure: usize,
            at: usize,
            head: Option<R>,
        }
        /// The root structures whose readings share a structure. `next` holds each source's next
        /// member by cost — exact for a head, else a lower bound: the cost of the member before it.
        struct Group<R> {
            sources: Vec<Source<R>>,
            next: BinaryHeap<Reverse<(Cost, usize)>>,
            seen: BTreeSet<Key>,
        }
        // One reading past the budget tells whether the budget cut anything.
        let want = k + 1;
        let mut tried = 0usize;
        let mut capped = false;
        let mut groups: Vec<Group<R>> = Vec::new();
        let mut by_key: BTreeMap<String, usize> = BTreeMap::new();
        // `(member, cost, root, structure)`: the next member to read of each root structure reached,
        // every structure's first member before any structure's second. The cost is a lower bound
        // until the member is built: a node gives its structures, and a structure its members,
        // cheapest first, so the one before bounds the next.
        let mut probes: BinaryHeap<Reverse<(usize, Cost, usize, usize)>> = BinaryHeap::new();
        for (r, &root) in roots.iter().enumerate() {
            if let Some(first) = self.member(root, 0, 0) {
                probes.push(Reverse((0, first.cost(), r, 0)));
            }
        }
        while groups.len() < want {
            let Some(Reverse((at, bound, r, structure))) = probes.pop() else {
                break;
            };
            let Some(member) = self.member(roots[r], structure, at) else {
                continue;
            };
            if member.cost() > bound {
                probes.push(Reverse((at, member.cost(), r, structure)));
                continue;
            }
            if at == 0 {
                probes.push(Reverse((0, member.cost(), r, structure + 1)));
            }
            if tried == MAX_READING_TRIES {
                capped = true;
                break;
            }
            tried += 1;
            let Some(reading) = finish(&member) else {
                probes.push(Reverse((at + 1, member.cost(), r, structure)));
                continue;
            };
            let key = reading.structure();
            let cost = reading.cost();
            let source = Source {
                node: roots[r],
                structure,
                at,
                head: Some(reading),
            };
            let g = match by_key.get(&key) {
                Some(&g) => g,
                None => {
                    by_key.insert(key, groups.len());
                    groups.push(Group {
                        sources: Vec::new(),
                        next: BinaryHeap::new(),
                        seen: BTreeSet::new(),
                    });
                    groups.len() - 1
                }
            };
            let group = &mut groups[g];
            group.next.push(Reverse((cost, group.sources.len())));
            group.sources.push(source);
        }

        let mut items: Vec<R> = Vec::new();
        let mut live = true;
        while live && items.len() < want {
            live = false;
            for group in &mut groups {
                // The cheapest reading this group has not given yet. Past [`MAX_READING_TRIES`]
                // only readings already read are given.
                while let Some(Reverse((bound, s))) = group.next.pop() {
                    let source = &mut group.sources[s];
                    let reading = match source.head.take() {
                        Some(head) => {
                            source.at += 1;
                            group.next.push(Reverse((head.cost(), s)));
                            head
                        }
                        None => {
                            if capped {
                                continue;
                            }
                            let Some(member) =
                                self.member(source.node, source.structure, source.at)
                            else {
                                continue;
                            };
                            if member.cost() > bound {
                                group.next.push(Reverse((member.cost(), s)));
                                continue;
                            }
                            if tried == MAX_READING_TRIES {
                                capped = true;
                                continue;
                            }
                            tried += 1;
                            source.at += 1;
                            group.next.push(Reverse((member.cost(), s)));
                            match finish(&member) {
                                Some(reading) => reading,
                                None => continue,
                            }
                        }
                    };
                    if group.seen.insert(reading.identity()) {
                        items.push(reading);
                        live = true;
                        break;
                    }
                }
                if items.len() == want {
                    break;
                }
            }
        }
        let more = items.len() > k;
        items.truncate(k);
        Extraction {
            structures: groups.len().min(items.len()),
            items,
            more,
            stopped: self.stopped + usize::from(capped),
            tried,
        }
    }

    /// Member `at` of structure `structure` of `node`, or `None` if there is no such structure or
    /// member.
    fn member(&mut self, node: NodeId, structure: usize, at: usize) -> Option<Arc<Item>> {
        while self.nodes[node].structures.len() <= structure {
            if !self.next_structure(node) {
                return None;
            }
        }
        while self.nodes[node].structures[structure].members.len() <= at {
            if !self.next_member(node, structure) {
                return None;
            }
        }
        Some(self.nodes[node].structures[structure].members[at].clone())
    }

    /// Find the node's next structure. `false` when there is none.
    fn next_structure(&mut self, node: NodeId) -> bool {
        let known = self.nodes[node].structures.len();
        while self.assign(node).is_some() {
            if self.nodes[node].structures.len() > known {
                return true;
            }
        }
        false
    }

    /// Build the first item of the node's cheapest unassigned stream and assign the stream to the
    /// structure of that item, which is returned. `None` when every stream is assigned.
    fn assign(&mut self, node: NodeId) -> Option<usize> {
        if !std::mem::replace(&mut self.nodes[node].opened, true) {
            self.open(node);
        }
        loop {
            if self.nodes[node].attempts == MAX_ATTEMPTS {
                self.nodes[node].expand = None;
            }
            if let Some((_, Pair { edge, left, right })) = self.nodes[node].expand.take() {
                for (left, right) in [(left + 1, right), (left, right + 1)] {
                    self.queue_pair(node, Pair { edge, left, right });
                }
            }
            let Reverse(mut queued) = self.nodes[node].frontier.pop()?;
            let Some(head) = &queued.head else {
                if !std::mem::replace(&mut queued.stream.started, true) {
                    self.nodes[node].expand = Some((queued.cost, queued.stream.pair));
                }
                match self.step(node, &mut queued.stream) {
                    Built::Item(head) => {
                        queued.cost = head.item.cost();
                        queued.head = Some(head);
                    }
                    Built::Refused => match self.bound(node, &mut queued.stream) {
                        Some(bound) => queued.cost = bound,
                        None => continue,
                    },
                    Built::End => continue,
                }
                self.nodes[node].frontier.push(Reverse(queued));
                continue;
            };
            let structure = key(format_args!(
                "{}|{}",
                skeleton_of(head.item.cat()),
                skeleton_of(&head.normal)
            ));
            let state = &mut self.nodes[node];
            let new = state.structures.len();
            let structure = *state.by_key.entry(structure).or_insert(new);
            if structure == new {
                state.structures.push(Structure::default());
            }
            state.structures[structure].heads.push(Reverse(queued));
            return Some(structure);
        }
    }

    /// The normal form of `sem`, as the felicity gate computes it: evaluated and read back, with
    /// its free variables, the holes a pronoun leaves, read as themselves. A sem that does not
    /// evaluate stands for itself.
    fn normal_form(&self, sem: &Exp) -> Exp {
        let mut rho = Rho::Nil;
        for name in free_vars(sem) {
            rho = rho.extend(Patt::Var(name.clone()), Val::Nt(Neut::Gen(0, name)));
        }
        eval_env(sem, &rho, &self.env)
            .ok()
            .and_then(|val| try_readback_val(0, &val).ok())
            .unwrap_or_else(|| sem.clone())
    }

    /// Find the structure's next member. `false` when there is none.
    fn next_member(&mut self, node: NodeId, structure: usize) -> bool {
        loop {
            let resting = std::mem::take(&mut self.nodes[node].structures[structure].resting);
            for mut stream in resting {
                let head = loop {
                    match self.step(node, &mut stream) {
                        Built::Item(head) => break Some(head),
                        Built::Refused => {}
                        Built::End => break None,
                    }
                };
                if let Some(head) = head {
                    let state = &mut self.nodes[node];
                    let queued = Queued {
                        cost: head.item.cost(),
                        seq: state.seq(),
                        stream,
                        head: Some(head),
                    };
                    state.structures[structure].heads.push(Reverse(queued));
                }
            }
            // A stream not assigned yet may belong to this structure and hold a cheaper member.
            let state = &self.nodes[node];
            let unassigned = (state.frontier.peek().map(|Reverse(queued)| queued.cost))
                .into_iter()
                .chain(state.expand.map(|(cost, _)| cost))
                .min();
            let cheapest = state.structures[structure].heads.peek();
            let settled = cheapest.is_some_and(|Reverse(head)| {
                unassigned.is_none_or(|unassigned| head.cost <= unassigned)
            });
            if !settled && self.assign(node).is_some() {
                continue;
            }
            let target = &mut self.nodes[node].structures[structure];
            let Some(Reverse(queued)) = target.heads.pop() else {
                return false;
            };
            target.resting.push(queued.stream);
            let Head { item, normal } = *queued.head.expect("a structure queues built items");
            if target
                .seen
                .insert(key(format_args!("{:?}|{normal:?}", item.cat())))
            {
                target.members.push(Arc::new(item));
                return true;
            }
        }
    }

    /// Queue the cheapest pair of every edge of `node`.
    fn open(&mut self, node: NodeId) {
        for edge in 0..self.forest.nodes[node].edges.len() {
            let pair = Pair {
                edge,
                left: 0,
                right: 0,
            };
            self.queue_pair(node, pair);
        }
    }

    /// Queue a structure pair, if it is new and both children have the structure.
    fn queue_pair(&mut self, node: NodeId, pair: Pair) {
        if self.nodes[node].queued.contains(&pair) {
            return;
        }
        let mut stream = Stream {
            pair,
            grid: BinaryHeap::new(),
            seen: BTreeSet::new(),
            expand: None,
            started: false,
            refusals: 0,
        };
        self.queue_entry(node, &mut stream, 0, 0);
        let Some(&Reverse((cost, _, _))) = stream.grid.peek() else {
            return;
        };
        let state = &mut self.nodes[node];
        state.queued.insert(pair);
        let queued = Queued {
            cost,
            seq: state.seq(),
            stream,
            head: None,
        };
        state.frontier.push(Reverse(queued));
    }

    /// Add a grid entry to a stream, if it is new and both children have the member.
    fn queue_entry(&mut self, node: NodeId, stream: &mut Stream, li: usize, ri: usize) {
        if !stream.seen.insert((li, ri)) {
            return;
        }
        let Pair { edge, left, right } = stream.pair;
        let forest = self.forest;
        let bound = match &forest.nodes[node].edges[edge] {
            Edge::Leaf(item) => ((left, right, li, ri) == (0, 0, 0, 0)).then(|| item.cost()),
            Edge::Combine { left: l, right: r }
            | Edge::Binary {
                left: l, right: r, ..
            } => self
                .member(*l, left, li)
                .zip(self.member(*r, right, ri))
                .map(|(l, r)| l.cost().saturating_add(r.cost())),
            // How many results of this shape the shift gives, the forest decided on the child's
            // representative.
            Edge::Unary { child, kind } => (ri == 0
                && (right == 0
                    || right < self.shifted(node, &forest.nodes[*child].rep, *kind).len()))
            .then(|| self.member(*child, left, li))
            .flatten()
            .map(|item| item.cost()),
        };
        if let Some(bound) = bound {
            stream.grid.push(Reverse((bound, li, ri)));
        }
    }

    /// The stream's lower bound on what it has left, or `None` if it has nothing left.
    fn bound(&mut self, node: NodeId, stream: &mut Stream) -> Option<Cost> {
        if let Some((li, ri)) = stream.expand.take() {
            self.queue_entry(node, stream, li + 1, ri);
            self.queue_entry(node, stream, li, ri + 1);
        }
        stream.grid.peek().map(|Reverse((cost, _, _))| *cost)
    }

    /// Build the stream's cheapest remaining grid entry.
    fn step(&mut self, node: NodeId, stream: &mut Stream) -> Built {
        if self.nodes[node].attempts == MAX_ATTEMPTS || self.bound(node, stream).is_none() {
            return Built::End;
        }
        let Some(Reverse((_, li, ri))) = stream.grid.pop() else {
            return Built::End;
        };
        stream.expand = Some((li, ri));
        let attempts = &mut self.nodes[node].attempts;
        *attempts += 1;
        if *attempts == MAX_ATTEMPTS {
            self.stopped += 1;
        }
        if let Some(item) = self.build(node, stream.pair, li, ri) {
            stream.refusals = 0;
            let normal = self.normal_form(item.sem());
            return Built::Item(Box::new(Head { item, normal }));
        }
        stream.refusals += 1;
        if stream.refusals < MAX_REFUSALS {
            return Built::Refused;
        }
        self.stopped += 1;
        stream.grid.clear();
        stream.expand = None;
        Built::End
    }

    /// The item an edge makes of member `li` of its left child's structure and member `ri` of its
    /// right child's, or `None` if its rule refuses them.
    fn build(&mut self, node: NodeId, pair: Pair, li: usize, ri: usize) -> Option<Item> {
        let forest = self.forest;
        let at = &forest.nodes[node];
        match &at.edges[pair.edge] {
            Edge::Leaf(item) => Some(item.clone()),
            Edge::Combine { left, right } => {
                let l = self.member(*left, pair.left, li)?;
                let r = self.member(*right, pair.right, ri)?;
                apply(&l, &r, &self.grammar.layer, at.rctx)
                    .map(|it| derived_combine(it, at.span, &[&l, &r]))
            }
            Edge::Binary { left, right, rule } => {
                let l = self.member(*left, pair.left, li)?;
                let r = self.member(*right, pair.right, ri)?;
                let step = Step::Binary(Grammar::bin_rule_name(*rule));
                self.grammar
                    .apply_bin_rule(*rule, &l, &r)
                    .map(|it| it.derived(at.span, step, &[&l, &r]))
            }
            Edge::Unary { child, kind } => {
                let item = self.member(*child, pair.left, li)?;
                self.shifted(node, &item, *kind).into_iter().nth(pair.right)
            }
        }
    }

    /// What the shift `kind` makes of `item` that belongs in `node`.
    ///
    /// A shift can give one item several results of different categories — a bare plural becomes a noun
    /// phrase, a raised subject and a raised object — and the forest builds a node, with its own edge,
    /// for each. An edge therefore takes only the results of its own node's shape ([`node_shape`]).
    /// The node's full signature would be too narrow: a raised category names the noun's sense, the
    /// forest made a node for the representative's sense only, and every other sense belongs there.
    fn shifted(&self, node: NodeId, item: &Item, kind: UnaryKind) -> Vec<Item> {
        let at = &self.forest.nodes[node];
        if let UnaryKind::AbsorbComma = kind {
            // The sentence pre-modifier is carried over the comma unchanged.
            return vec![item.clone().derived(at.span, Step::AbsorbComma, &[item])];
        }
        let Some(shift) = unary_shifts().iter().find(|s| s.kind == kind) else {
            return Vec::new();
        };
        let shape = node_shape(&at.rep);
        shift
            .run(self.grammar, item, at.span, at.rctx)
            .into_iter()
            .filter(|out| node_shape(out) == shape)
            .map(|out| out.derived(at.span, Step::Unary(shift.name), &[item]))
            .collect()
    }
}

impl NodeState {
    fn seq(&mut self) -> usize {
        self.next_seq += 1;
        self.next_seq
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::super::item::Combinator;
    use super::super::super::lemmatizer::Identity;
    use super::super::super::parse::{OpenParse, Parser};
    use super::super::super::pretty::pretty_term;
    use super::super::super::rules::RightContext;
    use super::super::forest::node_sig;
    use super::*;
    use crate::layer::{LayerBuilder, LayerStorage};
    use crate::nbe::term::Exp;
    use crate::ontology::Iri;

    /// Two nouns and a verb with three senses each, over the demo lexicon. `blick` is a gradable
    /// adjective too.
    /// The senses are numbered from 10000, which is what marks them as senses to a skeleton.
    pub(crate) fn parser() -> Parser {
        let mut esl = String::from(
            r#"
namespace core    = "urn:eigenius:core";
namespace lexicon = "urn:eigenius:lexicon";
resource lexicon:e_blick_adj : lexicon:LexicalEntry {
    lexicon:form     = "blick";
    lexicon:cat      = type_expr( lexicon:bwd(lexicon:m_all, lexicon:cat_s(lexicon:dcl, lexicon:adj), lexicon:cat_np(lexicon:Entity, lexicon:num_any)) );
    lexicon:sem      = lexicon:large_pos_sem;
    lexicon:sem_type = type_expr( lexicon:Entity -> Prop );
    lexicon:sense    = "blick.a";
}
"#,
        );
        for rank in 0..3 {
            for noun in ["blick", "zob"] {
                write!(
                    esl,
                    r#"
class lexicon:{noun}_1000{rank} : lexicon:Entity {{ description = "Sense {rank} of {noun}."; }}
resource lexicon:e_{noun}_1000{rank} : lexicon:LexicalEntry {{
    lexicon:form       = "{noun}";
    lexicon:cat        = type_expr( lexicon:cat_n(lexicon:{noun}_1000{rank}, lexicon:num_any) );
    lexicon:sem        = lexicon:{noun}_1000{rank};
    lexicon:sem_type   = type_expr( Set );
    lexicon:sense      = "{noun}.n.{rank}";
    lexicon:sense_rank = {rank};
}}
"#
                )
                .unwrap();
            }
            write!(
                esl,
                r#"
axiom lexicon:glorps_1000{rank} : lexicon:Entity -> lexicon:Entity -> Prop
resource lexicon:e_glorps_1000{rank} : lexicon:LexicalEntry {{
    lexicon:form       = "glorps";
    lexicon:cat        = type_expr( lexicon:fwd(lexicon:m_all, lexicon:bwd(lexicon:m_all, lexicon:cat_s(lexicon:dcl, lexicon:fin), lexicon:cat_np(lexicon:Entity, lexicon:sg)), lexicon:cat_np(lexicon:Entity, lexicon:num_any)) );
    lexicon:sem        = lexicon:glorps_1000{rank};
    lexicon:sem_type   = type_expr( lexicon:Entity -> lexicon:Entity -> Prop );
    lexicon:sense      = "glorp.v.{rank}";
    lexicon:sense_rank = {rank};
}}
"#
            )
            .unwrap();
        }
        for (rank, class) in ["CellLine", "Gene"].into_iter().enumerate() {
            write!(
                esl,
                r#"
resource lexicon:wug_1000{rank} : lexicon:{class} {{ core:description = "Sense {rank} of wug."; }}
resource lexicon:e_wug_{rank} : lexicon:LexicalEntry {{
    lexicon:form       = "wug";
    lexicon:cat        = type_expr( lexicon:cat_np(lexicon:{class}, lexicon:sg) );
    lexicon:sem        = lexicon:wug_1000{rank};
    lexicon:sem_type   = type_expr( lexicon:{class} );
    lexicon:sense      = "wug.n.{rank}";
    lexicon:sense_rank = {rank};
}}
"#
            )
            .unwrap();
        }
        let ctx = crate::testing::bootstrap_context();
        let demo = include_str!("../../../../experiments/lexicon/lexicon.esl");
        let mut layer = Arc::clone(ctx.head());
        for (name, source) in [("demo", demo), ("senses", &esl)] {
            let resources = crate::esl::compile(source, &layer).expect("the lexicon compiles");
            let mut builder = LayerBuilder::new(name, Some(Arc::clone(&layer)));
            for resource in resources {
                builder.add_resource(resource).expect("add a resource");
            }
            layer = Arc::new(builder.build(LayerStorage::in_memory()));
        }
        Parser::build(layer)
    }

    /// Every item of `node`, by brute force: each edge over the full product of its children's items,
    /// keyed by category and sem with the cheapest cost.
    pub(crate) fn exhaustive(
        grammar: &Grammar,
        forest: &Forest,
        node: NodeId,
        memo: &mut BTreeMap<NodeId, Vec<Item>>,
    ) -> Vec<Item> {
        if let Some(items) = memo.get(&node) {
            return items.clone();
        }
        let at = &forest.nodes[node];
        let mut found: BTreeMap<String, Item> = BTreeMap::new();
        for edge in &at.edges {
            let mut built = Vec::new();
            match edge {
                Edge::Leaf(item) => built.push(item.clone()),
                Edge::Combine { left, right } | Edge::Binary { left, right, .. } => {
                    let rights = exhaustive(grammar, forest, *right, memo);
                    for l in exhaustive(grammar, forest, *left, memo) {
                        built.extend(rights.iter().filter_map(|r| match edge {
                            Edge::Binary { rule, .. } => grammar.apply_bin_rule(*rule, &l, r),
                            _ => apply(&l, r, &grammar.layer, at.rctx),
                        }));
                    }
                }
                Edge::Unary { child, kind } => {
                    for item in exhaustive(grammar, forest, *child, memo) {
                        match unary_shifts().iter().find(|s| s.kind == *kind) {
                            Some(shift) => built.extend(
                                shift
                                    .run(grammar, &item, at.span, at.rctx)
                                    .into_iter()
                                    .filter(|out| node_shape(out) == node_shape(&at.rep)),
                            ),
                            None => built.push(item),
                        }
                    }
                }
            }
            for item in built {
                let key = format!("{:?}|{:?}", item.cat(), item.sem());
                match found.get(&key) {
                    Some(known) if known.cost() <= item.cost() => {}
                    _ => {
                        found.insert(key, item);
                    }
                }
            }
        }
        let items: Vec<Item> = found.into_values().collect();
        memo.insert(node, items.clone());
        items
    }

    /// Each reading of the roots, by sem, with its cheapest cost.
    fn all_readings(
        grammar: &Grammar,
        forest: &Forest,
        roots: &[NodeId],
    ) -> BTreeMap<String, Cost> {
        let mut memo = BTreeMap::new();
        let mut readings: BTreeMap<String, Cost> = BTreeMap::new();
        for &root in roots {
            for item in exhaustive(grammar, forest, root, &mut memo) {
                let cost = readings
                    .entry(format!("{:?}", item.sem()))
                    .or_insert(item.cost());
                *cost = item.cost().min(*cost);
            }
        }
        readings
    }

    pub(crate) const SENTENCES: [&str; 7] = [
        "a blick glorps a zob",
        "every blick zob cell line glorps HeLa",
        "a blick that glorps a zob glorps HeLa and BRCA1",
        "a blick zob glorps a blick zob",
        "a zob glorps HeLa and a blick glorps BRCA1",
        "blick instability glorps a blick zob",
        "HeLa , which glorps a blick zob , glorps a zob",
    ];

    /// With budget to spare, extraction finds exactly what the forest holds, each reading at its
    /// cheapest cost.
    #[test]
    fn an_unbounded_extraction_is_exhaustive() {
        let parser = parser();
        for text in SENTENCES {
            let (grammar, forest, roots) = parser.forest_of(text);
            let expected = all_readings(grammar, &forest, &roots);
            assert!(
                expected.len() >= 27,
                "{text:?} is ambiguous: {}",
                expected.len()
            );
            let got = Extractor::new(grammar, &forest).best(&roots, 1 << 20, |it| Some(it.clone()));
            assert!(!got.more && got.stopped == 0, "{text:?} is not cut");
            assert_eq!(
                got.items.len(),
                expected.len(),
                "{text:?}: no reading twice"
            );
            let got: BTreeMap<String, Cost> = got
                .items
                .iter()
                .map(|it| (format!("{:?}", it.sem()), it.cost()))
                .collect();
            assert_eq!(got, expected, "{text:?}");
        }
    }

    /// The budget buys the cheapest reading of every structure, cheapest structure first, before a
    /// second reading of any, and says when it left readings behind.
    #[test]
    fn the_budget_is_spent_on_structures_first() {
        let parser = parser();
        for text in SENTENCES {
            let (grammar, forest, roots) = parser.forest_of(text);
            let mut cheapest: BTreeMap<String, Cost> = BTreeMap::new();
            let mut memo = BTreeMap::new();
            for item in roots
                .iter()
                .flat_map(|&root| exhaustive(grammar, &forest, root, &mut memo))
            {
                let cost = cheapest
                    .entry(skeleton_of(item.sem()))
                    .or_insert(item.cost());
                *cost = item.cost().min(*cost);
            }
            let budget = cheapest.len();
            let got = Extractor::new(grammar, &forest).best(&roots, budget, |it| Some(it.clone()));
            assert!(got.more, "{text:?} has more readings than structures");
            assert_eq!(
                (got.items.len(), got.structures),
                (budget, budget),
                "{text:?}"
            );
            let costs: Vec<Cost> = got.items.iter().map(Item::cost).collect();
            assert!(costs.is_sorted(), "{text:?}: {costs:?}");
            let got: BTreeMap<String, Cost> = got
                .items
                .iter()
                .map(|it| (skeleton_of(it.sem()), it.cost()))
                .collect();
            assert_eq!(got, cheapest, "{text:?}");
        }
    }

    /// `item` with its sem in normal form, as the felicity gate reads it.
    fn normalized(grammar: &Grammar, item: &Item) -> Option<Item> {
        use crate::nbe::env::Rho;
        use crate::nbe::eval::eval_env;
        use crate::nbe::readback::try_readback_val;
        let value = eval_env(item.sem(), &Rho::Nil, &grammar.env()).ok()?;
        Some(item.with_sem(try_readback_val(0, &value).ok()?))
    }

    /// The structures a reading function's readings fall under, each at its cheapest cost.
    fn cheapest_structures(
        grammar: &Grammar,
        forest: &Forest,
        roots: &[NodeId],
        read: impl Fn(&Item) -> Option<Item>,
    ) -> BTreeMap<String, Cost> {
        let mut memo = BTreeMap::new();
        let mut cheapest: BTreeMap<String, Cost> = BTreeMap::new();
        for item in roots
            .iter()
            .flat_map(|&root| exhaustive(grammar, forest, root, &mut memo))
            .filter_map(|item| read(&item))
        {
            let cost = cheapest.entry(item.structure()).or_insert(item.cost());
            *cost = item.cost().min(*cost);
        }
        cheapest
    }

    /// The budget is spent on meanings, not derivations: a structure of the forest is the skeleton of
    /// the sem's normal form, so derivations whose terms differ but normalize to one meaning take one
    /// share, and a budget of one per meaning finds every meaning at its cheapest, whether or not the
    /// reading function normalizes. «HeLa glorps a zob with blick instability» derives its 4 meanings
    /// as 14 terms of distinct skeletons.
    #[test]
    fn the_budget_is_spent_on_meanings_not_derivations() {
        let parser = parser();
        let derived_twice = [
            "HeLa glorps a zob with blick instability",
            "a zob glorps HeLa with instability in BRCA1",
        ];
        for text in SENTENCES.into_iter().chain(derived_twice) {
            let (grammar, forest, roots) = parser.forest_of(text);
            let read = |it: &Item| normalized(grammar, it);
            let cheapest = cheapest_structures(grammar, &forest, &roots, read);
            let raw = cheapest_structures(grammar, &forest, &roots, |it| Some(it.clone()));
            if text == derived_twice[0] {
                assert_eq!((raw.len(), cheapest.len()), (14, 4), "{text:?}");
            } else if derived_twice.contains(&text) {
                assert!(
                    raw.len() > cheapest.len(),
                    "{text:?} derives a meaning twice"
                );
            }
            let budget = cheapest.len();
            let normalizing = Extractor::new(grammar, &forest).best(&roots, budget, read);
            let unnormalizing =
                Extractor::new(grammar, &forest).best(&roots, budget, |it| Some(it.clone()));
            for got in [normalizing, unnormalizing] {
                assert_eq!(got.items.len(), budget, "{text:?}");
                let got: BTreeMap<String, Cost> = got
                    .items
                    .iter()
                    .filter_map(|it| read(it).map(|read| (read.structure(), it.cost())))
                    .collect();
                assert_eq!(got, cheapest, "{text:?}");
            }
        }
    }

    /// A node's members are its meanings: two derivations with one category and one normal form are
    /// one member, so a parent combines each meaning once. The roots of «HeLa glorps a zob with blick
    /// instability» hold 252 terms of 72 meanings.
    #[test]
    fn a_meaning_derived_twice_is_one_member() {
        let parser = parser();
        for (text, terms, meanings) in [
            ("HeLa glorps a zob with blick instability", 252, 72),
            ("a zob glorps HeLa with instability in BRCA1", 180, 18),
        ] {
            let (grammar, forest, roots) = parser.forest_of(text);
            let mut extractor = Extractor::new(grammar, &forest);
            let mut memo = BTreeMap::new();
            let (mut found_terms, mut found_meanings) = (0, 0);
            for &root in &roots {
                let items = exhaustive(grammar, &forest, root, &mut memo);
                let meanings: BTreeSet<String> = items
                    .iter()
                    .map(|it| format!("{:?}|{:?}", it.cat(), extractor.normal_form(it.sem())))
                    .collect();
                let mut members = Vec::new();
                for structure in 0.. {
                    if extractor.member(root, structure, 0).is_none() {
                        break;
                    }
                    for at in 0.. {
                        let Some(member) = extractor.member(root, structure, at) else {
                            break;
                        };
                        members.push(format!(
                            "{:?}|{:?}",
                            member.cat(),
                            extractor.normal_form(member.sem())
                        ));
                    }
                }
                let distinct: BTreeSet<String> = members.iter().cloned().collect();
                assert_eq!(distinct.len(), members.len(), "{text:?}: no meaning twice");
                assert_eq!(distinct, meanings, "{text:?}");
                found_terms += items.len();
                found_meanings += meanings.len();
            }
            assert_eq!((found_terms, found_meanings), (terms, meanings), "{text:?}");
        }
    }

    /// A reading the function refuses passes its structure on to the next member: every structure
    /// is still read, at the cost of its cheapest member the function takes.
    #[test]
    fn a_refused_reading_passes_its_structure_to_the_next_member() {
        let parser = parser();
        let (grammar, forest, roots) = parser.forest_of("a blick glorps a zob");
        let refuse_cheapest_verb =
            |it: &Item| (!format!("{:?}", it.sem()).contains("glorps_10000")).then(|| it.clone());
        let expected = cheapest_structures(grammar, &forest, &roots, refuse_cheapest_verb);
        let got = Extractor::new(grammar, &forest).best(&roots, 1 << 20, refuse_cheapest_verb);
        let got: BTreeMap<String, Cost> =
            got.items.iter().fold(BTreeMap::new(), |mut cheapest, it| {
                let cost = cheapest.entry(it.structure()).or_insert(it.cost());
                *cost = it.cost().min(*cost);
                cheapest
            });
        assert!(!expected.is_empty());
        assert_eq!(got, expected);
    }

    /// A refused structure's next member is read only after every root structure's first, even
    /// where it is cheaper than some of them.
    #[test]
    fn a_refused_structure_waits_behind_every_unread_one() {
        let parser = parser();
        let (grammar, forest, roots) =
            parser.forest_of("a zob glorps HeLa with instability in BRCA1");
        let read: std::cell::RefCell<Vec<*const Item>> = std::cell::RefCell::new(Vec::new());
        let refuse_cheapest_verb = |it: &Item| {
            read.borrow_mut().push(it as *const Item);
            (!format!("{:?}", it.sem()).contains("glorps_10000")).then(|| it.clone())
        };
        let mut extractor = Extractor::new(grammar, &forest);
        extractor.best(&roots, 1 << 20, refuse_cheapest_verb);
        // Each read item as (cost, structure, member), with whether its structure's first member
        // was refused.
        let mut refused_first: BTreeSet<(NodeId, usize)> = BTreeSet::new();
        let mut order: Vec<(Cost, (NodeId, usize), usize)> = Vec::new();
        for &ptr in read.borrow().iter() {
            let (root, s, at) = roots
                .iter()
                .find_map(|&root| {
                    extractor.nodes[root]
                        .structures
                        .iter()
                        .enumerate()
                        .find_map(|(s, st)| {
                            let at = st.members.iter().position(|m| Arc::as_ptr(m) == ptr)?;
                            Some((root, s, at))
                        })
                })
                .expect("every item read is a root member");
            let member = &extractor.nodes[root].structures[s].members[at];
            if at == 0 && format!("{:?}", member.sem()).contains("glorps_10000") {
                refused_first.insert((root, s));
            }
            order.push((member.cost(), (root, s), at));
        }
        let first_reads: Vec<usize> = (0..order.len()).filter(|&i| order[i].2 == 0).collect();
        let retries: Vec<usize> = (0..order.len())
            .filter(|&i| order[i].2 > 0 && refused_first.contains(&order[i].1))
            .collect();
        let last_first = *first_reads.last().expect("first members are read");
        assert!(
            !retries.is_empty(),
            "a refused structure's next member is read"
        );
        assert!(retries.iter().all(|&i| i > last_first));
        // In cost order some retry would have come before a first member.
        assert!(retries
            .iter()
            .any(|&i| first_reads.iter().any(|&j| order[i].0 < order[j].0)));
    }

    /// The reading function is given at most [`MAX_READING_TRIES`] root items, and the result says
    /// when that bound was reached.
    #[test]
    fn the_reading_tries_are_capped_and_reported() {
        let parser = parser();
        let (grammar, ..) = parser.forest_of("HeLa");
        let per_root = MAX_ATTEMPTS - 96;
        let n = MAX_READING_TRIES / per_root + 1;
        let mut forest = Forest::new(n);
        let roots: Vec<NodeId> = (0..n)
            .map(|span| names(&mut forest, span, per_root))
            .collect();
        let got = Extractor::new(grammar, &forest).best(&roots, 1 << 20, |_: &Item| None::<Item>);
        assert!(got.items.is_empty());
        assert_eq!((got.tried, got.stopped), (MAX_READING_TRIES, 1));
    }

    /// One reading costs a fraction of what the forest holds.
    #[test]
    fn work_follows_demand() {
        let parser = parser();
        let (grammar, forest, roots) = parser.forest_of("a blick zob glorps a blick zob");
        let attempts = |k: usize| {
            let mut extractor = Extractor::new(grammar, &forest);
            extractor.best(&roots, k, |it| Some(it.clone()));
            extractor.nodes.iter().map(|n| n.attempts).sum::<usize>()
        };
        let (one, all) = (attempts(1), attempts(1 << 20));
        assert!(
            one * 10 < all,
            "{one} attempts for one reading, {all} for all"
        );
    }

    /// Every item extracted at a node is one the node stands for. A type shift with several results
    /// makes a node for each; none may hold the others'.
    #[test]
    fn a_node_holds_items_of_its_own_shape() {
        let parser = parser();
        for text in SENTENCES {
            let (grammar, forest, roots) = parser.forest_of(text);
            let mut extractor = Extractor::new(grammar, &forest);
            extractor.best(&roots, 1 << 20, |it| Some(it.clone()));
            let mut seen = 0;
            for (id, node) in extractor.nodes.iter().enumerate() {
                for item in node.structures.iter().flat_map(|s| &s.members) {
                    let rep = &forest.nodes[id].rep;
                    assert_eq!(node_shape(item), node_shape(rep), "{text:?}");
                    seen += 1;
                }
            }
            assert!(seen > forest.nodes.len(), "{text:?}: {seen} items");
        }
    }

    /// A structure's members are all found, cheapest first, though no other structure of its node was
    /// asked for: a member may come from a stream that no structure has yet.
    #[test]
    fn a_structure_finds_its_members_in_unassigned_streams() {
        let parser = parser();
        let structure_of = |it: &Item| (skeleton_of(it.cat()), skeleton_of(it.sem()));
        for text in SENTENCES {
            let (grammar, forest, _) = parser.forest_of(text);
            let mut extractor = Extractor::new(grammar, &forest);
            let mut memo = BTreeMap::new();
            // Parents before children, so that a child was asked only for what its parents needed.
            for node in (0..forest.nodes.len()).rev() {
                let Some(first) = extractor.member(node, 0, 0) else {
                    continue;
                };
                let got: Vec<Cost> = (0..)
                    .map_while(|at| extractor.member(node, 0, at))
                    .map(|it| it.cost())
                    .collect();
                let mut expected: Vec<Cost> = exhaustive(grammar, &forest, node, &mut memo)
                    .iter()
                    .filter(|it| structure_of(it) == structure_of(&first))
                    .map(Item::cost)
                    .collect();
                expected.sort();
                assert_eq!(got, expected, "{text:?}: {}", pretty_term(first.cat()));
            }
        }
    }

    /// The packed path and the flat chart agree on a lexicon with several senses per word, where a node
    /// holds many items. The second sentence needs the noun refinement in the packing signature:
    /// `blick zob` is an adjective-refined noun and a compound, and only the compound may go on to
    /// modify `cell line`.
    #[test]
    fn packed_equals_unpacked_on_ambiguous_words() {
        let packed = parser().with_packing(true);
        let flat = parser().with_packing(false);
        for text in SENTENCES {
            assert!(packed.routes_packed(text, &Identity), "{text:?}");
            let readings = |parser: &Parser| {
                let (closed, open) = parser.parse_open(text, &Identity);
                let mut sems: Vec<String> = closed.iter().map(|it| pretty_term(it.sem())).collect();
                sems.sort();
                (sems, open.len())
            };
            let (got, expected) = (readings(&packed), readings(&flat));
            assert!(!expected.0.is_empty() || expected.1 > 0, "{text:?} parses");
            assert_eq!(got, expected, "{text:?}");
        }
    }

    /// A parse returns its open readings in the budget's order, each structure's first before any
    /// structure's second, on both paths: the discourse harvest reads a prefix of them. Here the cost order
    /// is not that order.
    #[test]
    fn open_readings_keep_the_budgets_order() {
        let text = "a larger blick zob glorps HeLa";
        // Each reading's place among its structure's readings.
        let occurrences = |structures: Vec<String>| -> Vec<usize> {
            let mut seen: BTreeMap<String, usize> = BTreeMap::new();
            structures
                .into_iter()
                .map(|s| {
                    let n = seen.entry(s).or_insert(0);
                    *n += 1;
                    *n
                })
                .collect()
        };
        let spread = |occurrences: &[usize]| occurrences.windows(2).all(|w| w[0] <= w[1]);
        for packing in [true, false] {
            let (_, open) = parser().with_packing(packing).parse_open(text, &Identity);
            let given = occurrences(open.iter().map(|o| o.skeleton()).collect());
            let mut by_cost: Vec<&OpenParse> = open.iter().collect();
            by_cost.sort_by_key(|o| o.item.cost());
            let cheapest_first = occurrences(by_cost.iter().map(|o| o.skeleton()).collect());
            assert!(given.iter().any(|&n| n > 1), "packed={packing}");
            assert!(spread(&given), "packed={packing}: {given:?}");
            assert!(!spread(&cheapest_first), "packed={packing}");
        }
    }

    /// `cat_np(sense_i)` with a sem of its own.
    fn name(i: usize) -> Item {
        let ctor = |name: &str, args| {
            Exp::InductiveCtor(
                Iri::parse("urn:eigenius:lexicon:Cat").unwrap(),
                name.into(),
                args,
            )
        };
        let iri =
            |kind: &str| Iri::parse(&format!("urn:eigenius:lexicon:{kind}_{}", 1000 + i)).unwrap();
        let cat = ctor(
            "cat_np",
            vec![Exp::EigonClass(iri("class")), ctor("sg", Vec::new())],
        );
        let sem = Exp::EigonAxiom(iri("sem"));
        Item::from_parts(cat, sem, Combinator::Other, Cost::ZERO)
    }

    /// A node of `n` names over `span`.
    fn names(forest: &mut Forest, span: usize, n: usize) -> NodeId {
        let rep = name(0);
        let node = forest.get_or_create(span, span, node_sig(&rep), &rep, RightContext::Other);
        for i in 0..n {
            forest.push_edge(node, Edge::Leaf(name(i)));
        }
        node
    }

    /// A rule that refuses the cheapest sense of a word still reaches the others. `depends on` takes a
    /// gene; the cheapest `wug` is a cell line.
    #[test]
    fn a_refused_sense_does_not_hide_a_later_one() {
        let parser = parser();
        let (grammar, mut forest, _) = parser.forest_of("HeLa depends on wug");
        let wug = *forest.cells[3][3]
            .values()
            .find(|&&id| node_shape(&forest.nodes[id].rep).0 == "cat_np(_, sg)")
            .expect("a noun phrase node");
        let verb = *forest.cells[1][2].values().next().expect("a verb node");
        let mut memo = BTreeMap::new();
        let with = |object: &Item| {
            apply(
                &forest.nodes[verb].rep,
                object,
                &grammar.layer,
                RightContext::Other,
            )
        };
        let senses = exhaustive(grammar, &forest, wug, &mut memo);
        let taken: Vec<Item> = senses.iter().filter_map(with).collect();
        assert_eq!((senses.len(), taken.len()), (2, 1));
        assert!(with(&Extractor::new(grammar, &forest).member(wug, 0, 0).unwrap()).is_none());

        let rep = &taken[0];
        let root = forest.get_or_create(1, 3, node_sig(rep), rep, RightContext::Other);
        forest.push_edge(
            root,
            Edge::Combine {
                left: verb,
                right: wug,
            },
        );
        let got = Extractor::new(grammar, &forest).best(&[root], 10, |it| Some(it.clone()));
        assert_eq!(got.items.len(), 1);
        assert_eq!(got.items[0].sem(), rep.sem());
    }

    /// A rule that refuses everything it is offered is given up, and the result says so.
    #[test]
    fn a_stream_of_refusals_is_given_up_and_reported() {
        let parser = parser();
        let (grammar, ..) = parser.forest_of("HeLa");
        let mut forest = Forest::new(2);
        let left = names(&mut forest, 0, 40);
        let right = names(&mut forest, 1, 40);
        let rep = name(0);
        let root = forest.get_or_create(0, 1, node_sig(&rep), &rep, RightContext::Other);
        forest.push_edge(root, Edge::Combine { left, right });
        let mut extractor = Extractor::new(grammar, &forest);
        let got = extractor.best(&[root], 1, |it| Some(it.clone()));
        assert!(got.items.is_empty());
        assert_eq!(got.stopped, 1);
        assert_eq!(extractor.nodes[root].attempts, MAX_REFUSALS);
    }

    /// The work at one node is bounded, and the result says when the bound was reached.
    #[test]
    fn the_work_at_a_node_is_capped_and_reported() {
        let parser = parser();
        let (grammar, ..) = parser.forest_of("HeLa");
        let mut forest = Forest::new(1);
        let root = names(&mut forest, 0, MAX_ATTEMPTS + 10);
        let got = Extractor::new(grammar, &forest).best(&[root], 1 << 20, |it| Some(it.clone()));
        assert_eq!(got.items.len(), MAX_ATTEMPTS);
        assert_eq!(got.stopped, 1);
    }
}
