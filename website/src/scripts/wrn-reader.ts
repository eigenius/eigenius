/**
 * Eigenius Epistemic Reader — WRN Helicase Case Study client runtime.
 *
 * Powers the 3-tab interactive workbench at `/examples/wrn-helicase/`:
 *   1. Publication (58% journal reader + scrollbar minimap | 42% shared inspector)
 *   2. Argument Map (60% 6-stage swimlane DAG with live SVG edges | 40% shared inspector)
 *   3. Data & Recomputations (35% filterable warrant/audit/file catalog | 65% plot & table workbench)
 */

interface XrefItem {
  ref_type: string;
  rid: string;
  surface: string;
  citation_curie?: string;
  citation_type?: string;
  title?: string;
  pmid?: string;
  doi?: string;
  section_curie?: string;
}

interface ResolvedEntity {
  doc_token: string;
  entity_curie: string;
  short_name: string;
  primary_class: string;
  alignment_conclusion: string;
}

interface CompressionMeta {
  record_curie: string;
  summary_claim: string;
  summary_ordinal: number;
  compresses: string[];
  required_qualifiers: string[];
  discharged_qualifiers: string[];
  description: string;
}

const GROUND_ATOMS = ["verified", "observed", "declared"] as const;
type GroundAtom = (typeof GROUND_ATOMS)[number];
type GroundComboKey =
  | "verified"
  | "observed"
  | "declared"
  | "verified_observed"
  | "verified_declared"
  | "observed_declared"
  | "verified_observed_declared";
type StatusKey = GroundComboKey | "exempt" | "cut" | "unsupported";

function groundComboKey(grounds: Iterable<GroundAtom>): GroundComboKey {
  const s = new Set(grounds);
  return GROUND_ATOMS.filter((g) => s.has(g)).join("_") as GroundComboKey;
}

interface ClaimAlt {
  s: string[];
  g: GroundAtom[];
}

interface ClaimItem {
  ord: number;
  cnl: string;
  status: string;
  combo: StatusKey;
  basis?: string;
  alts?: ClaimAlt[];
  curie: string | null;
  sem?: string;
  gloss?: string;
  rank?: string;
  entities: ResolvedEntity[];
  thread?: string;
  // How the sentence is grounded (build_claim_bridges.py, GROUND KINDS).
  ground?: "authors" | "chain" | "citation";
  reading?: string;
  /** Chain sentences: one readout per alternative, each over the chain results it names. */
  readouts?: {
    curie: string;
    premise: string;
    results: { curie: string; whole: boolean; kind?: "conclusion" | "applied" | "observed" }[];
  }[];
  citing?: string;
  ref?: string;
  concl?: string;
  /** Citation sentences: the imported claim the sentence restates. */
  premise?: string;
  /** Citation sentences: the chain CURIE of the literature warrant (`wrnlit:*`). */
  lit_warrant?: string;
  compression?: CompressionMeta;
  compressed_into?: string[];
  qualifier_for?: string[];
}

interface UnitRecord {
  id: string;
  para: string;
  sec: string;
  role: string;
  loc: string;
  prose: string;
  cert: string;
  warrant: StatusKey;
  threads: string[];
  // Threads the unit's grounds fail without. Sentences the authors state depend on none.
  depends: string[];
  // What a pure Declared unit rests on: "Authors" or "Citation [n]".
  basis: string | null;
  xrefs: XrefItem[];
  claims: ClaimItem[];
  disc?: string;
  exemption?: { exemption_curie: string; reason: string };
}

interface WarrantAtom {
  id: string;
  label: string;
  desc: string;
  /** How the grounds term cites this leaf. */
  ground: GroundAtom;
  /** A verified leaf is a machine-checked proof; a declared leaf is a rule or a bare premise. */
  kind: "proof" | "rule" | "premise" | "data";
}

/** One alternative of a node's support: the node stands while every switch of some lane is on. */
interface SupportLane {
  id: string;
  label: string;
  grounds: GroundAtom[];
  warrants: WarrantAtom[];
  /** Nodes one of whose alternatives lies inside this lane. Display only. */
  uses: string[];
}

interface ArgNode {
  id: string;
  code: string;
  title: string;
  stage: string;
  warrant: GroundComboKey;
  rejected: boolean;
  discrepancy_id?: string;
  label: string;
  tier: string;
  chain_anchor: string;
  premise: string;
  leaves: string[];
  plot_id: string | null;
  sha256: string;
  metrics: { label: string; value: string }[];
  lanes: SupportLane[];
  unit_count: number;
  units: { unit_curie: string; locator: string; prose: string }[];
}

interface ArgEdge {
  source: string;
  target: string;
  /** Lanes of the target that use the source. */
  lanes: string[];
  /** True when every lane of the target uses the source. */
  all: boolean;
}

type DiscrepancyStatus = "paper_error" | "question" | "reproduces";

/** Icon and colour for a recomputation finding: only a paper error carries the warning sign. */
const DISC_STATUS_STYLE: Record<DiscrepancyStatus, { icon: string; color: string; bg: string; border: string }> = {
  paper_error: { icon: "⚠", color: "#FCD34D", bg: "rgba(245,158,11,0.2)", border: "rgba(245,158,11,0.5)" },
  question: { icon: "?", color: "#7DD3FC", bg: "rgba(56,189,248,0.18)", border: "rgba(56,189,248,0.5)" },
  reproduces: { icon: "✓", color: "#6EE7B7", bg: "rgba(16,185,129,0.18)", border: "rgba(16,185,129,0.5)" },
};

interface DiscrepancyRecord {
  id: string;
  code: string;
  title: string;
  severity: string;
  status: DiscrepancyStatus;
  primary_unit: string;
  related_units: string[];
  thread_id: string;
  published_prose: string;
  recomputed_grounding: string;
  sampleset_curie: string | null;
  finding_anchor: string;
}

interface SectionRecord {
  section_iri: string;
  title: string;
  section_kind: string;
  children: string[];
  jats_id?: string;
  short_loc?: string;
}

interface ParagraphRecord {
  para_iri: string;
  section_iri: string;
  stage_id: string;
  jats_locator: string;
  text: string;
  units: string[];
}

interface SampleSetRecord {
  curie: string;
  iri: string;
  kind: string;
  slice: string;
  sha256: string;
  columns: string;
  filter: string;
  recipe: string;
  pairs?: { x: number; y: number }[];
  n_total?: number;
  group_a?: number[];
  group_b?: number[];
  sizes_a?: number[];
  sizes_b?: number[];
  n_a?: number;
  n_b?: number;
  mean_a?: number;
  mean_b?: number;
}

interface LexiconEntry {
  kind: "umls" | "wn" | "hpo" | "doc";
  source: string;
  code: string;
  label: string;
  pos: string;
  gloss: string;
  url?: string;
  url_label?: string;
  alt_url?: string;
  alt_label?: string;
}

interface EslTargetMeta {
  kind: "conclusion" | "applied" | "observed" | "literature";
  curie: string;
  short_label?: string;
  iri: string;
  switch_id?: string | null;
  warrant: GroundComboKey;
  prop: string;
  desc?: string;
  file_sha256?: string | null;
  file_path?: string | null;
  ref_label?: string;
  node_id: string | null;
  other_nodes: string[];
  exact_node?: boolean;
  samplesets: string[];
  verified_theorems?: { curie: string; desc: string }[];
  alts: string[][];
  alt_grounds?: GroundAtom[][];
}

interface ReaderBundle {
  schema_version: string;
  publication: {
    title: string;
    authors: string[];
    journal: string;
    volume: string;
    pages: string;
    year: number;
    doi: string;
    pmid: string;
    pmcid: string;
    source_xml_sha256: string;
  };
  metrics: Record<string, number>;
  default_unit: string;
  stages: { id: string; order: number; title: string; subtitle: string }[];
  argument_nodes: ArgNode[];
  argument_edges: ArgEdge[];
  warrants: Record<string, WarrantAtom & { node_id: string }>;
  discrepancies: DiscrepancyRecord[];
  sections: SectionRecord[];
  paragraphs: ParagraphRecord[];
  units: UnitRecord[];
  plots: Record<string, any>;
  samplesets: Record<string, SampleSetRecord>;
  cell_lines: any[];
  entities: Record<string, any>;
  lexicon: Record<string, LexiconEntry>;
  esl_targets?: Record<string, EslTargetMeta>;
  bibliography: any[];
  pinned_files: any[];
}

const LEXICON_TOKEN_RE =
  /\b(?:C\d{7,8}|HP_\d{7}|(?:deg_|std_)?[nvasr]\d{8}(?:_[a-z0-9_]+)?|(?:ni|class|unk|panel)_[a-z0-9_]+)\b/g;

type TabKey = "pub" | "dag" | "data";
type FormalMode = "cnl" | "eigentt" | "esl";
type DataCatFilter = "warrants" | "discrepancies" | "samplesets" | "cells" | "files";

/** Discrete 7-swatch palette over non-empty subsets of {Verified, Observed, Declared} + boundary states. */
const STATUS_HEX: Record<StatusKey, string> = {
  verified: "#2E9D5D",
  observed: "#3A7CA5",
  declared: "#8B5CB0",
  observed_declared: "#D98C5F",
  verified_observed: "#17A598",
  verified_declared: "#8EA83B",
  verified_observed_declared: "#5B6AD0",
  exempt: "#64748B",
  cut: "#94A3B8",
  unsupported: "#F43F5E",
};

const STATUS_LABEL: Record<StatusKey, string> = {
  verified: "Verified",
  observed: "Observed",
  declared: "Declared",
  observed_declared: "Observed + Declared",
  verified_observed: "Verified + Observed",
  verified_declared: "Verified + Declared",
  verified_observed_declared: "Verified + Observed + Declared",
  exempt: "Exempt (D103)",
  cut: "Open Cut",
  unsupported: "Unsupported",
};

/** Chart series colors used inside `grouped_strip` SVG plots (independent of epistemic ground sets). */
const PLOT_SERIES_HEX: Record<string, string> = {
  verified: "#2E9D5D",
  derived: "#D98C5F",
  observed: "#3A7CA5",
  declared: "#8B5CB0",
};

const CARD_HELP: Record<string, { title: string; body: string }> = {
  disc: {
    title: "Recomputation Finding",
    body: "We recomputed the paper's statistics from the SHA-256-pinned public files (scripts in experiments/publications/wrn-helicase/recompute/). This box sets the published text beside the recomputed result. The status line says whether the published text is wrong (⚠), the numbers reproduce but the analysis or wording is open to question (?), or the published values reproduce (✓). The text is written by hand from the recompute output.",
  },
  exempt: {
    title: "Certification Boundary · Exempt Unit",
    body: "Non-empirical statements (ethics/IRB approvals, code and data availability links, reagent sourcing, or navigational labels) are explicitly placed outside factual warranting via an align:ExemptionRecord with a stated reason and accountable attribution, rather than being silently skipped or treated as proven science.",
  },
  comp: {
    title: "Non-Droppable Qualifier Compression Gate",
    body: "In standard logic, dropping a caveat is valid (A ∧ Q → A), which would let an Abstract sentence or Figure title over-generalize by omitting scope limits. An align:CompressionRecord binds this summary claim to the detailed body claims it compresses and lists the scope caveats (such as tested cancer lineages or MSS dispensability) the summary must keep. The gate (--check-compression-gate) checks that every caveat the record lists as required is also listed as discharged; it does not yet compare the wording of the summary against them.",
  },
  formal: {
    title: "Formalization (CNL, EigenTT & ESL Bridge)",
    body: "Shows how the published English sentence is translated into a typed proposition across three views: CNL & Gloss (Controlled-English decomposition and natural-language reading), EigenTT (the dependent-type proposition with interactive UMLS, WordNet 3.0, HPO, and domain-entity lexicon references and external links), and ESL Bridge (the justification:Conclusion that records the grounds of this sentence, with interactive references to claims, chain conclusions, statistical plans, SampleSets, pinned datasets, and literature warrants—hover any highlighted symbol to preview or click to jump). Each sentence is grounded in one of three ways: stated by the authors plus the encoder's declared reading; grounded on the chain via a statistical result or a direct SHA-256-pinned dataset observation (becoming unsupported when its switches are turned off); or grounded on a cited literature warrant.",
  },
  arg: {
    title: "Argument Position & Counterfactual Sandbox",
    body: "Shows where this claim sits in the 6-stage argument graph (the results it builds on ▲ and the conclusions that build on it ▼) and lets you run survives_without counterfactuals. Each switch is a leaf of the node's grounds term (a declared rule or premise, an observed input) or a pinned file an input was extracted from. A node with several alternatives stands while every switch of at least one alternative is on. For example, C-VAL survives without the published ANOVA through the lme4 likelihood-ratio test, and falls when the Source Data workbook both analyses read is switched off.",
  },
  grounded: {
    title: "Related Publication Sentences",
    body: "Lists every sentence across the Abstract, main text, Figure legends, and Methods filed under the selected argument node: the results it supports and the methods and legend sentences that describe its experiment. Each sentence carries its own ground-combination color code (from {Verified, Observed, Declared}). Click any sentence to jump directly to its location in the Publication reader.",
  },
  plot: {
    title: "Empirical Grounding & Plot",
    body: "Displays the quantitative summary metrics, interactive SVG plot (computed directly from the paper's pinned CSV/TSV data slices), and SHA-256 content hash of the underlying dataset leaf that anchors this evidence thread. Click 'Data & Recomputations →' to inspect the full SampleSet and provenance manifest.",
  },
  sampleset: {
    title: "In-Kernel SampleSet Inputs",
    body: "Lists the typed statistical SampleSet resources extracted from SHA-256-pinned data slices and evaluated inside the Eigenius statistics institution to warrant this node's quantitative conclusions.",
  },
  lit: {
    title: "Literature Reference Warrants (CiTO)",
    body: "Shows the exact published reference(s) cited by this sentence, typed with Citation Typing Ontology (CiTO) roles (such as obtains_background_from, uses_data_from, or uses_method_in) and linked to PubMed and DOI records. Literature-backed claims carry a Declared warrant attributable to the cited work rather than an in-paper experimental plot.",
  },
  declared_summary: {
    title: "Declared Evidence Summary",
    body: "Summarizes non-plot Declared nodes—such as the study's motivating hypothesis or qualitative microscopy readouts (e.g., metaphase Telomere PNA-FISH) where raw per-cell numeric tables were not deposited in the supplements—recording the author-declared parameters without attaching an unrelated statistical plot.",
  },
  observed_summary: {
    title: "Observed Dataset Summary",
    body: "Summarizes a SHA-256-pinned dataset observation witnessed by prov:ObservationTrace on chain (such as Supplementary Table 1's 1,415-cell-line MSI, MMR-loss, and dependency table). Descriptive cohort counts and cell-line annotations read directly from this dataset carry an Observed status and are byte-checked against the pinned slice by extract_samplesets.py --check.",
  },
};

function esc(s: string | null | undefined): string {
  if (!s) return "";
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

export async function initWrnReader(): Promise<void> {
  const root = document.getElementById("er-app");
  if (!root) return;

  let bundle: ReaderBundle;
  try {
    const resp = await fetch("/data/wrn-epistemic-reader.json");
    if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
    bundle = (await resp.json()) as ReaderBundle;
  } catch (err) {
    root.innerHTML = `<div style="padding:2rem;color:#FDA4AF;">Failed to load WRN Epistemic Reader bundle: ${esc(String(err))}</div>`;
    return;
  }

  // Lookup maps
  const unitsById = new Map<string, UnitRecord>();
  const unitByOrd = new Map<number, UnitRecord>();
  const claimByOrd = new Map<number, ClaimItem>();
  const unitOrder: string[] = [];
  bundle.units.forEach((u) => {
    unitsById.set(u.id, u);
    unitOrder.push(u.id);
    u.claims.forEach((c) => {
      unitByOrd.set(c.ord, u);
      claimByOrd.set(c.ord, c);
    });
  });

  const parasById = new Map<string, ParagraphRecord>();
  bundle.paragraphs.forEach((p) => parasById.set(p.para_iri, p));

  const secsById = new Map<string, SectionRecord>();
  bundle.sections.forEach((s) => secsById.set(s.section_iri, s));

  const nodesById = new Map<string, ArgNode>();
  bundle.argument_nodes.forEach((n) => nodesById.set(n.id, n));

  const discById = new Map<string, DiscrepancyRecord>();
  bundle.discrepancies.forEach((d) => discById.set(d.id, d));

  const bibByRid = new Map<string, any>();
  const bibByLabel = new Map<string, any>();
  bundle.bibliography.forEach((b) => {
    bibByRid.set(b.rid, b);
    if (b.label !== undefined && b.label !== null) bibByLabel.set(String(b.label), b);
  });

  // Precompute upstream / downstream adjacency on the argument graph
  const nodeUpstream = new Map<string, Set<string>>();
  const nodeDownstream = new Map<string, Set<string>>();
  bundle.argument_nodes.forEach((n) => {
    nodeUpstream.set(n.id, new Set());
    nodeDownstream.set(n.id, new Set());
  });
  bundle.argument_edges.forEach((e) => {
    nodeUpstream.get(e.target)?.add(e.source);
    nodeDownstream.get(e.source)?.add(e.target);
  });

  // Transitive ancestor / descendant helper for rich DAG highlighting
  function getAncestors(nid: string): Set<string> {
    const out = new Set<string>();
    const stack = Array.from(nodeUpstream.get(nid) ?? []);
    while (stack.length) {
      const cur = stack.pop()!;
      if (!out.has(cur)) {
        out.add(cur);
        (nodeUpstream.get(cur) ?? []).forEach((p) => stack.push(p));
      }
    }
    return out;
  }

  function getDescendants(nid: string): Set<string> {
    const out = new Set<string>();
    const stack = Array.from(nodeDownstream.get(nid) ?? []);
    while (stack.length) {
      const cur = stack.pop()!;
      if (!out.has(cur)) {
        out.add(cur);
        (nodeDownstream.get(cur) ?? []).forEach((c) => stack.push(c));
      }
    }
    return out;
  }

  // Reader state
  const state = {
    tab: "pub" as TabKey,
    selectedUnitId: bundle.default_unit || "wdoc:u0019",
    selectedNodeId: "wrn_selective_recomputed",
    hoveredUnitId: null as string | null,
    hoveredNodeId: null as string | null,
    formalMode: "cnl" as FormalMode,
    discrepancyLens: false,
    focusMode: false,
    darkPaper: false,
    searchQuery: "",
    disabledWarrants: new Set<string>(),
    breadcrumbs: [bundle.default_unit || "wdoc:u0019"] as string[],
    dataFilter: "warrants" as DataCatFilter,
    selectedDataItemId: "wrn_selective_recomputed",
    showAllAuthors: false,
    collapsedCards: new Set<string>(),
    openHelpCards: new Set<string>(),
    showAllGroundedUnits: false,
    splitMode: "auto" as "auto" | "side" | "stack",
    welcomeOpen: true,
  };

  // A node's alternatives. Switches every alternative shares are listed once; each alternative
  // then lists only what sets it apart. Past six alternatives the differing switches are
  // listed once as well, since the alternatives are their combinations.
  function renderLanes(node: ArgNode, laneValid: Record<string, boolean>): string {
    const row = (w: WarrantAtom): string => {
      if (w.ground === "verified") {
        return `
        <div class="er-warrant-row is-locked" title="Machine-checked formal proof in eigentt:logic_kernel — carries no revocable trust assumption">
          <div style="min-width:0;">
            <div style="font-family:var(--er-mono);font-size:0.72rem;font-weight:700;overflow-wrap:anywhere;color:#FFFFFF;"><i class="er-dot er-dot-verified" style="margin-right:5px;"></i>${esc(w.label)} <span style="font-weight:400;color:#6EE7B7;">· verified (logic_kernel proof)</span></div>
            <div style="font-size:0.68rem;line-height:1.4;color:var(--eigenius-grey-4);">${esc(w.desc)}</div>
          </div>
          <span class="er-locked-badge">🔒 PROOF</span>
        </div>`;
      }
      const isOn = !state.disabledWarrants.has(w.id);
      const tag = w.ground === "declared" ? `declared (${w.kind})` : w.ground;
      const dotCls = isOn ? w.ground : "unsupported";
      return `
        <div class="er-warrant-row" data-toggle-warrant="${esc(w.id)}" role="switch" aria-checked="${isOn}">
          <div style="min-width:0;">
            <div style="font-family:var(--er-mono);font-size:0.72rem;font-weight:700;overflow-wrap:anywhere;color:${isOn ? "#FFFFFF" : "#FDA4AF;text-decoration:line-through"};"><i class="er-dot er-dot-${esc(dotCls)}" style="margin-right:5px;"></i>${esc(w.label)} <span style="font-weight:400;color:var(--eigenius-grey-4);">· ${esc(tag)}</span></div>
            <div style="font-size:0.68rem;line-height:1.4;color:var(--eigenius-grey-4);">${esc(w.desc)}</div>
          </div>
          <div class="er-switch ${isOn ? "is-on" : ""}"></div>
        </div>`;
    };
    const group = (title: string, ok: boolean | null, warrants: WarrantAtom[], grounds?: GroundAtom[]): string => {
      const combo = grounds && grounds.length ? groundComboKey(grounds) : null;
      return `
      <div class="er-lane ${ok === false ? "is-broken" : ""}">
        <div style="display:flex;justify-content:space-between;align-items:center;gap:0.4rem;flex-wrap:wrap;">
          <span style="font-size:0.74rem;font-weight:700;color:${ok === false ? "#FDA4AF" : "#E2E8F0"};">${esc(title)}</span>
          <span style="display:inline-flex;align-items:center;gap:0.4rem;">
            ${combo && ok !== false ? `<span class="er-badge er-badge-${esc(combo)}" style="font-size:0.58rem;padding:0.04rem 0.36rem;"><span class="er-dot er-dot-${esc(combo)}"></span>${esc(STATUS_LABEL[combo])}</span>` : ""}
            ${ok === null ? "" : `<span style="font-family:var(--er-mono);font-size:0.65rem;font-weight:700;color:${ok ? "#6EE7B7" : "#FDA4AF"};">${ok ? "ACTIVE" : "BROKEN"}</span>`}
          </span>
        </div>
        ${warrants.map(row).join("")}
      </div>`;
    };

    if (node.lanes.length === 1) {
      return group(node.lanes[0].label, laneValid[node.lanes[0].id], node.lanes[0].warrants, node.lanes[0].grounds);
    }

    const inAll = (id: string) => node.lanes.every((l) => l.warrants.some((w) => w.id === id));
    const shared = node.lanes[0].warrants.filter((w) => inAll(w.id));
    let html = shared.length ? group("In every alternative", null, shared) : "";
    if (node.lanes.length <= 6) {
      html += node.lanes
        .map((l) => group(l.label, laneValid[l.id], l.warrants.filter((w) => !inAll(w.id)), l.grounds))
        .join("");
    } else {
      const seen = new Set<string>();
      const differing: WarrantAtom[] = [];
      for (const l of node.lanes) {
        for (const w of l.warrants) {
          if (inAll(w.id) || seen.has(w.id)) continue;
          seen.add(w.id);
          differing.push(w);
        }
      }
      const standingLanes = node.lanes.filter((l) => laneValid[l.id]);
      const standingGrounds = standingLanes.flatMap((l) => l.grounds);
      html += group(
        `${node.lanes.length} alternatives combine these (${standingLanes.length} stand)`,
        standingLanes.length > 0,
        differing,
        standingGrounds,
      );
    }
    return html;
  }

  // Counterfactual evaluation (`survives_without`) + live ground-combination projection:
  // a node's lanes are the minimal alternatives of its grounds term, and while at least one lane
  // stands, the node's live color code is the ground combination across its currently standing
  // alternatives. Likewise, each claim and multi-claim unit recomputes its ground combination live.
  function evaluateCounterfactuals(): {
    nodeValid: Record<string, boolean>;
    nodeStatus: Record<string, StatusKey>;
    laneValid: Record<string, boolean>;
    claimStatus: Record<number, StatusKey>;
    unitValid: Record<string, boolean>;
    unitStatus: Record<string, StatusKey>;
    unitBasis: Record<string, string | null>;
    unsupportedUnitCount: number;
    unsupportedNodeCount: number;
  } {
    const off = state.disabledWarrants;
    const nodeValid: Record<string, boolean> = {};
    const nodeStatus: Record<string, StatusKey> = {};
    const laneValid: Record<string, boolean> = {};
    for (const n of bundle.argument_nodes) {
      const activeGrounds: GroundAtom[] = [];
      let anyActive = false;
      for (const lane of n.lanes) {
        const active = lane.warrants.every((w) => !off.has(w.id));
        laneValid[lane.id] = active;
        if (active) {
          anyActive = true;
          activeGrounds.push(...lane.grounds);
        }
      }
      nodeValid[n.id] = anyActive;
      nodeStatus[n.id] = anyActive ? groundComboKey(activeGrounds) : "unsupported";
    }

    const claimStatus: Record<number, StatusKey> = {};
    const unitValid: Record<string, boolean> = {};
    const unitStatus: Record<string, StatusKey> = {};
    const unitBasis: Record<string, string | null> = {};
    let unsupportedUnitCount = 0;

    for (const u of bundle.units) {
      if (u.warrant === "exempt" || u.warrant === "cut") {
        for (const c of u.claims) claimStatus[c.ord] = c.combo;
        unitValid[u.id] = true;
        unitStatus[u.id] = u.warrant;
        unitBasis[u.id] = null;
        continue;
      }

      const unitGrounds: GroundAtom[] = [];
      const activeRefs = new Set<string>();
      let hasAuthors = false;
      let warrantedCount = 0;
      let allClaimsOk = true;

      for (const c of u.claims) {
        if (!c.alts) {
          claimStatus[c.ord] = c.combo;
          continue;
        }
        warrantedCount++;
        const standing = c.alts.filter((a) => a.s.every((w) => !off.has(w)));
        if (standing.length === 0) {
          claimStatus[c.ord] = "unsupported";
          allClaimsOk = false;
        } else {
          const cg = standing.flatMap((a) => a.g);
          claimStatus[c.ord] = groundComboKey(cg);
          unitGrounds.push(...cg);
          if (c.ground === "citation" && c.ref) activeRefs.add(c.ref);
          if (c.ground === "authors") hasAuthors = true;
        }
      }

      if (!allClaimsOk || warrantedCount === 0) {
        unitValid[u.id] = false;
        unitStatus[u.id] = "unsupported";
        unitBasis[u.id] = null;
        if (!allClaimsOk) unsupportedUnitCount++;
      } else {
        const st = groundComboKey(unitGrounds);
        unitValid[u.id] = true;
        unitStatus[u.id] = st;
        if (st === "declared") {
          if (activeRefs.size > 0) {
            const sortedRefs = Array.from(activeRefs).sort((a, b) => Number(a) - Number(b));
            unitBasis[u.id] = "Citation " + sortedRefs.map((r) => `[${r}]`).join(", ");
          } else if (hasAuthors) {
            unitBasis[u.id] = "Authors";
          } else {
            unitBasis[u.id] = null;
          }
        } else {
          unitBasis[u.id] = null;
        }
      }
    }

    const unsupportedNodeCount = bundle.argument_nodes.filter((n) => !nodeValid[n.id]).length;
    return {
      nodeValid,
      nodeStatus,
      laneValid,
      claimStatus,
      unitValid,
      unitStatus,
      unitBasis,
      unsupportedUnitCount,
      unsupportedNodeCount,
    };
  }

  // Build static shell inside `#er-app`
  const allChildSecs = new Set<string>();
  bundle.sections.forEach((s) => s.children.forEach((ch) => {
    if (secsById.has(ch)) allChildSecs.add(ch);
  }));
  const rootSectionIds = bundle.sections
    .map((s) => s.section_iri)
    .filter((id) => !allChildSecs.has(id));

  // Build section jump options
  const navSections: { id: string; label: string }[] = [];
  function collectNavSections(sid: string, depth: number): void {
    const sec = secsById.get(sid);
    if (!sec) return;
    const prefix = depth > 0 ? "  ".repeat(depth) + "↳ " : "";
    const shortTitle = sec.title.length > 52 ? sec.title.slice(0, 50) + "…" : sec.title;
    navSections.push({ id: sid, label: `${prefix}${shortTitle}` });
    for (const ch of sec.children) {
      if (secsById.has(ch)) collectNavSections(ch, depth + 1);
    }
  }
  rootSectionIds.forEach((rid) => collectNavSections(rid, 0));
  navSections.push({ id: "sec-references", label: "References (49 CiTO Warrants)" });

  root.innerHTML = `
    <div class="er-toolbar">
      <div class="er-tabs" role="tablist" aria-label="Epistemic Reader Views">
        <button class="er-tab-btn is-active" data-tab="pub" id="er-tab-pub" role="tab">
          <span>1. Publication</span>
          <span class="er-tab-count">${bundle.metrics.discourse_units} units</span>
          <span class="er-tab-alert er-hidden" id="er-pub-cf-badge"></span>
        </button>
        <button class="er-tab-btn" data-tab="dag" id="er-tab-dag" role="tab">
          <span>2. Argument Map</span>
          <span class="er-tab-count">${bundle.argument_nodes.length} nodes</span>
          <span class="er-tab-alert er-hidden" id="er-dag-cf-badge"></span>
        </button>
        <button class="er-tab-btn" data-tab="data" id="er-tab-data" role="tab">
          <span>3. Data &amp; Recomputations</span>
          <span class="er-tab-count">${Object.keys(bundle.plots).length} plots · ${Object.keys(bundle.samplesets).length} SAPs</span>
        </button>
      </div>

      <div class="er-legend" aria-label="Ground combinations ({Verified, Observed, Declared})">
        <span title="{Verified} — machine-checked formal proof (t : P)"><i class="er-dot er-dot-verified"></i> Verified</span>
        <span title="{Observed} — direct recorded measurement or SHA-256-pinned dataset"><i class="er-dot er-dot-observed"></i> Observed</span>
        <span title="{Declared} — asserted by authors, cited literature, or domain premise"><i class="er-dot er-dot-declared"></i> Declared</span>
        <span title="{Observed, Declared} — statistical / computational inference applying declared plan or rule to observed data"><i class="er-dot er-dot-observed_declared"></i> O+D</span>
        <span title="{Verified, Observed} — verified proof combined with observed input"><i class="er-dot er-dot-verified_observed"></i> V+O</span>
        <span title="{Verified, Declared} — verified proof combined with declared premise"><i class="er-dot er-dot-verified_declared"></i> V+D</span>
        <span title="{Verified, Observed, Declared} — verified proof, observed data, and declared premise"><i class="er-dot er-dot-verified_observed_declared"></i> V+O+D</span>
        <span title="Exempt (D103) — non-empirical governance, sourcing, or availability statement"><i class="er-dot er-dot-exempt"></i> Exempt</span>
      </div>

      <div class="er-controls">
        <select id="er-sec-jump" class="er-select" aria-label="Jump to section">
          ${navSections.map((s) => `<option value="${esc(s.id)}">${esc(s.label)}</option>`).join("")}
        </select>
        <input id="er-search-input" class="er-search" type="search" placeholder="Search prose, gene, line…" aria-label="Search publication" />
        <button id="er-btn-disc" class="er-pill-btn is-disc" type="button" title="Highlight the passages where recomputation corrects, questions or confirms the published text">
          <span>⚠ Findings (${bundle.discrepancies.length})</span>
        </button>
        <button id="er-btn-focus" class="er-pill-btn is-focus" type="button" title="Dim unrelated paragraphs to highlight upstream & downstream argument flow">
          <span>Focus Mode</span>
        </button>
        <button id="er-btn-paper-theme" class="er-pill-btn" type="button" title="Switch publication surface between Warm Journal Paper and Dark Navy">
          <span id="er-paper-theme-label">Dark Paper</span>
        </button>
        <button id="er-btn-split" class="er-pill-btn" type="button" title="Cycle split layout orientation (Auto / Side-by-Side / Top-Bottom)">
          <span id="er-split-label">Split: Auto</span>
        </button>
        <button id="er-btn-welcome" class="er-pill-btn" type="button" title="Open the Epistemic Reader overview guide">
          <span>? Guide</span>
        </button>
        <a href="/research/papers/wrn-epistemic-reader/" class="er-pill-btn" style="text-decoration:none;" title="Read the Technical Report on how this Epistemic Reader was constructed">
          <span>Technical Report ↗</span>
        </a>
        <button id="er-btn-reset-cf" class="er-pill-btn er-hidden" type="button">
          <span id="er-reset-cf-label">Reset Counterfactuals</span>
        </button>
      </div>
    </div>

    <div class="er-subbar" id="er-disc-subbar">
      <span style="font-size:0.72rem;font-weight:700;color:#FCD34D;white-space:nowrap;">Recomputation findings:</span>
      ${bundle.discrepancies
        .map(
          (d) =>
            `<button class="er-disc-chip" data-disc-unit="${esc(d.primary_unit)}" data-disc-id="${esc(d.id)}" type="button" title="${esc(d.severity)}">${DISC_STATUS_STYLE[d.status].icon} ${esc(d.code)}</button>`,
        )
        .join("")}
    </div>

    <div class="er-workspace" id="er-workspace">
      <!-- TAB 1 LEFT: Publication Reader + Scrollbar Minimap -->
      <div class="er-pub-pane" id="er-pub-pane">
        <div class="er-pub-scroll" id="er-pub-scroll">
          <div class="er-pub-column" id="er-pub-column"></div>
        </div>
        <div class="er-minimap" id="er-minimap" title="Publication epistemic minimap — click any tick to jump"></div>
      </div>

      <!-- TAB 2 LEFT: 6-Stage Argument Map -->
      <div class="er-dag-pane er-hidden" id="er-dag-pane">
        <div style="max-width:68rem;margin:0 auto 0.9rem auto;display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:0.5rem;">
          <div>
            <div style="font-size:0.72rem;font-weight:700;text-transform:uppercase;letter-spacing:0.12em;color:var(--eigenius-brand-bright);">Hierarchical Proof &amp; Warrant Architecture</div>
            <div style="font-size:0.82rem;color:var(--eigenius-grey-4);">Click any node to inspect its proof lanes, toggle counterfactual warrants, or jump to the prose sentences it grounds.</div>
          </div>
          <div style="display:flex;gap:0.75rem;font-size:0.72rem;color:var(--eigenius-grey-3);">
            <span style="color:#38BDF8;">▲ Upstream Premise</span>
            <span style="color:#FBBF24;">▼ Downstream Conclusion</span>
            <span style="color:#FDA4AF;">✕ Counterfactual Broken</span>
          </div>
        </div>
        <div style="position:relative;" id="er-dag-canvas-wrap">
          <svg id="er-dag-svg" style="position:absolute;inset:0;width:100%;height:100%;pointer-events:none;z-index:1;"></svg>
          <div class="er-dag-stage-list" id="er-dag-stages"></div>
        </div>
      </div>

      <div class="er-splitter" id="er-splitter" role="separator" aria-label="Resize Inspector pane (double-click to reset)" title="Drag to resize Inspector (double-click to reset)"></div>

      <!-- SHARED RIGHT INSPECTOR (Tabs 1 & 2) -->
      <aside class="er-inspector" id="er-inspector" aria-label="Eigenius Epistemic Inspector">
        <div class="er-insp-header">
          <div class="er-insp-toprow">
            <div style="display:flex;align-items:center;gap:0.45rem;flex-wrap:wrap;">
              <span class="er-insp-id" id="er-insp-id"></span>
              <span class="er-badge" id="er-insp-badge"></span>
            </div>
            <span style="font-family:var(--er-mono);font-size:0.7rem;color:var(--eigenius-grey-4);" id="er-insp-loc"></span>
          </div>
          <div class="er-breadcrumbs" id="er-breadcrumbs"></div>
        </div>
        <div class="er-insp-body" id="er-insp-body"></div>
      </aside>

      <!-- TAB 3: Data & Recomputations Split Workbench -->
      <div class="er-data-catalog er-hidden" id="er-data-catalog">
        <div class="er-cat-tabs" id="er-cat-tabs">
          <button class="er-seg-btn is-active" data-cat="warrants" type="button">Warrants (${bundle.argument_nodes.length})</button>
          <button class="er-seg-btn" data-cat="discrepancies" type="button">⚠ Findings (${bundle.discrepancies.length})</button>
          <button class="er-seg-btn" data-cat="samplesets" type="button">SampleSets (${Object.keys(bundle.samplesets).length})</button>
          <button class="er-seg-btn" data-cat="cells" type="button">Cell Lines (${bundle.cell_lines.length})</button>
          <button class="er-seg-btn" data-cat="files" type="button">Pinned Files (${bundle.pinned_files.length})</button>
        </div>
        <div class="er-cat-list" id="er-cat-list"></div>
      </div>
      <div class="er-data-detail er-hidden" id="er-data-detail"></div>
    </div>

    <div class="er-hover-pill" id="er-hover-pill"></div>
    <div class="er-plot-tip" id="er-plot-tip"></div>
    <div class="er-help-pop" id="er-help-pop" role="tooltip"></div>
    <div class="er-toast" id="er-toast"></div>

    <div class="er-welcome-backdrop" id="er-welcome-backdrop" role="dialog" aria-modal="true" aria-labelledby="er-welcome-title">
      <div class="er-welcome-dialog">
        <div class="er-welcome-head">
          <div>
            <div class="er-welcome-eyebrow">Eigenius Epistemic Reader · Full-Publication Verification</div>
            <h2 class="er-welcome-title" id="er-welcome-title">How every claim in this <em>Nature</em> paper is justified</h2>
          </div>
          <button class="er-welcome-close" id="er-welcome-close" type="button" aria-label="Close welcome guide">✕</button>
        </div>
        <div class="er-welcome-body">
          <p class="er-welcome-lead">
            This interactive viewer presents an epistemic encoding of
            <strong>Chan et al., <em>Nature</em> 568, 551–556 (2019)</strong>
            (<em>“WRN helicase is a synthetic lethal target in microsatellite unstable cancers”</em>).
            All <strong>${bundle.metrics.discourse_units}</strong> sentences across the Abstract, main text,
            14 Figures &amp; Extended Data Figures, and 25 Methods subsections have been decomposed into
            Controlled-English claims, parsed into dependent-type <strong>EigenTT</strong> propositions, and
            bridged across <strong>${bundle.metrics.validation_layers || 24} ESL layers</strong> back to SHA-256-pinned data slices, statistical
            recomputations, and literature citations.
          </p>

          <div class="er-welcome-grid">
            <button class="er-welcome-card" data-welcome-tab="pub" type="button">
              <span class="er-welcome-card-step">Tab 1</span>
              <span class="er-welcome-card-title">Publication</span>
              <span class="er-welcome-card-desc">
                Read the full paper with color-coded warrant bars alongside the <strong>Context Inspector</strong>.
                Click any sentence (or press <code>j</code>/<code>k</code>) to inspect its Controlled-English,
                EigenTT, and ESL formalization, summary caveat gates, and <strong>${bundle.discrepancies.length} recomputation findings</strong>.
              </span>
            </button>

            <button class="er-welcome-card" data-welcome-tab="dag" type="button">
              <span class="er-welcome-card-step">Tab 2</span>
              <span class="er-welcome-card-title">Argument Map</span>
              <span class="er-welcome-card-desc">
                Explore the <strong>6-stage, ${bundle.argument_nodes.length}-node scientific argument DAG</strong> from genome-scale screens to therapeutic synthesis.
                Switch a rule, an input or a source file off in the Inspector to run <code>survives_without</code> counterfactuals: a result stands while one of its alternatives is intact.
              </span>
            </button>

            <button class="er-welcome-card" data-welcome-tab="data" type="button">
              <span class="er-welcome-card-step">Tab 3</span>
              <span class="er-welcome-card-title">Data and Recomputations</span>
              <span class="er-welcome-card-desc">
                Inspect the underlying <strong>${bundle.argument_nodes.length} Warrants</strong>,
                <strong>${bundle.discrepancies.length} Recomputation Findings</strong>,
                <strong>${Object.keys(bundle.samplesets).length} in-kernel SampleSets</strong>,
                <strong>${bundle.cell_lines.length} cell-line profiles</strong>, and
                <strong>${bundle.pinned_files.length} SHA-256-pinned source files</strong> with interactive plots.
              </span>
            </button>
          </div>

          <div class="er-welcome-foot">
            <div class="er-welcome-warrants">
              <strong style="color:var(--eigenius-grey-2);">Ground combinations:</strong>
              <span title="{Verified} — machine-checked formal proof (t : P)"><i class="er-dot er-dot-verified"></i> Verified (V)</span>
              <span title="{Observed} — direct recorded measurement or SHA-256-pinned dataset"><i class="er-dot er-dot-observed"></i> Observed (O)</span>
              <span title="{Declared} — asserted by authors, cited literature, or domain premise"><i class="er-dot er-dot-declared"></i> Declared (D)</span>
              <span title="{Observed, Declared} — statistical / computational inference applying declared plan or rule to observed data"><i class="er-dot er-dot-observed_declared"></i> Observed + Declared</span>
              <span title="{Verified, Observed} — verified proof combined with observed input"><i class="er-dot er-dot-verified_observed"></i> Verified + Observed</span>
              <span title="{Verified, Declared} — verified proof combined with declared premise"><i class="er-dot er-dot-verified_declared"></i> Verified + Declared</span>
              <span title="{Verified, Observed, Declared} — verified proof, observed data, and declared premise"><i class="er-dot er-dot-verified_observed_declared"></i> Verified + Observed + Declared</span>
              <span title="Exempt (D103) — non-empirical governance, sourcing, or availability statement"><i class="er-dot er-dot-exempt"></i> Exempt</span>
              <span title="Open Cut — unlanded proof obligation"><i class="er-dot er-dot-cut"></i> Open Cut</span>
            </div>
            <div style="display:flex;align-items:center;gap:0.55rem;flex-wrap:wrap;">
              <a class="er-pill-btn" href="/research/papers/wrn-epistemic-reader/" style="text-decoration:none;padding:0.42rem 0.85rem;">Technical Report ↗</a>
              <button class="er-welcome-cta" id="er-welcome-start" type="button">Close &amp; Explore →</button>
            </div>
          </div>
        </div>
      </div>
    </div>
  `;

  // ── Toast & Clipboard Helpers ───────────────────────────────────────────
  let toastTimer: number | undefined;
  function showToast(msg: string): void {
    const el = document.getElementById("er-toast");
    if (!el) return;
    el.textContent = msg;
    el.style.display = "block";
    window.clearTimeout(toastTimer);
    toastTimer = window.setTimeout(() => {
      el.style.display = "none";
    }, 2200);
  }

  function copyText(txt: string, label = "Copied to clipboard"): void {
    navigator.clipboard?.writeText(txt).then(
      () => showToast(label),
      () => showToast("Copy unavailable"),
    );
  }

  function positionFloating(el: HTMLElement, x: number, y: number, dy = -38): void {
    el.style.display = "inline-flex";
    const rect = el.getBoundingClientRect();
    let left = x - rect.width / 2;
    let top = y + dy;
    if (left < 10) left = 10;
    if (left + rect.width > window.innerWidth - 10) left = window.innerWidth - rect.width - 10;
    if (top < 8) top = y + 20;
    el.style.left = `${left}px`;
    el.style.top = `${top}px`;
  }

  // ── Build Publication DOM Once (531 Units + 49 CiTO References) ─────────
  function buildPublicationDOM(): void {
    const col = document.getElementById("er-pub-column")!;
    const pub = bundle.publication;
    const m = bundle.metrics;
    const authorPreview = pub.authors.slice(0, 8).join(", ") + `, … +${pub.authors.length - 10} more, ` + pub.authors.slice(-2).join(" & ");

    let html = `
      <header class="er-masthead">
        <div class="er-journal-meta">
          <span>${esc(pub.journal)} · Vol. ${esc(pub.volume)}, pp. ${esc(pub.pages)} (${pub.year})</span>
          <span style="font-family:var(--er-mono);text-transform:none;letter-spacing:0.02em;">
            <a class="er-ext-link" href="https://doi.org/${esc(pub.doi)}" target="_blank" rel="noopener noreferrer" title="Open publisher DOI record in a new tab">DOI: ${esc(pub.doi)} ↗</a>
            <span> · </span>
            <a class="er-ext-link" href="https://pmc.ncbi.nlm.nih.gov/articles/${esc(pub.pmcid)}/" target="_blank" rel="noopener noreferrer" title="Open PubMed Central full-text article in a new tab">${esc(pub.pmcid)} ↗</a>
          </span>
        </div>
        <h1 class="er-pub-title">${esc(pub.title)}</h1>
        <p class="er-pub-authors" id="er-authors-line" title="Click to toggle full 41-author list" style="cursor:pointer;">
          ${esc(authorPreview)}
        </p>
        <div class="er-cert-strip">
          <span class="er-cert-pill">✓ ${m.validation_layers || 24} ESL Layers Valid · 0 Errors</span>
          <span><strong>${m.landed_claims}/${m.cnl_sentences}</strong> CNL claims encoded (${((100 * m.landed_claims) / m.cnl_sentences).toFixed(1)}%)</span>
          <span>·</span>
          <span><strong>${m.warranted_claims}</strong> kernel-warranted + <strong>${m.exempt_claims}</strong> D103 exempt</span>
          <span>·</span>
          <span><strong>${m.compression_records}</strong> compression gates passed</span>
          <span>·</span>
          <span>Use <kbd style="font-family:var(--er-mono);padding:0 4px;border:1px solid var(--er-paper-border);border-radius:3px;">j</kbd>/<kbd style="font-family:var(--er-mono);padding:0 4px;border:1px solid var(--er-paper-border);border-radius:3px;">k</kbd> to step sentences</span>
        </div>
      </header>
    `;

    function renderParagraph(pid: string): string {
      const p = parasById.get(pid);
      if (!p) return "";
      const pUnits = p.units.map((uid) => unitsById.get(uid)).filter((u): u is UnitRecord => Boolean(u));
      if (!pUnits.length) return "";

      const gutterSegs = pUnits
        .map(
          (u) =>
            `<span class="er-gutter-seg" id="gutter-${esc(u.id)}" data-unit-id="${esc(u.id)}" style="background:${STATUS_HEX[u.warrant] || STATUS_HEX.declared};" title="${esc(u.loc)} (${esc(STATUS_LABEL[u.warrant] + (u.warrant === "declared" && u.basis ? ` · ${u.basis}` : ""))})"></span>`,
        )
        .join("");

      const unitSpans = pUnits
        .map((u) => {
          const hasComp = u.claims.some((c) => Boolean(c.compression));
          const discBadge = u.disc ? `<span class="er-inline-tag is-disc">⚠ ${esc(u.disc)}</span>` : "";
          const compBadge = hasComp ? `<span class="er-inline-tag is-comp" title="D103 CompressionRecord: non-droppable qualifiers recorded">D103</span>` : "";
          return `<span class="er-unit ${u.disc ? "has-disc" : ""}" id="unit-${esc(u.id)}" data-unit-id="${esc(u.id)}">${esc(u.prose)}${discBadge}${compBadge}</span>`;
        })
        .join(" ");

      return `
        <div class="er-para-row" id="para-${esc(p.para_iri)}" data-para-id="${esc(p.para_iri)}">
          <div class="er-gutter">${gutterSegs}</div>
          <p class="er-para-text">${unitSpans}</p>
        </div>
      `;
    }

    function renderSection(sid: string, depth: number): string {
      const sec = secsById.get(sid);
      if (!sec) return "";
      const isFig = sid.startsWith("wdoc:fig_");
      let inner = "";
      for (const ch of sec.children) {
        if (secsById.has(ch)) {
          inner += renderSection(ch, depth + 1);
        } else {
          inner += renderParagraph(ch);
        }
      }

      if (isFig) {
        return `
          <div class="er-fig-card" id="sec-${esc(sid)}">
            <div class="er-fig-header">
              <span>${esc(sec.short_loc ? sec.short_loc.toUpperCase() : "FIGURE")} · Caption &amp; Quantitative Readouts</span>
              <span style="font-family:var(--er-mono);font-size:0.68rem;opacity:0.8;">${esc(sec.jats_id || "")}</span>
            </div>
            ${inner}
          </div>
        `;
      }

      return `
        <section class="er-sec-block" id="sec-${esc(sid)}">
          <h2 class="er-sec-heading" style="${depth > 0 ? "font-size:0.73rem;margin-top:1.25rem;" : ""}">
            <span>${esc(sec.title)}</span>
            <span style="font-family:var(--er-mono);font-size:0.66rem;font-weight:500;opacity:0.7;">${esc(sid.replace("wdoc:sec_", ""))}</span>
          </h2>
          ${inner}
        </section>
      `;
    }

    rootSectionIds.forEach((rid) => {
      html += renderSection(rid, 0);
    });

    // Full 49-entry CiTO Bibliography section
    html += `
      <section class="er-sec-block" id="sec-sec-references">
        <h2 class="er-sec-heading">
          <span>References · 49 CiTO-Typed Bibliography Warrants</span>
          <span style="font-family:var(--er-mono);font-size:0.66rem;">100% JATS &amp; 02-literature.esl aligned</span>
        </h2>
        <ol class="er-bib-list">
          ${bundle.bibliography
            .map(
              (b) => `
              <li class="er-bib-item" id="bib-${esc(b.rid)}">
                <div><strong>[${b.label}]</strong> ${esc(b.creator)} (${esc(String(b.issued_year || ""))}). <em>${esc(b.title)}</em>. ${esc(b.container_title)}.</div>
                <div class="er-bib-meta">
                  <span>CiTO: ${(b.citation_type || "reference:cites").replace("reference:", "")}</span>
                  ${b.in_core_chain ? `<span style="color:var(--er-verified);font-weight:700;">● Chain Warrant (${esc(b.citation_curie)})</span>` : `<span>● Aligned (${esc(b.citation_curie || "")})</span>`}
                  ${b.pmid ? `<a href="https://pubmed.ncbi.nlm.nih.gov/${esc(b.pmid)}/" target="_blank" rel="noopener" style="color:var(--er-observed);">PMID:${esc(b.pmid)} ↗</a>` : ""}
                  ${b.doi ? `<a href="https://doi.org/${esc(b.doi)}" target="_blank" rel="noopener" style="color:var(--er-observed);">DOI:${esc(b.doi)} ↗</a>` : ""}
                </div>
                ${b.rationale ? `<div style="font-size:0.74rem;color:var(--er-paper-muted);margin-top:0.22rem;">Warrant: ${esc(b.rationale)}</div>` : ""}
              </li>
            `,
            )
            .join("")}
        </ol>
      </section>
    `;

    col.innerHTML = html;

    // Toggle full author list
    document.getElementById("er-authors-line")?.addEventListener("click", () => {
      state.showAllAuthors = !state.showAllAuthors;
      const el = document.getElementById("er-authors-line");
      if (el) {
        el.textContent = state.showAllAuthors ? pub.authors.join(", ") : authorPreview;
      }
    });

    // Event delegation on publication sentences and gutter segments
    col.addEventListener("click", (ev) => {
      const target = (ev.target as HTMLElement).closest("[data-unit-id]") as HTMLElement | null;
      if (target?.dataset.unitId) {
        selectUnit(target.dataset.unitId, false);
      }
    });

    col.addEventListener("mouseover", (ev) => {
      const target = (ev.target as HTMLElement).closest(".er-unit") as HTMLElement | null;
      if (!target?.dataset.unitId) return;
      const uid = target.dataset.unitId;
      if (state.hoveredUnitId !== uid) {
        state.hoveredUnitId = uid;
        showUnitHoverPill(uid, ev as MouseEvent);
        updatePublicationHighlights();
      }
    });

    col.addEventListener("mousemove", (ev) => {
      if (state.hoveredUnitId) {
        const pill = document.getElementById("er-hover-pill")!;
        positionFloating(pill, (ev as MouseEvent).clientX, (ev as MouseEvent).clientY, -40);
      }
    });

    col.addEventListener("mouseout", (ev) => {
      const rel = (ev as MouseEvent).relatedTarget as HTMLElement | null;
      if (!rel || !rel.closest?.(".er-unit")) {
        state.hoveredUnitId = null;
        document.getElementById("er-hover-pill")!.style.display = "none";
        updatePublicationHighlights();
      }
    });

    // Build minimap ticks
    const minimap = document.getElementById("er-minimap")!;
    const total = bundle.units.length;
    minimap.innerHTML = bundle.units
      .map((u, idx) => {
        const pct = ((idx / Math.max(1, total - 1)) * 98 + 1).toFixed(2);
        const baseColor = u.disc ? "#F59E0B" : STATUS_HEX[u.warrant] || "#5C7A9E";
        return `<div class="er-minimap-tick" id="mm-${esc(u.id)}" data-unit-id="${esc(u.id)}" style="top:${pct}%;background:${baseColor};" title="${esc(u.loc)}"></div>`;
      })
      .join("");

    minimap.addEventListener("click", (ev) => {
      const t = (ev.target as HTMLElement).closest("[data-unit-id]") as HTMLElement | null;
      if (t?.dataset.unitId) {
        selectUnit(t.dataset.unitId, true);
      }
    });
  }

  function showUnitHoverPill(uid: string, ev: MouseEvent): void {
    const u = unitsById.get(uid);
    if (!u) return;
    const cf = evaluateCounterfactuals();
    const effWarrant = cf.unitStatus[u.id];
    const effBasis = cf.unitBasis[u.id];
    const nodeCode = u.threads[0] ? nodesById.get(u.threads[0])?.code || u.threads[0] : "—";
    const pillBasis = effWarrant === "declared" && effBasis ? ` · ${effBasis}` : "";
    const pill = document.getElementById("er-hover-pill")!;
    pill.innerHTML = `
      <span class="er-dot er-dot-${esc(effWarrant)}"></span>
      <span style="font-family:var(--er-mono);font-weight:700;">${esc(u.loc)}</span>
      <span style="opacity:0.55;">·</span>
      <span style="font-family:var(--er-mono);color:#93C5FD;">${esc(nodeCode)}</span>
      <span style="opacity:0.55;">·</span>
      <span>${esc(STATUS_LABEL[effWarrant] + pillBasis)}</span>
      <span style="opacity:0.55;">·</span>
      <span>${u.claims.length} CNL</span>
      ${u.disc ? `<span style="color:#FCD34D;font-weight:700;">⚠ ${esc(u.disc)}</span>` : ""}
    `;
    positionFloating(pill, ev.clientX, ev.clientY, -40);
  }

  // ── Fast Highlighting Pass on Publication & Minimap ─────────────────────
  function updatePublicationHighlights(): void {
    const cf = evaluateCounterfactuals();
    const focusUid = state.hoveredUnitId || state.selectedUnitId;
    const focusUnit = unitsById.get(focusUid);
    const activeTid = focusUnit?.threads[0] || state.selectedNodeId;
    const upTids = activeTid ? nodeUpstream.get(activeTid) ?? new Set<string>() : new Set<string>();
    const downTids = activeTid ? nodeDownstream.get(activeTid) ?? new Set<string>() : new Set<string>();
    const q = state.searchQuery.trim().toLowerCase();

    for (const u of bundle.units) {
      const span = document.getElementById(`unit-${u.id}`);
      const gutter = document.getElementById(`gutter-${u.id}`);
      const mm = document.getElementById(`mm-${u.id}`);
      const isSup = cf.unitValid[u.id];
      const effWarrant = cf.unitStatus[u.id];
      const effBasis = cf.unitBasis[u.id];

      const isSelected = u.id === state.selectedUnitId;
      const isUp = !isSelected && u.threads.some((t) => upTids.has(t));
      const isDown = !isSelected && !isUp && u.threads.some((t) => downTids.has(t));
      const isSearchHit = Boolean(
        q &&
          (u.prose.toLowerCase().includes(q) ||
            u.loc.toLowerCase().includes(q) ||
            u.claims.some((c) => c.cnl.toLowerCase().includes(q))),
      );

      if (span) {
        span.classList.toggle("is-selected", isSelected);
        span.classList.toggle("is-upstream", isUp);
        span.classList.toggle("is-downstream", isDown);
        span.classList.toggle("is-unsupported", !isSup);
        span.classList.toggle("is-search-hit", isSearchHit);
      }
      if (gutter) {
        gutter.style.background = STATUS_HEX[effWarrant] || STATUS_HEX.declared;
        gutter.title = `${u.loc} (${STATUS_LABEL[effWarrant]}${effWarrant === "declared" && effBasis ? ` · ${effBasis}` : ""})`;
        gutter.classList.toggle("is-selected", isSelected);
      }
      if (mm) {
        mm.classList.toggle("is-selected", isSelected);
        if (!isSup) {
          mm.style.background = STATUS_HEX.unsupported;
          mm.style.opacity = "0.95";
        } else if (u.disc) {
          mm.style.background = "#F59E0B";
          mm.style.opacity = "0.95";
        } else if (isSearchHit) {
          mm.style.background = "#FACC15";
          mm.style.opacity = "1";
        } else {
          mm.style.background = STATUS_HEX[effWarrant] || "#5C7A9E";
          mm.style.opacity = state.discrepancyLens ? "0.18" : "0.62";
        }
      }
    }

    // Paragraph dimming in Focus Mode or Discrepancy Lens or Search
    for (const p of bundle.paragraphs) {
      const row = document.getElementById(`para-${p.para_iri}`);
      if (!row) continue;
      let relevant = true;
      if (state.discrepancyLens) {
        relevant = p.units.some((uid) => Boolean(unitsById.get(uid)?.disc));
      } else if (q) {
        relevant = p.units.some((uid) => {
          const u = unitsById.get(uid);
          return u && (u.prose.toLowerCase().includes(q) || u.loc.toLowerCase().includes(q));
        });
      } else if (state.focusMode) {
        relevant = p.units.some((uid) => {
          const u = unitsById.get(uid);
          if (!u) return false;
          return (
            uid === state.selectedUnitId ||
            u.threads.includes(activeTid) ||
            u.threads.some((t) => upTids.has(t) || downTids.has(t))
          );
        });
      }
      row.classList.toggle("is-dimmed", !relevant);
    }
  }

  // ── SVG Interactive Plot Renderers (100% Real Data) ─────────────────────
  function renderPlotSVG(plotId: string | null | undefined, height = 195): string {
    if (!plotId) return `<div style="font-size:0.75rem;color:var(--eigenius-grey-4);">Declared literature / qualitative warrant (no numeric dataset plot).</div>`;
    const p = bundle.plots[plotId];
    if (!p) return `<div style="font-size:0.75rem;color:var(--eigenius-grey-4);">No plot attached.</div>`;

    const W = 380;
    const H = height;
    const padL = 44;
    const padR = 16;
    const padT = 16;
    const padB = 30;
    const pw = W - padL - padR;
    const ph = H - padT - padB;

    if (p.kind === "volcano") {
      const pts: any[] = p.points || [];
      const xMin = -1.05;
      const xMax = 0.55;
      const yMax = Math.max(10, ...pts.map((d) => d.negLogP)) * 1.05;
      const sx = (v: number) => padL + ((Math.max(xMin, Math.min(xMax, v)) - xMin) / (xMax - xMin)) * pw;
      const sy = (v: number) => padT + ph - (Math.max(0, Math.min(yMax, v)) / yMax) * ph;
      const zeroX = sx(0);

      const circles = pts
        .map((g) => {
          const cx = sx(g.delta).toFixed(1);
          const cy = sy(g.negLogP).toFixed(1);
          const tip = `${g.gene} | Δ=${g.delta} | ${g.qLabel} (MSI n=${g.n_msi}, MSS n=${g.n_mss})`;
          if (g.is_wrn) {
            return `
              <circle cx="${cx}" cy="${cy}" r="8.5" fill="#2E9D5D" opacity="0.25" />
              <circle cx="${cx}" cy="${cy}" r="4.8" fill="#2E9D5D" stroke="#A7F3D0" stroke-width="1.5" class="er-svg-pt" data-tip="${esc(tip)}" style="cursor:pointer;" />
              <text x="${Number(cx) + 8}" y="${Number(cy) + 4}" fill="#6EE7B7" font-size="10" font-family="monospace" font-weight="bold">WRN</text>
            `;
          }
          const fill = g.highlight ? "#7DD3FC" : "#64748B";
          const r = g.highlight ? "3.5" : "2.4";
          const lbl =
            g.gene === "RPL22L1" || g.gene === "BLM"
              ? `<text x="${Number(cx) + 5}" y="${Number(cy) + 3}" fill="#CBD5E1" font-size="8.5" font-family="monospace">${esc(g.gene)}</text>`
              : "";
          return `<circle cx="${cx}" cy="${cy}" r="${r}" fill="${fill}" opacity="0.78" class="er-svg-pt" data-tip="${esc(tip)}" style="cursor:pointer;" />${lbl}`;
        })
        .join("");

      return `
        <div style="margin-bottom:0.35rem;">
          <div style="font-size:0.74rem;font-weight:700;color:#F8FAFC;">${esc(p.title)}</div>
          <div style="font-size:0.67rem;color:var(--eigenius-grey-4);">${esc(p.subtitle)}</div>
        </div>
        <svg viewBox="0 0 ${W} ${H}" style="width:100%;height:auto;overflow:visible;">
          <line x1="${padL}" y1="${padT + ph}" x2="${W - padR}" y2="${padT + ph}" stroke="#3A4257" />
          <line x1="${padL}" y1="${padT}" x2="${padL}" y2="${padT + ph}" stroke="#3A4257" />
          <line x1="${zeroX}" y1="${padT}" x2="${zeroX}" y2="${padT + ph}" stroke="#3A4257" stroke-dasharray="3 3" />
          <text x="${padL + pw / 2}" y="${H - 4}" text-anchor="middle" fill="#8A95A5" font-size="8.5">${esc(p.x_label)}</text>
          <text x="11" y="${padT + ph / 2}" text-anchor="middle" transform="rotate(-90 11 ${padT + ph / 2})" fill="#8A95A5" font-size="8.5">${esc(p.y_label)}</text>
          <text x="${sx(-0.8)}" y="${padT + ph + 11}" text-anchor="middle" fill="#8A95A5" font-size="8" font-family="monospace">-0.8</text>
          <text x="${zeroX}" y="${padT + ph + 11}" text-anchor="middle" fill="#8A95A5" font-size="8" font-family="monospace">0</text>
          <text x="${sx(0.4)}" y="${padT + ph + 11}" text-anchor="middle" fill="#8A95A5" font-size="8" font-family="monospace">+0.4</text>
          ${circles}
        </svg>
      `;
    }

    if (p.kind === "scatter") {
      const pts: any[] = p.points || [];
      const xs = pts.map((d) => d.x);
      const ys = pts.map((d) => d.y);
      const xMin = Math.min(0, ...xs);
      const xMax = Math.max(1, ...xs) * 1.04;
      const yMin = Math.min(0, ...ys) * 1.08;
      const yMax = Math.max(0.2, ...ys) * 1.08;
      const sx = (v: number) => padL + ((v - xMin) / (xMax - xMin || 1)) * pw;
      const sy = (v: number) => padT + ph - ((v - yMin) / (yMax - yMin || 1)) * ph;

      const circles = pts
        .map((pt) => {
          const cx = sx(pt.x).toFixed(1);
          const cy = sy(pt.y).toFixed(1);
          let color = "#2E9D5D";
          if (pt.msi) {
            color = pt.msi === "MSI" ? "#2E9D5D" : pt.msi === "MSS" ? "#3A7CA5" : "#D98C5F";
          } else if (pt.common === false) {
            color = "#D98C5F";
          }
          const tip = `${pt.line} (${pt.lineage}) | x=${pt.x}, y=${pt.y}${pt.tp53 ? " | " + pt.tp53 : ""}`;
          return `<circle cx="${cx}" cy="${cy}" r="3.1" fill="${color}" opacity="0.82" class="er-svg-pt" data-tip="${esc(tip)}" style="cursor:pointer;" />`;
        })
        .join("");

      return `
        <div style="margin-bottom:0.35rem;">
          <div style="font-size:0.74rem;font-weight:700;color:#F8FAFC;">${esc(p.title)}</div>
          <div style="font-size:0.67rem;color:var(--eigenius-grey-4);">${esc(p.subtitle)}</div>
        </div>
        <svg viewBox="0 0 ${W} ${H}" style="width:100%;height:auto;overflow:visible;">
          <line x1="${padL}" y1="${padT + ph}" x2="${W - padR}" y2="${padT + ph}" stroke="#3A4257" />
          <line x1="${padL}" y1="${padT}" x2="${padL}" y2="${padT + ph}" stroke="#3A4257" />
          ${yMin < 0 && yMax > 0 ? `<line x1="${padL}" y1="${sy(0)}" x2="${W - padR}" y2="${sy(0)}" stroke="#3A4257" stroke-dasharray="3 3" />` : ""}
          <text x="${padL + pw / 2}" y="${H - 4}" text-anchor="middle" fill="#8A95A5" font-size="8.5">${esc(p.x_label)}</text>
          <text x="11" y="${padT + ph / 2}" text-anchor="middle" transform="rotate(-90 11 ${padT + ph / 2})" fill="#8A95A5" font-size="8.5">${esc(p.y_label)}</text>
          ${circles}
        </svg>
      `;
    }

    if (p.kind === "trajectories") {
      const series: any[] = p.series || [];
      const xMax = 21;
      const yMax = 1680;
      const sx = (v: number) => padL + (v / xMax) * pw;
      const sy = (v: number) => padT + ph - (v / yMax) * ph;

      const paths = series
        .map((s) => {
          const color = s.dox ? "#2E9D5D" : "#D98C5F";
          const dAttr = s.points
            .map((pt: any, i: number) => `${i === 0 ? "M" : "L"} ${sx(pt.day).toFixed(1)} ${sy(pt.volume).toFixed(1)}`)
            .join(" ");
          const dots = s.points
            .map(
              (pt: any) =>
                `<circle cx="${sx(pt.day).toFixed(1)}" cy="${sy(pt.volume).toFixed(1)}" r="2.6" fill="${color}" class="er-svg-pt" data-tip="${esc(`${s.mouse} (${s.arm}) · Day ${pt.day}: ${pt.volume} mm³`)}" style="cursor:pointer;" />`,
            )
            .join("");
          return `<path d="${dAttr}" fill="none" stroke="${color}" stroke-width="1.6" opacity="0.8" />${dots}`;
        })
        .join("");

      return `
        <div style="margin-bottom:0.35rem;">
          <div style="font-size:0.74rem;font-weight:700;color:#F8FAFC;">${esc(p.title)}</div>
          <div style="font-size:0.67rem;color:var(--eigenius-grey-4);">${esc(p.subtitle)}</div>
        </div>
        <svg viewBox="0 0 ${W} ${H}" style="width:100%;height:auto;overflow:visible;">
          <line x1="${padL}" y1="${padT + ph}" x2="${W - padR}" y2="${padT + ph}" stroke="#3A4257" />
          <line x1="${padL}" y1="${padT}" x2="${padL}" y2="${padT + ph}" stroke="#3A4257" />
          <text x="${W - padR - 4}" y="${padT + 10}" text-anchor="end" fill="#6EE7B7" font-size="8.5" font-family="monospace">● shWRN1 +Dox (impaired)</text>
          <text x="${W - padR - 4}" y="${padT + 21}" text-anchor="end" fill="#FDBA74" font-size="8.5" font-family="monospace">● shWRN1 -Dox (ctrl)</text>
          <text x="${padL + pw / 2}" y="${H - 4}" text-anchor="middle" fill="#8A95A5" font-size="8.5">${esc(p.x_label)}</text>
          <text x="11" y="${padT + ph / 2}" text-anchor="middle" transform="rotate(-90 11 ${padT + ph / 2})" fill="#8A95A5" font-size="8.5">${esc(p.y_label)}</text>
          ${paths}
        </svg>
      `;
    }

    if (p.kind === "recq_box") {
      const pars: any[] = p.paralogs || [];
      const yMin = -2.2;
      const yMax = 0.8;
      const sy = (v: number) => padT + ph - ((Math.max(yMin, Math.min(yMax, v)) - yMin) / (yMax - yMin)) * ph;
      const gw = pw / Math.max(1, pars.length);

      const boxes = pars
        .map((pr, idx) => {
          const cx = padL + gw * (idx + 0.5);
          const drawBox = (st: any, dx: number, col: string, tag: string) => {
            const bx = cx + dx;
            const tip = `${pr.gene} (${tag}, n=${st.n}) | median=${st.median}, IQR=[${st.q25}, ${st.q75}]`;
            return `
              <line x1="${bx}" y1="${sy(st.min)}" x2="${bx}" y2="${sy(st.max)}" stroke="${col}" stroke-width="1.2" />
              <rect x="${bx - 9}" y="${sy(st.q75)}" width="18" height="${Math.max(2, sy(st.q25) - sy(st.q75))}" fill="${col}" fill-opacity="0.28" stroke="${col}" stroke-width="1.2" class="er-svg-pt" data-tip="${esc(tip)}" style="cursor:pointer;" />
              <line x1="${bx - 9}" y1="${sy(st.median)}" x2="${bx + 9}" y2="${sy(st.median)}" stroke="#FFFFFF" stroke-width="1.6" />
            `;
          };
          return `
            ${drawBox(pr.msi, -11, "#2E9D5D", "MSI")}
            ${drawBox(pr.mss, 11, "#3A7CA5", "MSS")}
            <text x="${cx}" y="${padT + ph + 13}" text-anchor="middle" fill="#CBD5E1" font-size="8.5" font-family="monospace">${esc(pr.gene)}</text>
          `;
        })
        .join("");

      return `
        <div style="margin-bottom:0.35rem;">
          <div style="font-size:0.74rem;font-weight:700;color:#F8FAFC;">${esc(p.title)}</div>
          <div style="font-size:0.67rem;color:var(--eigenius-grey-4);">${esc(p.subtitle)}</div>
        </div>
        <svg viewBox="0 0 ${W} ${H}" style="width:100%;height:auto;overflow:visible;">
          <line x1="${padL}" y1="${padT + ph}" x2="${W - padR}" y2="${padT + ph}" stroke="#3A4257" />
          <line x1="${padL}" y1="${padT}" x2="${padL}" y2="${padT + ph}" stroke="#3A4257" />
          <line x1="${padL}" y1="${sy(0)}" x2="${W - padR}" y2="${sy(0)}" stroke="#3A4257" stroke-dasharray="3 3" />
          <line x1="${padL}" y1="${sy(-1)}" x2="${W - padR}" y2="${sy(-1)}" stroke="#F43F5E" stroke-dasharray="2 3" opacity="0.55" />
          <text x="11" y="${padT + ph / 2}" text-anchor="middle" transform="rotate(-90 11 ${padT + ph / 2})" fill="#8A95A5" font-size="8.5">${esc(p.y_label)}</text>
          ${boxes}
        </svg>
      `;
    }

    if (p.kind === "cell_summary_bars") {
      const groups: any[] = (p.summary?.groups || []).slice(0, 10);
      const yMax = Math.max(1, ...groups.map((g) => g.mean)) * 1.15;
      const sy = (v: number) => padT + ph - (v / yMax) * ph;
      const bw = pw / Math.max(1, groups.length);
      const bars = groups
        .map((g, idx) => {
          const cx = padL + bw * (idx + 0.5);
          const col = g.condition === "WRN_KO" || g.condition !== "control" ? "#D98C5F" : "#3A7CA5";
          const top = sy(g.mean);
          const h = Math.max(2, padT + ph - top);
          const tip = `${g.cell_line} · ${g.readout} (${g.condition}) | mean=${g.mean}, median=${g.median} (n=${g.n_cells.toLocaleString()} cells)`;
          return `
            <rect x="${cx - Math.min(12, bw * 0.36)}" y="${top}" width="${Math.min(24, bw * 0.72)}" height="${h}" rx="2" fill="${col}" opacity="0.85" class="er-svg-pt" data-tip="${esc(tip)}" style="cursor:pointer;" />
            <text x="${cx}" y="${padT + ph + 11}" text-anchor="middle" fill="#94A3B8" font-size="7" font-family="monospace">${esc(g.cell_line)}</text>
            <text x="${cx}" y="${padT + ph + 20}" text-anchor="middle" fill="#64748B" font-size="6.5">${esc(g.condition === "control" ? "ctrl" : "KO")}</text>
          `;
        })
        .join("");

      return `
        <div style="margin-bottom:0.35rem;">
          <div style="font-size:0.74rem;font-weight:700;color:#F8FAFC;">${esc(p.title)}</div>
          <div style="font-size:0.67rem;color:var(--eigenius-grey-4);">${esc(p.subtitle)}</div>
        </div>
        <svg viewBox="0 0 ${W} ${H}" style="width:100%;height:auto;overflow:visible;">
          <line x1="${padL}" y1="${padT + ph}" x2="${W - padR}" y2="${padT + ph}" stroke="#3A4257" />
          <line x1="${padL}" y1="${padT}" x2="${padL}" y2="${padT + ph}" stroke="#3A4257" />
          <text x="11" y="${padT + ph / 2}" text-anchor="middle" transform="rotate(-90 11 ${padT + ph / 2})" fill="#8A95A5" font-size="8.5">${esc(p.y_label)}</text>
          ${bars}
        </svg>
      `;
    }

    // Default: `grouped_strip`
    const groups: any[] = p.groups || [];
    const allVals: number[] = groups.flatMap((g) => g.points.map((pt: any) => pt.val));
    const yMin = Math.min(0, ...allVals) * 1.08;
    const yMax = Math.max(1.0, ...allVals) * 1.1;
    const sy = (v: number) => padT + ph - ((v - yMin) / (yMax - yMin || 1)) * ph;
    const gw = pw / Math.max(1, groups.length);

    const colsSvg = groups
      .map((g, giIdx) => {
        const cx = padL + gw * (giIdx + 0.5);
        const col = PLOT_SERIES_HEX[g.color] || "#2E9D5D";
        const vals = g.points.map((pt: any) => pt.val);
        const avg = vals.length ? vals.reduce((a: number, b: number) => a + b, 0) / vals.length : 0;
        const lo = vals.length ? Math.min(...vals) : 0;
        const hi = vals.length ? Math.max(...vals) : 0;
        const ptsSvg = g.points
          .map((pt: any, pi: number) => {
            const jit = ((pi % 5) - 2) * 3.4;
            return `<circle cx="${(cx + jit).toFixed(1)}" cy="${sy(pt.val).toFixed(1)}" r="2.8" fill="${col}" opacity="0.85" class="er-svg-pt" data-tip="${esc(`${pt.name} (${pt.sub}) · ${pt.val}`)}" style="cursor:pointer;" />`;
          })
          .join("");
        return `
          <line x1="${cx}" y1="${sy(lo)}" x2="${cx}" y2="${sy(hi)}" stroke="${col}" stroke-width="1.3" opacity="0.55" />
          <line x1="${cx - 13}" y1="${sy(avg)}" x2="${cx + 13}" y2="${sy(avg)}" stroke="#FFFFFF" stroke-width="2" />
          ${ptsSvg}
          <text x="${cx}" y="${padT + ph + 13}" text-anchor="middle" fill="#CBD5E1" font-size="7.8" font-family="monospace">${esc(g.label)}</text>
        `;
      })
      .join("");

    return `
      <div style="margin-bottom:0.35rem;">
        <div style="font-size:0.74rem;font-weight:700;color:#F8FAFC;">${esc(p.title)}</div>
        <div style="font-size:0.67rem;color:var(--eigenius-grey-4);">${esc(p.subtitle)}</div>
      </div>
      <svg viewBox="0 0 ${W} ${H}" style="width:100%;height:auto;overflow:visible;">
        <line x1="${padL}" y1="${padT + ph}" x2="${W - padR}" y2="${padT + ph}" stroke="#3A4257" />
        <line x1="${padL}" y1="${padT}" x2="${padL}" y2="${padT + ph}" stroke="#3A4257" />
        ${typeof p.threshold === "number" ? `<line x1="${padL}" y1="${sy(p.threshold)}" x2="${W - padR}" y2="${sy(p.threshold)}" stroke="#F59E0B" stroke-dasharray="3 3" opacity="0.75" />` : ""}
        <text x="11" y="${padT + ph / 2}" text-anchor="middle" transform="rotate(-90 11 ${padT + ph / 2})" fill="#8A95A5" font-size="8.5">${esc(p.y_label)}</text>
        ${colsSvg}
      </svg>
    `;
  }

  // Delegate SVG plot point tooltips and interactive [?] / lexicon popovers across the entire app
  let helpPopTimer: number | undefined;
  function cancelHideHelpPop(): void {
    if (helpPopTimer !== undefined) {
      window.clearTimeout(helpPopTimer);
      helpPopTimer = undefined;
    }
  }
  function hideHelpPopNow(): void {
    cancelHideHelpPop();
    const pop = document.getElementById("er-help-pop");
    if (pop) pop.style.display = "none";
  }
  function scheduleHideHelpPop(): void {
    cancelHideHelpPop();
    helpPopTimer = window.setTimeout(() => {
      const pop = document.getElementById("er-help-pop");
      if (pop) pop.style.display = "none";
    }, 180);
  }

  function showHelpPopForButton(btn: HTMLElement): void {
    const hk = btn.dataset.cardHelp || "";
    const ck = btn.dataset.cardKey || "";
    if (ck && state.openHelpCards.has(ck)) return;
    const help = CARD_HELP[hk];
    if (!help) return;
    cancelHideHelpPop();
    const pop = document.getElementById("er-help-pop")!;
    pop.innerHTML = `<div class="er-help-pop-title">${esc(help.title)}</div><div>${esc(help.body)}</div>`;
    positionPopoverNear(pop, btn);
  }

  function positionPopoverNear(pop: HTMLElement, anchor: HTMLElement): void {
    pop.style.display = "block";
    const br = anchor.getBoundingClientRect();
    const pr = pop.getBoundingClientRect();
    let left = br.left + br.width / 2 - pr.width / 2;
    if (left < 12) left = 12;
    if (left + pr.width > window.innerWidth - 12) left = window.innerWidth - pr.width - 12;
    let top = br.bottom + 5;
    if (top + pr.height > window.innerHeight - 12) {
      top = Math.max(12, br.top - pr.height - 5);
    }
    pop.style.left = `${left}px`;
    pop.style.top = `${top}px`;
  }

  function showLexPopForToken(el: HTMLElement): void {
    const tok = el.dataset.lexTok || "";
    const lex = bundle.lexicon?.[tok];
    if (!lex) return;
    cancelHideHelpPop();
    const pop = document.getElementById("er-help-pop")!;
    const primaryLink = lex.url
      ? `<a class="er-lex-link" href="${esc(lex.url)}" target="_blank" rel="noopener noreferrer">${esc(lex.url_label || lex.source)} ↗</a>`
      : "";
    const altLink = lex.alt_url
      ? `<a class="er-lex-link" href="${esc(lex.alt_url)}" target="_blank" rel="noopener noreferrer">${esc(lex.alt_label || "External")} ↗</a>`
      : "";
    const linksRow =
      primaryLink || altLink
        ? `<div class="er-lex-links" style="margin-top:0.45rem;padding-top:0.38rem;border-top:1px solid var(--eigenius-navy-5);">${primaryLink}${altLink}</div>`
        : "";
    pop.innerHTML = `
      <div class="er-help-pop-title">${esc(lex.source)} · ${esc(lex.code)} <span style="opacity:0.75;text-transform:none;letter-spacing:0;">(${esc(lex.pos)})</span></div>
      <div style="font-weight:700;color:#FFFFFF;margin-bottom:0.2rem;">${esc(lex.label)}</div>
      <div style="color:var(--eigenius-grey-3);">${esc(lex.gloss)}</div>
      ${linksRow}
    `;
    positionPopoverNear(pop, el);
  }

  function flashElement(el: HTMLElement | null | undefined): void {
    if (!el) return;
    el.classList.remove("er-flash-target");
    void el.offsetWidth;
    el.classList.add("er-flash-target");
  }

  function splitTopArrow(src: string): string[] {
    const out: string[] = [];
    let depth = 0;
    let inStr = false;
    let start = 0;
    for (let i = 0; i < src.length; i++) {
      const ch = src[i];
      if (inStr) {
        if (ch === "\\" && i + 1 < src.length) i++;
        else if (ch === '"') inStr = false;
      } else if (ch === '"') {
        inStr = true;
      } else if (ch === "(") {
        depth++;
      } else if (ch === ")") {
        depth--;
      } else if (depth === 0 && src.startsWith("->", i)) {
        out.push(src.slice(start, i).trim());
        i += 1;
        start = i + 1;
      }
    }
    out.push(src.slice(start).trim());
    return out;
  }

  function evaluateEslTarget(tgt: EslTargetMeta | undefined): {
    broken: boolean;
    standing: number;
    total: number;
    status: StatusKey;
  } {
    if (!tgt) return { broken: false, standing: 1, total: 1, status: "observed_declared" };
    if (tgt.alts.length === 0) return { broken: false, standing: 1, total: 1, status: tgt.warrant };
    const standingIndices: number[] = [];
    tgt.alts.forEach((alt, idx) => {
      if (alt.every((sw) => !state.disabledWarrants.has(sw))) standingIndices.push(idx);
    });
    if (standingIndices.length === 0) {
      return { broken: true, standing: 0, total: tgt.alts.length, status: "unsupported" };
    }
    const activeGrounds = standingIndices.flatMap((idx) => tgt.alt_grounds?.[idx] ?? []);
    const status = activeGrounds.length ? groundComboKey(activeGrounds) : tgt.warrant;
    return { broken: false, standing: standingIndices.length, total: tgt.alts.length, status };
  }

  function isSampleSetBroken(ssCurie: string): boolean {
    if (state.disabledWarrants.has(ssCurie)) return true;
    const targets = bundle.esl_targets;
    if (!targets) return false;
    for (const t of Object.values(targets)) {
      if (t.kind === "applied" && t.samplesets.includes(ssCurie) && t.alts[0]) {
        const lineageLeaves = t.alts[0].filter((sw) => sw !== t.switch_id);
        if (lineageLeaves.some((sw) => state.disabledWarrants.has(sw))) return true;
      }
    }
    return false;
  }

  function showEslPopForToken(el: HTMLElement): void {
    const kind = el.dataset.eslKind || "";
    const target = el.dataset.eslTarget || "";
    if (!kind || !target) return;
    cancelHideHelpPop();
    const pop = document.getElementById("er-help-pop")!;
    const linksWrap = (inner: string) =>
      inner
        ? `<div class="er-lex-links" style="margin-top:0.45rem;padding-top:0.38rem;border-top:1px solid var(--eigenius-navy-5);">${inner}</div>`
        : "";

    if (kind === "claim") {
      const ord = Number(target);
      const c = claimByOrd.get(ord);
      const cu = unitByOrd.get(ord);
      if (!c) return;
      const cf = evaluateCounterfactuals();
      const cSt = cf.claimStatus[c.ord] || c.combo;
      const cBasis = cSt === "declared" && c.basis ? ` · ${c.basis}` : "";
      const semPreview = c.sem
        ? `<div style="font-family:var(--er-mono);font-size:0.68rem;color:#CBD5E1;background:var(--eigenius-navy-1);padding:0.32rem 0.45rem;border-radius:0.3rem;margin-top:0.3rem;overflow-wrap:anywhere;">${esc(c.sem.length > 160 ? c.sem.slice(0, 157) + "…" : c.sem)}</div>`
        : "";
      const btns = [
        c.sem
          ? `<button class="er-lex-link" data-jump-claim-mode="eigentt" data-claim-ord="${c.ord}" type="button">Open in EigenTT →</button>`
          : "",
        `<button class="er-lex-link" data-jump-claim-mode="cnl" data-claim-ord="${c.ord}" type="button">CNL &amp; Gloss →</button>`,
      ]
        .filter(Boolean)
        .join("");
      pop.innerHTML = `
        <div class="er-help-pop-title">Prose Claim · ${esc(c.curie || `wrn_prose:cut_${c.ord}`)} <span style="color:${STATUS_HEX[cSt]};text-transform:none;letter-spacing:0;">(${esc(STATUS_LABEL[cSt] + cBasis)})</span></div>
        <div style="font-size:0.68rem;color:var(--eigenius-grey-4);margin-bottom:0.2rem;">CNL #${c.ord}${cu ? ` · ${esc(cu.loc)}` : ""}</div>
        <div style="font-weight:600;color:#FFFFFF;margin-bottom:0.2rem;">“${esc(c.cnl)}”</div>
        ${c.gloss ? `<div style="color:var(--eigenius-grey-3);"><strong>Gloss:</strong> ${esc(c.gloss)}</div>` : ""}
        ${semPreview}
        ${linksWrap(btns)}
      `;
      positionPopoverNear(pop, el);
      return;
    }

    if (kind === "result") {
      const tgt = bundle.esl_targets?.[target];
      if (!tgt) return;
      const st = evaluateEslTarget(tgt);
      const effWar = st.status;
      const tNode = tgt.node_id ? nodesById.get(tgt.node_id) : undefined;
      const shortProp = tgt.prop.replace(/urn:eigenius:pub:wrn:/g, "wrn:");

      if (tgt.kind === "conclusion") {
        const subNote = tNode
          ? `${tNode.code} · ${tNode.title}${tgt.exact_node === false ? " (sub-arm)" : ""}`
          : tgt.curie;
        const btns = [
          tNode
            ? `<button class="er-lex-link" data-open-dag="${esc(tNode.id)}" type="button">Argument Map (${esc(tNode.code)}) →</button>`
            : "",
          tNode
            ? `<button class="er-lex-link" data-open-data="${esc(tNode.id)}" type="button">Data &amp; SAPs →</button>`
            : "",
          tgt.samplesets.length === 1
            ? `<button class="er-lex-link" data-open-sampleset="${esc(tgt.samplesets[0])}" type="button">SampleSet →</button>`
            : "",
        ]
          .filter(Boolean)
          .join("");
        const verHtml = (tgt.verified_theorems ?? [])
          .map(
            (vt) =>
              `<div style="font-size:0.68rem;color:#A7F3D0;background:rgba(46,157,93,0.14);border:1px solid rgba(46,157,93,0.38);padding:0.25rem 0.42rem;border-radius:0.28rem;margin-bottom:0.22rem;">🔒 <code>${esc(vt.curie)}</code>${vt.desc ? ` — ${esc(vt.desc)}` : ""}</div>`,
          )
          .join("");
        pop.innerHTML = `
          <div class="er-help-pop-title">Chain Conclusion · ${esc(tgt.curie)} <span style="color:${STATUS_HEX[effWar]};">(${esc(STATUS_LABEL[effWar])})</span></div>
          <div style="font-weight:700;color:#FFFFFF;margin-bottom:0.22rem;">${esc(subNote)}</div>
          <div style="font-family:var(--er-mono);font-size:0.68rem;color:#E2E8F0;background:var(--eigenius-navy-1);padding:0.32rem 0.45rem;border-radius:0.3rem;margin-bottom:0.26rem;overflow-wrap:anywhere;">${esc(shortProp)}</div>
          ${verHtml}
          <div style="font-size:0.7rem;color:${st.broken ? "#FDA4AF" : "#6EE7B7"};font-family:var(--er-mono);">${tgt.alts.every((a) => a.length === 0) ? "Machine-checked formal proof (0 revocable assumptions)" : `${st.standing}/${st.total} alternative${st.total === 1 ? "" : "s"} stand`}</div>
          ${linksWrap(btns)}
        `;
        positionPopoverNear(pop, el);
        return;
      }

      if (tgt.kind === "observed") {
        const swOff = tgt.switch_id ? state.disabledWarrants.has(tgt.switch_id) : false;
        const disp = tgt.short_label || tgt.curie;
        const nodeLabel = tNode
          ? `${tNode.code} · ${tNode.title}${tgt.exact_node === false ? " (uses pinned file)" : ""}`
          : "";
        const btns = [
          tNode
            ? `<button class="er-lex-link" data-open-dag="${esc(tNode.id)}" type="button">Argument Map (${esc(tNode.code)}) →</button>`
            : "",
          tgt.file_sha256
            ? `<button class="er-lex-link" data-open-file="${esc(tgt.file_sha256)}" type="button">Pinned Files →</button>`
            : "",
          tgt.switch_id
            ? `<button class="er-lex-link" data-toggle-warrant="${esc(tgt.switch_id)}" type="button">${swOff ? "Turn Switch ON" : "Turn Switch OFF"}</button>`
            : "",
        ]
          .filter(Boolean)
          .join("");
        pop.innerHTML = `
          <div class="er-help-pop-title">Pinned Dataset Observation · ${esc(disp)} <span style="color:${STATUS_HEX[effWar]};">(${st.broken ? (swOff ? "Switch OFF" : "Source OFF") : esc(STATUS_LABEL[effWar])})</span></div>
          ${nodeLabel ? `<div style="font-weight:700;color:#FFFFFF;margin-bottom:0.18rem;">${esc(nodeLabel)}</div>` : ""}
          ${tgt.file_path ? `<div style="font-family:var(--er-mono);font-size:0.7rem;color:#7DD3FC;margin-bottom:0.2rem;">Slice: <code>${esc(tgt.file_path)}</code>${tgt.file_sha256 ? ` · sha256:${esc(tgt.file_sha256.slice(0, 14))}…` : ""}</div>` : ""}
          ${tgt.desc ? `<div style="color:var(--eigenius-grey-3);margin-bottom:0.2rem;">${esc(tgt.desc)}</div>` : ""}
          <div style="font-size:0.68rem;color:#6EE7B7;font-family:var(--er-mono);">Byte-verified against pinned slice (extract_samplesets.py --check)</div>
          ${linksWrap(btns)}
        `;
        positionPopoverNear(pop, el);
        return;
      }

      // `applied` plan or wrapped-R program declaration
      const swOff = tgt.switch_id ? state.disabledWarrants.has(tgt.switch_id) : false;
      const kindTitle = tgt.samplesets.length ? "Statistical Plan Warrant" : "Wrapped-R Program Warrant";
      const btns = [
        tgt.samplesets[0]
          ? `<button class="er-lex-link" data-open-sampleset="${esc(tgt.samplesets[0])}" type="button">SampleSet (${esc(tgt.samplesets[0])}) →</button>`
          : "",
        tNode
          ? `<button class="er-lex-link" data-open-dag="${esc(tNode.id)}" type="button">Argument Map (${esc(tNode.code)}) →</button>`
          : "",
        !tgt.samplesets.length && tNode
          ? `<button class="er-lex-link" data-open-data="${esc(tNode.id)}" type="button">Data &amp; Plot →</button>`
          : "",
        tgt.switch_id
          ? `<button class="er-lex-link" data-toggle-warrant="${esc(tgt.switch_id)}" type="button">${swOff ? "Turn Switch ON" : "Turn Switch OFF"}</button>`
          : "",
      ]
        .filter(Boolean)
        .join("");
      pop.innerHTML = `
        <div class="er-help-pop-title">${kindTitle} · ${esc(tgt.curie)} <span style="color:${STATUS_HEX[effWar]};">(${st.broken ? (swOff ? "Switch OFF" : "Input OFF") : esc(STATUS_LABEL[effWar])})</span></div>
        ${tNode ? `<div style="font-weight:700;color:#FFFFFF;margin-bottom:0.18rem;">${esc(tNode.code)} · ${esc(tNode.title)}</div>` : ""}
        <div style="font-family:var(--er-mono);font-size:0.68rem;color:#E2E8F0;background:var(--eigenius-navy-1);padding:0.3rem 0.45rem;border-radius:0.3rem;margin-bottom:0.25rem;overflow-wrap:anywhere;">${esc(shortProp)}</div>
        ${tgt.desc ? `<div style="color:var(--eigenius-grey-3);">${esc(tgt.desc)}</div>` : ""}
        ${linksWrap(btns)}
      `;
      positionPopoverNear(pop, el);
      return;
    }

    if (kind === "sampleset") {
      const ss = bundle.samplesets[target];
      if (!ss) return;
      const isOff = state.disabledWarrants.has(ss.curie);
      const broken = isSampleSetBroken(ss.curie);
      const statsLine =
        ss.n_a !== undefined
          ? `Group A (n=${ss.n_a}, mean=${ss.mean_a}) vs. Group B (n=${ss.n_b}, mean=${ss.mean_b})`
          : `Paired observations: n = ${ss.n_total}`;
      const btns = [
        `<button class="er-lex-link" data-open-sampleset="${esc(ss.curie)}" type="button">Open SampleSet →</button>`,
        ss.curie in bundle.warrants
          ? `<button class="er-lex-link" data-toggle-warrant="${esc(ss.curie)}" type="button">${isOff ? "Turn Switch ON" : "Turn Switch OFF"}</button>`
          : "",
      ]
        .filter(Boolean)
        .join("");
      pop.innerHTML = `
        <div class="er-help-pop-title">In-Kernel SampleSet · ${esc(ss.curie)} <span style="opacity:0.8;text-transform:none;letter-spacing:0;">(stats:${esc(ss.kind)}${broken ? " · OFF" : ""})</span></div>
        <div style="font-family:var(--er-mono);font-size:0.71rem;font-weight:700;color:#6EE7B7;margin-bottom:0.2rem;">${esc(statsLine)}</div>
        <div style="color:var(--eigenius-grey-3);font-size:0.71rem;">Slice: <code>${esc(ss.slice)}</code> · sha256:${esc(ss.sha256.slice(0, 14))}…</div>
        ${linksWrap(btns)}
      `;
      positionPopoverNear(pop, el);
      return;
    }

    if (kind === "lit") {
      const refLbl = el.dataset.refLabel || "";
      const tgt = bundle.esl_targets?.[target];
      const bib = bibByLabel.get(refLbl || tgt?.ref_label || "");
      const swOff = tgt?.switch_id ? state.disabledWarrants.has(tgt.switch_id) : false;
      const tNode = tgt?.node_id ? nodesById.get(tgt.node_id) : undefined;
      const citoRole = ((bib?.citation_type as string) || "reference:cites").replace("reference:", "").replace(/_/g, " ");
      const btns = [
        bib ? `<button class="er-lex-link" data-jump-bib="${esc(bib.rid)}" type="button">Ref [${esc(String(bib.label))}] in Paper ↓</button>` : "",
        tNode ? `<button class="er-lex-link" data-open-dag="${esc(tNode.id)}" type="button">Argument Map (${esc(tNode.code)}) →</button>` : "",
        bib?.pmid ? `<a class="er-lex-link" href="https://pubmed.ncbi.nlm.nih.gov/${esc(bib.pmid)}/" target="_blank" rel="noopener noreferrer">PMID:${esc(bib.pmid)} ↗</a>` : "",
        bib?.doi ? `<a class="er-lex-link" href="https://doi.org/${esc(bib.doi)}" target="_blank" rel="noopener noreferrer">DOI ↗</a>` : "",
        tgt?.switch_id
          ? `<button class="er-lex-link" data-toggle-warrant="${esc(tgt.switch_id)}" type="button">${swOff ? "Turn Switch ON" : "Turn Switch OFF"}</button>`
          : "",
      ]
        .filter(Boolean)
        .join("");
      pop.innerHTML = `
        <div class="er-help-pop-title">CiTO Literature Warrant [${esc(refLbl || tgt?.ref_label || "?")}] · ${esc(target)}</div>
        ${bib ? `<div style="font-weight:700;color:#FFFFFF;margin-bottom:0.18rem;">${esc(bib.creator)} (${esc(String(bib.issued_year || ""))}) <span style="font-weight:400;color:var(--eigenius-grey-4);">· ${esc(citoRole)}</span></div><div style="color:var(--eigenius-grey-3);margin-bottom:0.25rem;"><em>${esc(bib.title)}</em></div>` : ""}
        ${tgt?.prop ? `<div style="font-family:var(--er-mono);font-size:0.68rem;color:#D8B4FE;background:var(--eigenius-navy-1);padding:0.28rem 0.45rem;border-radius:0.3rem;overflow-wrap:anywhere;">${esc(tgt.prop)}</div>` : ""}
        ${linksWrap(btns)}
      `;
      positionPopoverNear(pop, el);
      return;
    }

    if (kind === "unit") {
      const tu = unitsById.get(target);
      if (!tu) return;
      pop.innerHTML = `
        <div class="er-help-pop-title">Manuscript Discourse Unit · ${esc(tu.id)} <span style="opacity:0.75;text-transform:none;letter-spacing:0;">(${esc(tu.loc)})</span></div>
        <div style="font-size:0.7rem;color:#D8B4FE;margin-bottom:0.2rem;">Declared by <code>wdoc:authors</code> (Chan et al., Nature 2019)</div>
        <div style="color:var(--eigenius-grey-2);font-family:var(--er-serif);">“${esc(tu.prose.length > 200 ? tu.prose.slice(0, 197) + "…" : tu.prose)}”</div>
        ${linksWrap(`<button class="er-lex-link" data-jump-unit="${esc(tu.id)}" type="button">Highlight in Manuscript ←</button>`)}
      `;
      positionPopoverNear(pop, el);
      return;
    }

    if (kind === "exempt") {
      const u = unitsById.get(state.selectedUnitId);
      const reason = u?.exemption?.reason || "D103 §7.2 non-empirical governance / availability exemption.";
      pop.innerHTML = `
        <div class="er-help-pop-title">D103 §7.2 Exemption Record · ${esc(target)}</div>
        <div style="color:var(--eigenius-grey-3);">${esc(reason)}</div>
      `;
      positionPopoverNear(pop, el);
      return;
    }

    if (kind === "bridge" || kind === "concl_self") {
      const ord = Number(el.dataset.claimOrd || "0");
      const c = claimByOrd.get(ord);
      const cu = unitByOrd.get(ord);
      const depNodeId = cu?.depends?.[0];
      const dNode = depNodeId ? nodesById.get(depNodeId) : undefined;
      const roleDesc =
        kind === "concl_self"
          ? "Kernel-checked justification:Conclusion proving Grounds(P_claim) in eigentt:logic_kernel."
          : c?.ground === "authors"
            ? "Encoder reading bridge (wdoc:encoding_agent) translating the authors' statement into its parsed EigenTT proposition."
            : c?.ground === "citation"
              ? `Encoder citation bridge aligning imported literature warrant [${c.ref}] with this sentence's proposition.`
              : c?.readouts?.length && c.readouts.every((r) => r.results.every((x) => x.kind === "observed"))
                ? "Encoder readout bridge aligning the SHA-256-pinned dataset observation with this sentence's proposition (verified against pinned slice bytes by extract_samplesets.py --check)."
                : "Encoder readout bridge aligning the upstream recomputed chain premise(s) with this sentence's proposition.";
      const btns = [
        c?.sem
          ? `<button class="er-lex-link" data-jump-claim-mode="eigentt" data-claim-ord="${ord}" type="button">EigenTT (#${ord}) →</button>`
          : "",
        dNode
          ? `<button class="er-lex-link" data-open-dag="${esc(dNode.id)}" type="button">Argument Map (${esc(dNode.code)}) →</button>`
          : "",
      ]
        .filter(Boolean)
        .join("");
      pop.innerHTML = `
        <div class="er-help-pop-title">${kind === "concl_self" ? "Prose Claim Conclusion" : "Encoder Bridge Declaration"} · ${esc(target)}</div>
        <div style="color:var(--eigenius-grey-3);">${esc(roleDesc)}</div>
        ${linksWrap(btns)}
      `;
      positionPopoverNear(pop, el);
    }
  }

  root.addEventListener("mouseover", (ev) => {
    const target = ev.target as HTMLElement;
    if (target.closest?.("#er-help-pop")) {
      cancelHideHelpPop();
      return;
    }
    const eslEl = target.closest?.("[data-esl-kind]") as HTMLElement | null;
    if (eslEl) {
      showEslPopForToken(eslEl);
      return;
    }
    const lexEl = target.closest?.("[data-lex-tok]") as HTMLElement | null;
    if (lexEl) {
      showLexPopForToken(lexEl);
      return;
    }
    const hBtn = target.closest?.("[data-card-help]") as HTMLElement | null;
    if (hBtn) {
      showHelpPopForButton(hBtn);
      return;
    }
    const pt = target.closest?.(".er-svg-pt") as HTMLElement | null;
    if (pt?.dataset.tip) {
      const tip = document.getElementById("er-plot-tip")!;
      tip.textContent = pt.dataset.tip;
      positionFloating(tip, (ev as MouseEvent).clientX, (ev as MouseEvent).clientY, -32);
    }
  });
  root.addEventListener("mousemove", (ev) => {
    const tip = document.getElementById("er-plot-tip")!;
    if (tip.style.display !== "none" && (ev.target as HTMLElement).closest?.(".er-svg-pt")) {
      positionFloating(tip, (ev as MouseEvent).clientX, (ev as MouseEvent).clientY, -32);
    }
  });
  root.addEventListener("mouseout", (ev) => {
    const target = ev.target as HTMLElement;
    const popZone = target.closest?.("[data-card-help], [data-lex-tok], [data-esl-kind], #er-help-pop") as HTMLElement | null;
    if (popZone) {
      const rel = (ev as MouseEvent).relatedTarget as HTMLElement | null;
      if (rel && (popZone.contains(rel) || rel.closest?.("#er-help-pop") || rel.closest?.("[data-lex-tok], [data-esl-kind], [data-card-help]"))) {
        cancelHideHelpPop();
      } else {
        scheduleHideHelpPop();
      }
    }
    if (target.closest?.(".er-svg-pt")) {
      document.getElementById("er-plot-tip")!.style.display = "none";
    }
  });
  root.addEventListener("focusin", (ev) => {
    const eslEl = (ev.target as HTMLElement).closest?.("[data-esl-kind]") as HTMLElement | null;
    if (eslEl) {
      showEslPopForToken(eslEl);
      return;
    }
    const lexEl = (ev.target as HTMLElement).closest?.("[data-lex-tok]") as HTMLElement | null;
    if (lexEl) {
      showLexPopForToken(lexEl);
      return;
    }
    const hBtn = (ev.target as HTMLElement).closest?.("[data-card-help]") as HTMLElement | null;
    if (hBtn) showHelpPopForButton(hBtn);
  });
  root.addEventListener("focusout", (ev) => {
    const rel = (ev as FocusEvent).relatedTarget as HTMLElement | null;
    if ((ev.target as HTMLElement).closest?.("[data-card-help], [data-lex-tok], [data-esl-kind], #er-help-pop")) {
      if (!rel || !rel.closest?.("#er-help-pop")) {
        scheduleHideHelpPop();
      }
    }
  });
  document.getElementById("er-insp-body")?.addEventListener("scroll", () => {
    hideHelpPopNow();
  });

  // ── Render Shared Right Inspector (Tabs 1 & 2) ──────────────────────────
  function renderInspector(): void {
    const cf = evaluateCounterfactuals();
    const u = unitsById.get(state.selectedUnitId) || bundle.units[0];
    const activeNodeId =
      state.tab === "dag"
        ? state.selectedNodeId
        : u.depends[0] || "";
    // In the Publication tab the inspector shows a thread only if the sentence rests on it.
    const node = nodesById.get(activeNodeId);
    const topicNode = state.tab === "pub" && !node && u.threads[0] ? nodesById.get(u.threads[0]) : undefined;

    const effWarrant: StatusKey =
      state.tab === "dag" && node
        ? cf.nodeStatus[node.id]
        : cf.unitStatus[u.id];
    const effBasis = state.tab === "pub" ? cf.unitBasis[u.id] : null;

    document.getElementById("er-insp-id")!.textContent =
      state.tab === "dag" && node
        ? `${node.code} · ${node.title}`
        : `${u.id}${node ? ` (${node.code})` : topicNode ? ` (${topicNode.code})` : ""}`;
    const badge = document.getElementById("er-insp-badge")!;
    badge.className = `er-badge er-badge-${effWarrant}`;
    const basisLabel = state.tab === "pub" && effWarrant === "declared" && effBasis ? ` · ${effBasis}` : "";
    badge.innerHTML = `<span class="er-dot er-dot-${effWarrant}"></span>${esc(STATUS_LABEL[effWarrant] + basisLabel)}`;
    document.getElementById("er-insp-loc")!.textContent =
      state.tab === "dag" && node ? `${node.unit_count} related sentences` : u.loc;

    // Breadcrumbs
    const bc = document.getElementById("er-breadcrumbs")!;
    bc.innerHTML = state.breadcrumbs
      .map((bUid, i) => {
        const bu = unitsById.get(bUid);
        const label = bu ? bu.loc.replace(/^#/, "") : bUid;
        return `${i > 0 ? `<span style="opacity:0.4;">›</span>` : ""}<button class="er-crumb ${bUid === state.selectedUnitId ? "is-current" : ""}" data-jump-unit="${esc(bUid)}" type="button">${esc(label)}</button>`;
      })
      .join("");

    let bodyHtml = "";

    const resolveHelpKey = (cardKey: string) => (cardKey.startsWith("comp_") ? "comp" : cardKey);
    const renderCardToggle = (cardKey: string, titleHtml: string, titleStyle = "") => {
      const collapsed = state.collapsedCards.has(cardKey);
      const helpKey = resolveHelpKey(cardKey);
      const helpOpen = state.openHelpCards.has(cardKey);
      return `<div class="er-card-title-group">
        <button class="er-card-toggle" data-toggle-card="${esc(cardKey)}" type="button" aria-expanded="${!collapsed}">
          <span class="er-card-chev">▾</span>
          <span class="er-card-title" ${titleStyle ? `style="${titleStyle}"` : ""}>${titleHtml}</span>
        </button>
        <button class="er-help-btn ${helpOpen ? "is-active" : ""}" data-card-help="${esc(helpKey)}" data-card-key="${esc(cardKey)}" type="button" aria-label="Explain this inspector box" aria-expanded="${helpOpen}">?</button>
      </div>`;
    };
    const renderCardHelpBanner = (cardKey: string) => {
      if (!state.openHelpCards.has(cardKey)) return "";
      const help = CARD_HELP[resolveHelpKey(cardKey)];
      if (!help) return "";
      return `<div class="er-card-help-banner"><strong style="color:#FFFFFF;">${esc(help.title)}:</strong> ${esc(help.body)}</div>`;
    };
    const cardCls = (cardKey: string, extra = "") =>
      `er-card ${extra} ${state.collapsedCards.has(cardKey) ? "is-collapsed" : ""} ${state.openHelpCards.has(cardKey) ? "has-help-open" : ""}`
        .replace(/\s+/g, " ")
        .trim();

    // 1. Audit Discrepancy Card (if active unit or node carries F1/F3/F4/F7/F14b)
    const discId = state.tab === "dag" ? node?.discrepancy_id : u.disc || node?.discrepancy_id;
    const disc = discId ? discById.get(discId) : undefined;
    if (disc) {
      bodyHtml += `
        <div class="${cardCls("disc", "er-card-disc")}">
          <div class="er-card-head">
            ${renderCardToggle("disc", `${DISC_STATUS_STYLE[disc.status].icon} Recomputation Finding · ${esc(disc.code)}`, `color:${DISC_STATUS_STYLE[disc.status].color};`)}
            <span style="font-size:0.68rem;font-weight:700;color:${DISC_STATUS_STYLE[disc.status].color};">${esc(disc.severity)}</span>
          </div>
          ${renderCardHelpBanner("disc")}
          <div class="er-card-body">
            <div style="font-size:0.8rem;font-weight:700;color:#FFFFFF;">${esc(disc.title)}</div>
            <div class="er-diff-grid">
              <div class="er-diff-box">
                <div class="er-mini-label">Published Manuscript</div>
                <div>${esc(disc.published_prose)}</div>
              </div>
              <div class="er-diff-box is-recomputed">
                <div class="er-mini-label" style="color:#6EE7B7;">Eigenius Recomputed</div>
                <div>${esc(disc.recomputed_grounding)}</div>
              </div>
            </div>
          </div>
        </div>
      `;
    }

    // 2. D103 Compression Record / Exemption Record Card (in Tab 1)
    if (state.tab === "pub") {
      if (u.exemption) {
        bodyHtml += `
          <div class="${cardCls("exempt")}">
            <div class="er-card-head">
              ${renderCardToggle("exempt", "D103 §7.2 Certification Boundary · Exempt Unit")}
              <span style="font-family:var(--er-mono);font-size:0.68rem;color:#CBD5E1;">${esc(u.exemption.exemption_curie)}</span>
            </div>
            ${renderCardHelpBanner("exempt")}
            <div class="er-card-body" style="font-size:0.78rem;color:var(--eigenius-grey-3);">
              ${esc(u.exemption.reason)}
            </div>
          </div>
        `;
      }
      const compClaims = u.claims.filter((c) => Boolean(c.compression));
      for (const cc of compClaims) {
        const comp = cc.compression!;
        const compKey = `comp_${comp.record_curie}`;
        const renderOrdBtn = (curie: string, tag: string) => {
          const ord = Number(curie.split("_").pop());
          const targetU = unitByOrd.get(ord);
          return `<button class="er-node-pill" data-jump-unit="${esc(targetU?.id || "")}" type="button" title="${esc(targetU?.prose || curie)}">${esc(tag)} #${ord} (${esc(targetU?.loc || "")})</button>`;
        };
        bodyHtml += `
          <div class="${cardCls(compKey, "er-card-comp")}">
            <div class="er-card-head">
              ${renderCardToggle(compKey, "✓ D103 Non-Droppable Qualifier Compression Gate", "color:#6EE7B7;")}
              <span style="font-family:var(--er-mono);font-size:0.68rem;color:#6EE7B7;">${esc(comp.record_curie)}</span>
            </div>
            ${renderCardHelpBanner(compKey)}
            <div class="er-card-body">
              <div style="font-size:0.76rem;color:var(--eigenius-grey-3);">${esc(comp.description)}</div>
              <div>
                <div class="er-mini-label">Compresses Body Claims (${comp.compresses.length})</div>
                <div class="er-entity-row">${comp.compresses.map((c) => renderOrdBtn(c, "Body")).join("")}</div>
              </div>
              <div>
                <div class="er-mini-label" style="color:#6EE7B7;">Required &amp; Discharged Caveat Qualifiers (${comp.discharged_qualifiers.length}/${comp.required_qualifiers.length})</div>
                <div class="er-entity-row">${comp.required_qualifiers.map((q) => renderOrdBtn(q, "Qualifier")).join("")}</div>
              </div>
            </div>
          </div>
        `;
      }
    }

    // 3. Prose / CNL / EigenTT / ESL Formalization Card (in Tab 1)
    if (state.tab === "pub") {
      const allEnts = new Map<string, ResolvedEntity>();
      u.claims.forEach((c) => c.entities.forEach((e) => allEnts.set(e.entity_curie, e)));

      let formalContent = "";
      if (state.formalMode === "cnl") {
        formalContent = u.claims
          .map((c) => {
            const cSt = cf.claimStatus[c.ord] || c.combo;
            const cBasis = cSt === "declared" && c.basis ? ` · ${c.basis}` : "";
            return `
            <div class="er-cnl-item" id="er-claim-anchor-${c.ord}">
              <div style="display:flex;justify-content:space-between;align-items:center;gap:0.4rem;flex-wrap:wrap;margin-bottom:0.28rem;">
                <span style="font-family:var(--er-mono);font-size:0.68rem;font-weight:700;color:var(--eigenius-brand-bright);">${esc(c.curie || `cut_${c.ord}`)}</span>
                <span style="display:inline-flex;align-items:center;gap:0.4rem;flex-wrap:wrap;">
                  <span class="er-badge er-badge-${esc(cSt)}" style="font-size:0.59rem;padding:0.05rem 0.38rem;"><span class="er-dot er-dot-${esc(cSt)}"></span>${esc(STATUS_LABEL[cSt] + cBasis)}</span>
                  <span style="font-family:var(--er-mono);font-size:0.64rem;color:var(--eigenius-grey-4);">${esc(c.status)}</span>
                </span>
              </div>
              <div style="font-size:0.8rem;color:#F8FAFC;line-height:1.48;">“${esc(c.cnl)}”</div>
              ${c.gloss ? `<div style="font-size:0.72rem;color:var(--eigenius-grey-4);margin-top:0.28rem;line-height:1.45;"><strong>Gloss:</strong> ${esc(c.gloss)}</div>` : ""}
            </div>
          `;
          })
          .join("");
      } else if (state.formalMode === "eigentt") {
        const seenLex = new Map<string, LexiconEntry>();
        const highlightSem = (sem: string): string => {
          let out = "";
          let lastIdx = 0;
          LEXICON_TOKEN_RE.lastIndex = 0;
          let m: RegExpExecArray | null;
          while ((m = LEXICON_TOKEN_RE.exec(sem)) !== null) {
            out += esc(sem.slice(lastIdx, m.index));
            const tok = m[0];
            const lex = bundle.lexicon?.[tok];
            if (lex) {
              if (!seenLex.has(tok)) seenLex.set(tok, lex);
              if (lex.url) {
                out += `<a class="er-lex-tok is-${esc(lex.kind)}" href="${esc(lex.url)}" target="_blank" rel="noopener noreferrer" data-lex-tok="${esc(tok)}">${esc(tok)}</a>`;
              } else {
                out += `<span class="er-lex-tok is-${esc(lex.kind)}" tabindex="0" data-lex-tok="${esc(tok)}">${esc(tok)}</span>`;
              }
            } else {
              out += esc(tok);
            }
            lastIdx = m.index + tok.length;
          }
          out += esc(sem.slice(lastIdx));
          return out;
        };

        const semBlocksHtml = u.claims
          .map((c) => {
            const hdr = `<span class="er-code-comment">// CNL #${c.ord}: ${esc(c.cnl)}</span>`;
            const body = c.sem
              ? highlightSem(c.sem)
              : `<span class="er-code-comment">(OPEN D62/D47 cut item — hypothetical proof obligation)</span>`;
            const ftr = c.rank ? `\n<span class="er-code-comment">// ${esc(c.rank)}</span>` : "";
            return `<span id="er-claim-anchor-${c.ord}">${hdr}\n${body}${ftr}</span>`;
          })
          .join("\n\n");

        const srcShort: Record<string, string> = {
          umls: "UMLS",
          wn: "WordNet",
          hpo: "HPO",
          doc: "Doc / Entity",
        };
        const lexRowsHtml =
          seenLex.size > 0
            ? `<div>
                <div class="er-mini-label">Lexicon References (${seenLex.size} · hover inline IDs or open external records)</div>
                <div class="er-lex-list">
                  ${Array.from(seenLex.entries())
                    .map(([tok, lex]) => {
                      const primaryLink = lex.url
                        ? `<a class="er-lex-link" href="${esc(lex.url)}" target="_blank" rel="noopener noreferrer">${esc(lex.url_label || lex.source)} ↗</a>`
                        : "";
                      const altLink = lex.alt_url
                        ? `<a class="er-lex-link" href="${esc(lex.alt_url)}" target="_blank" rel="noopener noreferrer">${esc(lex.alt_label || "Alt")} ↗</a>`
                        : "";
                      return `
                        <div class="er-lex-item">
                          <div class="er-lex-top">
                            <div class="er-lex-ident">
                              <span class="er-lex-src is-${esc(lex.kind)}">${esc(srcShort[lex.kind] || lex.source)}</span>
                              <code style="font-family:var(--er-mono);font-size:0.7rem;color:#CBD5E1;">${esc(tok)}</code>
                              <strong style="font-size:0.77rem;color:#FFFFFF;">${esc(lex.label)}</strong>
                              <span style="font-size:0.68rem;color:var(--eigenius-grey-5);">(${esc(lex.pos)})</span>
                            </div>
                            ${primaryLink || altLink ? `<div class="er-lex-links">${primaryLink}${altLink}</div>` : ""}
                          </div>
                          <div class="er-lex-gloss">${esc(lex.gloss)}</div>
                        </div>
                      `;
                    })
                    .join("")}
                </div>
              </div>`
            : "";

        formalContent = `<pre class="er-code-box">${semBlocksHtml}</pre>${lexRowsHtml}`;
      } else {
        const eslClaimTok = (ord: number, label: string): string =>
          `<button class="er-esl-tok is-claim" data-esl-kind="claim" data-esl-target="${ord}" type="button">${esc(label)}</button>`;
        const eslUnitTok = (unitId: string, label = unitId): string =>
          `<button class="er-esl-tok is-declared" data-esl-kind="unit" data-esl-target="${esc(unitId)}" type="button">${esc(label)}</button>`;
        const eslExemptTok = (exCurie: string): string =>
          `<button class="er-esl-tok is-declared" data-esl-kind="exempt" data-esl-target="${esc(exCurie)}" type="button">${esc(exCurie)}</button>`;
        const eslBridgeTok = (bridgeCurie: string, ord: number, isRef = false): string =>
          `<button class="er-esl-tok is-bridge" data-esl-kind="bridge" data-esl-target="${esc(bridgeCurie)}" data-claim-ord="${ord}" ${isRef ? "" : `id="er-esl-decl-${esc(bridgeCurie)}"`} type="button">${esc(bridgeCurie)}</button>`;
        const eslConclSelfTok = (conclCurie: string, ord: number, broken: boolean): string =>
          `<button class="er-esl-tok is-bridge ${broken ? "is-broken" : ""}" data-esl-kind="concl_self" data-esl-target="${esc(conclCurie)}" data-claim-ord="${ord}" type="button">${esc(conclCurie)}</button>`;
        const eslSampleSetTok = (ssCurie: string): string => {
          const broken = isSampleSetBroken(ssCurie);
          return `<button class="er-esl-tok is-observed ${broken ? "is-broken" : ""}" data-esl-kind="sampleset" data-esl-target="${esc(ssCurie)}" type="button">${esc(ssCurie)}</button>`;
        };
        const eslLitTok = (litCurie: string, refLbl: string, label: string): string => {
          const tgt = bundle.esl_targets?.[litCurie];
          const st = evaluateEslTarget(tgt);
          return `<button class="er-esl-tok is-${esc(st.broken ? "declared" : st.status)} ${st.broken ? "is-broken" : ""}" data-esl-kind="lit" data-esl-target="${esc(litCurie)}" data-ref-label="${esc(refLbl)}" type="button">${esc(label)}</button>`;
        };
        const eslResultTok = (resCurie: string, label?: string): string => {
          const tgt = bundle.esl_targets?.[resCurie];
          const st = evaluateEslTarget(tgt);
          const war = st.broken ? tgt?.warrant || "observed_declared" : st.status;
          const disp = label ?? tgt?.short_label ?? resCurie;
          return `<button class="er-esl-tok is-${esc(war)} ${st.broken ? "is-broken" : ""}" data-esl-kind="result" data-esl-target="${esc(resCurie)}" type="button">${esc(disp)}</button>`;
        };
        const formatReadoutPremiseHtml = (r: {
          premise: string;
          results: { curie: string; whole: boolean; kind?: "conclusion" | "applied" | "observed" }[];
        }): string => {
          const parts = splitTopArrow(r.premise);
          const ssRe = /"urn:eigenius:pub:wrn:([A-Za-z0-9_]+_sampleset)"/g;
          const fileAssertRe = /^core:Asserts\("urn:eigenius:ingest:file:([0-9a-f]{64})"\)$/;
          return parts
            .map((part, idx) => {
              const res = r.results[idx];
              const fm = fileAssertRe.exec(part);
              if (fm && res) {
                return `core:Asserts("${eslResultTok(res.curie)}")`;
              }
              if (ssRe.test(part)) {
                ssRe.lastIndex = 0;
                let out = "";
                let last = 0;
                let m: RegExpExecArray | null;
                while ((m = ssRe.exec(part)) !== null) {
                  out += esc(part.slice(last, m.index)) + `"${eslSampleSetTok(`wrn:${m[1]}`)}"`;
                  last = m.index + m[0].length;
                }
                out += esc(part.slice(last));
                return out;
              }
              return res ? eslResultTok(res.curie, part) : esc(part);
            })
            .join(" -&gt; ");
        };

        const eslBlocksHtml = u.claims
          .map((c) => {
            if (!c.curie) {
              return `<span class="er-code-comment">// </span>${eslClaimTok(c.ord, `wrn_prose:cut_${c.ord}`)}<span class="er-code-comment"> — D62/D47 CutItem</span>`;
            }
            if (!c.concl) {
              const exPart = u.exemption?.exemption_curie
                ? eslExemptTok(u.exemption.exemption_curie)
                : `<span class="er-code-comment">align:ExemptionRecord</span>`;
              return `resource ${eslClaimTok(c.ord, c.curie)} : encoding:EncodedClaim {\n  encoding:from_unit = "${eslUnitTok(u.id)}";\n  <span class="er-code-comment">// Exempted via </span>${exPart}\n}`;
            }
            const pClaim = eslClaimTok(c.ord, `P_claim_${c.ord}`);
            if (c.ground === "authors") {
              const rdDecl = eslBridgeTok(c.reading || `wrn_bridge:reading_claim_${c.ord}`, c.ord, false);
              const rdRef = eslBridgeTok(c.reading || `wrn_bridge:reading_claim_${c.ord}`, c.ord, true);
              const uTok = eslUnitTok(u.id);
              const authorsTerm = `app(declared("${rdRef}", Asserts("${uTok}") -&gt; ${pClaim}),\n        declared("${uTok}", Asserts("${uTok}")))`;
              return `<span class="er-code-comment">// Stated by the authors; the encoder declares the reading.</span>\nresource ${rdDecl} : justification:Declaration {\n  prov:was_attributed_to = wdoc:encoding_agent;\n  eigentt:proposition = type_expr(\n    Asserts("${uTok}") -&gt; ${pClaim}\n  );\n}\nresource ${eslUnitTok(u.id, `${u.id}_trace`)} : prov:DeclarationTrace {\n  prov:was_attributed_to = wdoc:authors;\n}\nresource ${eslConclSelfTok(c.concl, c.ord, false)} : justification:Conclusion {\n  justification:grounds_judgement = holds(\n    eigentt:logic_kernel,\n    type_expr(${authorsTerm}),\n    type_expr(justification:Grounds(${pClaim}))\n  );\n}`;
            }
            if (c.ground === "citation") {
              const litCurie = c.lit_warrant || `wrnlit:lit_ref_${c.ref || ""}`;
              const refLbl = c.ref || "";
              const ctDecl = eslBridgeTok(c.citing || `wrn_bridge:citing_claim_${c.ord}`, c.ord, false);
              const ctRef = eslBridgeTok(c.citing || `wrn_bridge:citing_claim_${c.ord}`, c.ord, true);
              const litBroken = evaluateEslTarget(bundle.esl_targets?.[litCurie]).broken;
              const premTok = c.premise ? eslLitTok(litCurie, refLbl, c.premise) : "";
              return `<span class="er-code-comment">// Restates the claim imported from reference </span>${eslLitTok(litCurie, refLbl, `[${refLbl}]`)}<span class="er-code-comment">.</span>\nresource ${ctDecl} : justification:Declaration {\n  prov:was_attributed_to = wdoc:encoding_agent;\n  eigentt:proposition = type_expr(\n    (${premTok}) -&gt; ${pClaim}\n  );\n}\nresource ${eslConclSelfTok(c.concl, c.ord, litBroken)} : justification:Conclusion {\n  justification:grounds_judgement = holds(\n    eigentt:logic_kernel,\n    type_expr(app(declared("${ctRef}", ...), declared("${eslLitTok(litCurie, refLbl, litCurie)}", ...))),\n    type_expr(justification:Grounds(${pClaim}))\n  );\n}`;
            }
            const readouts = c.readouts ?? [];
            const claimBroken =
              readouts.length > 0 &&
              readouts.every((r) => r.results.some((x) => evaluateEslTarget(bundle.esl_targets?.[x.curie]).broken));
            const decls = readouts
              .map(
                (r) =>
                  `resource ${eslBridgeTok(r.curie, c.ord, false)} : justification:Declaration {\n  prov:was_attributed_to = wdoc:encoding_agent;\n  eigentt:proposition = type_expr(\n    ${formatReadoutPremiseHtml(r)} -&gt; ${pClaim}\n  );\n}`,
              )
              .join("\n");
            const terms = readouts.map((r) =>
              r.results.reduce(
                (acc, x) => {
                  const xTgt = bundle.esl_targets?.[x.curie];
                  const fn =
                    x.kind === "observed"
                      ? "observed"
                      : xTgt?.warrant === "verified"
                        ? "verified"
                        : x.whole
                          ? "grounds"
                          : "applied";
                  return `app(${acc}, ${fn}(${eslResultTok(x.curie)}))`;
                },
                `declared("${eslBridgeTok(r.curie, c.ord, true)}", ...)`,
              ),
            );
            const term = terms.slice(1).reduce((acc, t) => `sum_l(${acc},\n          ${t})`, terms[0] ?? "");
            const onlyObs = readouts.every((r) => r.results.every((x) => x.kind === "observed"));
            const onlyVer = readouts.every((r) =>
              r.results.every((x) => bundle.esl_targets?.[x.curie]?.warrant === "verified"),
            );
            const onlyVO = readouts.every((r) =>
              r.results.every((x) => bundle.esl_targets?.[x.curie]?.warrant === "verified_observed"),
            );
            const headerComment = onlyObs
              ? `// States a direct observation recorded in a SHA-256-pinned dataset on chain.\n// observed(F): recorded dataset F witnessed by prov:ObservationTrace (byte-checked by extract_samplesets.py --check).`
              : onlyVer
                ? `// States a mathematical identity established by a machine-checked formal proof in eigentt:logic_kernel.\n// verified(C): kernel-checked dependent proof judgement (0 revocable trust assumptions).`
                : onlyVO
                  ? `// States a cohort reduction verified by eigentt:reduce + eigentt:refl over a SHA-256-pinned observed cohort.\n// grounds(C): app(verified(thm), observed(cohort)) — V+O grounds.`
                  : `// States ${readouts.length > 1 ? `a result ${readouts.length} analyses each establish` : "results the chain establishes"}.\n// grounds(C): the grounds term of chain conclusion C, inlined with its alternatives.\n// applied(D): plan or program declaration D applied to its recorded inputs.`;
            return `<span class="er-code-comment">${headerComment}</span>\n${decls}\nresource ${eslConclSelfTok(c.concl, c.ord, claimBroken)} : justification:Conclusion {\n  justification:grounds_judgement = holds(\n    eigentt:logic_kernel,\n    type_expr(${term}),\n    type_expr(justification:Grounds(${pClaim}))\n  );\n}`;
          })
          .join("\n\n");
        formalContent = `<pre class="er-code-box">${eslBlocksHtml}</pre>`;
      }

      bodyHtml += `
        <div class="${cardCls("formal")}">
          <div class="er-card-head">
            ${renderCardToggle("formal", `Formalization (${u.claims.length} CNL Claim${u.claims.length === 1 ? "" : "s"})`)}
            <div class="er-seg-group">
              <button class="er-seg-btn ${state.formalMode === "cnl" ? "is-active" : ""}" data-fmode="cnl" type="button">CNL &amp; Gloss</button>
              <button class="er-seg-btn ${state.formalMode === "eigentt" ? "is-active" : ""}" data-fmode="eigentt" type="button">EigenTT</button>
              <button class="er-seg-btn ${state.formalMode === "esl" ? "is-active" : ""}" data-fmode="esl" type="button">ESL Bridge</button>
            </div>
          </div>
          ${renderCardHelpBanner("formal")}
          <div class="er-card-body">
            <div style="font-family:var(--er-serif);font-size:0.84rem;line-height:1.55;color:var(--eigenius-grey-2);padding:0.45rem 0.6rem;background:var(--eigenius-navy-1);border-left:3px solid ${STATUS_HEX[effWarrant]};border-radius:0.25rem;">
              ${esc(u.prose)}
            </div>
            ${formalContent}
            ${
              allEnts.size > 0
                ? `<div>
                    <div class="er-mini-label">Post-Parse Resolved Entities (align:DenotesEntity · D103 §6.1)</div>
                    <div class="er-entity-row">
                      ${Array.from(allEnts.values())
                        .map((e) => {
                          const fullEnt = bundle.entities[e.entity_curie];
                          const desc = fullEnt?.description || e.primary_class;
                          const dtok = (e.doc_token || "").replace(/^doc:/, "");
                          const lexEnt = bundle.lexicon?.[dtok];
                          const clsShort = e.primary_class.split(":")[1] || e.primary_class;
                          if (lexEnt?.url) {
                            return `<a class="er-ent-chip" href="${esc(lexEnt.url)}" target="_blank" rel="noopener noreferrer" title="${esc(`${e.doc_token} -> ${e.entity_curie}: ${desc} (Open in ${lexEnt.url_label || "external database"})`)}">${esc(e.short_name)} <span style="opacity:0.6;">(${esc(clsShort)})</span> ↗</a>`;
                          }
                          return `<span class="er-ent-chip" title="${esc(`${e.doc_token} -> ${e.entity_curie}: ${desc}`)}">${esc(e.short_name)} <span style="opacity:0.6;">(${esc(clsShort)})</span></span>`;
                        })
                        .join("")}
                    </div>
                  </div>`
                : ""
            }
          </div>
        </div>
      `;
    }

    // 3b. Cited Literature Reference Warrant(s) Card (exact per-sentence [N] citations, or node-level refs on non-plot DAG nodes)
    const citedRids: string[] = [];
    if (state.tab === "pub") {
      for (const xr of u.xrefs) {
        if (xr.ref_type === "bibr" && xr.rid && !citedRids.includes(xr.rid)) {
          citedRids.push(xr.rid);
        }
      }
    } else if (node && !node.plot_id) {
      for (const gu of node.units) {
        const fullU = unitsById.get(gu.unit_curie);
        if (!fullU) continue;
        for (const xr of fullU.xrefs) {
          if (xr.ref_type === "bibr" && xr.rid && !citedRids.includes(xr.rid)) {
            citedRids.push(xr.rid);
          }
        }
      }
      citedRids.sort((a, b) => Number(a.slice(1)) - Number(b.slice(1)));
    }
    const citedBibs = citedRids.map((rid) => bibByRid.get(rid)).filter(Boolean);

    if (citedBibs.length > 0) {
      const litHeader =
        citedBibs.length === 1
          ? `Literature Reference Warrant ([${citedBibs[0].label}])`
          : `Literature Reference Warrants (${citedBibs.map((b) => `[${b.label}]`).join(", ")})`;
      bodyHtml += `
        <div class="${cardCls("lit")}">
          <div class="er-card-head">
            ${renderCardToggle("lit", esc(litHeader))}
            <span class="er-badge er-badge-declared" style="font-size:0.62rem;padding:0.1rem 0.42rem;">CiTO Warrant</span>
          </div>
          ${renderCardHelpBanner("lit")}
          <div class="er-card-body">
            ${citedBibs
              .map((b) => {
                const citoRole = (b.citation_type || "reference:cites").replace("reference:", "").replace(/_/g, " ");
                const pmidLink = b.pmid
                  ? `<a class="er-lex-link" href="https://pubmed.ncbi.nlm.nih.gov/${esc(b.pmid)}/" target="_blank" rel="noopener noreferrer">PMID:${esc(b.pmid)} ↗</a>`
                  : "";
                const doiLink = b.doi
                  ? `<a class="er-lex-link" href="https://doi.org/${esc(b.doi)}" target="_blank" rel="noopener noreferrer">DOI:${esc(b.doi)} ↗</a>`
                  : "";
                const jumpRefBtn = `<button class="er-node-pill" data-jump-bib="${esc(b.rid)}" type="button">Ref [${b.label}] ↓</button>`;
                return `
                  <div class="er-lex-item">
                    <div class="er-lex-top">
                      <div class="er-lex-ident">
                        <span class="er-lex-src is-doc">[${b.label}]</span>
                        <strong style="font-size:0.78rem;color:#FFFFFF;">${esc(b.creator)} (${esc(String(b.issued_year || ""))})</strong>
                        <span style="font-family:var(--er-mono);font-size:0.66rem;color:var(--eigenius-grey-4);">· ${esc(citoRole)}</span>
                      </div>
                      <div class="er-lex-links">${pmidLink}${doiLink}${jumpRefBtn}</div>
                    </div>
                    <div style="font-size:0.77rem;color:var(--eigenius-grey-2);line-height:1.45;">
                      <em>${esc(b.title)}</em>. <span style="color:var(--eigenius-grey-4);">${esc(b.container_title)}.</span>
                    </div>
                    <div style="font-family:var(--er-mono);font-size:0.67rem;color:#D8B4FE;">
                      ESL Warrant: ${esc(b.citation_curie || b.doc_work_curie)}
                    </div>
                    ${b.rationale ? `<div class="er-lex-gloss"><strong>Role in argument:</strong> ${esc(b.rationale)}</div>` : ""}
                  </div>
                `;
              })
              .join("")}
          </div>
        </div>
      `;
    }

    // 4. Argument Position & Counterfactual Sandbox (`survives_without`)
    const plotNode: ArgNode | undefined =
      state.tab === "dag"
        ? node?.plot_id
          ? node
          : undefined
        : u.depends.map((tid) => nodesById.get(tid)).find((n): n is ArgNode => Boolean(n?.plot_id));

    if (node) {
      const ups = Array.from(nodeUpstream.get(node.id) ?? []);
      const downs = Array.from(nodeDownstream.get(node.id) ?? []);
      const activeLanes = node.lanes.filter((l) => cf.laneValid[l.id]).length;
      const sentenceCiteBanner =
        state.tab === "pub" && !plotNode && citedBibs.length > 0
          ? `<div style="font-size:0.73rem;line-height:1.45;color:#E9D5FF;background:rgba(139,92,176,0.14);border:1px solid rgba(139,92,176,0.38);padding:0.42rem 0.6rem;border-radius:0.35rem;">
              <strong>Sentence citation warrant:</strong> ${citedBibs.map((b) => `[${b.label}] ${esc(b.creator)} (${esc(String(b.issued_year || ""))}) · <code>${esc(b.citation_curie || b.doc_work_curie)}</code>`).join(" ; ")}
            </div>`
          : "";

      bodyHtml += `
        <div class="${cardCls("arg")}">
          <div class="er-card-head">
            ${renderCardToggle("arg", `Argument &amp; Counterfactuals (${esc(node.code)})`)}
            <div style="display:flex;align-items:center;gap:0.45rem;flex-wrap:wrap;">
              <span style="font-family:var(--er-mono);font-size:0.7rem;font-weight:700;color:${activeLanes > 0 ? "#6EE7B7" : "#FDA4AF"};">${activeLanes}/${node.lanes.length} alternatives stand</span>
              ${state.tab === "pub" ? `<button class="er-link-btn" data-open-dag="${esc(node.id)}" type="button">Argument Map →</button>` : ""}
            </div>
          </div>
          ${renderCardHelpBanner("arg")}
          <div class="er-card-body">
            ${sentenceCiteBanner}
            <div style="font-family:var(--er-mono);font-size:0.74rem;line-height:1.5;overflow-wrap:anywhere;color:#E2E8F0;background:var(--eigenius-navy-1);padding:0.45rem 0.6rem;border-radius:0.35rem;border:1px solid var(--eigenius-navy-5);">
              ${esc(node.premise)}
            </div>
            <div style="display:flex;flex-wrap:wrap;gap:0.35rem;align-items:center;">
              <span class="er-mini-label" style="margin:0 0.25rem 0 0;">Upstream:</span>
              ${
                ups.length
                  ? ups
                      .map((id) => {
                        const un = nodesById.get(id)!;
                        return `<button class="er-node-pill" data-select-node="${esc(id)}" type="button" style="border-color:rgba(56,189,248,0.45);color:#7DD3FC;">▲ ${esc(un.code)}</button>`;
                      })
                      .join("")
                  : `<span style="font-size:0.72rem;color:var(--eigenius-grey-5);">Root leaf / observation</span>`
              }
              <span class="er-mini-label" style="margin:0 0.25rem 0 0.5rem;">Downstream:</span>
              ${
                downs.length
                  ? downs
                      .map((id) => {
                        const dn = nodesById.get(id)!;
                        return `<button class="er-node-pill" data-select-node="${esc(id)}" type="button" style="border-color:rgba(251,191,36,0.45);color:#FDE68A;">▼ ${esc(dn.code)}</button>`;
                      })
                      .join("")
                  : `<span style="font-size:0.72rem;color:var(--eigenius-grey-5);">Terminal conclusion</span>`
              }
            </div>

            ${renderLanes(node, cf.laneValid)}
          </div>
        </div>
      `;

      // In Tab 2 (Argument Map), show the clickable list of grounded prose sentences (natural height, expandable)
      if (state.tab === "dag") {
        const shownUnits = state.showAllGroundedUnits ? node.units : node.units.slice(0, 10);
        const hiddenCount = node.units.length - shownUnits.length;
        bodyHtml += `
          <div class="${cardCls("grounded")}">
            <div class="er-card-head">
              ${renderCardToggle("grounded", `Related Publication Sentences (${node.unit_count})`)}
              <span style="font-size:0.68rem;color:var(--eigenius-grey-4);">Click to open in Publication</span>
            </div>
            ${renderCardHelpBanner("grounded")}
            <div class="er-card-body">
              ${shownUnits
                .map((gu) => {
                  const guSt = cf.unitStatus[gu.unit_curie] || "declared";
                  const guBasis = cf.unitBasis[gu.unit_curie];
                  const guLabel = STATUS_LABEL[guSt] + (guSt === "declared" && guBasis ? ` · ${guBasis}` : "");
                  return `
                  <button class="er-cat-item" data-jump-pub-unit="${esc(gu.unit_curie)}" type="button">
                    <div style="display:flex;justify-content:space-between;align-items:center;gap:0.4rem;flex-wrap:wrap;margin-bottom:0.15rem;">
                      <span style="font-family:var(--er-mono);font-size:0.68rem;color:var(--eigenius-brand-bright);"><i class="er-dot er-dot-${esc(guSt)}" style="margin-right:5px;"></i>${esc(gu.locator)} (${esc(gu.unit_curie)})</span>
                      <span style="font-family:var(--er-mono);font-size:0.62rem;color:var(--eigenius-grey-4);">${esc(guLabel)}</span>
                    </div>
                    <div style="font-size:0.75rem;line-height:1.45;color:var(--eigenius-grey-2);">${esc(gu.prose)}</div>
                  </button>
                `;
                })
                .join("")}
              ${
                node.units.length > 10
                  ? `<button class="er-link-btn" data-toggle-all-units="1" type="button" style="align-self:flex-start;">
                      ${state.showAllGroundedUnits ? "Show first 10 sentences" : `Show all ${node.units.length} sentences (+${hiddenCount} more)`}
                    </button>`
                  : ""
              }
            </div>
          </div>
        `;
      }

      // 5. Empirical Grounding & Interactive Mini-Plot Card (ONLY when backed by an empirical dataset/plot)
      if (plotNode && plotNode.plot_id) {
        bodyHtml += `
          <div class="${cardCls("plot")}">
            <div class="er-card-head">
              ${renderCardToggle("plot", "Empirical Grounding &amp; Plot")}
              <button class="er-link-btn" data-open-data="${esc(plotNode.id)}" type="button">Data &amp; Recomputations →</button>
            </div>
            ${renderCardHelpBanner("plot")}
            <div class="er-card-body">
              <div class="er-metrics-grid">
                ${plotNode.metrics
                  .map(
                    (m) => `
                    <div class="er-metric-cell">
                      <div class="er-mini-label" style="margin:0;">${esc(m.label)}</div>
                      <div class="er-metric-val">${esc(m.value)}</div>
                    </div>
                  `,
                  )
                  .join("")}
              </div>
              <div class="er-plot-frame">
                ${renderPlotSVG(plotNode.plot_id, 185)}
              </div>
              ${
                plotNode.sha256
                  ? `<div class="er-hash-bar">
                      <span>SHA-256: <strong style="color:#6EE7B7;">${esc(plotNode.sha256)}</strong></span>
                      <button class="er-node-pill" data-copy-hash="${esc(plotNode.sha256)}" type="button">Copy</button>
                    </div>`
                  : ""
              }
            </div>
          </div>
        `;
      } else if (node.warrant === "observed") {
        const anchorSha = node.chain_anchor.startsWith("urn:eigenius:ingest:file:")
          ? node.chain_anchor.slice("urn:eigenius:ingest:file:".length)
          : "";
        bodyHtml += `
          <div class="${cardCls("observed_summary")}">
            <div class="er-card-head">
              ${renderCardToggle("observed_summary", "Observed Dataset Summary")}
              <div style="display:flex;align-items:center;gap:0.4rem;">
                <span class="er-badge er-badge-observed" style="font-size:0.62rem;padding:0.1rem 0.42rem;">Pinned Dataset</span>
                ${anchorSha ? `<button class="er-link-btn" data-open-file="${esc(anchorSha)}" type="button">Pinned Files →</button>` : ""}
              </div>
            </div>
            ${renderCardHelpBanner("observed_summary")}
            <div class="er-card-body">
              <div class="er-metrics-grid">
                ${node.metrics
                  .map(
                    (m) => `
                    <div class="er-metric-cell">
                      <div class="er-mini-label" style="margin:0;">${esc(m.label)}</div>
                      <div class="er-metric-val">${esc(m.value)}</div>
                    </div>
                  `,
                  )
                  .join("")}
              </div>
              <div style="font-size:0.75rem;line-height:1.48;color:var(--eigenius-grey-3);">
                Grounded directly on a SHA-256-pinned dataset observation (<code>${esc(anchorSha ? `file:${anchorSha.slice(0, 12)}…` : node.chain_anchor)}</code>) witnessed by <code>prov:ObservationTrace</code> on chain and byte-verified by <code>extract_samplesets.py --check</code>.
              </div>
            </div>
          </div>
        `;
      } else if (citedBibs.length === 0) {
        bodyHtml += `
          <div class="${cardCls("declared_summary")}">
            <div class="er-card-head">
              ${renderCardToggle("declared_summary", "Declared Evidence Summary")}
              <span class="er-badge er-badge-declared" style="font-size:0.62rem;padding:0.1rem 0.42rem;">No Numeric Plot</span>
            </div>
            ${renderCardHelpBanner("declared_summary")}
            <div class="er-card-body">
              <div class="er-metrics-grid">
                ${node.metrics
                  .map(
                    (m) => `
                    <div class="er-metric-cell">
                      <div class="er-mini-label" style="margin:0;">${esc(m.label)}</div>
                      <div class="er-metric-val">${esc(m.value)}</div>
                    </div>
                  `,
                  )
                  .join("")}
              </div>
              <div style="font-size:0.75rem;line-height:1.48;color:var(--eigenius-grey-4);">
                This claim carries an explicit <strong>Declared</strong> warrant (${esc(node.chain_anchor)})—either a motivating study hypothesis or a qualitative microscopy readout without a deposited numeric supplement table—so no empirical dataset plot is attached.
              </div>
            </div>
          </div>
        `;
      }
    } else if (topicNode) {
      bodyHtml += `
        <div class="er-card">
          <div class="er-card-head">
            <span class="er-card-title">Topic</span>
            <button class="er-link-btn" data-open-dag="${esc(topicNode.id)}" type="button">Argument Map →</button>
          </div>
          <div class="er-card-body" style="font-size:0.76rem;line-height:1.5;color:var(--eigenius-grey-4);">
            Filed under <strong style="color:#FFFFFF;">${esc(topicNode.code)} · ${esc(topicNode.title)}</strong>.
            This sentence is ${esc(u.warrant === "observed" ? "grounded directly on a SHA-256-pinned dataset observation (see the ESL Bridge view)" : u.basis === "Authors" ? "stated by the authors" : u.basis ? "grounded by " + u.basis.toLowerCase() : "grounded on chain evidence outside this node's conclusion (see the ESL Bridge view)")};
            it does not rest on that thread's computation, so the thread's plot and counterfactual switches are not shown here.
          </div>
        </div>
      `;
    }

    document.getElementById("er-insp-body")!.innerHTML = bodyHtml;
  }

  // ── Render Tab 2: 6-Stage Argument Map + SVG Dependency Wires ───────────
  function renderArgumentMap(): void {
    const cf = evaluateCounterfactuals();
    const stagesEl = document.getElementById("er-dag-stages")!;
    const focusNid = state.hoveredNodeId || state.selectedNodeId;
    const ancs = getAncestors(focusNid);
    const descs = getDescendants(focusNid);

    stagesEl.innerHTML = bundle.stages
      .map((st) => {
        const stNodes = bundle.argument_nodes.filter((n) => n.stage === st.id);
        return `
          <div class="er-stage-band" data-stage-id="${esc(st.id)}">
            <div class="er-stage-hdr">
              <span class="er-stage-title">${esc(st.title)}</span>
              <span class="er-stage-sub">${esc(st.subtitle)}</span>
            </div>
            <div class="er-stage-nodes">
              ${stNodes
                .map((n) => {
                  const ok = cf.nodeValid[n.id];
                  const effW = cf.nodeStatus[n.id];
                  const isSel = n.id === state.selectedNodeId;
                  const isUp = ancs.has(n.id);
                  const isDown = descs.has(n.id);
                  return `
                    <button class="er-dag-node ${isSel ? "is-selected" : ""} ${isUp ? "is-upstream" : ""} ${isDown ? "is-downstream" : ""} ${!ok ? "is-unsupported" : ""}"
                      id="dagnode-${esc(n.id)}" data-dag-node="${esc(n.id)}" type="button">
                      <div class="er-dag-node-top">
                        <span class="er-dag-code"><i class="er-dot er-dot-${esc(effW)}" style="margin-right:5px;"></i>${esc(n.code)}</span>
                        <span style="display:flex;gap:3px;align-items:center;">
                          ${n.lanes.length > 1 ? `<span class="er-inline-tag is-comp" style="margin:0;">${n.lanes.length} lanes</span>` : ""}
                          ${n.discrepancy_id ? `<span class="er-inline-tag is-disc" style="margin:0;">⚠ ${esc(n.discrepancy_id)}</span>` : ""}
                          ${n.rejected ? `<span class="er-inline-tag" style="margin:0;background:rgba(139,92,176,0.25);color:#D8B4FE;">Rejected Alt.</span>` : ""}
                        </span>
                      </div>
                      <div class="er-dag-title">${esc(n.title)}</div>
                      <div class="er-dag-meta">
                        <span>${esc(n.metrics[0]?.value || "")}</span>
                        <span>${n.unit_count} sent.</span>
                      </div>
                    </button>
                  `;
                })
                .join("")}
            </div>
          </div>
        `;
      })
      .join("");

    window.requestAnimationFrame(drawArgumentEdges);
  }

  function drawArgumentEdges(): void {
    if (state.tab !== "dag") return;
    const svg = document.getElementById("er-dag-svg")!;
    const wrap = document.getElementById("er-dag-canvas-wrap")!;
    const wrapRect = wrap.getBoundingClientRect();
    if (wrapRect.width < 10) return;

    const cf = evaluateCounterfactuals();
    const focusNid = state.hoveredNodeId || state.selectedNodeId;
    const ancs = getAncestors(focusNid);
    const descs = getDescendants(focusNid);

    svg.setAttribute("viewBox", `0 0 ${wrapRect.width} ${wrapRect.height}`);
    let paths = "";
    for (const e of bundle.argument_edges) {
      const sEl = document.getElementById(`dagnode-${e.source}`);
      const tEl = document.getElementById(`dagnode-${e.target}`);
      if (!sEl || !tEl) continue;
      const sr = sEl.getBoundingClientRect();
      const tr = tEl.getBoundingClientRect();
      const x1 = sr.left + sr.width / 2 - wrapRect.left;
      const y1 = sr.bottom - wrapRect.top;
      const x2 = tr.left + tr.width / 2 - wrapRect.left;
      const y2 = tr.top - wrapRect.top;
      const midY = (y1 + y2) / 2;

      const broken = !cf.nodeValid[e.source] || !e.lanes.some((l) => cf.laneValid[l]);
      const isUpEdge = (e.target === focusNid || ancs.has(e.target)) && (e.source === focusNid || ancs.has(e.source));
      const isDownEdge = (e.source === focusNid || descs.has(e.source)) && (e.target === focusNid || descs.has(e.target));

      let stroke = "rgba(92, 122, 158, 0.24)";
      let width = "1.2";
      if (broken) {
        stroke = "rgba(244, 63, 94, 0.72)";
        width = "1.8";
      } else if (isUpEdge) {
        stroke = "rgba(56, 189, 248, 0.82)";
        width = "2.1";
      } else if (isDownEdge) {
        stroke = "rgba(251, 191, 36, 0.82)";
        width = "2.1";
      }

      paths += `<path d="M ${x1.toFixed(1)} ${y1.toFixed(1)} C ${x1.toFixed(1)} ${midY.toFixed(1)}, ${x2.toFixed(1)} ${midY.toFixed(1)}, ${x2.toFixed(1)} ${y2.toFixed(1)}" fill="none" stroke="${stroke}" stroke-width="${width}" ${broken ? 'stroke-dasharray="4 3"' : ""} />`;
    }
    svg.innerHTML = paths;
  }

  // ── Render Tab 3: Data & Recomputations Workbench ───────────────────────
  function renderDataWorkbench(): void {
    const listEl = document.getElementById("er-cat-list")!;
    const detailEl = document.getElementById("er-data-detail")!;

    document.querySelectorAll("#er-cat-tabs [data-cat]").forEach((btn) => {
      btn.classList.toggle("is-active", (btn as HTMLElement).dataset.cat === state.dataFilter);
    });

    if (state.dataFilter === "warrants") {
      const cf = evaluateCounterfactuals();
      if (!nodesById.has(state.selectedDataItemId)) {
        state.selectedDataItemId = "wrn_selective_recomputed";
      }
      listEl.innerHTML = bundle.argument_nodes
        .map((n) => {
          const effN = cf.nodeStatus[n.id];
          return `
          <button class="er-cat-item ${state.selectedDataItemId === n.id ? "is-active" : ""}" data-data-id="${esc(n.id)}" type="button">
            <div style="display:flex;justify-content:space-between;align-items:center;">
              <span style="font-family:var(--er-mono);font-size:0.73rem;font-weight:700;color:#FFFFFF;"><i class="er-dot er-dot-${esc(effN)}" style="margin-right:5px;"></i>${esc(n.code)}</span>
              <span style="font-family:var(--er-mono);font-size:0.66rem;color:var(--eigenius-grey-4);">${esc(STATUS_LABEL[effN])}</span>
            </div>
            <div style="font-size:0.78rem;font-weight:600;margin-top:0.18rem;">${esc(n.title)}</div>
          </button>
        `;
        })
        .join("");

      const n = nodesById.get(state.selectedDataItemId)!;
      const effSel = cf.nodeStatus[n.id];
      const relatedSS = n.leaves.map((iri) => "wrn:" + iri.split(":").pop()).filter((c) => c in bundle.samplesets);

      detailEl.innerHTML = `
        <div style="max-width:56rem;">
          <div style="display:flex;align-items:center;justify-content:space-between;gap:0.75rem;flex-wrap:wrap;margin-bottom:0.8rem;">
            <div>
              <div style="font-family:var(--er-mono);font-size:0.75rem;color:var(--eigenius-brand-bright);">${esc(n.code)} · ${esc(n.chain_anchor)}</div>
              <h2 style="margin:0.2rem 0 0 0;font-size:1.35rem;color:#FFFFFF;">${esc(n.title)}</h2>
            </div>
            <span class="er-badge er-badge-${esc(effSel)}"><span class="er-dot er-dot-${esc(effSel)}"></span>${esc(STATUS_LABEL[effSel])}</span>
          </div>
          <p style="font-size:0.86rem;color:var(--eigenius-grey-3);margin:0 0 1rem 0;">${esc(n.label)}</p>

          <div class="er-metrics-grid" style="margin-bottom:1rem;">
            ${n.metrics.map((m) => `<div class="er-metric-cell"><div class="er-mini-label">${esc(m.label)}</div><div class="er-metric-val" style="font-size:0.88rem;">${esc(m.value)}</div></div>`).join("")}
          </div>

          ${
            n.plot_id
              ? `<div class="er-plot-frame" style="padding:1rem;margin-bottom:1rem;">
                  ${renderPlotSVG(n.plot_id, 240)}
                </div>`
              : n.warrant === "observed"
                ? `<div class="er-card" style="margin-bottom:1rem;">
                    <div class="er-card-head"><span class="er-card-title">Observed Dataset Basis (SHA-256-Pinned Table)</span></div>
                    <div class="er-card-body" style="font-size:0.8rem;line-height:1.52;color:var(--eigenius-grey-3);">
                      <div><strong>${esc(n.code)}</strong> is an <strong>Observed</strong> dataset leaf (<code>${esc(n.chain_anchor)}</code>) witnessed by <code>prov:ObservationTrace</code> on chain and byte-verified by <code>extract_samplesets.py --check</code>.</div>
                      <div style="font-family:var(--er-mono);font-size:0.74rem;color:#E2E8F0;background:var(--eigenius-navy-1);padding:0.45rem 0.6rem;border-radius:0.35rem;border:1px solid var(--eigenius-navy-5);">${esc(n.premise)}</div>
                    </div>
                  </div>`
                : `<div class="er-card" style="margin-bottom:1rem;">
                    <div class="er-card-head"><span class="er-card-title">Declared Ground Basis (Literature / Hypothesis / Qualitative Readout)</span></div>
                    <div class="er-card-body" style="font-size:0.8rem;line-height:1.52;color:var(--eigenius-grey-3);">
                      <div><strong>${esc(n.code)}</strong> rests solely on <strong>Declared</strong> grounds (<code>${esc(n.chain_anchor)}</code>) rather than an in-paper numeric dataset plot.</div>
                      <div style="font-family:var(--er-mono);font-size:0.74rem;color:#E2E8F0;background:var(--eigenius-navy-1);padding:0.45rem 0.6rem;border-radius:0.35rem;border:1px solid var(--eigenius-navy-5);">${esc(n.premise)}</div>
                    </div>
                  </div>`
          }

          ${
            relatedSS.length > 0
              ? `<div class="er-card" style="margin-bottom:1rem;">
                  <div class="er-card-head"><span class="er-card-title">In-Kernel SampleSet Inputs (${relatedSS.length})</span></div>
                  <div class="er-card-body">
                    ${relatedSS
                      .map((sc) => {
                        const ss = bundle.samplesets[sc];
                        return `
                          <div class="er-cnl-item">
                            <div style="font-family:var(--er-mono);font-size:0.74rem;font-weight:700;color:#6EE7B7;">${esc(ss.curie)} (${esc(ss.kind)})</div>
                            <div style="font-size:0.74rem;color:var(--eigenius-grey-3);margin-top:0.2rem;">Slice: <code>${esc(ss.slice)}</code> · ${esc(ss.filter)}</div>
                            ${ss.n_a !== undefined ? `<div style="font-family:var(--er-mono);font-size:0.72rem;color:#E2E8F0;margin-top:0.25rem;">Group A (n=${ss.n_a}, mean=${ss.mean_a}) vs. Group B (n=${ss.n_b}, mean=${ss.mean_b})</div>` : `<div style="font-family:var(--er-mono);font-size:0.72rem;color:#E2E8F0;margin-top:0.25rem;">Paired observations: n = ${ss.n_total}</div>`}
                          </div>
                        `;
                      })
                      .join("")}
                  </div>
                </div>`
              : ""
          }

          <div class="er-card">
            <div class="er-card-head"><span class="er-card-title">Prose Sentences Related to ${esc(n.code)} (${n.unit_count})</span></div>
            <div class="er-card-body">
              ${(state.showAllGroundedUnits ? n.units : n.units.slice(0, 12))
                .map((gu) => {
                  const guSt = cf.unitStatus[gu.unit_curie] || "declared";
                  return `
                  <button class="er-cat-item" data-jump-pub-unit="${esc(gu.unit_curie)}" type="button">
                    <span style="font-family:var(--er-mono);font-size:0.7rem;color:var(--eigenius-brand-bright);"><i class="er-dot er-dot-${esc(guSt)}" style="margin-right:5px;"></i>${esc(gu.locator)}</span> — <span style="font-size:0.77rem;line-height:1.45;">${esc(gu.prose)}</span>
                  </button>
                `;
                })
                .join("")}
              ${
                n.units.length > 12
                  ? `<button class="er-link-btn" data-toggle-all-units="1" type="button" style="align-self:flex-start;">
                      ${state.showAllGroundedUnits ? "Show first 12 sentences" : `Show all ${n.units.length} sentences (+${n.units.length - 12} more)`}
                    </button>`
                  : ""
              }
            </div>
          </div>
        </div>
      `;
      return;
    }

    if (state.dataFilter === "discrepancies") {
      if (!discById.has(state.selectedDataItemId)) state.selectedDataItemId = bundle.discrepancies[0].id;
      listEl.innerHTML = bundle.discrepancies
        .map(
          (d) => `
          <button class="er-cat-item ${state.selectedDataItemId === d.id ? "is-active" : ""}" data-data-id="${esc(d.id)}" type="button">
            <div style="font-family:var(--er-mono);font-size:0.73rem;font-weight:700;color:${DISC_STATUS_STYLE[d.status].color};">${DISC_STATUS_STYLE[d.status].icon} ${esc(d.code)}</div>
            <div style="font-size:0.76rem;margin-top:0.18rem;">${esc(d.title)}</div>
          </button>
        `,
        )
        .join("");

      const d = discById.get(state.selectedDataItemId)!;
      const node = nodesById.get(d.thread_id);
      detailEl.innerHTML = `
        <div style="max-width:54rem;">
          <span class="er-badge" style="background:${DISC_STATUS_STYLE[d.status].bg};color:${DISC_STATUS_STYLE[d.status].color};border-color:${DISC_STATUS_STYLE[d.status].border};">${DISC_STATUS_STYLE[d.status].icon} ${esc(d.severity)}</span>
          <h2 style="margin:0.5rem 0 0.8rem 0;font-size:1.3rem;color:#FFFFFF;">${esc(d.code)} — ${esc(d.title)}</h2>
          <div class="er-diff-grid" style="margin-bottom:1rem;">
            <div class="er-diff-box"><div class="er-mini-label">Published Prose</div><div>${esc(d.published_prose)}</div></div>
            <div class="er-diff-box is-recomputed"><div class="er-mini-label" style="color:#6EE7B7;">Recomputed</div><div>${esc(d.recomputed_grounding)}</div></div>
          </div>
          ${node ? `<div class="er-plot-frame" style="padding:1rem;margin-bottom:1rem;">${renderPlotSVG(node.plot_id, 235)}</div>` : ""}
          <div style="display:flex;gap:0.5rem;flex-wrap:wrap;">
            ${d.related_units.map((uc) => `<button class="er-link-btn" data-jump-pub-unit="${esc(uc)}" type="button">Jump to ${esc(unitsById.get(uc)?.loc || uc)} in Publication →</button>`).join("")}
          </div>
        </div>
      `;
      return;
    }

    if (state.dataFilter === "samplesets") {
      const ssKeys = Object.keys(bundle.samplesets);
      if (!bundle.samplesets[state.selectedDataItemId]) state.selectedDataItemId = ssKeys[0];
      listEl.innerHTML = ssKeys
        .map((k) => {
          const s = bundle.samplesets[k];
          return `
            <button class="er-cat-item ${state.selectedDataItemId === k ? "is-active" : ""}" data-data-id="${esc(k)}" type="button">
              <div style="font-family:var(--er-mono);font-size:0.72rem;font-weight:700;color:#6EE7B7;">${esc(s.curie)}</div>
              <div style="font-size:0.72rem;color:var(--eigenius-grey-4);margin-top:0.12rem;line-height:1.38;">${esc(s.kind)} · ${esc(s.columns)}</div>
            </button>
          `;
        })
        .join("");

      const s = bundle.samplesets[state.selectedDataItemId];
      const rawJson = s.pairs
        ? JSON.stringify(s.pairs, null, 2)
        : `Group A (n=${s.n_a}, mean=${s.mean_a}):\n[${(s.group_a || []).join(", ")}]\n\nGroup B (n=${s.n_b}, mean=${s.mean_b}):\n[${(s.group_b || []).join(", ")}]`;

      detailEl.innerHTML = `
        <div style="max-width:54rem;">
          <div style="font-family:var(--er-mono);font-size:0.75rem;color:#6EE7B7;">stats:${esc(s.kind)} SampleSetResource</div>
          <h2 style="margin:0.2rem 0 0.7rem 0;font-size:1.3rem;color:#FFFFFF;">${esc(s.curie)}</h2>
          <div class="er-card" style="margin-bottom:1rem;">
            <div class="er-card-body" style="font-size:0.8rem;">
              <div><strong>Pinned Slice:</strong> <code>${esc(s.slice)}</code></div>
              <div><strong>Columns:</strong> ${esc(s.columns)}</div>
              <div><strong>Filter:</strong> ${esc(s.filter)}</div>
              <div><strong>Recipe:</strong> <code>${esc(s.recipe)}</code></div>
              <div class="er-hash-bar">
                <span>SHA-256: <strong style="color:#6EE7B7;">${esc(s.sha256)}</strong></span>
                <button class="er-node-pill" data-copy-hash="${esc(s.sha256)}" type="button">Copy</button>
              </div>
            </div>
          </div>
          <pre class="er-code-box">${esc(rawJson)}</pre>
        </div>
      `;
      return;
    }

    if (state.dataFilter === "cells") {
      listEl.innerHTML = bundle.cell_lines
        .map(
          (cl: any) => `
          <button class="er-cat-item ${state.selectedDataItemId === cl.curie ? "is-active" : ""}" data-data-id="${esc(cl.curie)}" type="button">
            <div style="display:flex;justify-content:space-between;">
              <span style="font-family:var(--er-mono);font-size:0.75rem;font-weight:700;color:#FFFFFF;">${esc(cl.short_name)}</span>
              <span style="font-family:var(--er-mono);font-size:0.68rem;color:${cl.msi_status === "MSI" ? "#6EE7B7" : "#7DD3FC"};">${esc(cl.msi_status)}</span>
            </div>
            <div style="font-size:0.72rem;color:var(--eigenius-grey-4);">${esc(cl.lineage || "")} · ${esc(cl.tp53_status)}</div>
          </button>
        `,
        )
        .join("");

      detailEl.innerHTML = `
        <div style="max-width:58rem;">
          <h2 style="margin:0 0 0.8rem 0;font-size:1.25rem;color:#FFFFFF;">Experimental Cancer Cell Line Panel (wrn-domain-entities.esl)</h2>
          <div class="er-card">
            <div class="er-table-wrap">
            <table class="er-table">
              <thead>
                <tr>
                  <th>Cell Line</th>
                  <th>Lineage</th>
                  <th>NGS MSI</th>
                  <th>MMR Loss</th>
                  <th>TP53 Status</th>
                  <th>MS Deletions</th>
                  <th>WRN CERES / DRIVE</th>
                </tr>
              </thead>
              <tbody>
                ${bundle.cell_lines
                  .map((cl: any) => {
                    const deps = (cl.wrn_dependencies || [])
                      .map((d: any) => `${d.screen.split("-")[0]}: ${d.value}`)
                      .join(" · ");
                    return `
                      <tr>
                        <td style="font-family:var(--er-mono);font-weight:700;color:#FFFFFF;">${esc(cl.short_name)}</td>
                        <td>${esc(cl.lineage || "—")}</td>
                        <td style="color:${cl.msi_status === "MSI" ? "#6EE7B7" : "#7DD3FC"};font-weight:700;">${esc(cl.msi_status)}</td>
                        <td style="font-family:var(--er-mono);">${esc(cl.mmr_loss_gene || "—")}</td>
                        <td>${esc(cl.tp53_status)}</td>
                        <td style="font-family:var(--er-mono);">${cl.ms_deletions !== null && cl.ms_deletions !== undefined ? cl.ms_deletions : "—"}</td>
                        <td style="font-family:var(--er-mono);font-size:0.7rem;">${esc(deps || "—")}</td>
                      </tr>
                    `;
                  })
                  .join("")}
              </tbody>
            </table>
            </div>
          </div>
        </div>
      `;
      return;
    }

    // `files` (SHA-256 pinned source files)
    listEl.innerHTML = bundle.pinned_files
      .map(
        (f: any, idx: number) => `
        <button class="er-cat-item ${state.selectedDataItemId === f.sha256 ? "is-active" : ""}" data-copy-hash="${esc(f.sha256)}" type="button">
          <div style="font-family:var(--er-mono);font-size:0.71rem;font-weight:700;color:#7DD3FC;">#${idx + 1} · ${esc(f.local_path.split("/").pop() || f.local_path)}</div>
          <div style="font-family:var(--er-mono);font-size:0.65rem;color:var(--eigenius-grey-5);margin-top:0.12rem;">sha256:${esc((f.sha256 || "").slice(0, 20))}…</div>
        </button>
      `,
      )
      .join("");

    detailEl.innerHTML = `
      <div style="max-width:60rem;">
        <h2 style="margin:0 0 0.75rem 0;font-size:1.25rem;color:#FFFFFF;">Content-Addressed Data Manifest (${bundle.pinned_files.length} Pinned Files · data/sources.tsv)</h2>
        <div class="er-card">
          <div class="er-table-wrap">
          <table class="er-table">
            <thead>
              <tr><th>Local Slice / Artifact</th><th>Role</th><th>SHA-256 Content Hash (click to copy)</th></tr>
            </thead>
            <tbody>
              ${bundle.pinned_files
                .map(
                  (f: any) => `
                  <tr id="er-pfile-${esc(f.sha256)}" style="${state.selectedDataItemId === f.sha256 ? "background:rgba(56,189,248,0.14);" : ""}">
                    <td style="font-family:var(--er-mono);font-size:0.72rem;color:#FFFFFF;">${esc(f.local_path)}</td>
                    <td style="font-size:0.73rem;color:var(--eigenius-grey-3);">${esc(f.role)}</td>
                    <td><button class="er-node-pill" data-copy-hash="${esc(f.sha256)}" type="button">${esc((f.sha256 || "").slice(0, 24))}…</button></td>
                  </tr>
                `,
                )
                .join("")}
            </tbody>
          </table>
          </div>
        </div>
      </div>
    `;
  }

  // ── Master State Transitions & Top-Bar Updates ──────────────────────────
  function switchTab(tab: TabKey): void {
    state.tab = tab;
    document.querySelectorAll(".er-tab-btn").forEach((b) => {
      b.classList.toggle("is-active", (b as HTMLElement).dataset.tab === tab);
    });
    document.getElementById("er-pub-pane")!.classList.toggle("er-hidden", tab !== "pub");
    document.getElementById("er-dag-pane")!.classList.toggle("er-hidden", tab !== "dag");
    document.getElementById("er-splitter")!.classList.toggle("er-hidden", tab === "data");
    document.getElementById("er-inspector")!.classList.toggle("er-hidden", tab === "data");
    document.getElementById("er-data-catalog")!.classList.toggle("er-hidden", tab !== "data");
    document.getElementById("er-data-detail")!.classList.toggle("er-hidden", tab !== "data");
    document.getElementById("er-sec-jump")!.classList.toggle("er-hidden", tab !== "pub");
    document.getElementById("er-search-input")!.classList.toggle("er-hidden", tab !== "pub");
    document.getElementById("er-btn-paper-theme")!.classList.toggle("er-hidden", tab !== "pub");

    syncAll();
  }

  function selectUnit(uid: string, scroll: boolean): void {
    const u = unitsById.get(uid);
    if (!u) return;
    state.selectedUnitId = uid;
    if (u.depends[0] || u.threads[0]) state.selectedNodeId = u.depends[0] || u.threads[0];
    state.breadcrumbs = state.breadcrumbs.filter((x) => x !== uid);
    state.breadcrumbs.push(uid);
    if (state.breadcrumbs.length > 6) state.breadcrumbs.shift();

    if (state.tab !== "pub") {
      switchTab("pub");
    } else {
      syncAll();
    }

    if (scroll) {
      window.requestAnimationFrame(() => {
        document.getElementById(`unit-${uid}`)?.scrollIntoView({ behavior: "smooth", block: "center" });
      });
    }
  }

  function syncToolbar(): void {
    const cf = evaluateCounterfactuals();
    const pubBadge = document.getElementById("er-pub-cf-badge")!;
    const dagBadge = document.getElementById("er-dag-cf-badge")!;
    const resetBtn = document.getElementById("er-btn-reset-cf")!;
    const resetLbl = document.getElementById("er-reset-cf-label")!;

    if (state.disabledWarrants.size > 0) {
      resetBtn.classList.remove("er-hidden");
      resetBtn.classList.add("is-reset-active");
      resetLbl.textContent = `Reset Counterfactuals (${state.disabledWarrants.size} off)`;
      pubBadge.classList.toggle("er-hidden", cf.unsupportedUnitCount === 0);
      pubBadge.textContent = `${cf.unsupportedUnitCount} unsupported`;
      dagBadge.classList.toggle("er-hidden", cf.unsupportedNodeCount === 0);
      dagBadge.textContent = `${cf.unsupportedNodeCount} broken`;
    } else {
      resetBtn.classList.add("er-hidden");
      pubBadge.classList.add("er-hidden");
      dagBadge.classList.add("er-hidden");
    }

    document.getElementById("er-btn-disc")!.classList.toggle("is-active", state.discrepancyLens);
    document.getElementById("er-disc-subbar")!.classList.toggle("is-open", state.discrepancyLens);
    document.getElementById("er-btn-focus")!.classList.toggle("is-active", state.focusMode);
    document.getElementById("er-pub-pane")!.classList.toggle("is-dark-paper", state.darkPaper);
    document.getElementById("er-paper-theme-label")!.textContent = state.darkPaper ? "Warm Paper" : "Dark Paper";

    const ws = document.getElementById("er-workspace")!;
    ws.classList.toggle("is-stacked", state.splitMode === "stack");
    ws.classList.toggle("is-side-forced", state.splitMode === "side");
    const splitLbl =
      state.splitMode === "auto"
        ? "Split: Auto"
        : state.splitMode === "stack"
          ? "Split: Top/Bottom"
          : "Split: Side-by-Side";
    document.getElementById("er-split-label")!.textContent = splitLbl;
  }

  function syncAll(): void {
    syncToolbar();
    if (state.tab === "pub") {
      updatePublicationHighlights();
      renderInspector();
    } else if (state.tab === "dag") {
      renderArgumentMap();
      renderInspector();
    } else {
      renderDataWorkbench();
    }
  }

  // ── Global Click & Control Handlers ─────────────────────────────────────
  root.addEventListener("click", (ev) => {
    const el = ev.target as HTMLElement;

    const tabBtn = el.closest("[data-tab]") as HTMLElement | null;
    if (tabBtn?.dataset.tab) {
      switchTab(tabBtn.dataset.tab as TabKey);
      return;
    }

    const welcomeTabBtn = el.closest("[data-welcome-tab]") as HTMLElement | null;
    if (welcomeTabBtn?.dataset.welcomeTab) {
      setWelcomeOpen(false);
      switchTab(welcomeTabBtn.dataset.welcomeTab as TabKey);
      return;
    }

    const helpBtnClick = el.closest("[data-card-help]") as HTMLElement | null;
    if (helpBtnClick?.dataset.cardKey) {
      const ck = helpBtnClick.dataset.cardKey;
      if (state.openHelpCards.has(ck)) state.openHelpCards.delete(ck);
      else state.openHelpCards.add(ck);
      const pop = document.getElementById("er-help-pop");
      if (pop) pop.style.display = "none";
      renderInspector();
      return;
    }

    const cardTog = el.closest("[data-toggle-card]") as HTMLElement | null;
    if (cardTog?.dataset.toggleCard) {
      const ck = cardTog.dataset.toggleCard;
      if (state.collapsedCards.has(ck)) state.collapsedCards.delete(ck);
      else state.collapsedCards.add(ck);
      renderInspector();
      return;
    }

    const allUnitsBtn = el.closest("[data-toggle-all-units]") as HTMLElement | null;
    if (allUnitsBtn) {
      state.showAllGroundedUnits = !state.showAllGroundedUnits;
      if (state.tab === "data") renderDataWorkbench();
      else renderInspector();
      return;
    }

    const jumpClaimBtn = el.closest("[data-jump-claim-mode]") as HTMLElement | null;
    if (jumpClaimBtn?.dataset.jumpClaimMode) {
      hideHelpPopNow();
      const mode = jumpClaimBtn.dataset.jumpClaimMode as FormalMode;
      const ord = Number(jumpClaimBtn.dataset.claimOrd || "0");
      state.formalMode = mode;
      renderInspector();
      window.requestAnimationFrame(() => {
        const anchor = document.getElementById(`er-claim-anchor-${ord}`);
        anchor?.scrollIntoView({ behavior: "smooth", block: "nearest" });
        flashElement(anchor);
      });
      return;
    }

    const openSampleSetView = (ssCurie: string): void => {
      state.dataFilter = "samplesets";
      state.selectedDataItemId = ssCurie;
      switchTab("data");
      window.requestAnimationFrame(() => {
        document.querySelector("#er-cat-list .er-cat-item.is-active")?.scrollIntoView({ behavior: "smooth", block: "nearest" });
      });
    };

    const openFile = el.closest("[data-open-file]") as HTMLElement | null;
    if (openFile?.dataset.openFile) {
      hideHelpPopNow();
      const sha = openFile.dataset.openFile;
      state.dataFilter = "files";
      state.selectedDataItemId = sha;
      switchTab("data");
      window.requestAnimationFrame(() => {
        document.querySelector("#er-cat-list .er-cat-item.is-active")?.scrollIntoView({ behavior: "smooth", block: "nearest" });
        const rowEl = document.getElementById(`er-pfile-${sha}`);
        rowEl?.scrollIntoView({ behavior: "smooth", block: "center" });
        flashElement(rowEl);
      });
      return;
    }

    const openSS = el.closest("[data-open-sampleset]") as HTMLElement | null;
    if (openSS?.dataset.openSampleset) {
      hideHelpPopNow();
      openSampleSetView(openSS.dataset.openSampleset);
      return;
    }

    const eslTokBtn = el.closest("[data-esl-kind]") as HTMLElement | null;
    if (eslTokBtn?.dataset.eslKind) {
      hideHelpPopNow();
      const kind = eslTokBtn.dataset.eslKind;
      const target = eslTokBtn.dataset.eslTarget || "";

      if (kind === "claim") {
        const ord = Number(target);
        const c = claimByOrd.get(ord);
        state.formalMode = c?.sem ? "eigentt" : "cnl";
        renderInspector();
        window.requestAnimationFrame(() => {
          const anchor = document.getElementById(`er-claim-anchor-${ord}`);
          anchor?.scrollIntoView({ behavior: "smooth", block: "nearest" });
          flashElement(anchor);
        });
        return;
      }

      if (kind === "result") {
        const tgt = bundle.esl_targets?.[target];
        if (!tgt) return;
        if (tgt.kind === "applied" && tgt.samplesets[0]) {
          openSampleSetView(tgt.samplesets[0]);
          return;
        }
        if (tgt.node_id) {
          state.selectedNodeId = tgt.node_id;
          state.showAllGroundedUnits = false;
          switchTab("dag");
          window.requestAnimationFrame(() => {
            const dn = document.getElementById(`dagnode-${tgt.node_id}`);
            dn?.scrollIntoView({ behavior: "smooth", block: "center" });
            flashElement(dn);
          });
          return;
        }
        if (tgt.kind === "observed" && tgt.file_sha256) {
          state.dataFilter = "files";
          state.selectedDataItemId = tgt.file_sha256;
          switchTab("data");
          window.requestAnimationFrame(() => {
            const rowEl = document.getElementById(`er-pfile-${tgt.file_sha256}`);
            rowEl?.scrollIntoView({ behavior: "smooth", block: "center" });
            flashElement(rowEl);
          });
        }
        return;
      }

      if (kind === "sampleset") {
        if (bundle.samplesets[target]) {
          openSampleSetView(target);
        }
        return;
      }

      if (kind === "lit") {
        const refLbl = eslTokBtn.dataset.refLabel || bundle.esl_targets?.[target]?.ref_label || "";
        const bib = bibByLabel.get(refLbl);
        if (bib) {
          if (state.tab !== "pub") switchTab("pub");
          window.requestAnimationFrame(() => {
            const bibEl = document.getElementById(`bib-${bib.rid}`);
            bibEl?.scrollIntoView({ behavior: "smooth", block: "center" });
            flashElement(bibEl);
          });
        }
        return;
      }

      if (kind === "unit") {
        selectUnit(target, true);
        window.requestAnimationFrame(() => {
          flashElement(document.getElementById(`unit-${target}`));
        });
        return;
      }

      if (kind === "exempt") {
        state.collapsedCards.delete("exempt");
        renderInspector();
        window.requestAnimationFrame(() => {
          const card = document.querySelector('#er-insp-body [data-toggle-card="exempt"]')?.closest(".er-card") as HTMLElement | null;
          card?.scrollIntoView({ behavior: "smooth", block: "nearest" });
          flashElement(card);
        });
        return;
      }

      if (kind === "bridge") {
        const declEl = document.getElementById(`er-esl-decl-${target}`);
        if (declEl && declEl !== eslTokBtn) {
          declEl.scrollIntoView({ behavior: "smooth", block: "nearest" });
          flashElement(declEl);
        } else {
          const ord = Number(eslTokBtn.dataset.claimOrd || "0");
          const c = claimByOrd.get(ord);
          state.formalMode = c?.sem ? "eigentt" : "cnl";
          renderInspector();
          window.requestAnimationFrame(() => {
            flashElement(document.getElementById(`er-claim-anchor-${ord}`));
          });
        }
        return;
      }

      if (kind === "concl_self") {
        const ord = Number(eslTokBtn.dataset.claimOrd || "0");
        const cu = unitByOrd.get(ord);
        const argToggle = document.querySelector('#er-insp-body [data-toggle-card="arg"]');
        if (argToggle && cu?.depends?.length) {
          state.collapsedCards.delete("arg");
          renderInspector();
          window.requestAnimationFrame(() => {
            const card = document.querySelector('#er-insp-body [data-toggle-card="arg"]')?.closest(".er-card") as HTMLElement | null;
            card?.scrollIntoView({ behavior: "smooth", block: "nearest" });
            flashElement(card);
          });
        } else {
          const c = claimByOrd.get(ord);
          state.formalMode = c?.sem ? "eigentt" : "cnl";
          renderInspector();
          window.requestAnimationFrame(() => {
            flashElement(document.getElementById(`er-claim-anchor-${ord}`));
          });
        }
        return;
      }
    }

    const fmodeBtn = el.closest("[data-fmode]") as HTMLElement | null;
    if (fmodeBtn?.dataset.fmode) {
      hideHelpPopNow();
      state.formalMode = fmodeBtn.dataset.fmode as FormalMode;
      renderInspector();
      return;
    }

    const jumpU = el.closest("[data-jump-unit]") as HTMLElement | null;
    if (jumpU?.dataset.jumpUnit) {
      hideHelpPopNow();
      selectUnit(jumpU.dataset.jumpUnit, true);
      window.requestAnimationFrame(() => {
        flashElement(document.getElementById(`unit-${jumpU.dataset.jumpUnit}`));
      });
      return;
    }

    const jumpPubU = el.closest("[data-jump-pub-unit]") as HTMLElement | null;
    if (jumpPubU?.dataset.jumpPubUnit) {
      hideHelpPopNow();
      selectUnit(jumpPubU.dataset.jumpPubUnit, true);
      return;
    }

    const jumpBib = el.closest("[data-jump-bib]") as HTMLElement | null;
    if (jumpBib?.dataset.jumpBib) {
      hideHelpPopNow();
      const rid = jumpBib.dataset.jumpBib;
      if (state.tab !== "pub") switchTab("pub");
      window.requestAnimationFrame(() => {
        const bibEl = document.getElementById(`bib-${rid}`);
        bibEl?.scrollIntoView({ behavior: "smooth", block: "center" });
        flashElement(bibEl);
      });
      return;
    }

    const discChip = el.closest("[data-disc-unit]") as HTMLElement | null;
    if (discChip?.dataset.discUnit) {
      selectUnit(discChip.dataset.discUnit, true);
      return;
    }

    const togW = el.closest("[data-toggle-warrant]") as HTMLElement | null;
    if (togW?.dataset.toggleWarrant) {
      hideHelpPopNow();
      const wid = togW.dataset.toggleWarrant;
      if (state.disabledWarrants.has(wid)) state.disabledWarrants.delete(wid);
      else state.disabledWarrants.add(wid);
      syncAll();
      return;
    }

    const dagNodeBtn = el.closest("[data-dag-node]") as HTMLElement | null;
    if (dagNodeBtn?.dataset.dagNode) {
      state.selectedNodeId = dagNodeBtn.dataset.dagNode;
      state.showAllGroundedUnits = false;
      syncAll();
      return;
    }

    const selNodeBtn = el.closest("[data-select-node]") as HTMLElement | null;
    if (selNodeBtn?.dataset.selectNode) {
      const nid = selNodeBtn.dataset.selectNode;
      state.selectedNodeId = nid;
      state.showAllGroundedUnits = false;
      if (state.tab === "pub") {
        const firstU = nodesById.get(nid)?.units[0]?.unit_curie;
        if (firstU) selectUnit(firstU, true);
      } else {
        syncAll();
      }
      return;
    }

    const openDag = el.closest("[data-open-dag]") as HTMLElement | null;
    if (openDag?.dataset.openDag) {
      hideHelpPopNow();
      state.selectedNodeId = openDag.dataset.openDag;
      state.showAllGroundedUnits = false;
      switchTab("dag");
      window.requestAnimationFrame(() => {
        const dn = document.getElementById(`dagnode-${state.selectedNodeId}`);
        dn?.scrollIntoView({ behavior: "smooth", block: "center" });
        flashElement(dn);
      });
      return;
    }

    const openData = el.closest("[data-open-data]") as HTMLElement | null;
    if (openData?.dataset.openData) {
      hideHelpPopNow();
      state.dataFilter = "warrants";
      state.selectedDataItemId = openData.dataset.openData;
      switchTab("data");
      return;
    }

    const catBtn = el.closest("[data-cat]") as HTMLElement | null;
    if (catBtn?.dataset.cat) {
      state.dataFilter = catBtn.dataset.cat as DataCatFilter;
      renderDataWorkbench();
      return;
    }

    const dataItem = el.closest("[data-data-id]") as HTMLElement | null;
    if (dataItem?.dataset.dataId) {
      state.selectedDataItemId = dataItem.dataset.dataId;
      renderDataWorkbench();
      return;
    }

    const copyBtn = el.closest("[data-copy-hash]") as HTMLElement | null;
    if (copyBtn?.dataset.copyHash) {
      copyText(copyBtn.dataset.copyHash, "SHA-256 fingerprint copied");
      return;
    }
  });

  // Hover on DAG nodes for live ancestor/descendant wire illumination
  const dagStagesEl = document.getElementById("er-dag-stages")!;
  dagStagesEl.addEventListener("mouseover", (ev) => {
    const nEl = (ev.target as HTMLElement).closest("[data-dag-node]") as HTMLElement | null;
    const nid = nEl?.dataset.dagNode || null;
    if (nid !== state.hoveredNodeId) {
      state.hoveredNodeId = nid;
      renderArgumentMap();
    }
  });
  dagStagesEl.addEventListener("mouseleave", () => {
    if (state.hoveredNodeId !== null) {
      state.hoveredNodeId = null;
      renderArgumentMap();
    }
  });

  document.getElementById("er-btn-disc")?.addEventListener("click", () => {
    state.discrepancyLens = !state.discrepancyLens;
    if (state.discrepancyLens && !unitsById.get(state.selectedUnitId)?.disc) {
      selectUnit(bundle.discrepancies[0].primary_unit, true);
    } else {
      syncAll();
    }
  });

  document.getElementById("er-btn-focus")?.addEventListener("click", () => {
    state.focusMode = !state.focusMode;
    syncAll();
  });

  document.getElementById("er-btn-paper-theme")?.addEventListener("click", () => {
    state.darkPaper = !state.darkPaper;
    syncToolbar();
  });

  document.getElementById("er-btn-split")?.addEventListener("click", () => {
    state.splitMode =
      state.splitMode === "auto" ? "stack" : state.splitMode === "stack" ? "side" : "auto";
    syncToolbar();
    if (state.tab === "dag") window.requestAnimationFrame(drawArgumentEdges);
  });

  // Draggable split divider between primary pane and Inspector
  const splitter = document.getElementById("er-splitter")!;
  const workspaceEl = document.getElementById("er-workspace")!;
  let draggingSplit = false;

  function isWorkspaceStacked(): boolean {
    return getComputedStyle(workspaceEl).flexDirection === "column";
  }

  splitter.addEventListener("pointerdown", (ev) => {
    draggingSplit = true;
    splitter.classList.add("is-dragging");
    splitter.setPointerCapture(ev.pointerId);
    ev.preventDefault();
  });

  splitter.addEventListener("pointermove", (ev) => {
    if (!draggingSplit) return;
    const rect = workspaceEl.getBoundingClientRect();
    if (isWorkspaceStacked()) {
      const inspPct = Math.min(76, Math.max(20, ((rect.bottom - ev.clientY) / Math.max(1, rect.height)) * 100));
      workspaceEl.style.setProperty("--er-insp-vsize", `${inspPct.toFixed(1)}%`);
    } else {
      const inspPct = Math.min(68, Math.max(26, ((rect.right - ev.clientX) / Math.max(1, rect.width)) * 100));
      workspaceEl.style.setProperty("--er-insp-size", `${inspPct.toFixed(1)}%`);
    }
    if (state.tab === "dag") window.requestAnimationFrame(drawArgumentEdges);
  });

  const endSplitDrag = (ev: PointerEvent) => {
    if (!draggingSplit) return;
    draggingSplit = false;
    splitter.classList.remove("is-dragging");
    if (splitter.hasPointerCapture(ev.pointerId)) {
      splitter.releasePointerCapture(ev.pointerId);
    }
  };
  splitter.addEventListener("pointerup", endSplitDrag);
  splitter.addEventListener("pointercancel", endSplitDrag);
  splitter.addEventListener("dblclick", () => {
    workspaceEl.style.setProperty("--er-insp-size", "42%");
    workspaceEl.style.setProperty("--er-insp-vsize", "46%");
    if (state.tab === "dag") window.requestAnimationFrame(drawArgumentEdges);
  });

  document.getElementById("er-btn-reset-cf")?.addEventListener("click", () => {
    state.disabledWarrants.clear();
    syncAll();
    showToast("All warrants & bridges restored");
  });

  document.getElementById("er-sec-jump")?.addEventListener("change", (ev) => {
    const sid = (ev.target as HTMLSelectElement).value;
    const target = document.getElementById(`sec-${sid}`);
    target?.scrollIntoView({ behavior: "smooth", block: "start" });
  });

  document.getElementById("er-search-input")?.addEventListener("input", (ev) => {
    state.searchQuery = (ev.target as HTMLInputElement).value;
    updatePublicationHighlights();
  });

  function setWelcomeOpen(open: boolean): void {
    state.welcomeOpen = open;
    document.getElementById("er-welcome-backdrop")?.classList.toggle("er-hidden", !open);
  }

  document.getElementById("er-btn-welcome")?.addEventListener("click", () => {
    setWelcomeOpen(true);
  });
  document.getElementById("er-welcome-close")?.addEventListener("click", () => {
    setWelcomeOpen(false);
  });
  document.getElementById("er-welcome-start")?.addEventListener("click", () => {
    setWelcomeOpen(false);
  });
  document.getElementById("er-welcome-backdrop")?.addEventListener("click", (ev) => {
    if (ev.target === ev.currentTarget) {
      setWelcomeOpen(false);
    }
  });

  // Keyboard navigation (`Escape` closes welcome modal; `j` / `k` or `ArrowDown` / `ArrowUp` steps sentences)
  window.addEventListener("keydown", (ev) => {
    if (ev.key === "Escape" && state.welcomeOpen) {
      ev.preventDefault();
      setWelcomeOpen(false);
      return;
    }
    const tag = (ev.target as HTMLElement)?.tagName;
    if (tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA") return;
    if (state.welcomeOpen) return;
    if (state.tab !== "pub") return;
    if (ev.key === "j" || ev.key === "ArrowDown") {
      ev.preventDefault();
      const idx = unitOrder.indexOf(state.selectedUnitId);
      if (idx >= 0 && idx + 1 < unitOrder.length) {
        selectUnit(unitOrder[idx + 1], true);
      }
    } else if (ev.key === "k" || ev.key === "ArrowUp") {
      ev.preventDefault();
      const idx = unitOrder.indexOf(state.selectedUnitId);
      if (idx > 0) {
        selectUnit(unitOrder[idx - 1], true);
      }
    }
  });

  window.addEventListener("resize", () => {
    if (state.tab === "dag") window.requestAnimationFrame(drawArgumentEdges);
  });

  // Initial mount
  buildPublicationDOM();
  syncAll();
}
