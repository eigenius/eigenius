#!/usr/bin/env python3
"""Generate Phase-2 claim-to-evidence bridges, compression records, and exemptions.

Connects the 734 parsed EigenTT propositions in `wrn-prose-claims.esl` (`wrn_prose:claim_*`)
to the WRN Helicase recomputation and provenance chain (`chain/00..09-*.esl`,
`wrn-program-inputs.esl`, `wrn-domain-entities.esl`, `wrn-entity-alignment.esl`) via:

1. `justification:Declaration` (`wrn_bridge:bridge_claim_{k}`) + `prov:DeclarationTrace`
   linking the exact upstream statistical/program/literature premise `Q` to the parsed
   prose proposition `P_k` (`Q -> P_k`).
2. Kernel-checked `justification:Conclusion` (`wrn_bridge:concl_claim_{k}`) proving
   `justification:Grounds(P_k)` by applying `bridge_claim_{k}` to the full EigenTT
   proof certificate of `Q` (`observed(sampleset/pinned_file)` + `declared(plan/rule/lit)`).
3. D103 §7.2 `align:CompressionRecord`s (`wrn_bridge:comp_*`) for Abstract thesis claims,
   all 14 Figure / Extended Data Figure title claims, and Discussion synthesis claims,
   explicitly tracking and discharging non-droppable scope/mechanism qualifiers.
4. D103 §7.2 `align:ExemptionRecord`s (`wrn_bridge:exempt_*`) for institutional IRB/IACUC
   compliance, reagent/data availability statements, and supplementary-material labels.
"""

from __future__ import annotations

import json
import re
from pathlib import Path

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


# ── Reusable EigenTT proof threads mirroring chain/02..09 ────────────────────

PROOF_THREADS: dict[str, dict] = {
    "lit_synthetic_lethality": {
        "label": "CiTO literature warrant [1]: synthetic lethality exploitable for cancer therapy",
        "tier": "literature_warrant",
        "chain_anchor": "urn:eigenius:pub:wrn:lit:lit_synthetic_lethality",
        "leaves": ["urn:eigenius:pub:wrn:lit:lit_synthetic_lethality"],
        "premise": 'litclaim:SyntheticLethalityExploitable("anticancer_therapy")',
        "aliases": [],
        "cert": 'declared("urn:eigenius:pub:wrn:lit:lit_synthetic_lethality", litclaim:SyntheticLethalityExploitable("anticancer_therapy"))',
    },
    "h1_msi_vulnerability": {
        "label": "Motivating MSI/dMMR synthetic-lethal vulnerability hypothesis (H1, refs [1,4,8])",
        "tier": "declared_hypothesis",
        "chain_anchor": "urn:eigenius:pub:wrn:h1",
        "leaves": ["urn:eigenius:pub:wrn:h1"],
        "premise": 'onco:SelectivelyEssential("some_gene", "MSI")',
        "aliases": [],
        "cert": 'declared("urn:eigenius:pub:wrn:h1", onco:SelectivelyEssential("some_gene", "MSI"))',
    },
    "dd_achilles": {
        "label": "Genome-wide CRISPR-CERES differential dependency in Project Achilles (limma Q = 4.8e-24)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:dd_achilles",
        "leaves": [
            "urn:eigenius:pub:wrn:dd_achilles",
            "urn:eigenius:pub:wrn:ds_achilles",
            "urn:eigenius:pub:wrn:ds_supp1",
            "urn:eigenius:pub:wrn:lit:lit_ceres_method",
            "urn:eigenius:pub:wrn:lit:lit_limma_method",
        ],
        "premise": 'onco:TopDifferentialDependency("WRN", "Achilles_MSI")',
        "aliases": [],
        "cert": 'declared("urn:eigenius:pub:wrn:dd_achilles", onco:TopDifferentialDependency("WRN", "Achilles_MSI"))',
    },
    "dd_drive": {
        "label": "Genome-scale RNAi DEMETER2 differential dependency in Project DRIVE (limma Q = 1.5e-45)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:dd_drive",
        "leaves": [
            "urn:eigenius:pub:wrn:dd_drive",
            "urn:eigenius:pub:wrn:ds_drive",
            "urn:eigenius:pub:wrn:ds_supp1",
            "urn:eigenius:pub:wrn:lit:lit_drive_data",
        ],
        "premise": 'onco:TopDifferentialDependency("WRN", "DRIVE_MSI")',
        "aliases": [],
        "cert": 'declared("urn:eigenius:pub:wrn:dd_drive", onco:TopDifferentialDependency("WRN", "DRIVE_MSI"))',
    },
    "msi_classification_and_omics": {
        "label": "Pinned Supplementary Table 1 & CCLE Phase II NGS/PCR MSI and MMR-loss annotations (1,415 lines)",
        "tier": "pinned_dataset_observation",
        "chain_anchor": "urn:eigenius:pub:wrn:ds_supp1",
        "leaves": [
            "urn:eigenius:pub:wrn:ds_supp1",
            "urn:eigenius:ingest:file:eebd460257982a98cf6ce9f14e189ae0c4398a686f4181bc037c5591e87243f2",
            "urn:eigenius:ingest:file:ad26cb4460308d0522fed0121c27bce05c033e423f627629606738ffdec03eb8",
        ],
        "premise": 'core:Asserts("urn:eigenius:pub:wrn:ds_supp1")',
        "aliases": [],
        "cert": 'observed("urn:eigenius:pub:wrn:ds_supp1", core:Asserts("urn:eigenius:pub:wrn:ds_supp1"))',
    },
    "wrn_selective_recomputed": {
        "label": "Kernel-recomputed MSI vs MSS WRN dependency Wilcoxon rank-sum (n = 37 vs 91) + two-screen replication",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_wrn_selective_recomputed",
        "leaves": [
            "urn:eigenius:pub:wrn:wrn_dep_sampleset",
            "urn:eigenius:pub:wrn:wrn_dep_plan_yields_main_effect",
            "urn:eigenius:pub:wrn:bridge_msi_selective",
        ],
        "premise": 'onco:SelectivelyEssential("WRN", "MSI")',
        "aliases": [
            'B_SS = "urn:eigenius:pub:wrn:wrn_dep_sampleset"',
            'B_CLAIM = "urn:eigenius:pub:wrn:wrn_dep_plan_yields_main_effect"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_msi_selective"',
            "B_OBS = core:Asserts(B_SS)",
            "B_STAT = measurements:lt(measurements:mean_diff_of(B_SS), 0.0)",
            'B_SE = onco:SelectivelyEssential("WRN", "MSI")',
            "B_CS = app(declared(B_CLAIM, B_OBS -> B_STAT), observed(B_SS, B_OBS))",
        ],
        "cert": "app(declared(B_BRIDGE, B_STAT -> B_SE), B_CS)",
    },
    "recq_recomputed": {
        "label": "Kernel-recomputed RecQ helicase family specificity Wilcoxon test (ED Fig 1c, n = 32 vs 413)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_recq_recomputed",
        "leaves": [
            "urn:eigenius:pub:wrn:wrn_recq_sampleset",
            "urn:eigenius:pub:wrn:wrn_recq_plan_yields_main_effect",
            "urn:eigenius:pub:wrn:recq_uniqueness_rule",
        ],
        "premise": 'onco:OnlyMSISelectiveInFamily("WRN", "RecQ_helicases")',
        "aliases": [
            'B_SS = "urn:eigenius:pub:wrn:wrn_recq_sampleset"',
            'B_CLAIM = "urn:eigenius:pub:wrn:wrn_recq_plan_yields_main_effect"',
            'B_RULE = "urn:eigenius:pub:wrn:recq_uniqueness_rule"',
            "B_OBS = core:Asserts(B_SS)",
            "B_STAT = measurements:lt(measurements:mean_diff_of(B_SS), 0.0)",
            'B_OM = onco:OnlyMSISelectiveInFamily("WRN", "RecQ_helicases")',
            "B_CS = app(declared(B_CLAIM, B_OBS -> B_STAT), observed(B_SS, B_OBS))",
        ],
        "cert": "app(declared(B_RULE, B_STAT -> B_OM), B_CS)",
    },
    "biomarker_recomputed": {
        "label": "Kernel-recomputed MSI biomarker PPV >= 0.7 & sensitivity >= 0.9 classifier (ED Fig 1d-e)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_biomarker_recomputed",
        "leaves": [
            "urn:eigenius:pub:wrn:wrn_dep_sampleset",
            "urn:eigenius:pub:wrn:biomarker_plan_yields_ppv",
            "urn:eigenius:pub:wrn:biomarker_plan_yields_sensitivity",
            "urn:eigenius:pub:wrn:bridge_biomarker",
        ],
        "premise": 'onco:StrongBiomarker("MSI", "WRN_dependency")',
        "aliases": [
            'B_SS = "urn:eigenius:pub:wrn:wrn_dep_sampleset"',
            'B_C0 = "urn:eigenius:pub:wrn:biomarker_plan_yields_ppv"',
            'B_C1 = "urn:eigenius:pub:wrn:biomarker_plan_yields_sensitivity"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_biomarker"',
            "B_OBS = core:Asserts(B_SS)",
            "B_PPV = measurements:ge(measurements:ppv(B_SS), 0.7)",
            "B_SENS = measurements:ge(measurements:sensitivity(B_SS), 0.9)",
            'B_SB = onco:StrongBiomarker("MSI", "WRN_dependency")',
            "B_CS0 = app(declared(B_C0, B_OBS -> B_PPV), observed(B_SS, B_OBS))",
            "B_CS1 = app(declared(B_C1, B_OBS -> B_SENS), observed(B_SS, B_OBS))",
            "B_CERT1 = app(declared(B_BRIDGE, B_PPV -> B_SENS -> B_SB), B_CS0)",
        ],
        "cert": "app(B_CERT1, B_CS1)",
    },
    "lineage_mutator_recomputed": {
        "label": "Kernel-recomputed MSI-predominant vs rare-lineage microsatellite deletion load Wilcoxon (ED Fig 2b, P = 1.7e-9)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_lineage_mutator_recomputed",
        "leaves": [
            "urn:eigenius:pub:wrn:mutator_load_sampleset",
            "urn:eigenius:pub:wrn:mutator_load_plan_yields_main_effect",
            "urn:eigenius:pub:wrn:bridge_lineage_mutator",
        ],
        "premise": 'onco:ElevatedMutatorLoadInCommonLineages("MSI_common", "MSI_uncommon")',
        "aliases": [
            'B_SS = "urn:eigenius:pub:wrn:mutator_load_sampleset"',
            'B_CLAIM = "urn:eigenius:pub:wrn:mutator_load_plan_yields_main_effect"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_lineage_mutator"',
            "B_OBS = core:Asserts(B_SS)",
            "B_STAT = measurements:lt(measurements:mean_diff_of(B_SS), 0.0)",
            'B_EM = onco:ElevatedMutatorLoadInCommonLineages("MSI_common", "MSI_uncommon")',
            "B_CS = app(declared(B_CLAIM, B_OBS -> B_STAT), observed(B_SS, B_OBS))",
        ],
        "cert": "app(declared(B_BRIDGE, B_STAT -> B_EM), B_CS)",
    },
    "refine_recomputed": {
        "label": "Kernel-recomputed Spearman correlation between MS deletion load and WRN dependency (ED Fig 2c-d, n = 51)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_refine_recomputed",
        "leaves": [
            "urn:eigenius:pub:wrn:wrn_corr_sampleset",
            "urn:eigenius:pub:wrn:wrn_corr_plan_yields_main_effect",
            "urn:eigenius:pub:wrn:bridge_mutator_load",
        ],
        "premise": 'onco:DependencyCorrelatesWithMutatorLoad("WRN", "MSI")',
        "aliases": [
            'B_SS = "urn:eigenius:pub:wrn:wrn_corr_sampleset"',
            'B_CLAIM = "urn:eigenius:pub:wrn:wrn_corr_plan_yields_main_effect"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_mutator_load"',
            "B_OBS = core:Asserts(B_SS)",
            "B_STAT = measurements:lt(measurements:spearman_rho(B_SS), 0.0)",
            'B_DC = onco:DependencyCorrelatesWithMutatorLoad("WRN", "MSI")',
            "B_CS = app(declared(B_CLAIM, B_OBS -> B_STAT), observed(B_SS, B_OBS))",
        ],
        "cert": "app(declared(B_BRIDGE, B_STAT -> B_DC), B_CS)",
    },
    "val_recomputed": {
        "label": "Kernel-recomputed competitive-growth nested ANOVA (ED Fig 3b, KM12 P = 2.74e-19 & OVK18 P = 1.2e-7; dual lme4 SAP P = 2.15e-6)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_val_recomputed",
        "leaves": [
            "urn:eigenius:pub:wrn:viab_KM12_sampleset",
            "urn:eigenius:pub:wrn:viab_OVK18_sampleset",
            "urn:eigenius:pub:wrn:viab_KM12_plan_yields_main_effect",
            "urn:eigenius:pub:wrn:viab_OVK18_plan_yields_main_effect",
            "urn:eigenius:pub:wrn:bridge_viability",
            "urn:eigenius:pub:wrn:concl_viab_KM12_biological",
        ],
        "premise": 'onco:SelectiveViabilityDependence("WRN", "MSI")',
        "aliases": [
            'B_SS0 = "urn:eigenius:pub:wrn:viab_KM12_sampleset"',
            'B_SS1 = "urn:eigenius:pub:wrn:viab_OVK18_sampleset"',
            'B_C0 = "urn:eigenius:pub:wrn:viab_KM12_plan_yields_main_effect"',
            'B_C1 = "urn:eigenius:pub:wrn:viab_OVK18_plan_yields_main_effect"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_viability"',
            "B_OBS0 = core:Asserts(B_SS0)",
            "B_OBS1 = core:Asserts(B_SS1)",
            "B_K = measurements:lt(measurements:mean_diff_of(B_SS0), 0.0)",
            "B_O = measurements:lt(measurements:mean_diff_of(B_SS1), 0.0)",
            'B_SVD = onco:SelectiveViabilityDependence("WRN", "MSI")',
            "B_CS0 = app(declared(B_C0, B_OBS0 -> B_K), observed(B_SS0, B_OBS0))",
            "B_CS1 = app(declared(B_C1, B_OBS1 -> B_O), observed(B_SS1, B_OBS1))",
            "B_CERT1 = app(declared(B_BRIDGE, B_K -> B_O -> B_SVD), B_CS0)",
        ],
        "cert": "app(B_CERT1, B_CS1)",
    },
    "ontarget_rescue_wt": {
        "label": "Kernel-recomputed sgWRN-EIJ wild-type WRN cDNA rescue t-test (Fig 2c, P = 2.4e-7) + on-target specificity rule",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_ontarget",
        "leaves": [
            "urn:eigenius:pub:wrn:rescue_wt_sampleset",
            "urn:eigenius:pub:wrn:rescue_wt_plan_yields_main_effect",
            "urn:eigenius:pub:wrn:bridge_rescue_wt",
            "urn:eigenius:pub:wrn:ontarget_rule",
        ],
        "premise": 'onco:OnTarget("WRN", "MSI_viability")',
        "aliases": [
            'B_SS = "urn:eigenius:pub:wrn:rescue_wt_sampleset"',
            'B_CLAIM = "urn:eigenius:pub:wrn:rescue_wt_plan_yields_main_effect"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_rescue_wt"',
            'B_RULE = "urn:eigenius:pub:wrn:ontarget_rule"',
            "B_OBS = core:Asserts(B_SS)",
            "B_STAT = measurements:lt(measurements:mean_diff_of(B_SS), 0.0)",
            'B_RD = onco:RescuesDepletion("WRN_cDNA_WT", "sgWRN_EIJ")',
            'B_OT = onco:OnTarget("WRN", "MSI_viability")',
            "B_CS = app(declared(B_CLAIM, B_OBS -> B_STAT), observed(B_SS, B_OBS))",
        ],
        "cert": "app(declared(B_RULE, B_RD -> B_OT), app(declared(B_BRIDGE, B_STAT -> B_RD), B_CS))",
    },
    "exo_dispensable_recomputed": {
        "label": "Kernel-recomputed exonuclease-dead E84A WRN cDNA rescue (Fig 2c, P = 3.4e-6) + Swanson 2004 [14]",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_exo_dispensable",
        "leaves": [
            "urn:eigenius:pub:wrn:rescue_e84a_sampleset",
            "urn:eigenius:pub:wrn:rescue_e84a_plan_yields_main_effect",
            "urn:eigenius:pub:wrn:bridge_rescue_e84a",
            "urn:eigenius:pub:wrn:lit:lit_wrn_separable",
            "urn:eigenius:pub:wrn:exo_rule",
        ],
        "premise": 'onco:DispensableActivity("WRN", "exonuclease")',
        "aliases": [
            'B_SS = "urn:eigenius:pub:wrn:rescue_e84a_sampleset"',
            'B_CLAIM = "urn:eigenius:pub:wrn:rescue_e84a_plan_yields_main_effect"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_rescue_e84a"',
            'B_LIT = "urn:eigenius:pub:wrn:lit:lit_wrn_separable"',
            'B_RULE = "urn:eigenius:pub:wrn:exo_rule"',
            "B_OBS = core:Asserts(B_SS)",
            "B_STAT = measurements:lt(measurements:mean_diff_of(B_SS), 0.0)",
            'B_SEP = litclaim:WRNActivitiesSeparable("WRN")',
            'B_RD = onco:RescuesDepletion("WRN_cDNA_E84A", "sgWRN_EIJ")',
            'B_DA = onco:DispensableActivity("WRN", "exonuclease")',
            "B_CS = app(declared(B_CLAIM, B_OBS -> B_STAT), observed(B_SS, B_OBS))",
            "B_CERT1 = app(declared(B_RULE, B_SEP -> B_RD -> B_DA), declared(B_LIT, B_SEP))",
        ],
        "cert": "app(B_CERT1, app(declared(B_BRIDGE, B_STAT -> B_RD), B_CS))",
    },
    "helicase_required": {
        "label": "Structure-function dissection: helicase-dead K577M fails to rescue sgWRN-EIJ (Fig 2c, P = 0.13 n.s.) + Swanson 2004 [14]",
        "tier": "experimental_design_deduction",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_helicase_required",
        "leaves": [
            "urn:eigenius:pub:wrn:lit:lit_wrn_separable",
            "urn:eigenius:pub:wrn:va_fail_k577m",
            "urn:eigenius:pub:wrn:helicase_rule",
        ],
        "premise": 'onco:RequiresActivity("WRN", "helicase")',
        "aliases": [
            'B_RULE = "urn:eigenius:pub:wrn:helicase_rule"',
            'B_LIT = "urn:eigenius:pub:wrn:lit:lit_wrn_separable"',
            'B_ART = "urn:eigenius:pub:wrn:va_fail_k577m"',
            'B_SEP = litclaim:WRNActivitiesSeparable("WRN")',
            'B_FR = onco:FailsToRescue("WRN_cDNA_K577M", "sgWRN_EIJ")',
            'B_RA = onco:RequiresActivity("WRN", "helicase")',
            "B_CERT1 = app(declared(B_RULE, B_SEP -> B_FR -> B_RA), declared(B_LIT, B_SEP))",
        ],
        "cert": "app(B_CERT1, declared(B_ART, B_FR))",
    },
    "invivo_xenograft_lme4": {
        "label": "Wrapped-R lme4 random-slope mixed-model LRT on KM12 shWRN1 xenografts (Fig 2d, 73 obs, P = 0.048) + MSI organoid",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_vivo",
        "leaves": [
            "urn:eigenius:pub:wrn:vivo_xenograft_table",
            "urn:eigenius:pub:wrn:vivo_lme4_yields_result",
            "urn:eigenius:ingest:file:e9c006d12398d87a36801d4d2ecee56a9932c3536d3ba780f1bb6234a560c89e",
        ],
        "premise": 'onco:InVivoDependence("WRN", "MSI")',
        "aliases": [
            'B_TBL = "urn:eigenius:pub:wrn:vivo_xenograft_table"',
            'B_PROG = "urn:eigenius:pub:wrn:vivo_lme4_yields_result"',
            "B_OBS = core:Asserts(B_TBL)",
            'B_IVD = onco:InVivoDependence("WRN", "MSI")',
        ],
        "cert": "app(declared(B_PROG, B_OBS -> B_IVD), observed(B_TBL, B_OBS))",
    },
    "invivo_seed_control": {
        "label": "C911 seed-matched shRNA control logic in KM12 xenografts (Fig 2d) + Buehler 2012 [16]",
        "tier": "experimental_design_deduction",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_vivo_ontarget",
        "leaves": [
            "urn:eigenius:pub:wrn:lit:lit_c911_design",
            "urn:eigenius:pub:wrn:vivo_seed_control",
            "urn:eigenius:pub:wrn:seed_control_rule",
        ],
        "premise": 'onco:OnTarget("WRN", "xenograft_growth")',
        "aliases": [
            'B_RULE = "urn:eigenius:pub:wrn:seed_control_rule"',
            'B_LIT = "urn:eigenius:pub:wrn:lit:lit_c911_design"',
            'B_ART = "urn:eigenius:pub:wrn:vivo_seed_control"',
            'B_C911 = litclaim:C911ControlIsValid("shRNA")',
            'B_SC = onco:SeedControlInert("WRN", "xenograft_growth")',
            'B_OT = onco:OnTarget("WRN", "xenograft_growth")',
            "B_CERT1 = app(declared(B_RULE, B_C911 -> B_SC -> B_OT), declared(B_LIT, B_C911))",
        ],
        "cert": "app(B_CERT1, declared(B_ART, B_SC))",
    },
    "cellcycle_recomputed": {
        "label": "Kernel-recomputed EdU S-phase nested ANOVAs across KM12, SW48, and OVK18 (ED Fig 4b)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_cellcycle_recomputed",
        "leaves": [
            "urn:eigenius:pub:wrn:cc_KM12_sampleset",
            "urn:eigenius:pub:wrn:cc_SW48_sampleset",
            "urn:eigenius:pub:wrn:cc_OVK18_sampleset",
            "urn:eigenius:pub:wrn:bridge_cellcycle",
        ],
        "premise": 'onco:CausesCellCycleArrest("WRN", "MSI")',
        "aliases": [
            'B_SS0 = "urn:eigenius:pub:wrn:cc_KM12_sampleset"',
            'B_SS1 = "urn:eigenius:pub:wrn:cc_SW48_sampleset"',
            'B_SS2 = "urn:eigenius:pub:wrn:cc_OVK18_sampleset"',
            'B_C0 = "urn:eigenius:pub:wrn:cc_KM12_plan_yields_main_effect"',
            'B_C1 = "urn:eigenius:pub:wrn:cc_SW48_plan_yields_main_effect"',
            'B_C2 = "urn:eigenius:pub:wrn:cc_OVK18_plan_yields_main_effect"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_cellcycle"',
            "B_OBS0 = core:Asserts(B_SS0)",
            "B_OBS1 = core:Asserts(B_SS1)",
            "B_OBS2 = core:Asserts(B_SS2)",
            "B_K = measurements:lt(measurements:mean_diff_of(B_SS0), 0.0)",
            "B_S = measurements:lt(measurements:mean_diff_of(B_SS1), 0.0)",
            "B_O = measurements:lt(measurements:mean_diff_of(B_SS2), 0.0)",
            'B_CA = onco:CausesCellCycleArrest("WRN", "MSI")',
            "B_CS0 = app(declared(B_C0, B_OBS0 -> B_K), observed(B_SS0, B_OBS0))",
            "B_CS1 = app(declared(B_C1, B_OBS1 -> B_S), observed(B_SS1, B_OBS1))",
            "B_CS2 = app(declared(B_C2, B_OBS2 -> B_O), observed(B_SS2, B_OBS2))",
            "B_CERT1 = app(declared(B_BRIDGE, B_K -> B_S -> B_O -> B_CA), B_CS0)",
            "B_CERT2 = app(B_CERT1, B_CS1)",
        ],
        "cert": "app(B_CERT2, B_CS2)",
    },
    "apoptosis_recomputed": {
        "label": "Kernel-recomputed Annexin V / PI apoptosis nested ANOVAs across KM12, SW48, OVK18 (ED Fig 4c) + shRNA (ED Fig 4d)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_apoptosis_recomputed",
        "leaves": [
            "urn:eigenius:pub:wrn:apop_KM12_sampleset",
            "urn:eigenius:pub:wrn:apop_SW48_sampleset",
            "urn:eigenius:pub:wrn:apop_OVK18_sampleset",
            "urn:eigenius:pub:wrn:apop_shrna_KM12_sampleset",
            "urn:eigenius:pub:wrn:bridge_apoptosis",
        ],
        "premise": 'onco:CausesApoptosis("WRN", "MSI")',
        "aliases": [
            'B_SS0 = "urn:eigenius:pub:wrn:apop_KM12_sampleset"',
            'B_SS1 = "urn:eigenius:pub:wrn:apop_SW48_sampleset"',
            'B_SS2 = "urn:eigenius:pub:wrn:apop_OVK18_sampleset"',
            'B_C0 = "urn:eigenius:pub:wrn:apop_KM12_plan_yields_main_effect"',
            'B_C1 = "urn:eigenius:pub:wrn:apop_SW48_plan_yields_main_effect"',
            'B_C2 = "urn:eigenius:pub:wrn:apop_OVK18_plan_yields_main_effect"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_apoptosis"',
            "B_OBS0 = core:Asserts(B_SS0)",
            "B_OBS1 = core:Asserts(B_SS1)",
            "B_OBS2 = core:Asserts(B_SS2)",
            "B_K = measurements:lt(measurements:mean_diff_of(B_SS0), 0.0)",
            "B_S = measurements:lt(measurements:mean_diff_of(B_SS1), 0.0)",
            "B_O = measurements:lt(measurements:mean_diff_of(B_SS2), 0.0)",
            'B_CA = onco:CausesApoptosis("WRN", "MSI")',
            "B_CS0 = app(declared(B_C0, B_OBS0 -> B_K), observed(B_SS0, B_OBS0))",
            "B_CS1 = app(declared(B_C1, B_OBS1 -> B_S), observed(B_SS1, B_OBS1))",
            "B_CS2 = app(declared(B_C2, B_OBS2 -> B_O), observed(B_SS2, B_OBS2))",
            "B_CERT1 = app(declared(B_BRIDGE, B_K -> B_S -> B_O -> B_CA), B_CS0)",
            "B_CERT2 = app(B_CERT1, B_CS1)",
        ],
        "cert": "app(B_CERT2, B_CS2)",
    },
    "p53_activation_and_gsea": {
        "label": "Wrapped-R emmeans p-p53(S15)/p21 IF over 175,974 cells (Fig 3b-c, ED Fig 5) + Loughery 2014 [17] + RNA-seq GSEA (GSE126464)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_p53_activation",
        "leaves": [
            "urn:eigenius:ingest:file:8d26fbb8aafb610a4952c6281b4088b41bb1ffc6d3318b16c7f7ca164c86c519",
            "urn:eigenius:pub:wrn:if_ed5_yields_result",
            "urn:eigenius:pub:wrn:lit:lit_ps15_readout",
            "urn:eigenius:pub:wrn:p53_activation_rule",
            "urn:eigenius:ingest:file:e66c70f32079bc137b6e3849fc71d5cf0d3e42caed3e8b8e7be4a3bc4876daa5",
        ],
        "premise": 'onco:ActivatesP53Response("WRN", "MSI")',
        "aliases": [
            'B_RULE = "urn:eigenius:pub:wrn:p53_activation_rule"',
            'B_LIT = "urn:eigenius:pub:wrn:lit:lit_ps15_readout"',
            'B_FILE = "urn:eigenius:ingest:file:8d26fbb8aafb610a4952c6281b4088b41bb1ffc6d3318b16c7f7ca164c86c519"',
            'B_PROG = "urn:eigenius:pub:wrn:if_ed5_yields_result"',
            'B_PS15 = litclaim:pS15MarksP53Activation("p53")',
            'B_RM = onco:RaisesP53DamageMarkers("WRN", "MSI")',
            'B_AP = onco:ActivatesP53Response("WRN", "MSI")',
            "B_OBS = core:Asserts(B_FILE)",
            "B_CERT1 = app(declared(B_RULE, B_PS15 -> B_RM -> B_AP), declared(B_LIT, B_PS15))",
        ],
        "cert": "app(B_CERT1, app(declared(B_PROG, B_OBS -> B_RM), observed(B_FILE, B_OBS)))",
    },
    "p53_modulates_recomputed": {
        "label": "Kernel-recomputed TP53-intact vs TP53-impaired MSI WRN dependency Wilcoxon (ED Fig 5g, n = 23 vs 13, P = 0.02)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_p53_modulates",
        "leaves": [
            "urn:eigenius:pub:wrn:p53_dep_sampleset",
            "urn:eigenius:pub:wrn:p53_dep_plan_yields_main_effect",
            "urn:eigenius:pub:wrn:bridge_p53_modulates",
        ],
        "premise": 'onco:ModulatesDependence("TP53", "WRN")',
        "aliases": [
            'B_SS = "urn:eigenius:pub:wrn:p53_dep_sampleset"',
            'B_CLAIM = "urn:eigenius:pub:wrn:p53_dep_plan_yields_main_effect"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_p53_modulates"',
            "B_OBS = core:Asserts(B_SS)",
            "B_STAT = measurements:lt(measurements:mean_diff_of(B_SS), 0.0)",
            'B_MD = onco:ModulatesDependence("TP53", "WRN")',
            "B_CS = app(declared(B_CLAIM, B_OBS -> B_STAT), observed(B_SS, B_OBS))",
        ],
        "cert": "app(declared(B_BRIDGE, B_STAT -> B_MD), B_CS)",
    },
    "dsb_gh2ax_recomputed": {
        "label": "Wrapped-R per-cell gamma-H2AX intensity & foci + Apple-53BP1 foci warrants (Fig 4a-c, ED Fig 6, 166,922 cells)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_dsb_gh2ax",
        "leaves": [
            "urn:eigenius:ingest:file:d8da9e9535f0f863e8ca541c63982804fa1e0fb9e9a9d3d721650c08ef625f95",
            "urn:eigenius:ingest:file:70abbad2f5319ae18ed840cd36bb3b75805ecd5c75f2adf940858e719e4b198c",
            "urn:eigenius:ingest:file:1ba6dc6f78b10cee9ebc25287cc35170fffc11c357e6f371469395bfc14e9b83",
            "urn:eigenius:pub:wrn:gh2ax_yields_result",
        ],
        "premise": 'onco:CausesDSBs("WRN", "MSI")',
        "aliases": [
            'B_FILE = "urn:eigenius:ingest:file:d8da9e9535f0f863e8ca541c63982804fa1e0fb9e9a9d3d721650c08ef625f95"',
            'B_PROG = "urn:eigenius:pub:wrn:gh2ax_yields_result"',
            "B_OBS = core:Asserts(B_FILE)",
            'B_DSB = onco:CausesDSBs("WRN", "MSI")',
        ],
        "cert": "app(declared(B_PROG, B_OBS -> B_DSB), observed(B_FILE, B_OBS))",
    },
    "ddr_signaling_recomputed": {
        "label": "Wrapped-R per-cell phospho-ATM(S1981) foci interaction lm (ED Fig 7, 191,241 cells) + Chk2(T68) immunoblot",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_ddr_signaling",
        "leaves": [
            "urn:eigenius:ingest:file:9a718df80087dece5ca9c36af2cb647f06913e1a4a54b7dd038a60ba2cc325de",
            "urn:eigenius:pub:wrn:patm_yields_result",
            "urn:eigenius:pub:wrn:mech_dsb",
        ],
        "premise": 'onco:ActivatesDSBResponse("WRN", "MSI")',
        "aliases": [
            'B_FILE = "urn:eigenius:ingest:file:9a718df80087dece5ca9c36af2cb647f06913e1a4a54b7dd038a60ba2cc325de"',
            'B_PROG = "urn:eigenius:pub:wrn:patm_yields_result"',
            "B_OBS = core:Asserts(B_FILE)",
            'B_DDR = onco:ActivatesDSBResponse("WRN", "MSI")',
        ],
        "cert": "app(declared(B_PROG, B_OBS -> B_DDR), observed(B_FILE, B_OBS))",
    },
    "not_telomere_fish": {
        "label": "Telomere PNA-FISH of metaphase spreads ruling out telomeric fusion/loss defect (Fig 4d-e, ED Fig 8a)",
        "tier": "experimental_design_deduction",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_not_telomere",
        "leaves": [
            "urn:eigenius:pub:wrn:fish_readout",
            "urn:eigenius:ingest:file:90a7bc2dd50f6a934ab1f051c8cdf670a1507dd8c19736937fb371bf7a63b6de",
        ],
        "premise": 'onco:NotViaTelomereDefect("WRN", "MSI")',
        "aliases": [],
        "cert": 'declared("urn:eigenius:pub:wrn:fish_readout", onco:NotViaTelomereDefect("WRN", "MSI"))',
    },
    "coloc_recomputed": {
        "label": "Kernel-recomputed WRN-fibrillarin Pearson colocalization t-test (ED Fig 8d) + Bendtsen 2014 [20]",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_coloc_recomputed",
        "leaves": [
            "urn:eigenius:pub:wrn:coloc_sampleset",
            "urn:eigenius:pub:wrn:coloc_plan_yields_main_effect",
            "urn:eigenius:pub:wrn:bridge_coloc",
            "urn:eigenius:pub:wrn:lit:lit_wrn_nucleolar",
        ],
        "premise": 'onco:ReducedNucleolarColocalization("WRN", "MSI")',
        "aliases": [
            'B_SS = "urn:eigenius:pub:wrn:coloc_sampleset"',
            'B_CLAIM = "urn:eigenius:pub:wrn:coloc_plan_yields_main_effect"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_coloc"',
            "B_OBS = core:Asserts(B_SS)",
            "B_STAT = measurements:lt(measurements:mean_diff_of(B_SS), 0.0)",
            'B_RC = onco:ReducedNucleolarColocalization("WRN", "MSI")',
            "B_CS = app(declared(B_CLAIM, B_OBS -> B_STAT), observed(B_SS, B_OBS))",
        ],
        "cert": "app(declared(B_BRIDGE, B_STAT -> B_RC), B_CS)",
    },
    "paralog_recomputed": {
        "label": "Wrapped-R gene-loss linear regression over 1.6 GB DepMap omics container + POLE control (ED Fig 9a-b, worst P ~ 1e-58)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_paralog",
        "leaves": [
            "urn:eigenius:ingest:file:14e82c398188b9f61ad2255301726551884354e90d1fd4ea612bfe6c709c85ed",
            "urn:eigenius:pub:wrn:paralog_ctrl_yields_result",
        ],
        "premise": 'onco:NotExplainedByParalogLoss("WRN", "MSI")',
        "aliases": [
            'B_FILE = "urn:eigenius:ingest:file:14e82c398188b9f61ad2255301726551884354e90d1fd4ea612bfe6c709c85ed"',
            'B_PROG = "urn:eigenius:pub:wrn:paralog_ctrl_yields_result"',
            "B_OBS = core:Asserts(B_FILE)",
            'B_PAR = onco:NotExplainedByParalogLoss("WRN", "MSI")',
        ],
        "cert": "app(declared(B_PROG, B_OBS -> B_PAR), observed(B_FILE, B_OBS))",
    },
    "hcr_recomputed": {
        "label": "Kernel-recomputed FM-HCR plasmid mismatch-repair reactivation t-test in HCT116 Ch3+5 (ED Fig 10a)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_hcr_recomputed",
        "leaves": [
            "urn:eigenius:pub:wrn:hcr_sampleset",
            "urn:eigenius:pub:wrn:hcr_plan_yields_main_effect",
            "urn:eigenius:pub:wrn:bridge_hcr",
            "urn:eigenius:pub:wrn:lit:lit_msh3_instability",
        ],
        "premise": 'onco:MMRRestorationRestoresRepair("HCT116", "Ch3plus5")',
        "aliases": [
            'B_SS = "urn:eigenius:pub:wrn:hcr_sampleset"',
            'B_CLAIM = "urn:eigenius:pub:wrn:hcr_plan_yields_main_effect"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_hcr"',
            "B_OBS = core:Asserts(B_SS)",
            "B_STAT = measurements:lt(measurements:mean_diff_of(B_SS), 0.0)",
            'B_MR = onco:MMRRestorationRestoresRepair("HCT116", "Ch3plus5")',
            "B_CS = app(declared(B_CLAIM, B_OBS -> B_STAT), observed(B_SS, B_OBS))",
        ],
        "cert": "app(declared(B_BRIDGE, B_STAT -> B_MR), B_CS)",
    },
    "mmr_restoration_recomputed": {
        "label": "Kernel-recomputed HCT116 Ch3+5 MMR restoration & MLH1-KO re-sensitization crossed ANOVAs (Fig 4f, ED Fig 10c, P = 5.7e-20)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_mmr",
        "leaves": [
            "urn:eigenius:pub:wrn:mmr_rescue_sampleset",
            "urn:eigenius:pub:wrn:mmr_resens1_sampleset",
            "urn:eigenius:pub:wrn:mmr_resens2_sampleset",
            "urn:eigenius:pub:wrn:bridge_mmr_restoration",
            "urn:eigenius:pub:wrn:mmr_rule",
        ],
        "premise": 'onco:ContributesToDependence("dMMR", "WRN")',
        "aliases": [
            'B_SS0 = "urn:eigenius:pub:wrn:mmr_rescue_sampleset"',
            'B_SS1 = "urn:eigenius:pub:wrn:mmr_resens1_sampleset"',
            'B_SS2 = "urn:eigenius:pub:wrn:mmr_resens2_sampleset"',
            'B_C0 = "urn:eigenius:pub:wrn:mmr_rescue_plan_yields_main_effect"',
            'B_C1 = "urn:eigenius:pub:wrn:mmr_resens1_plan_yields_main_effect"',
            'B_C2 = "urn:eigenius:pub:wrn:mmr_resens2_plan_yields_main_effect"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_mmr_restoration"',
            'B_RULE = "urn:eigenius:pub:wrn:mmr_rule"',
            "B_OBS0 = core:Asserts(B_SS0)",
            "B_OBS1 = core:Asserts(B_SS1)",
            "B_OBS2 = core:Asserts(B_SS2)",
            "B_K = measurements:lt(measurements:mean_diff_of(B_SS0), 0.0)",
            "B_S = measurements:lt(measurements:mean_diff_of(B_SS1), 0.0)",
            "B_O = measurements:lt(measurements:mean_diff_of(B_SS2), 0.0)",
            'B_RP = onco:RestorationPartiallyRescues("dMMR", "WRN")',
            'B_CD = onco:ContributesToDependence("dMMR", "WRN")',
            "B_CS0 = app(declared(B_C0, B_OBS0 -> B_K), observed(B_SS0, B_OBS0))",
            "B_CS1 = app(declared(B_C1, B_OBS1 -> B_S), observed(B_SS1, B_OBS1))",
            "B_CS2 = app(declared(B_C2, B_OBS2 -> B_O), observed(B_SS2, B_OBS2))",
            "B_CERT1 = app(declared(B_BRIDGE, B_K -> B_S -> B_O -> B_RP), B_CS0)",
            "B_CERT2 = app(B_CERT1, B_CS1)",
            "B_CERT_RP = app(B_CERT2, B_CS2)",
        ],
        "cert": "app(declared(B_RULE, B_RP -> B_CD), B_CERT_RP)",
    },
    "main_synthesis": {
        "label": "Capstone 6-premise synthesis modus ponens (C-VAL + C-VIVO + D-HELICASE + C-MECH + C-MMR + C-PARALOG -> SyntheticLethal)",
        "tier": "capstone_synthesis",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_main",
        "leaves": [
            "urn:eigenius:pub:wrn:viab_KM12_sampleset",
            "urn:eigenius:pub:wrn:viab_OVK18_sampleset",
            "urn:eigenius:pub:wrn:vivo_xenograft_table",
            "urn:eigenius:pub:wrn:lit:lit_wrn_separable",
            "urn:eigenius:pub:wrn:va_fail_k577m",
            "urn:eigenius:pub:wrn:mech_dsb",
            "urn:eigenius:pub:wrn:cc_KM12_sampleset",
            "urn:eigenius:pub:wrn:cc_SW48_sampleset",
            "urn:eigenius:pub:wrn:cc_OVK18_sampleset",
            "urn:eigenius:pub:wrn:apop_KM12_sampleset",
            "urn:eigenius:pub:wrn:apop_SW48_sampleset",
            "urn:eigenius:pub:wrn:apop_OVK18_sampleset",
            "urn:eigenius:pub:wrn:mmr_rescue_sampleset",
            "urn:eigenius:pub:wrn:mmr_resens1_sampleset",
            "urn:eigenius:pub:wrn:mmr_resens2_sampleset",
            "urn:eigenius:ingest:file:14e82c398188b9f61ad2255301726551884354e90d1fd4ea612bfe6c709c85ed",
            "urn:eigenius:pub:wrn:synthesis_rule",
        ],
        "premise": 'onco:SyntheticLethal("WRN", "MSI")',
        "aliases": [
            # 1. C-VAL (SelectiveViabilityDependence)
            'M_V_SS0 = "urn:eigenius:pub:wrn:viab_KM12_sampleset"',
            'M_V_SS1 = "urn:eigenius:pub:wrn:viab_OVK18_sampleset"',
            'M_V_K = measurements:lt(measurements:mean_diff_of(M_V_SS0), 0.0)',
            'M_V_O = measurements:lt(measurements:mean_diff_of(M_V_SS1), 0.0)',
            'M_SVD = onco:SelectiveViabilityDependence("WRN", "MSI")',
            'M_V_CS0 = app(declared("urn:eigenius:pub:wrn:viab_KM12_plan_yields_main_effect", core:Asserts(M_V_SS0) -> M_V_K), observed(M_V_SS0, core:Asserts(M_V_SS0)))',
            'M_V_CS1 = app(declared("urn:eigenius:pub:wrn:viab_OVK18_plan_yields_main_effect", core:Asserts(M_V_SS1) -> M_V_O), observed(M_V_SS1, core:Asserts(M_V_SS1)))',
            'M_C_SVD = app(app(declared("urn:eigenius:pub:wrn:bridge_viability", M_V_K -> M_V_O -> M_SVD), M_V_CS0), M_V_CS1)',
            # 2. C-VIVO (InVivoDependence)
            'M_IV_TBL = "urn:eigenius:pub:wrn:vivo_xenograft_table"',
            'M_IVD = onco:InVivoDependence("WRN", "MSI")',
            'M_C_IVD = app(declared("urn:eigenius:pub:wrn:vivo_lme4_yields_result", core:Asserts(M_IV_TBL) -> M_IVD), observed(M_IV_TBL, core:Asserts(M_IV_TBL)))',
            # 3. D-HELICASE (RequiresActivity)
            'M_SEP = litclaim:WRNActivitiesSeparable("WRN")',
            'M_FR = onco:FailsToRescue("WRN_cDNA_K577M", "sgWRN_EIJ")',
            'M_RA = onco:RequiresActivity("WRN", "helicase")',
            'M_C_RA = app(app(declared("urn:eigenius:pub:wrn:helicase_rule", M_SEP -> M_FR -> M_RA), declared("urn:eigenius:pub:wrn:lit:lit_wrn_separable", M_SEP)), declared("urn:eigenius:pub:wrn:va_fail_k577m", M_FR))',
            # 4. C-MECH (DSBDrivenLethality)
            'M_CC0 = "urn:eigenius:pub:wrn:cc_KM12_sampleset"',
            'M_CC1 = "urn:eigenius:pub:wrn:cc_SW48_sampleset"',
            'M_CC2 = "urn:eigenius:pub:wrn:cc_OVK18_sampleset"',
            'M_CC_K = measurements:lt(measurements:mean_diff_of(M_CC0), 0.0)',
            'M_CC_S = measurements:lt(measurements:mean_diff_of(M_CC1), 0.0)',
            'M_CC_O = measurements:lt(measurements:mean_diff_of(M_CC2), 0.0)',
            'M_CA = onco:CausesCellCycleArrest("WRN", "MSI")',
            'M_CC_CS0 = app(declared("urn:eigenius:pub:wrn:cc_KM12_plan_yields_main_effect", core:Asserts(M_CC0) -> M_CC_K), observed(M_CC0, core:Asserts(M_CC0)))',
            'M_CC_CS1 = app(declared("urn:eigenius:pub:wrn:cc_SW48_plan_yields_main_effect", core:Asserts(M_CC1) -> M_CC_S), observed(M_CC1, core:Asserts(M_CC1)))',
            'M_CC_CS2 = app(declared("urn:eigenius:pub:wrn:cc_OVK18_plan_yields_main_effect", core:Asserts(M_CC2) -> M_CC_O), observed(M_CC2, core:Asserts(M_CC2)))',
            'M_C_CA = app(app(app(declared("urn:eigenius:pub:wrn:bridge_cellcycle", M_CC_K -> M_CC_S -> M_CC_O -> M_CA), M_CC_CS0), M_CC_CS1), M_CC_CS2)',
            'M_AP0 = "urn:eigenius:pub:wrn:apop_KM12_sampleset"',
            'M_AP1 = "urn:eigenius:pub:wrn:apop_SW48_sampleset"',
            'M_AP2 = "urn:eigenius:pub:wrn:apop_OVK18_sampleset"',
            'M_AP_K = measurements:lt(measurements:mean_diff_of(M_AP0), 0.0)',
            'M_AP_S = measurements:lt(measurements:mean_diff_of(M_AP1), 0.0)',
            'M_AP_O = measurements:lt(measurements:mean_diff_of(M_AP2), 0.0)',
            'M_AA = onco:CausesApoptosis("WRN", "MSI")',
            'M_AP_CS0 = app(declared("urn:eigenius:pub:wrn:apop_KM12_plan_yields_main_effect", core:Asserts(M_AP0) -> M_AP_K), observed(M_AP0, core:Asserts(M_AP0)))',
            'M_AP_CS1 = app(declared("urn:eigenius:pub:wrn:apop_SW48_plan_yields_main_effect", core:Asserts(M_AP1) -> M_AP_S), observed(M_AP1, core:Asserts(M_AP1)))',
            'M_AP_CS2 = app(declared("urn:eigenius:pub:wrn:apop_OVK18_plan_yields_main_effect", core:Asserts(M_AP2) -> M_AP_O), observed(M_AP2, core:Asserts(M_AP2)))',
            'M_C_AA = app(app(app(declared("urn:eigenius:pub:wrn:bridge_apoptosis", M_AP_K -> M_AP_S -> M_AP_O -> M_AA), M_AP_CS0), M_AP_CS1), M_AP_CS2)',
            'M_DSB = onco:CausesDSBs("WRN", "MSI")',
            'M_DL = onco:DSBDrivenLethality("WRN", "MSI")',
            'M_C_DL = app(app(app(declared("urn:eigenius:pub:wrn:mech_rule", M_DSB -> M_CA -> M_AA -> M_DL), declared("urn:eigenius:pub:wrn:mech_dsb", M_DSB)), M_C_CA), M_C_AA)',
            # 5. C-MMR (ContributesToDependence)
            'M_MM0 = "urn:eigenius:pub:wrn:mmr_rescue_sampleset"',
            'M_MM1 = "urn:eigenius:pub:wrn:mmr_resens1_sampleset"',
            'M_MM2 = "urn:eigenius:pub:wrn:mmr_resens2_sampleset"',
            'M_MM_K = measurements:lt(measurements:mean_diff_of(M_MM0), 0.0)',
            'M_MM_S = measurements:lt(measurements:mean_diff_of(M_MM1), 0.0)',
            'M_MM_O = measurements:lt(measurements:mean_diff_of(M_MM2), 0.0)',
            'M_RP = onco:RestorationPartiallyRescues("dMMR", "WRN")',
            'M_CD = onco:ContributesToDependence("dMMR", "WRN")',
            'M_MM_CS0 = app(declared("urn:eigenius:pub:wrn:mmr_rescue_plan_yields_main_effect", core:Asserts(M_MM0) -> M_MM_K), observed(M_MM0, core:Asserts(M_MM0)))',
            'M_MM_CS1 = app(declared("urn:eigenius:pub:wrn:mmr_resens1_plan_yields_main_effect", core:Asserts(M_MM1) -> M_MM_S), observed(M_MM1, core:Asserts(M_MM1)))',
            'M_MM_CS2 = app(declared("urn:eigenius:pub:wrn:mmr_resens2_plan_yields_main_effect", core:Asserts(M_MM2) -> M_MM_O), observed(M_MM2, core:Asserts(M_MM2)))',
            'M_C_RP = app(app(app(declared("urn:eigenius:pub:wrn:bridge_mmr_restoration", M_MM_K -> M_MM_S -> M_MM_O -> M_RP), M_MM_CS0), M_MM_CS1), M_MM_CS2)',
            'M_C_CD = app(declared("urn:eigenius:pub:wrn:mmr_rule", M_RP -> M_CD), M_C_RP)',
            # 6. C-PARALOG (NotExplainedByParalogLoss)
            'M_PF = "urn:eigenius:ingest:file:14e82c398188b9f61ad2255301726551884354e90d1fd4ea612bfe6c709c85ed"',
            'M_PAR = onco:NotExplainedByParalogLoss("WRN", "MSI")',
            'M_C_PAR = app(declared("urn:eigenius:pub:wrn:paralog_ctrl_yields_result", core:Asserts(M_PF) -> M_PAR), observed(M_PF, core:Asserts(M_PF)))',
            # Synthesis spine
            'M_SL = onco:SyntheticLethal("WRN", "MSI")',
            'M_RULE_P = M_SVD -> M_IVD -> M_RA -> M_DL -> M_CD -> M_PAR -> M_SL',
            'M_S1 = app(declared("urn:eigenius:pub:wrn:synthesis_rule", M_RULE_P), M_C_SVD)',
            'M_S2 = app(M_S1, M_C_IVD)',
            'M_S3 = app(M_S2, M_C_RA)',
            'M_S4 = app(M_S3, M_C_DL)',
            'M_S5 = app(M_S4, M_C_CD)',
        ],
        "cert": "app(M_S5, M_C_PAR)",
    },
}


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
        51: "dd_drive",
        65: "dd_drive",
        140: "helicase_required",
        144: "helicase_required",
        145: "helicase_required",
        148: "helicase_required",
        149: "helicase_required",
        152: "invivo_seed_control",
        154: "invivo_seed_control",
        174: "invivo_seed_control",
        190: "apoptosis_recomputed",
        191: "apoptosis_recomputed",
        193: "apoptosis_recomputed",
        318: "not_telomere_fish",
        319: "mmr_restoration_recomputed",
        321: "mmr_restoration_recomputed",
        322: "not_telomere_fish",
        399: "hcr_recomputed",
        424: "hcr_recomputed",
        425: "hcr_recomputed",
        426: "hcr_recomputed",
        427: "hcr_recomputed",
        441: "hcr_recomputed",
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
    if locator in {"#body.p1.s2", "#body.p1.s3", "#body.p1.s4", "#body.p2.s1"}:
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
    if locator in {"#ed-fig1.p1.s0", "#ed-fig1.p1.s1", "#ed-fig1.p1.s2"}:
        return "msi_classification_and_omics"
    if locator in {"#ed-fig1.p1.s3", "#ed-fig1.p1.s4", "#ed-fig1.p1.s5", "#ed-fig1.p1.s6"}:
        return "recq_recomputed"
    if locator.startswith("#ed-fig1.p1."):
        return "biomarker_recomputed"

    # Body §p3 + ED Fig 2 (Lineage & mutator load)
    if locator == "#body.p3.s1":
        return "wrn_selective_recomputed"
    if locator == "#body.p3.s5":
        return "biomarker_recomputed"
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
    if locator.startswith("#body.p12.") or locator.startswith("#ed-fig9."):
        return "paralog_recomputed"

    # Body §p13-p14 + ED Fig 10 (MMR restoration & mutator-load interplay)
    if locator in {"#body.p14.s1", "#body.p14.s2"}:
        return "refine_recomputed"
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
        return "p53_activation_and_gsea"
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
        return "mmr_restoration_recomputed"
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
        "compresses": [50, 51, 84, 112, 114, 116, 150, 155, 160],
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
        "compresses": [112, 122, 148, 150, 155, 160],
        "qualifiers": [113, 123, 147, 152, 156],
        "desc": "Figure 2 title compressing multi-assay, rescue, domain-dissection, xenograft, and organoid validation with sgWRN2 [123], E84A [147], C911 [152], and shRNA escape [156] qualifiers.",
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
        "compresses": [187, 190, 220, 222, 224, 226],
        "qualifiers": [225, 228, 229, 235],
        "desc": "Figure 3 title compressing GSEA and phospho-p53(S15) DDR induction with MSS/TP53-mutant response qualifiers [225, 228, 229, 235].",
    },
    {
        "id": "comp_edfig5_title",
        "summary": 252,
        "compresses": [224, 226, 255, 262, 268, 270],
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
        "compresses": [364, 365, 366, 367, 368, 375],
        "qualifiers": [354, 363],
        "desc": "Extended Data Figure 8 title compressing nucleoplasmic WRN relocalization in MSI cells with non-telomeric FISH [354] and WRN antibody specificity [363] controls.",
    },
    {
        "id": "comp_edfig9_title_paralog",
        "summary": 387,
        "compresses": [380, 382, 383, 384, 389, 390, 391],
        "qualifiers": [383, 392],
        "desc": "Extended Data Figure 9 title (part 1) compressing genome-wide gene-loss linear regression controlling for paralog co-inactivation [383, 392].",
    },
    {
        "id": "comp_edfig9_title_hypermut",
        "summary": 388,
        "compresses": [385, 386, 394],
        "qualifiers": [385],
        "desc": "Extended Data Figure 9 title (part 2) compressing POLE-mutant hypermutated MSS non-dependence [385].",
    },
    {
        "id": "comp_edfig10_title",
        "summary": 423,
        "compresses": [399, 404, 405, 406, 409, 424, 430],
        "qualifiers": [408, 409, 413],
        "desc": "Extended Data Figure 10 title compressing HCT116 Ch3+5 MMR restoration and MLH1-KO re-sensitization [408] with the partial-only rescue caveat [409, 413].",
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
        'namespace umlscui       = "urn:eigenius:umlscui";',
        'namespace units         = "urn:eigenius:units";',
        'namespace wdoc          = "urn:eigenius:pub:wrn-doc";',
        'namespace wrn_doc       = "urn:eigenius:pub:wrn-doc";',
        'namespace wn            = "urn:eigenius:wn";',
        'namespace wrn           = "urn:eigenius:pub:wrn";',
        'namespace wrn_prose     = "urn:eigenius:pub:wrn-prose";',
        'namespace wrn_bridge    = "urn:eigenius:pub:wrn-bridge";',
        "",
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
            premise = thread["premise"]
            rationale = f"[{loc} | CNL #{k}] «{cnl_text}» — grounded via {thread['label']} ({thread['chain_anchor']})."

            alias_lines = list(thread["aliases"]) + [
                f"B_TARGET_PROP = ({premise}) -> ({term_k})"
            ]
            alias_block = ",\n                     ".join(alias_lines)
            bridge_iri = f"urn:eigenius:pub:wrn-bridge:bridge_claim_{k}"
            cert_expr = f'app(declared("{bridge_iri}", B_TARGET_PROP), {thread["cert"]})'

            lines.extend(
                [
                    f"resource wrn_bridge:bridge_claim_{k} : justification:Declaration {{",
                    f'    core:short_name         = "bridge_claim_{k}";',
                    "    prov:was_attributed_to  = wdoc:encoding_agent;",
                    "    prov:had_primary_source = wrn_bridge:warrant_prose_claim_alignment;",
                    f'    prov:rationale          = "{esc(rationale)}";',
                    "    eigentt:proposition     = type_expr(",
                    f"        ({premise}) -> ({term_k})",
                    "    );",
                    "}",
                    f"resource wrn_bridge:bridge_claim_{k}_trace : prov:DeclarationTrace {{",
                    f"    prov:resource           = wrn_bridge:bridge_claim_{k};",
                    "    prov:was_attributed_to  = wdoc:encoding_agent;",
                    "    prov:had_primary_source = wrn_bridge:warrant_prose_claim_alignment;",
                    f'    prov:timestamp          = "{TIMESTAMP}";',
                    "}",
                    f"resource wrn_bridge:concl_claim_{k} : justification:Conclusion {{",
                    "    justification:grounds_judgement =",
                    "        holds(eigentt:logic_kernel,",
                    f"              type_expr(alias\n                     {alias_block}\n                 in\n                     {cert_expr}),",
                    f"              type_expr(justification:Grounds({term_k})));",
                    "}",
                ]
            )

            warranted_claim_records.append(
                {
                    "cnl_ordinal": k,
                    "claim_curie": f"wrn_prose:claim_{k}",
                    "bridge_curie": f"wrn_bridge:bridge_claim_{k}",
                    "conclusion_curie": f"wrn_bridge:concl_claim_{k}",
                    "unit_curie": uid,
                    "locator": loc,
                    "thread_id": thread_id,
                    "tier": thread["tier"],
                    "chain_anchor": thread["chain_anchor"],
                    "premise": premise,
                    "leaves": thread["leaves"],
                }
            )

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
        "threads": {
            tid: {
                "label": t["label"],
                "tier": t["tier"],
                "chain_anchor": t["chain_anchor"],
                "premise": t["premise"],
                "leaves": t["leaves"],
            }
            for tid, t in PROOF_THREADS.items()
        },
        "exemptions": exempt_unit_records,
        "compressions": compression_records_meta,
        "warranted": warranted_claim_records,
        "cuts": cut_claim_records,
    }
    OUT_SUMMARY_JSON.write_text(json.dumps(summary, indent=2) + "\n")

    total_esl_resources = (
        1  # warrant_prose_claim_alignment
        + len(exempt_unit_records)
        + len(compression_records_meta)
        + 3 * len(warranted_claim_records)
    )
    print(f"Wrote {OUT_ESL.name}: {total_esl_resources} resources ({len(lines)} lines)")
    print(
        f"  Warranted claims:   {len(warranted_claim_records)} / {len(claim_props)} landed "
        f"(+{sum(len(x['cnl_ordinals']) for x in exempt_unit_records)} exempt = "
        f"{len(warranted_claim_records) + sum(len(x['cnl_ordinals']) for x in exempt_unit_records)} / {len(claim_props)})"
    )
    print(f"  Exempt units:       {len(exempt_unit_records)}")
    print(f"  CompressionRecords: {len(compression_records_meta)}")
    print(f"  Cut sentences:      {len(cut_claim_records)} -> {[c['cnl_ordinal'] for c in cut_claim_records]}")
    for tid, cnt in sorted(thread_counts.items(), key=lambda kv: -kv[1]):
        print(f"    {tid:30s} {cnt:4d}")


if __name__ == "__main__":
    main()
