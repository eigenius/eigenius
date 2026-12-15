#!/usr/bin/env python3
"""Generate the grounds of every prose claim, the compression records and the exemptions.

Each parsed proposition `P_k` in `wrn-prose-claims.esl` (`wrn_prose:claim_k`) gets a
kernel-checked `justification:Conclusion` (`wrn_bridge:concl_claim_k`) of
`justification:Grounds(P_k)`. Its term is one of three kinds (see GROUND KINDS below):

- `authors`: the authors state the sentence; the encoder declares the reading
  (`wrn_bridge:reading_claim_k`).
- `chain`: the sentence states results the chain establishes; the encoder declares the
  readout (`wrn_bridge:readout_claim_k`) and the term applies it to the grounds of those
  results, read from `chain/` by `chain_terms`. No grounds term is written in this file.
- `citation`: the sentence restates a claim imported from a cited reference
  (`wrn_bridge:citing_claim_k`).

Also emitted: D103 §7.2 `align:CompressionRecord`s (`wrn_bridge:comp_*`) for the abstract
thesis claims, the figure titles and the discussion synthesis claims, and
`align:ExemptionRecord`s (`wrn_bridge:exempt_*`) for compliance, availability and
supplementary-label units.
"""

from __future__ import annotations

import json
import re
from dataclasses import dataclass
from pathlib import Path

import chain_terms

PROSE_DIR = Path(__file__).resolve().parent
ALIGN_JSON = PROSE_DIR / "cnl-alignment.json"
PROSE_CLAIMS_ESL = PROSE_DIR / "wrn-prose-claims.esl"
OUT_ESL = PROSE_DIR / "wrn-claim-bridges.esl"
OUT_SUMMARY_JSON = PROSE_DIR / "claim-bridge-summary.json"

TIMESTAMP = "2026-11-30T18:15:00Z"


def esc(s: str) -> str:
    return s.replace("\\", "\\\\").replace('"', '\\"')


def extract_claim_propositions(esl_text: str) -> dict[int, str]:
    """Extract `{ordinal: term_esl}` verbatim from `wrn-prose-claims.esl`."""
    props: dict[int, str] = {}
    marker = "eigentt:proposition = type_expr("
    for m in re.finditer(r"^resource wrn_prose:claim_(\d+)\b", esl_text, re.M):
        k = int(m.group(1))
        tp = esl_text.find(marker, m.end())
        if tp == -1:
            raise ValueError(f"Missing eigentt:proposition for claim_{k}")
        start = tp + len(marker)
        depth = 1
        i = start
        in_str = False
        while i < len(esl_text) and depth > 0:
            ch = esl_text[i]
            if in_str:
                if ch == "\\" and i + 1 < len(esl_text):
                    i += 2
                    continue
                if ch == '"':
                    in_str = False
            else:
                if ch == '"':
                    in_str = True
                elif ch == "(":
                    depth += 1
                elif ch == ")":
                    depth -= 1
            i += 1
        if depth != 0:
            raise ValueError(f"Unbalanced parentheses in claim_{k}")
        props[k] = esl_text[start : i - 1].strip()
    return props


# ── Evidence threads ─────────────────────────────────────────────────────────
# One entry per argument node of the reader. `chain_anchor` names the chain resource the
# thread stands for. For a `justification:Conclusion` the grounds term and the proposition
# are read from the chain (`chain_terms`); nothing here restates them. A thread that is one
# leaf (a literature claim, the hypothesis, the pinned table) gives that leaf's proposition
# as `premise`. `label` describes the evidence and must match the chain conclusion.

PROOF_THREADS: dict[str, dict] = {
    "lit_synthetic_lethality": {
        "label": "CiTO literature warrant [1]: synthetic lethality exploitable for cancer therapy",
        "tier": "literature_warrant",
        "chain_anchor": "urn:eigenius:pub:wrn:lit:lit_synthetic_lethality",
        "premise": 'litclaim:SyntheticLethalityExploitable("anticancer_therapy")',
    },
    "h1_msi_vulnerability": {
        "label": "Declared MSI/dMMR synthetic-lethal vulnerability hypothesis (wrn:h1)",
        "tier": "declared_hypothesis",
        "chain_anchor": "urn:eigenius:pub:wrn:h1",
        "premise": 'onco:SelectivelyEssential("some_gene", "MSI")',
    },
    "dd_achilles": {
        "label": "Wrapped-R limma moderated-t CRISPR-CERES differential dependency in Project Achilles (Fig 1c, Q = 4.81e-24)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_dd_achilles",
    },
    "dd_drive": {
        "label": "Wrapped-R limma moderated-t RNAi DEMETER2 differential dependency in Project DRIVE (Fig 1c, Q = 1.46e-45)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_dd_drive",
    },
    "dd_gdsc_pcr": {
        "label": "Wrapped-R limma moderated-t under GDSC multiplex-PCR MSI calls in Achilles (Q = 4.66e-20) & DRIVE (Q = 3.66e-28, ED Fig 1b)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_dd_gdsc_two_screen",
    },
    "pcr_msi_recomputed": {
        "label": "Kernel-recomputed GDSC multiplex-PCR MSI-H vs MSS/MSI-L WRN dependency Wilcoxons in Achilles (19 vs 292) & DRIVE (23 vs 253, ED Fig 1b)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_pcr_msi_recomputed",
    },
    "msi_classification_and_omics": {
        "label": "Pinned Supplementary Table 1 MSI, MMR-loss, and dependency annotations (1,415 cell lines)",
        "tier": "pinned_dataset_observation",
        "chain_anchor": "urn:eigenius:ingest:file:eebd460257982a98cf6ce9f14e189ae0c4398a686f4181bc037c5591e87243f2",
        "premise": 'core:Asserts("urn:eigenius:ingest:file:eebd460257982a98cf6ce9f14e189ae0c4398a686f4181bc037c5591e87243f2")',
    },
    "screened_cohort_counts": {
        "label": "Kernel-verified fold (`eigentt:reduce`) over observed 680-line screened cohort in Supplementary Table 1: 51 unique MSI & 541 unique MSS cell lines (3 indeterminate excluded)",
        "tier": "verified_cohort_reduction",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_obs_screened_counts",
    },
    "wrn_selective_recomputed": {
        "label": "WRN selectively essential in MSI on any of four grounds: kernel-recomputed Wilcoxon in MSI-predominant lineages (ED Fig 2a, n = 37 vs 91); two-screen limma discovery rule (Fig 1c); two-screen limma under GDSC PCR MSI calls (ED Fig 1b); kernel-recomputed Wilcoxons under GDSC PCR MSI calls",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_wrn_selective",
    },
    "recq_recomputed": {
        "label": "Kernel-recomputed RecQ helicase family WRN Wilcoxon test + family-uniqueness rule (ED Fig 1c, n = 32 vs 413)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_recq_recomputed",
    },
    "biomarker_recomputed": {
        "label": "MSI strong biomarker (ED Fig 1d-e, n = 37 vs 91) on either ground: verified exact-rational cohort fold (PPV = 27/37 >= 0.70r & sensitivity = 27/27 >= 0.90r) or kernel-recomputed ClassificationAnalysisPlan",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_biomarker_recomputed",
    },
    "biomarker_lineage_recomputed": {
        "label": "Kernel-recomputed MSI biomarker lineage-delineation precision Wilcoxon (ED Fig 1d-e, 27/37 predominant vs 2/14 rare, P = 1.8e-4) over the all-lineage biomarker result",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_biomarker_lineage_recomputed",
    },
    "lineage_mutator_recomputed": {
        "label": "Kernel-recomputed MSI-predominant vs rare-lineage microsatellite deletion load Wilcoxon (ED Fig 2b, P = 1.7e-9)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_lineage_mutator_recomputed",
    },
    "lineage_dep_recomputed": {
        "label": "Kernel-recomputed predominant-lineage vs rare-lineage MSI WRN dependency Wilcoxon (ED Fig 2c, n = 37 vs 14, P = 1.1e-5)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_lineage_dep_recomputed",
    },
    "refine_recomputed": {
        "label": "Kernel-recomputed Spearman correlation between MS deletion load and WRN dependency across all MSI lines (ED Fig 2c, n = 51)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_refine_recomputed",
    },
    "refine_common_recomputed": {
        "label": "Kernel-recomputed Spearman correlation between MS deletions and WRN dependency in MSI-predominant lineages (ED Fig 2d, n = 37, rho = -0.57)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_refine_common_recomputed",
    },
    "val_recomputed": {
        "label": "Competitive-growth viability loss in KM12 & OVK18 (ED Fig 3b) under either analysis: kernel-recomputed two-way ANOVAs with guide as fixed effect (P = 2.74e-19, 1.2e-7) or wrapped-R lme4 likelihood-ratio tests with guide as random effect",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_val_recomputed",
    },
    "ontarget_rescue_wt": {
        "label": "Kernel-recomputed sgWRN-EIJ wild-type WRN cDNA rescue t-test (Fig 2c, P = 2.4e-7) + on-target specificity rule over the competitive-growth viability loss",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_ontarget",
    },
    "wrn_catalytic_disjoint": {
        "label": "Kernel-verified WRN catalytic domain disjointness & allele apartness: E84A (aa 84 in exonuclease [38, 236]) != K577M (aa 577 in helicase [500, 859]), 236 < 500",
        "tier": "verified_formal_proof",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_wrn_catalytic_disjoint",
    },
    "wrn_separable_mutants": {
        "label": "Verified WRN exonuclease/helicase domain disjointness (V-STRUCT) paired with Swanson et al. 2004 [14] biochemical separability of E84A and K577M",
        "tier": "verified_plus_literature_warrant",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_wrn_separable_mutants",
    },
    "exo_dispensable_recomputed": {
        "label": "Kernel-recomputed exonuclease-dead E84A WRN cDNA rescue (Fig 2c, P = 3.4e-6) + verified/Swanson [14] separable-mutant dissection + the on-target wild-type rescue",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_exo_dispensable",
    },
    "helicase_required": {
        "label": "Declared helicase-dead K577M non-rescue readout (Fig 2c) + verified/Swanson [14] separable-mutant dissection + the on-target wild-type rescue",
        "tier": "experimental_design_deduction",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_helicase_required",
    },
    "invivo_xenograft_lme4": {
        "label": "Wrapped-R lme4 random-slope mixed-model LRT & negative Dox slope on KM12 shWRN1 xenografts (Fig 2d, 73 obs, P = 0.048)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_vivo",
    },
    "invivo_seed_control": {
        "label": "C911 seed-matched shRNA control deduction over the KM12 xenograft growth impairment (Fig 2d) + Buehler 2012 [16]",
        "tier": "experimental_design_deduction",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_vivo_ontarget",
    },
    "cellcycle_recomputed": {
        "label": "Kernel-recomputed EdU S-phase two-way ANOVAs across KM12, SW48, and OVK18 (ED Fig 4b)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_cellcycle_recomputed",
    },
    "apoptosis_recomputed": {
        "label": "Apoptosis after WRN loss on either ground: kernel-recomputed Annexin V / PI two-way ANOVAs across KM12, SW48, and OVK18 with CRISPR (ED Fig 4c) or the kernel-recomputed shRNA apoptotic-fraction Welch test in KM12 (ED Fig 4d)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_apoptosis_recomputed",
    },
    "gsea_rnaseq": {
        "label": "Wrapped-R limma-voom + fgsea Hallmark mRNA-seq GSEA on WRN-silenced MSI cells (Fig 3a, GEO GSE126464)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_gsea_transcriptional",
    },
    "p53_activation_and_gsea": {
        "label": "Wrapped-R emmeans nuclear p-p53(S15) & p21 IF over 175,974 cells (ED Fig 5b/d/f) + Loughery 2014 [17]",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_p53_activation",
    },
    "p53_modulates_recomputed": {
        "label": "Kernel-recomputed TP53-intact vs TP53-impaired MSI WRN dependency Wilcoxon (ED Fig 5g, n = 23 vs 13, P = 0.02) over WRN's selective essentiality in MSI",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_p53_modulates",
    },
    "dsb_gh2ax_recomputed": {
        "label": "Double-strand breaks after WRN loss on either ground: wrapped-R per-cell nuclear gamma-H2AX intensity emmeans interaction in OVK18 vs ES2 (ED Fig 6c, 32,882 cells) or wrapped-R Apple-53BP1 foci interaction lm (ED Fig 6f/h)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_dsb",
    },
    "ddr_signaling_recomputed": {
        "label": "Wrapped-R per-cell nuclear phospho-ATM(S1981) foci interaction lm (ED Fig 7b/d, 191,241 cells)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_ddr_signaling",
    },
    "not_telomere_fish": {
        "label": "Declared telomere PNA-FISH metaphase readout ruling out telomeric fusion/loss defect (Fig 4d-e, ED Fig 8a)",
        "tier": "experimental_design_deduction",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_not_telomere",
    },
    "coloc_recomputed": {
        "label": "Kernel-recomputed WRN-fibrillarin Pearson colocalization t-test in MSI vs MSS cells (ED Fig 8d, P = 3.2e-8)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_coloc_recomputed",
    },
    "rpl22l1_paralog_hit": {
        "label": "Wrapped-R limma moderated-t ranking RPL22L1 #2 genome-wide in Achilles (Q = 4.50e-12) & DRIVE (Q = 1.48e-26, Fig 1c)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_rpl22l1_two_screen",
    },
    "paralog_recomputed": {
        "label": "Wrapped-R single-gene-loss linear regression over 1.6 GB DepMap omics container (ED Fig 9a, worst P ~ 1e-58)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_paralog",
    },
    "hcr_recomputed": {
        "label": "Kernel-recomputed FM-HCR plasmid mismatch-repair reactivation t-test in HCT116 Ch3+5 (ED Fig 10a, P = 2.3e-3)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_hcr_recomputed",
    },
    "mmr_restoration_recomputed": {
        "label": "Kernel-recomputed 7-day viability HCT116 Ch3+5 MMR restoration & MLH1-KO re-sensitization crossed ANOVAs (ED Fig 10c, P = 5.7e-20) over the FM-HCR repair-restoration control",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_mmr",
    },
    "mmr_clonogenic_recomputed": {
        "label": "Kernel-recomputed 15-day clonogenic HCT116 Ch3+5 MMR rescue & MLH1-KO reversal crossed ANOVAs (ED Fig 10f, rescue P = 3.59e-6) over the FM-HCR repair-restoration control",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_mmr_clonogenic_recomputed",
    },
    "main_synthesis": {
        "label": "Capstone 7-premise synthesis modus ponens (C-WRN + C-VAL + C-VIVO + D-HELICASE + C-MECH + C-MMR + R-PARALOG -> SyntheticLethal)",
        "tier": "capstone_synthesis",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_main",
    },
}


def _load_thread_propositions() -> None:
    """Give each conclusion-anchored thread the proposition its chain conclusion carries."""
    for t in PROOF_THREADS.values():
        name = t["chain_anchor"].rsplit(":", 1)[-1]
        if name.startswith("concl_"):
            t["premise"] = chain_terms.block("wrn:" + name).prop


_load_thread_propositions()

# ── Explicit D103 §7.2 Exempt Discourse Units ────────────────────────────────

EXEMPT_LOCATORS: dict[str, str] = {
    "#methods/cell-line-and-reagents.p0.s9": "Repository availability instruction rather than an empirical experimental claim.",
    "#methods/cell-line-and-reagents.p1.s1": "Institutional informed-consent compliance statement (DFCI IRB governance).",
    "#methods/cell-line-and-reagents.p1.s2": "Institutional Review Board protocol approval statement (DFCI IRB governance).",
    "#methods/cell-line-and-reagents.p1.s3": "Clinical sample de-identification compliance procedure.",
    "#methods/cell-line-and-reagents.p1.s4": "Protected health information (PHI) restricted-database governance statement.",
    "#methods/cell-line-and-reagents.p1.s5": "Institutional medical ethics compliance attestation.",
    "#methods/cell-line-and-reagents.p1.s12": "Prospective external distributor deposition statement.",
    "#methods/in-vivo-xenograft-studies.p0.s0": "Institutional Animal Care and Use Committee (IACUC) protocol approval statement.",
    "#methods/in-vivo-xenograft-studies.p0.s1": "Institutional animal welfare ethics attestation.",
    "#methods/in-vivo-xenograft-studies.p0.s9": "Institutional humane endpoint tumor-volume compliance statement.",
    "#methods/in-vivo-xenograft-studies.p0.s10": "Reporting-summary methodological disclosure (non-blinded study design).",
    "#methods/in-vivo-xenograft-studies.p0.s11": "Reporting-summary methodological disclosure (no prior sample-size power calculation).",
    "#body/code-data-availability.p0.s0": "Publication data-availability pointer to Nature Source Data spreadsheets.",
    "#body/code-data-availability.p0.s1": "Public repository accession pointer (NCBI GEO GSE126464).",
    "#body/code-data-availability.p0.s2": "Public repository hosting pointer (Figshare DepMap datasets).",
    "#body/code-data-availability.p0.s3": "Public repository scope description (Figshare WRN study archive).",
    "#body/code-data-availability.p0.s4": "Public repository publication year metadata.",
    "#body/code-data-availability.p1.s0": "Code availability pointer to public GitHub repository.",
    "#body/code-data-availability.p1.s1": "Portal navigation pointer to the DepMap WRN portal.",
    "#supp/sd1.p0.s0": "Supplementary material navigation label (Nature Research Reporting Summary).",
    "#supp/sd2.p0.s0": "Supplementary material navigation label (Supplementary Information Guide).",
    "#supp/sd3.p0.s0": "Supplementary material navigation label (Supplementary Table 1).",
}


# ════════════════════════════════════════════════════════════════════════════
# GROUND KINDS
# ════════════════════════════════════════════════════════════════════════════
#
# A sentence's grounds say why a reader may rely on it. Three kinds:
#
#   authors     The authors state it. Protocol steps, figure descriptions, replicate counts,
#               interpretation, null results, and results the chain does not establish.
#                   app(declared(reading_claim_k, Asserts(unit) -> P_k),
#                       declared(unit, Asserts(unit)))
#               Leaves: the sentence itself, declared by `wdoc:authors` (the trace is in
#               wrn-document-model.esl), and the encoder's reading of it as P_k.
#
#   chain       The sentence states results or direct dataset observations the chain establishes
#               (CHAIN_READOUTS).
#                   app(declared(readout_claim_k, R1 -> ... -> Rn -> P_k), <grounds of R1>, ...)
#               Each R is a chain conclusion, taken whole with every alternative of its
#               grounds; one plan or program applied to its recorded inputs; or a SHA-256-pinned
#               dataset witnessed by `prov:ObservationTrace` (byte-checked against the pinned
#               slice by `extract/extract_samplesets.py --check`). The term is read from the
#               chain, never written here. A sentence that two analyses of the same data each
#               support carries one readout per analysis, joined by `sum_l`. No sum with the
#               authors ground: the paper argues the sentence from the data, so it is
#               unsupported once every alternative is withdrawn.
#
#   citation    The sentence restates cited prior work that chain/02-literature.esl carries
#               as a warrant with an imported claim L (CITATION_READOUTS).
#                   app(declared(citing_claim_k, L -> P_k), declared(warrant, L))
#               A cited sentence whose reference has no imported claim is `authors`.
#
# `assign_thread` only files a sentence under a topic. It supplies no premise.
#
# Open, 2026-12-12:
#   - authors ground as ONE leaf (re-attribute wrn_prose:claim_k to wdoc:authors) instead of
#     sentence + reading. Follow-up comparison requested; the second opinion argues against
#     it: the authors wrote the sentence, not the reading the ranker selected.
#   - null results ("spared", "no significant increase") are `authors`; revisit.

@dataclass(frozen=True)
class Result:
    """A result or observed dataset the chain establishes, cited by a sentence."""

    curie: str
    block: chain_terms.Block
    kind: str  # "conclusion" | "applied" | "observed"

    @property
    def whole(self) -> bool:
        return self.kind == "conclusion"


def concl(name: str) -> Result:
    """Chain conclusion `wrn:<name>`. The sentence inherits every alternative of its grounds."""
    return Result(f"wrn:{name}", chain_terms.block(f"wrn:{name}"), "conclusion")


def applied(name: str) -> Result:
    """Plan or program declaration `wrn:<name>` applied to its recorded inputs: one statistic."""
    return Result(f"wrn:{name}", chain_terms.applied(f"wrn:{name}"), "applied")


SUPP_TABLE_1_CSV = "urn:eigenius:ingest:file:eebd460257982a98cf6ce9f14e189ae0c4398a686f4181bc037c5591e87243f2"
SOURCEDATA_FIG2_XLSX = "urn:eigenius:ingest:file:e9c006d12398d87a36801d4d2ecee56a9932c3536d3ba780f1bb6234a560c89e"


def observed_dataset(iri: str) -> Result:
    """Direct descriptive readout from SHA-256-pinned dataset `iri` on chain (`core:Asserts(iri)`)."""
    if iri.startswith("urn:eigenius:ingest:file:"):
        curie = f"file:{iri.rsplit(':', 1)[-1]}"
    elif iri.startswith("urn:eigenius:pub:wrn:"):
        curie = f"wrn:{iri.rsplit(':', 1)[-1]}"
    else:
        curie = iri
    return Result(curie, chain_terms.observed(iri), "observed")


def one_of(*alternatives: list[Result]) -> tuple[list[Result], ...]:
    """Several analyses, any one of which supports the sentence."""
    return alternatives


def _plans(*names: str) -> list[Result]:
    return [applied(f"{n}_plan_yields_main_effect") for n in names]


THREAD = None
_ARREST_AND_APOPTOSIS = [concl("concl_cellcycle_recomputed"), concl("concl_apoptosis_recomputed")]

# ordinal -> the chain results the sentence restates.
#   THREAD          the conclusion of the thread the sentence is filed under
#   [r1, r2, ...]   these results jointly: the readout is `R1 -> R2 -> ... -> sentence`
#   one_of(a, b)    either list suffices; each gets its own readout declaration
# A sentence that states a conclusion cites it with `concl`, so it stands while any
# alternative of that conclusion stands. A sentence that states one analysis (#84: the
# 37-vs-91 Wilcoxon readout) cites that plan with `applied` and falls with it.
#
# Reviewed 2026-12-12 by an independent reader against the chain and the data slices. Rules
# the review enforced: a null result is `authors`; a sentence that quotes a number is
# `authors`, because R is a domain proposition and carries no number; a sentence whose data
# no program reads is `authors`; a sentence spanning several results names all of them in R.
# Settled after a second opinion, same rules: #47, #55, #88, #161, #289, #387 are `authors`
# (count, comparator, ratio, organoid, Chk2 blot and genome-wide scope are not in R); #96
# names both results it states; #18 stays on helicase_required, whose status is Declared.
# Second review, 2026-12-12, plus post-review rulings & program closures:
#   #220, #221, #222 -> `chain` (`gsea_rnaseq`): `programs/mechanism/gsea-*.json` now gate
#                       G2M/E2F, APOPTOSIS, and P53_PATHWAY on `padj < 0.05` and emit the
#                       three declared propositions (`08a` verified against R programs).
#   #287             -> `authors`: states gamma-H2AX foci and 53BP1 foci; only the 53BP1 foci
#                       program supports it (gamma-H2AX foci depend on ceiling imputation, F14b).
#   #52              -> `chain` (`dd_gdsc_pcr`): upgraded to two-screen GDSC multiplex-PCR MSI
#                       limma moderated-t across Achilles + DRIVE (`concl_dd_gdsc_two_screen`).
#   #153             -> `chain` (`invivo_xenograft_lme4`): `xenograft-lme4-program.json` now gates
#                       on both LRT `pval < 0.05` and negative `Day:DoxY` slope (`-29.4 mm^3/day`).
#   #146, #189, #191, #410 -> `authors` per rulings (#146 null phrasing; #189 G1/G2-M interpretation
#                       over %S plans; #191 PI staining vs total Annexin-V+PI plans; #410 "abolished"
#                       while one MLH1-KO derivative remains slightly above parental baseline).
# Counterfactual edge calls, 2026-12-12 (docs/08): #14, #17, #163, #194, #236, #442, #443
# state conclusions that now have alternatives (C-WRN, C-VAL, C-APOP, C-DSB) and cite them
# whole; #114 states the two MSI competition-assay effects and carries both analyses of them.
# Direct pinned-dataset observations, 2026-12-13: #47, #48, #85, #86, #90, #259, #478 (over
# pinned Supplementary Table 1 `OBS-MSI`) and #694 (over pinned Fig. 2 Source Data `MOESM3`
# sheet `Fig 2d`) cite `observed_dataset(...)`; `extract/extract_samplesets.py --check`
# enforces byte-level verification of every `observed_dataset` entry against the pinned slices.
CHAIN_READOUTS: dict[int, list[Result] | tuple[list[Result], ...] | None] = {
    # Direct dataset observations (`O`) & verified cohort reductions (`V+O`) over pinned Supplementary Table 1 (`OBS-MSI`) & Fig. 2 Source Data (`MOESM3`).
    47: [concl("concl_obs_screened_counts")],
    48: [concl("concl_obs_indeterminate_excluded")],
    85: [concl("concl_obs_rare_msi_count")],
    86: [concl("concl_obs_rare_msi_partition")],
    90: [concl("concl_obs_rare_msi_mmr_loss")],
    259: [observed_dataset(SUPP_TABLE_1_CSV)],
    478: [observed_dataset(SUPP_TABLE_1_CSV)],
    694: [concl("concl_obs_xenograft_arm_counts")],
    # Pure Verified (`V`): ED Fig. 9a zero-residual dependency difference identity (#392).
    392: [concl("concl_full_explanation_zero_residual")],
    # Verified + Declared (`V+D`): V-STRUCT catalytic domain disjointness + Swanson 2004 [14] (#143, #144, #550).
    143: [concl("concl_wrn_separable_mutants")],
    144: [concl("concl_wrn_separable_mutants")],
    550: [concl("concl_wrn_separable_mutants")],
    # wrn_selective_recomputed. #14 says "in vitro and in vivo": screen result and xenograft.
    14: [concl("concl_wrn_selective"), concl("concl_vivo")],
    66: THREAD,
    84: _plans("wrn_dep"),  # the plan's own readout: 37 MSI vs 91 MSS, MSI-predominant lineages
    # dd_achilles / dd_drive / dd_gdsc_pcr (ED Fig. 1b) / Fig. 1 title (#58)
    50: THREAD, 51: THREAD, 52: THREAD,
    58: [concl("concl_dd_achilles"), concl("concl_dd_drive"), concl("concl_rpl22l1_achilles"), concl("concl_rpl22l1_drive")],
    # lineage_dep_recomputed / biomarker_lineage_recomputed / refine_recomputed / refine_common_recomputed
    89: THREAD,
    91: THREAD,
    # The ED Fig. 2 title: greater mutational burden (ED Fig. 2b) and greater WRN dependency (ED Fig. 2a/c).
    96: _plans("mutator_load", "wrn_dep", "lineage_wrn_dep"),
    94: _plans("wrn_corr"),
    95: _plans("wrn_corr_common"),
    414: _plans("wrn_corr"),
    # val_recomputed: #114 states the two MSI competition-assay effects (ED Fig. 3b), which the
    # published ANOVAs and the guide-as-random-effect lme4 tests each establish from the same data.
    114: one_of(
        _plans("viab_KM12", "viab_OVK18"),
        [concl("concl_viab_KM12_biological"), concl("concl_viab_OVK18_biological")],
    ),
    125: THREAD,
    # ontarget_rescue_wt: #122 states the rescue, #124 the on-target attribution
    122: [concl("concl_rescue_wt_recomputed")],
    124: THREAD,
    # exo_dispensable_recomputed / helicase_required
    19: THREAD, 147: THREAD, 18: THREAD,
    # invivo_xenograft_lme4. #153 is the direct shWRN1 xenograft impairment readout; the Fig. 2 title spans the viability and xenograft results.
    153: THREAD,
    163: [concl("concl_val_recomputed"), concl("concl_vivo")],
    # cellcycle_recomputed / apoptosis_recomputed (#189 and #191 are `authors` per ruling).
    # #190 names Annexin V staining across the three MSI lines: the CRISPR plans, not the shRNA one.
    187: _plans("cc_KM12", "cc_SW48", "cc_OVK18"),
    190: _plans("apop_KM12", "apop_SW48", "apop_OVK18"),
    17: _ARREST_AND_APOPTOSIS, 194: _ARREST_AND_APOPTOSIS, 443: _ARREST_AND_APOPTOSIS,
    # gsea_rnaseq (GEO GSE126464 Hallmark GSEA, Fig. 3a) & p53_activation_and_gsea (ED Fig. 5 IF)
    220: [concl("concl_gsea_proliferation")],
    221: [concl("concl_gsea_apoptosis")],
    222: [concl("concl_gsea_p53")],
    223: [applied("if_ed5_yields_result")],
    226: [applied("if_ed5_yields_result")],
    233: THREAD, 252: THREAD,
    # The Fig. 3 title: arrest, apoptosis and the p53 response.
    236: _ARREST_AND_APOPTOSIS + [concl("concl_p53_activation")],
    # p53_modulates_recomputed
    234: THREAD,
    # dsb_gh2ax_recomputed
    16: THREAD, 296: THREAD, 324: THREAD,
    # ddr_signaling_recomputed / coloc / rpl22l1_paralog_hit (RPL22L1 rank #2 in Achilles & DRIVE, Fig. 1c)
    340: THREAD,
    365: _plans("coloc"),
    382: THREAD,
    # mmr_restoration_recomputed (7-day viability ED Fig. 10c) / mmr_clonogenic_recomputed (15-day clonogenic ED Fig. 10f; #410 is `authors` per ruling) / hcr_recomputed
    405: _plans("mmr_rescue"),
    406: _plans("mmr_resens1", "mmr_resens2"),
    408: [concl("concl_mmr_restoration_recomputed")],
    409: _plans("mmr_clono_rescue"),
    411: THREAD, 423: THREAD, 399: THREAD,
    # main_synthesis
    20: THREAD,
    # "induces DSBs and activates DSB responses"
    442: [concl("concl_dsb"), concl("concl_ddr_signaling")],
}


def chain_ground(k: int, alternatives: tuple[list[Result], ...]) -> tuple[list[dict], list[str], str]:
    """Readout declarations, alias lines and grounds term for a sentence stating chain results.

    One readout per alternative: `R1 -> ... -> Rn -> P_CLAIM`, applied to the grounds of each
    R in turn. Each result's aliases are prefixed so two results never share a name.
    """
    several = len(alternatives) > 1
    readouts, alias_lines, terms = [], [], []
    for a, results in enumerate(alternatives, 1):
        name = f"readout_claim_{k}" if a == 1 else f"readout_claim_{k}_alt{a}"
        tag = "B_READOUT" if a == 1 else f"B_READOUT_ALT{a}"
        blocks = [res.block.prefixed(f"A{a}R{r}_" if several else f"R{r}_") for r, res in enumerate(results, 1)]
        # No parentheses round the premise: `A -> B -> P` takes A and B in turn.
        premise = " -> ".join(
            f"({b.prop})" if len(chain_terms.split_top(b.prop, "->")) > 1 else b.prop for b in blocks
        )
        term = f"declared({tag}, {premise} -> P_CLAIM)"
        for b in blocks:
            alias_lines += b.alias_lines()
            term = f"app({term}, {b.term})"
        alias_lines.append(f'{tag} = "urn:eigenius:pub:wrn-bridge:{name}"')
        readouts.append(
            {
                "curie": f"wrn_bridge:{name}",
                "premise": premise,
                "results": [{"curie": res.curie, "whole": res.whole, "kind": res.kind} for res in results],
            }
        )
        terms.append(term)
    cert = terms[0]
    for t in terms[1:]:
        cert = f"sum_l({cert}, {t})"
    return readouts, alias_lines, cert


# Literature warrants of chain/02-literature.esl that carry an imported claim.
LIT_WARRANTS: dict[str, tuple[str, str]] = {
    "lit_synthetic_lethality": ("1", 'litclaim:SyntheticLethalityExploitable("anticancer_therapy")'),
    "lit_wrn_separable": ("14", 'litclaim:WRNActivitiesSeparable("WRN")'),
    "lit_c911_design": ("16", 'litclaim:C911ControlIsValid("shRNA")'),
    "lit_ps15_readout": ("17", 'litclaim:pS15MarksP53Activation("p53")'),
    "lit_wrn_nucleolar": ("20", 'litclaim:WRNNucleolarDynamics("WRN")'),
    "lit_drive_data": ("11", 'litclaim:DRIVEDependencyDataset("DRIVE")'),
}

# ordinal -> literature warrant whose imported claim the sentence restates. A sentence that
# says what THIS study did with a cited method or dataset is `authors`, not a restatement.
# #152 (describes this study's C911 reagent) and #455 (says which data this study used) are
# `authors`. #39, #278, #279 are `authors`: "398 cell lines" and the ATM/ATR kinases are not in the
# imported propositions. #367 is kept as a paraphrase of WRNNucleolarDynamics.
CITATION_READOUTS: dict[int, str] = {
    4: "lit_synthetic_lethality",
    141: "lit_wrn_separable",
    224: "lit_ps15_readout",
    367: "lit_wrn_nucleolar",
}


def authors_ground(k: int, unit_iri: str, term_k: str) -> tuple[list[str], str]:
    """Aliases and grounds term for "the authors state sentence k"."""
    aliases = [
        f'A_UNIT = "{unit_iri}"',
        "A_SAID = core:Asserts(A_UNIT)",
        f'A_READING = "urn:eigenius:pub:wrn-bridge:reading_claim_{k}"',
        f"P_CLAIM = {term_k}",
    ]
    return aliases, "app(declared(A_READING, A_SAID -> P_CLAIM), declared(A_UNIT, A_SAID))"


def assign_thread(ordinal: int, locator: str) -> str:
    """Deterministic mapping of each non-exempt CNL ordinal/locator to its evidence thread."""
    # Fine-grained per-ordinal overrides where a single sentence unit splits across two threads
    ordinal_overrides = {
        16: "dsb_gh2ax_recomputed",
        17: "apoptosis_recomputed",
        18: "helicase_required",
        19: "exo_dispensable_recomputed",
        35: "h1_msi_vulnerability",
        39: "dd_drive",
        46: "pcr_msi_recomputed",
        47: "screened_cohort_counts",
        48: "screened_cohort_counts",
        51: "dd_drive",
        52: "dd_gdsc_pcr",
        63: "pcr_msi_recomputed",
        65: "dd_drive",
        89: "lineage_dep_recomputed",
        90: "lineage_dep_recomputed",
        91: "biomarker_lineage_recomputed",
        95: "refine_common_recomputed",
        140: "helicase_required",
        141: "wrn_catalytic_disjoint",
        142: "wrn_catalytic_disjoint",
        143: "wrn_separable_mutants",
        144: "wrn_separable_mutants",
        145: "helicase_required",
        148: "helicase_required",
        149: "helicase_required",
        152: "invivo_seed_control",
        154: "invivo_seed_control",
        174: "invivo_seed_control",
        190: "apoptosis_recomputed",
        191: "apoptosis_recomputed",
        193: "apoptosis_recomputed",
        220: "gsea_rnaseq",
        221: "gsea_rnaseq",
        222: "gsea_rnaseq",
        318: "not_telomere_fish",
        319: "mmr_restoration_recomputed",
        321: "mmr_restoration_recomputed",
        322: "not_telomere_fish",
        382: "rpl22l1_paralog_hit",
        383: "rpl22l1_paralog_hit",
        399: "hcr_recomputed",
        409: "mmr_clonogenic_recomputed",
        410: "mmr_clonogenic_recomputed",
        424: "hcr_recomputed",
        425: "hcr_recomputed",
        426: "hcr_recomputed",
        427: "hcr_recomputed",
        441: "hcr_recomputed",
        548: "wrn_separable_mutants",
        549: "wrn_separable_mutants",
        550: "wrn_separable_mutants",
        551: "wrn_separable_mutants",
        552: "wrn_catalytic_disjoint",
        553: "wrn_separable_mutants",
    }
    if ordinal in ordinal_overrides:
        return ordinal_overrides[ordinal]

    # Abstract
    if locator.startswith("#abstract.p0.s0") or locator.startswith("#abstract.p0.s1") or locator.startswith("#abstract.p0.s2"):
        return "lit_synthetic_lethality"
    if locator.startswith("#abstract.p0.s3"):
        return "h1_msi_vulnerability"
    if locator.startswith("#abstract.p0.s4"):
        return "wrn_selective_recomputed"
    if locator.startswith("#abstract.p0.s7"):
        return "main_synthesis"

    # Body §p0 (Introduction)
    if locator in {"#body.p0.s4", "#body.p0.s5"}:
        return "lit_synthetic_lethality"
    if locator.startswith("#body.p0."):
        return "h1_msi_vulnerability"

    # Body §p1-p2 + Fig 1 + ED Fig 1
    if locator in {"#body.p1.s0", "#body.p1.s1", "#body.p2.s0"}:
        return "dd_achilles"
    if locator == "#body.p2.s1":
        return "dd_gdsc_pcr"
    if locator in {"#body.p1.s2", "#body.p1.s3", "#body.p1.s4"}:
        return "msi_classification_and_omics"
    if locator == "#body.p2.s2":
        return "recq_recomputed"
    if locator == "#body.p2.s3":
        return "biomarker_recomputed"
    if locator == "#fig1.p0.s0":
        return "wrn_selective_recomputed"
    if locator in {"#fig1.p1.s3", "#fig1.p1.s4"}:
        return "msi_classification_and_omics"
    if locator.startswith("#fig1.p1."):
        return "dd_achilles"
    if locator == "#ed-fig1.p0.s0":
        return "wrn_selective_recomputed"
    if locator == "#ed-fig1.p1.s2":
        return "dd_gdsc_pcr"
    if locator in {"#ed-fig1.p1.s0", "#ed-fig1.p1.s1"}:
        return "msi_classification_and_omics"
    if locator in {"#ed-fig1.p1.s3", "#ed-fig1.p1.s4", "#ed-fig1.p1.s5", "#ed-fig1.p1.s6"}:
        return "recq_recomputed"
    if locator in {"#ed-fig1.p1.s7", "#ed-fig1.p1.s8"}:
        return "biomarker_lineage_recomputed"
    if locator.startswith("#ed-fig1.p1."):
        return "biomarker_recomputed"

    # Body §p3 + ED Fig 2 (Lineage & mutator load)
    if locator == "#body.p3.s1":
        return "wrn_selective_recomputed"
    if locator == "#body.p3.s4":
        return "lineage_dep_recomputed"
    if locator == "#body.p3.s5":
        return "biomarker_lineage_recomputed"
    if locator == "#body.p3.s7":
        return "refine_recomputed"
    if locator.startswith("#body.p3."):
        return "lineage_mutator_recomputed"
    if locator == "#ed-fig2.p0.s0":
        return "lineage_mutator_recomputed"
    if locator in {"#ed-fig2.p1.s0", "#ed-fig2.p1.s1", "#ed-fig2.p1.s2"}:
        return "wrn_selective_recomputed"
    if locator in {"#ed-fig2.p1.s3", "#ed-fig2.p1.s4", "#ed-fig2.p1.s5", "#ed-fig2.p1.s6"}:
        return "lineage_mutator_recomputed"
    if locator in {"#ed-fig2.p1.s9", "#ed-fig2.p1.s10"}:
        return "refine_common_recomputed"
    if locator.startswith("#ed-fig2.p1."):
        return "refine_recomputed"

    # Body §p4-p6 + ED Fig 3 + Fig 2 (Wet-lab validation, rescue, helicase/exo, in vivo)
    if locator in {"#body.p4.s0", "#body.p4.s1", "#body.p4.s2", "#body.p4.s3", "#body.p4.s4"}:
        return "val_recomputed"
    if locator in {"#body.p4.s5", "#body.p4.s6", "#body.p4.s7"}:
        return "ontarget_rescue_wt"
    if locator.startswith("#ed-fig3."):
        return "val_recomputed"
    if locator.startswith("#body.p5."):
        return "exo_dispensable_recomputed"
    if locator.startswith("#body.p6."):
        return "invivo_xenograft_lme4"
    if locator == "#fig2.p0.s0":
        return "invivo_xenograft_lme4"
    if locator in {"#fig2.p1.s0", "#fig2.p1.s1", "#fig2.p1.s2", "#fig2.p1.s3", "#fig2.p1.s13", "#fig2.p1.s14", "#fig2.p1.s15", "#fig2.p1.s16"}:
        return "val_recomputed"
    if locator in {"#fig2.p1.s4", "#fig2.p1.s5", "#fig2.p1.s6", "#fig2.p1.s7", "#fig2.p1.s8"}:
        return "ontarget_rescue_wt"
    if locator.startswith("#fig2.p1."):
        return "invivo_xenograft_lme4"

    # Body §p7 + ED Fig 4 (Cell cycle & apoptosis)
    if locator.startswith("#body.p7."):
        return "cellcycle_recomputed"
    if locator == "#ed-fig4.p0.s0":
        return "cellcycle_recomputed"
    if locator in {"#ed-fig4.p1.s6", "#ed-fig4.p1.s7", "#ed-fig4.p1.s8", "#ed-fig4.p1.s9", "#ed-fig4.p1.s12", "#ed-fig4.p1.s13", "#ed-fig4.p1.s14", "#ed-fig4.p1.s15"}:
        return "apoptosis_recomputed"
    if locator.startswith("#ed-fig4.p1."):
        return "cellcycle_recomputed"

    # Body §p8 + Fig 3 + ED Fig 5 (mRNA-seq GSEA & p53 response)
    if locator in {"#body.p8.s0", "#body.p8.s1", "#fig3.p1.s0", "#fig3.p1.s1"}:
        return "gsea_rnaseq"
    if locator in {"#body.p8.s6", "#body.p8.s7"}:
        return "p53_modulates_recomputed"
    if locator == "#body.p8.s8" and ordinal in {234, 235}:
        return "p53_modulates_recomputed"
    if locator.startswith("#body.p8.") or locator.startswith("#fig3."):
        return "p53_activation_and_gsea"
    if locator in {"#ed-fig5.p1.s13", "#ed-fig5.p1.s15", "#ed-fig5.p1.s16"}:
        return "p53_modulates_recomputed"
    if locator.startswith("#ed-fig5."):
        return "p53_activation_and_gsea"

    # Body §p9 + Fig 4 + ED Fig 6 + ED Fig 7 (DSBs & DDR signaling)
    if locator in {"#body.p9.s0", "#body.p9.s4"}:
        return "ddr_signaling_recomputed"
    if locator.startswith("#body.p9."):
        return "dsb_gh2ax_recomputed"
    if locator == "#fig4.p0.s0":
        return "dsb_gh2ax_recomputed"
    if locator in {"#fig4.p1.s7", "#fig4.p1.s8", "#fig4.p1.s9", "#fig4.p1.s10"}:
        return "not_telomere_fish"
    if locator in {"#fig4.p1.s11", "#fig4.p1.s12", "#fig4.p1.s13", "#fig4.p1.s14"}:
        return "mmr_restoration_recomputed"
    if locator.startswith("#fig4.p1."):
        return "dsb_gh2ax_recomputed"
    if locator.startswith("#ed-fig6."):
        return "dsb_gh2ax_recomputed"
    if locator.startswith("#ed-fig7."):
        return "ddr_signaling_recomputed"

    # Body §p10-p11 + ED Fig 8 (Telomere PNA-FISH & nucleolar WRN localization)
    if locator.startswith("#body.p10."):
        return "not_telomere_fish"
    if locator.startswith("#body.p11."):
        return "coloc_recomputed"
    if locator in {"#ed-fig8.p1.s0", "#ed-fig8.p1.s1", "#ed-fig8.p1.s2"}:
        return "not_telomere_fish"
    if locator.startswith("#ed-fig8."):
        return "coloc_recomputed"

    # Body §p12 + ED Fig 9 (Paralog & POLE specificity controls)
    if locator == "#body.p12.s2":
        return "rpl22l1_paralog_hit"
    if locator.startswith("#body.p12.") or locator.startswith("#ed-fig9."):
        return "paralog_recomputed"

    # Body §p13-p14 + ED Fig 10 (MMR restoration & mutator-load interplay)
    if locator in {"#body.p14.s1", "#body.p14.s2"}:
        return "refine_recomputed"
    if locator in {"#body.p13.s4", "#ed-fig10.p1.s9", "#ed-fig10.p1.s10", "#ed-fig10.p1.s11", "#ed-fig10.p1.s12"}:
        return "mmr_clonogenic_recomputed"
    if locator.startswith("#body.p13.") or locator.startswith("#body.p14.") or locator.startswith("#ed-fig10."):
        return "mmr_restoration_recomputed"

    # Body §p15 (Synthesis & therapeutic outlook)
    if locator.startswith("#body.p15."):
        return "main_synthesis"

    # Methods subsections
    if locator.startswith("#methods/genetic-dependency-data.p0.s2"):
        return "dd_drive"
    if locator.startswith("#methods/genetic-dependency-data.") or locator.startswith("#methods/differential-dependency-analysis."):
        return "dd_achilles"
    if locator == "#methods/cell-line-annotations.p0.s1":
        return "p53_modulates_recomputed"
    if (
        locator.startswith("#methods/genomics-data.")
        or locator.startswith("#methods/cell-line-annotations.")
        or locator.startswith("#methods/microsatellite-classification.")
        or locator.startswith("#methods/mmr-status.")
    ):
        return "msi_classification_and_omics"
    if locator.startswith("#methods/dependency-and-biomarker-analysis."):
        return "biomarker_recomputed"
    if locator.startswith("#methods/assessing-potential-wrn-synthetic-lethality."):
        return "paralog_recomputed"
    if locator.startswith("#methods/mrna-sequencing.") or locator.startswith("#methods/differential-expression-analysis."):
        return "gsea_rnaseq"
    if locator.startswith("#methods/cell-line-and-reagents.p1."):
        return "invivo_xenograft_lme4"
    if locator.startswith("#methods/cell-line-and-reagents.") or locator.startswith("#methods/lentiviral-production."):
        return "ontarget_rescue_wt"
    if locator.startswith("#methods/generation-of-ectopic-wrn-cdna-expressing-cell-l."):
        return "exo_dispensable_recomputed"
    if locator in {"#methods/sgrnas.p0.s7", "#methods/sgrnas.p0.s8"}:
        return "mmr_restoration_recomputed"
    if locator.startswith("#methods/sgrnas.") or locator.startswith("#methods/shrnas."):
        return "ontarget_rescue_wt"
    if locator.startswith("#methods/immunoblotting."):
        return "dsb_gh2ax_recomputed"
    if locator.startswith("#methods/immunofluorescence.p1."):
        return "coloc_recomputed"
    if locator.startswith("#methods/immunofluorescence."):
        return "dsb_gh2ax_recomputed"
    if locator.startswith("#methods/cell-viability-assay.p1."):
        return "invivo_xenograft_lme4"
    if locator == "#methods/clonogenic-assay.p0.s12":
        return "mmr_clonogenic_recomputed"
    if (
        locator.startswith("#methods/cell-viability-assay.")
        or locator.startswith("#methods/luciferase-competitive-growth-assay.")
        or locator.startswith("#methods/clonogenic-assay.")
    ):
        return "val_recomputed"
    if locator.startswith("#methods/cell-cycle-analysis."):
        return "cellcycle_recomputed"
    if locator.startswith("#methods/apoptosis-assay."):
        return "apoptosis_recomputed"
    if locator.startswith("#methods/in-vivo-xenograft-studies."):
        return "invivo_xenograft_lme4"
    if locator.startswith("#methods/telomere-pna-fish-of-metaphase-spreads."):
        return "not_telomere_fish"
    if locator.startswith("#methods/fluorescence-based-multiplexed-host-cell-reactiv."):
        return "hcr_recomputed"

    raise ValueError(f"Unmapped CNL ordinal {ordinal} at locator {locator}")


# ── D103 §7.2 Compression Records (Abstract, Figure Titles, Synthesis) ───────

COMPRESSION_SPECS: list[dict] = [
    {
        "id": "comp_abstract_14",
        "summary": 14,
        "compresses": [50, 51, 84, 112, 114, 116, 153, 155, 160],
        "qualifiers": [15, 89, 91],
        "desc": "Abstract summary of in vitro and in vivo WRN selective essentiality, preserving MSS dispensability [15] and MSI-predominant lineage scope [89, 91].",
    },
    {
        "id": "comp_abstract_16",
        "summary": 16,
        "compresses": [287, 288, 289, 292, 352, 353],
        "qualifiers": [288, 293, 354],
        "desc": "Abstract summary of MSI-selective DSB induction, preserving MSS non-induction [288], shRNA Cas9-independence [293], and non-telomeric specificity [354].",
    },
    {
        "id": "comp_abstract_17",
        "summary": 17,
        "compresses": [187, 188, 190, 191, 220, 222],
        "qualifiers": [192, 193, 234, 235],
        "desc": "Abstract summary of MSI-selective apoptosis and cell-cycle arrest, preserving MSS non-response [192, 193] and partial TP53 modulation [234, 235].",
    },
    {
        "id": "comp_abstract_18",
        "summary": 18,
        "compresses": [143, 144, 145, 147, 148, 149],
        "qualifiers": [19, 124, 147],
        "desc": "Abstract summary of WRN helicase requirement, preserving exonuclease dispensability [19, 147] and sgWRN-EIJ on-target rescue specificity [124].",
    },
    {
        "id": "comp_abstract_20",
        "summary": 20,
        "compresses": [50, 51, 124, 148, 161, 287, 384, 411],
        "qualifiers": [91, 235, 386, 409, 413, 448],
        "desc": "Abstract capstone synthetic-lethal vulnerability claim, tracking lineage scope [91], TP53 non-sole dependence [235], POLE non-sufficiency [386], partial dMMR rescue [409, 413], and delayed-onset Werner syndrome [448].",
    },
    {
        "id": "comp_abstract_21",
        "summary": 21,
        "compresses": [140, 149, 162, 445, 449, 450],
        "qualifiers": [91, 147, 409, 413, 448],
        "desc": "Abstract therapeutic drug-target claim, tracking MSI-predominant biomarker scope [91], helicase-vs-exonuclease selectivity [147], partial dMMR rescue [409, 413], and Werner-syndrome therapeutic window [448].",
    },
    {
        "id": "comp_synthesis_445",
        "summary": 445,
        "compresses": [36, 50, 51, 64, 65, 84],
        "qualifiers": [48, 91, 383],
        "desc": "Discussion biomarker-stratified population claim compressing CRISPR/RNAi differential-dependency discovery with indeterminate-MSI exclusion [48], predominant-lineage enrichment [91], and RPL22L1 paralog distinction [383].",
    },
    {
        "id": "comp_fig1_title",
        "summary": 58,
        "compresses": [50, 51, 52, 84, 382],
        "qualifiers": [48, 53, 91],
        "desc": "Figure 1 title compressing CRISPR/RNAi differential-dependency discovery of WRN (#1) and RPL22L1 (#2) with indeterminate-MSI exclusion [48], RecQ uniqueness [53], and lineage biomarker scope [91].",
    },
    {
        "id": "comp_edfig1_title",
        "summary": 66,
        "compresses": [50, 51, 52, 53, 54, 71, 78],
        "qualifiers": [48, 53, 91],
        "desc": "Extended Data Figure 1 title compressing PCR-concordant WRN discovery, RecQ family uniqueness [53], and lineage biomarker specificity [91].",
    },
    {
        "id": "comp_edfig2_title",
        "summary": 96,
        "compresses": [84, 88, 89, 94, 95, 97, 101, 106],
        "qualifiers": [85, 90, 92],
        "desc": "Extended Data Figure 2 title compressing lineage mutational burden and WRN dependency, preserving rare-lineage dMMR events [85, 90] and non-sole-dMMR caveat [92].",
    },
    {
        "id": "comp_edfig3_title",
        "summary": 125,
        "compresses": [114, 116, 127, 128, 131],
        "qualifiers": [115, 117],
        "desc": "Extended Data Figure 3 title compressing CRISPR competition and shRNA clonogenic validation with MSS non-impairment controls [115, 117].",
    },
    {
        "id": "comp_fig2_title",
        "summary": 163,
        "compresses": [112, 122, 148, 153, 155, 160],
        "qualifiers": [113, 123, 147, 152, 154, 156],
        "desc": "Figure 2 title compressing multi-assay, rescue, domain-dissection, xenograft, and organoid validation with sgWRN2 [123], E84A [147], C911 [152, 154], and shRNA escape [156] qualifiers.",
    },
    {
        "id": "comp_edfig4_title",
        "summary": 194,
        "compresses": [187, 188, 190, 191, 210, 212, 214],
        "qualifiers": [192, 193],
        "desc": "Extended Data Figure 4 title compressing EdU S-phase depletion and Annexin V/PI apoptosis with MSS negative controls [192, 193].",
    },
    {
        "id": "comp_fig3_title",
        "summary": 236,
        "compresses": [187, 190, 220, 222, 223, 224, 226],
        "qualifiers": [225, 228, 229, 235],
        "desc": "Figure 3 title compressing GSEA and phospho-p53(S15) DDR induction with MSS/TP53-mutant response qualifiers [225, 228, 229, 235].",
    },
    {
        "id": "comp_edfig5_title",
        "summary": 252,
        "compresses": [223, 224, 226, 255, 262, 268, 270],
        "qualifiers": [229, 235, 259, 264],
        "desc": "Extended Data Figure 5 title compressing p-p53 and p21 IF activation, preserving p53-null KM12 p21 absence [259, 264] and TP53-mutant WRN sensitivity [229, 235].",
    },
    {
        "id": "comp_fig4_title",
        "summary": 296,
        "compresses": [287, 292, 306, 307, 352, 404, 405],
        "qualifiers": [288, 293, 308, 354, 409, 413],
        "desc": "Figure 4 title compressing gamma-H2AX, metaphase fragmentation, and Ch3+5 DSB suppression with MSS [288, 308], shRNA [293], non-telomeric [354], and partial-MMR [409, 413] qualifiers.",
    },
    {
        "id": "comp_edfig6_title",
        "summary": 324,
        "compresses": [287, 325, 327, 329, 333, 335, 337],
        "qualifiers": [288, 330],
        "desc": "Extended Data Figure 6 title compressing per-cell gamma-H2AX and Apple-53BP1 foci/intensity across colon and ovarian panels with MSS comparators [288, 330].",
    },
    {
        "id": "comp_edfig7_title",
        "summary": 340,
        "compresses": [289, 290, 291, 342, 344, 345],
        "qualifiers": [293, 294],
        "desc": "Extended Data Figure 7 title compressing phospho-ATM(S1981) foci and phospho-Chk2(T68) signaling with shRNA [293] and p53-independent DSB toxicity [294] qualifiers.",
    },
    {
        "id": "comp_edfig8_title",
        "summary": 369,
        "compresses": [364, 365, 366, 367, 368],
        "qualifiers": [354, 363],
        "desc": "Extended Data Figure 8 title compressing nucleoplasmic WRN relocalization in MSI cells with non-telomeric FISH [354] and WRN antibody specificity [363] controls.",
    },
    {
        "id": "comp_edfig9_title",
        "summary": 387,
        "compresses": [380, 382, 383, 384, 385, 386, 389, 390, 391, 394],
        "qualifiers": [383, 385, 392],
        "desc": "Extended Data Figure 9 title compressing genome-wide gene-loss linear regression controlling for paralog co-inactivation [383, 392] and POLE-mutant hypermutated MSS non-dependence [385].",
    },
    {
        "id": "comp_edfig10_title",
        "summary": 423,
        "compresses": [399, 404, 405, 406, 409, 410, 424, 430],
        "qualifiers": [408, 409, 413],
        "desc": "Extended Data Figure 10 title compressing HCT116 Ch3+5 MMR restoration and MLH1-KO re-sensitization [408, 410] with the partial-only rescue caveat [409, 413].",
    },
    {
        "id": "comp_synthesis_442",
        "summary": 442,
        "compresses": [287, 289, 290, 291, 352],
        "qualifiers": [288, 293, 354],
        "desc": "Discussion synthesis of WRN-loss DSB and DDR induction, preserving MSS non-induction [288], shRNA Cas9-independence [293], and non-telomeric locus [354].",
    },
    {
        "id": "comp_synthesis_443",
        "summary": 443,
        "compresses": [187, 190, 191, 220, 222],
        "qualifiers": [192, 193, 235],
        "desc": "Discussion synthesis of preferential cell death and cell-cycle arrest in MSI, preserving MSS inertness [192, 193] and partial TP53 modulation [235].",
    },
    {
        "id": "comp_synthesis_449",
        "summary": 449,
        "compresses": [50, 51, 124, 148, 149, 161, 411, 450],
        "qualifiers": [91, 147, 409, 413, 446, 448],
        "desc": "Discussion therapeutic recommendation for WRN helicase inhibitors in MSI cancers, preserving lineage biomarker [91], exonuclease dispensability [147], partial dMMR rescue [409, 413, 446], and delayed-onset Werner syndrome [448].",
    },
]


def main() -> None:
    align_data = json.loads(ALIGN_JSON.read_text())
    esl_text = PROSE_CLAIMS_ESL.read_text()
    claim_props = extract_claim_propositions(esl_text)

    lines: list[str] = [
        "// Phase-2 claim-to-evidence bridges (`wrn_bridge:bridge_claim_*`, `wrn_bridge:concl_claim_*`),",
        "// D103 §7.2 compression records (`wrn_bridge:comp_*`), and exemptions (`wrn_bridge:exempt_*`),",
        "// generated deterministically by `build_claim_bridges.py`.",
        "",
        'namespace HP            = "urn:obo:HP";',
        'namespace align         = "urn:eigenius:align";',
        'namespace core          = "urn:eigenius:core";',
        'namespace doc           = "urn:eigenius:doc";',
        'namespace eigentt       = "urn:eigenius:eigentt";',
        'namespace encoding      = "urn:eigenius:encoding";',
        'namespace justification = "urn:eigenius:justification";',
        'namespace lexicon       = "urn:eigenius:lexicon";',
        'namespace litclaim      = "urn:eigenius:pub:wrn:litclaim";',
        'namespace logic         = "urn:eigenius:logic";',
        'namespace measurements  = "urn:eigenius:measurements";',
        'namespace notebook      = "urn:eigenius:notebook";',
        'namespace onco          = "urn:eigenius:benchmark:onco";',
        'namespace ontology      = "urn:eigenius:ontology";',
        'namespace prov          = "urn:eigenius:prov";',
        'namespace stats         = "urn:eigenius:measurements";',
        'namespace umlscui       = "urn:eigenius:umlscui";',
        'namespace units         = "urn:eigenius:units";',
        'namespace wdoc          = "urn:eigenius:pub:wrn-doc";',
        'namespace wrn_doc       = "urn:eigenius:pub:wrn-doc";',
        'namespace wn            = "urn:eigenius:wn";',
        'namespace wrn           = "urn:eigenius:pub:wrn";',
        'namespace wrn_prose     = "urn:eigenius:pub:wrn-prose";',
        'namespace wrn_bridge    = "urn:eigenius:pub:wrn-bridge";',
        "",
        "resource wrn_bridge:warrant_prose_reading : prov:Source {",
        "    prov:was_attributed_to = wdoc:encoding_agent;",
        '    core:short_name        = "warrant_prose_reading";',
        '    core:description       = "The controlled-English rewrite (cnl-alignment.json) of a source sentence and the EigenTT reading the ranker selected for it (wrn_prose:claim_*, wrn_prose:decision_*).";',
        "}",
        "resource wrn_bridge:warrant_prose_claim_alignment : prov:Source {",
        "    prov:was_attributed_to = wdoc:encoding_agent;",
        '    core:short_name        = "warrant_prose_claim_alignment";',
        '    core:description       = "Section-, xref-, and quantitative-readout-anchored semantic alignment from parsed CNL EigenTT propositions (wrn_prose:claim_*) to WRN recomputation chain premises (D103 §6.2 / §7.1).";',
        "}",
        "",
        "// ════════════════════════════════════════════════════════════════════════════",
        "// 1. D103 §7.2 Exempt Discourse Units (`align:ExemptionRecord`)",
        "// ════════════════════════════════════════════════════════════════════════════",
        "",
    ]

    exempt_unit_records: list[dict] = []
    warranted_claim_records: list[dict] = []
    cut_claim_records: list[dict] = []
    thread_counts: dict[str, int] = {}
    ground_counts: dict[str, int] = {}
    seen_readouts: set[int] = set()

    # Emit ExemptionRecords first, and collect per-sentence mappings
    for u in align_data["units"]:
        loc = u["locator"]
        uid = u["unit_curie"]
        if loc in EXEMPT_LOCATORS:
            reason = EXEMPT_LOCATORS[loc]
            short_uid = uid.split(":")[1]
            ex_id = f"exempt_{short_uid}"
            lines.extend(
                [
                    f"resource wrn_bridge:{ex_id} : align:ExemptionRecord {{",
                    f'    core:short_name        = "{ex_id}";',
                    f"    align:exempt_unit      = {uid};",
                    f'    align:exemption_reason = "{esc(reason)}";',
                    "    prov:was_attributed_to = wdoc:encoding_agent;",
                    "}",
                ]
            )
            exempt_unit_records.append(
                {
                    "exemption_curie": f"wrn_bridge:{ex_id}",
                    "unit_curie": uid,
                    "locator": loc,
                    "reason": reason,
                    "cnl_ordinals": [c["cnl_ordinal"] for c in u["cnl"]],
                }
            )

    lines.extend(
        [
            "",
            "// ════════════════════════════════════════════════════════════════════════════",
            "// 2. D103 §7.2 Compression Records (`align:CompressionRecord`)",
            "// ════════════════════════════════════════════════════════════════════════════",
            "",
        ]
    )

    compression_records_meta: list[dict] = []
    for spec in COMPRESSION_SPECS:
        cid = spec["id"]
        s_ord = spec["summary"]
        assert s_ord in claim_props, f"Summary claim_{s_ord} not landed!"
        for q in spec["compresses"] + spec["qualifiers"]:
            assert q in claim_props, f"Referenced claim_{q} in {cid} not landed!"
        comp_arr = ", ".join(f'"urn:eigenius:pub:wrn-prose:claim_{q}"' for q in spec["compresses"])
        qual_arr = ", ".join(f'"urn:eigenius:pub:wrn-prose:claim_{q}"' for q in spec["qualifiers"])
        lines.extend(
            [
                f"resource wrn_bridge:{cid} : align:CompressionRecord {{",
                f'    core:short_name           = "{cid}";',
                f'    core:description          = "{esc(spec["desc"])}";',
                f"    align:summary_claim       = wrn_prose:claim_{s_ord};",
                f"    align:compresses          = [{comp_arr}];",
                f"    align:required_qualifiers = [{qual_arr}];",
                f"    align:discharged_qualifiers = [{qual_arr}];",
                "    prov:was_attributed_to    = wdoc:authors;",
                "}",
            ]
        )
        compression_records_meta.append(
            {
                "record_curie": f"wrn_bridge:{cid}",
                "summary_claim": f"wrn_prose:claim_{s_ord}",
                "summary_ordinal": s_ord,
                "compresses": [f"wrn_prose:claim_{q}" for q in spec["compresses"]],
                "required_qualifiers": [f"wrn_prose:claim_{q}" for q in spec["qualifiers"]],
                "discharged_qualifiers": [f"wrn_prose:claim_{q}" for q in spec["qualifiers"]],
                "description": spec["desc"],
            }
        )

    lines.extend(
        [
            "",
            "// ════════════════════════════════════════════════════════════════════════════",
            "// 3. Prose Claim Bridges & Kernel-Checked Conclusions (`Grounds(P_prose)`)",
            "// ════════════════════════════════════════════════════════════════════════════",
            "",
        ]
    )

    for u in align_data["units"]:
        loc = u["locator"]
        uid = u["unit_curie"]
        if loc in EXEMPT_LOCATORS:
            continue
        for c in u["cnl"]:
            k = c["cnl_ordinal"]
            cnl_text = c["cnl_text"]
            if k not in claim_props:
                cut_claim_records.append(
                    {
                        "cnl_ordinal": k,
                        "unit_curie": uid,
                        "locator": loc,
                        "cnl_text": cnl_text,
                    }
                )
                continue

            thread_id = assign_thread(k, loc)
            thread = PROOF_THREADS[thread_id]
            thread_counts[thread_id] = thread_counts.get(thread_id, 0) + 1
            term_k = claim_props[k]
            unit_iri = "urn:eigenius:pub:wrn-doc:" + uid.split(":")[1]
            where = f"[{loc} | CNL #{k}] «{cnl_text}»"
            rec: dict = {
                "cnl_ordinal": k,
                "claim_curie": f"wrn_prose:claim_{k}",
                "conclusion_curie": f"wrn_bridge:concl_claim_{k}",
                "unit_curie": uid,
                "locator": loc,
                "thread_id": thread_id,
            }

            # Each branch yields the declarations the grounds term cites (name, proposition,
            # rationale), the aliases of the term, and the term.
            if k in CHAIN_READOUTS:
                results = CHAIN_READOUTS[k]
                if results is THREAD:
                    results = [concl(thread["chain_anchor"].rsplit(":", 1)[-1])]
                alternatives = results if isinstance(results, tuple) else (results,)
                readouts, alias_lines, cert_expr = chain_ground(k, alternatives)
                kind, source = "chain", "warrant_prose_claim_alignment"
                decls = [
                    (
                        r["curie"].split(":", 1)[1],
                        f"{r['premise']} -> ({term_k})",
                        f"{where} states the result {r['premise']}, established by "
                        + ", ".join(x["curie"] for x in r["results"])
                        + ".",
                    )
                    for r in readouts
                ]
                alias_lines.append(f"P_CLAIM = {term_k}")
                rec.update(ground_kind=kind, readouts=readouts, premise=None)
            elif k in CITATION_READOUTS:
                wname = CITATION_READOUTS[k]
                label, lit_prop = LIT_WARRANTS[wname]
                warrant_iri = f"urn:eigenius:pub:wrn:lit:{wname}"
                kind, source = "citation", "warrant_prose_claim_alignment"
                decls = [
                    (
                        f"citing_claim_{k}",
                        f"({lit_prop}) -> ({term_k})",
                        f"{where} restates the claim imported from reference [{label}] ({wname}).",
                    )
                ]
                alias_lines = [
                    f'L_WARRANT = "{warrant_iri}"',
                    f"L_CLAIM = {lit_prop}",
                    f'L_CITING = "urn:eigenius:pub:wrn-bridge:citing_claim_{k}"',
                    f"P_CLAIM = {term_k}",
                ]
                cert_expr = "app(declared(L_CITING, L_CLAIM -> P_CLAIM), declared(L_WARRANT, L_CLAIM))"
                rec.update(
                    ground_kind=kind,
                    citing_curie=f"wrn_bridge:citing_claim_{k}",
                    tier="literature_warrant",
                    chain_anchor=warrant_iri,
                    premise=lit_prop,
                    reference_label=label,
                )
            else:
                kind, source = "authors", "warrant_prose_reading"
                decls = [
                    (
                        f"reading_claim_{k}",
                        f'core:Asserts("{unit_iri}") -> ({term_k})',
                        f"{where} is the encoder reading of what {uid} states.",
                    )
                ]
                alias_lines, cert_expr = authors_ground(k, unit_iri, term_k)
                rec.update(
                    ground_kind=kind,
                    reading_curie=f"wrn_bridge:reading_claim_{k}",
                    tier="authors_statement",
                    chain_anchor=None,
                    premise=None,
                )

            for decl, prop, rationale in decls:
                lines.extend(
                    [
                        f"resource wrn_bridge:{decl} : justification:Declaration {{",
                        f'    core:short_name         = "{decl}";',
                        "    prov:was_attributed_to  = wdoc:encoding_agent;",
                        f"    prov:had_primary_source = wrn_bridge:{source};",
                        f'    prov:rationale          = "{esc(rationale)}";',
                        "    eigentt:proposition     = type_expr(",
                        f"        {prop}",
                        "    );",
                        "}",
                        f"resource wrn_bridge:{decl}_trace : prov:DeclarationTrace {{",
                        f"    prov:resource           = wrn_bridge:{decl};",
                        "    prov:was_attributed_to  = wdoc:encoding_agent;",
                        f"    prov:had_primary_source = wrn_bridge:{source};",
                        f'    prov:timestamp          = "{TIMESTAMP}";',
                        "}",
                    ]
                )
            alias_block = ",\n                     ".join(alias_lines)
            lines.extend(
                [
                    f"resource wrn_bridge:concl_claim_{k} : justification:Conclusion {{",
                    "    justification:grounds_judgement =",
                    "        holds(eigentt:logic_kernel,",
                    f"              type_expr(alias\n                     {alias_block}\n                 in\n                     {cert_expr}),",
                    f"              type_expr(justification:Grounds({term_k})));",
                    "}",
                ]
            )
            ground_counts[kind] = ground_counts.get(kind, 0) + 1
            seen_readouts.add(k)
            warranted_claim_records.append(rec)

    stale = (set(CHAIN_READOUTS) | set(CITATION_READOUTS)) - seen_readouts
    assert not stale, f"readout tables name sentences that did not land: {sorted(stale)}"
    assert not set(CHAIN_READOUTS) & set(CITATION_READOUTS)

    OUT_ESL.write_text("\n".join(lines) + "\n")

    summary = {
        "total_discourse_units": len(align_data["units"]),
        "total_cnl_sentences": sum(len(u["cnl"]) for u in align_data["units"]),
        "landed_claims": len(claim_props),
        "warranted_claims": len(warranted_claim_records),
        "exempt_discourse_units": len(exempt_unit_records),
        "exempt_claims": sum(len(x["cnl_ordinals"]) for x in exempt_unit_records),
        "cut_sentences": len(cut_claim_records),
        "compression_records": len(compression_records_meta),
        "thread_counts": dict(sorted(thread_counts.items())),
        "ground_counts": dict(sorted(ground_counts.items())),
        "threads": {
            tid: {
                "label": t["label"],
                "tier": t["tier"],
                "chain_anchor": t["chain_anchor"],
                "premise": t["premise"],
            }
            for tid, t in PROOF_THREADS.items()
        },
        "exemptions": exempt_unit_records,
        "compressions": compression_records_meta,
        "warranted": warranted_claim_records,
        "cuts": cut_claim_records,
    }
    OUT_SUMMARY_JSON.write_text(json.dumps(summary, indent=2) + "\n")

    text = OUT_ESL.read_text()
    total_esl_resources = len(re.findall(r"^resource ", text, re.M))
    print(f"Wrote {OUT_ESL.name}: {total_esl_resources} resources ({text.count(chr(10))} lines)")
    print(
        f"  Warranted claims:   {len(warranted_claim_records)} / {len(claim_props)} landed "
        f"(+{sum(len(x['cnl_ordinals']) for x in exempt_unit_records)} exempt = "
        f"{len(warranted_claim_records) + sum(len(x['cnl_ordinals']) for x in exempt_unit_records)} / {len(claim_props)})"
    )
    print(f"  Ground kinds:       {dict(sorted(ground_counts.items()))}")
    print(f"  Exempt units:       {len(exempt_unit_records)}")
    print(f"  CompressionRecords: {len(compression_records_meta)}")
    print(f"  Cut sentences:      {len(cut_claim_records)} -> {[c['cnl_ordinal'] for c in cut_claim_records]}")
    for tid, cnt in sorted(thread_counts.items(), key=lambda kv: -kv[1]):
        print(f"    {tid:30s} {cnt:4d}")


if __name__ == "__main__":
    main()
