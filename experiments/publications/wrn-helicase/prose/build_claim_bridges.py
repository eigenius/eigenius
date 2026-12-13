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
        "premise": 'litclaim:SyntheticLethalityExploitable("anticancer_therapy")',
        "aliases": [],
        "cert": 'declared("urn:eigenius:pub:wrn:lit:lit_synthetic_lethality", litclaim:SyntheticLethalityExploitable("anticancer_therapy"))',
    },
    "h1_msi_vulnerability": {
        "label": "Declared MSI/dMMR synthetic-lethal vulnerability hypothesis (wrn:h1)",
        "tier": "declared_hypothesis",
        "chain_anchor": "urn:eigenius:pub:wrn:h1",
        "premise": 'onco:SelectivelyEssential("some_gene", "MSI")',
        "aliases": [],
        "cert": 'declared("urn:eigenius:pub:wrn:h1", onco:SelectivelyEssential("some_gene", "MSI"))',
    },
    "dd_achilles": {
        "label": "Wrapped-R limma moderated-t CRISPR-CERES differential dependency in Project Achilles (Fig 1c, Q = 4.81e-24)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_dd_achilles",
        "premise": 'onco:TopDifferentialDependency("WRN", "Achilles_MSI")',
        "aliases": [
            'B_FILE = "urn:eigenius:ingest:file:2186669de8ade17bfbf7f2bc3e67e8af59d644800bf793ef103c67a4692eb68b"',
            'B_PROG = "urn:eigenius:pub:wrn:dd_achilles_limma_yields_result"',
            "B_OBS = core:Asserts(B_FILE)",
            'B_TDD = onco:TopDifferentialDependency("WRN", "Achilles_MSI")',
        ],
        "cert": "app(declared(B_PROG, B_OBS -> B_TDD), observed(B_FILE, B_OBS))",
    },
    "dd_drive": {
        "label": "Wrapped-R limma moderated-t RNAi DEMETER2 differential dependency in Project DRIVE (Fig 1c, Q = 1.46e-45)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_dd_drive",
        "premise": 'onco:TopDifferentialDependency("WRN", "DRIVE_MSI")',
        "aliases": [
            'B_FILE = "urn:eigenius:ingest:file:3f863c296188be1aa8a491ef5489b135a9bfd65266f05d0690225d20fc38254b"',
            'B_PROG = "urn:eigenius:pub:wrn:dd_drive_limma_yields_result"',
            "B_OBS = core:Asserts(B_FILE)",
            'B_TDD = onco:TopDifferentialDependency("WRN", "DRIVE_MSI")',
        ],
        "cert": "app(declared(B_PROG, B_OBS -> B_TDD), observed(B_FILE, B_OBS))",
    },
    "dd_gdsc_pcr": {
        "label": "Wrapped-R limma moderated-t under GDSC multiplex-PCR MSI calls in Achilles (Q = 4.66e-20) & DRIVE (Q = 3.66e-28, ED Fig 1b)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_dd_gdsc_two_screen",
        "premise": 'onco:TopDifferentialDependency("WRN", "GDSC_PCR_two_screen")',
        "aliases": [
            'B_F_ACH = "urn:eigenius:ingest:file:2186669de8ade17bfbf7f2bc3e67e8af59d644800bf793ef103c67a4692eb68b"',
            'B_F_DRV = "urn:eigenius:ingest:file:3f863c296188be1aa8a491ef5489b135a9bfd65266f05d0690225d20fc38254b"',
            'B_P_ACH = "urn:eigenius:pub:wrn:dd_gdsc_limma_yields_result"',
            'B_P_DRV = "urn:eigenius:pub:wrn:dd_gdsc_drive_limma_yields_result"',
            'B_BR = "urn:eigenius:pub:wrn:bridge_dd_gdsc_two_screen"',
            "B_O_ACH = core:Asserts(B_F_ACH)",
            "B_O_DRV = core:Asserts(B_F_DRV)",
            'B_T_ACH = onco:TopDifferentialDependency("WRN", "Achilles_GDSC_MSI")',
            'B_T_DRV = onco:TopDifferentialDependency("WRN", "DRIVE_GDSC_MSI")',
            'B_T_TWO = onco:TopDifferentialDependency("WRN", "GDSC_PCR_two_screen")',
            "B_C_ACH = app(declared(B_P_ACH, B_O_ACH -> B_T_ACH), observed(B_F_ACH, B_O_ACH))",
            "B_C_DRV = app(declared(B_P_DRV, B_O_DRV -> B_T_DRV), observed(B_F_DRV, B_O_DRV))",
        ],
        "cert": "app(app(declared(B_BR, B_T_ACH -> B_T_DRV -> B_T_TWO), B_C_ACH), B_C_DRV)",
    },
    "pcr_msi_recomputed": {
        "label": "Kernel-recomputed GDSC multiplex-PCR MSI-H vs MSS/MSI-L WRN dependency Wilcoxons in Achilles (19 vs 292) & DRIVE (23 vs 253, ED Fig 1b)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_pcr_msi_recomputed",
        "premise": 'onco:SelectivelyEssential("WRN", "MSI_PCR")',
        "aliases": [
            'B_SS0 = "urn:eigenius:pub:wrn:pcr_msi_achilles_sampleset"',
            'B_SS1 = "urn:eigenius:pub:wrn:pcr_msi_drive_sampleset"',
            'B_C0 = "urn:eigenius:pub:wrn:pcr_msi_achilles_plan_yields_main_effect"',
            'B_C1 = "urn:eigenius:pub:wrn:pcr_msi_drive_plan_yields_main_effect"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_pcr_msi_selective"',
            "B_OBS0 = core:Asserts(B_SS0)",
            "B_OBS1 = core:Asserts(B_SS1)",
            "B_K = measurements:lt(measurements:mean_diff_of(B_SS0), 0.0)",
            "B_O = measurements:lt(measurements:mean_diff_of(B_SS1), 0.0)",
            'B_SE = onco:SelectivelyEssential("WRN", "MSI_PCR")',
            "B_CS0 = app(declared(B_C0, B_OBS0 -> B_K), observed(B_SS0, B_OBS0))",
            "B_CS1 = app(declared(B_C1, B_OBS1 -> B_O), observed(B_SS1, B_OBS1))",
        ],
        "cert": "app(app(declared(B_BRIDGE, B_K -> B_O -> B_SE), B_CS0), B_CS1)",
    },
    "msi_classification_and_omics": {
        "label": "Pinned Supplementary Table 1 MSI, MMR-loss, and dependency annotations (1,415 cell lines)",
        "tier": "pinned_dataset_observation",
        "chain_anchor": "urn:eigenius:pub:wrn:ds_supp1",
        "premise": 'core:Asserts("urn:eigenius:pub:wrn:ds_supp1")',
        "aliases": [],
        "cert": 'observed("urn:eigenius:pub:wrn:ds_supp1", core:Asserts("urn:eigenius:pub:wrn:ds_supp1"))',
    },
    "wrn_selective_recomputed": {
        "label": "Kernel-recomputed MSI vs MSS WRN dependency Wilcoxon rank-sum in MSI-predominant lineages (ED Fig 2a, n = 37 vs 91)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_wrn_selective_recomputed",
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
        "label": "Kernel-recomputed RecQ helicase family WRN Wilcoxon test + family-uniqueness rule (ED Fig 1c, n = 32 vs 413)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_recq_recomputed",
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
        "label": "Kernel-recomputed MSI biomarker PPV >= 0.7 & sensitivity >= 0.9 classifier (ED Fig 1d-e, n = 37 vs 91)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_biomarker_recomputed",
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
    "biomarker_lineage_recomputed": {
        "label": "Kernel-recomputed MSI biomarker lineage-delineation precision Wilcoxon (ED Fig 1d-e, 27/37 predominant vs 2/14 rare, P = 1.8e-4)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_biomarker_lineage_recomputed",
        "premise": 'onco:LineageDelineationImprovesBiomarker("MSI_predominant", "WRN_dependency")',
        "aliases": [
            'B_SS_DEP = "urn:eigenius:pub:wrn:wrn_dep_sampleset"',
            'B_SS_LIN = "urn:eigenius:pub:wrn:biomarker_lineage_precision_sampleset"',
            'B_C0 = "urn:eigenius:pub:wrn:biomarker_plan_yields_ppv"',
            'B_C1 = "urn:eigenius:pub:wrn:biomarker_plan_yields_sensitivity"',
            'B_C2 = "urn:eigenius:pub:wrn:biomarker_lineage_precision_plan_yields_main_effect"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_biomarker_lineage"',
            "B_O_DEP = core:Asserts(B_SS_DEP)",
            "B_O_LIN = core:Asserts(B_SS_LIN)",
            "B_PPV = measurements:ge(measurements:ppv(B_SS_DEP), 0.7)",
            "B_SENS = measurements:ge(measurements:sensitivity(B_SS_DEP), 0.9)",
            "B_LIN = measurements:lt(measurements:mean_diff_of(B_SS_LIN), 0.0)",
            'B_LB = onco:LineageDelineationImprovesBiomarker("MSI_predominant", "WRN_dependency")',
            "B_CS0 = app(declared(B_C0, B_O_DEP -> B_PPV), observed(B_SS_DEP, B_O_DEP))",
            "B_CS1 = app(declared(B_C1, B_O_DEP -> B_SENS), observed(B_SS_DEP, B_O_DEP))",
            "B_CS2 = app(declared(B_C2, B_O_LIN -> B_LIN), observed(B_SS_LIN, B_O_LIN))",
        ],
        "cert": "app(app(app(declared(B_BRIDGE, B_PPV -> B_SENS -> B_LIN -> B_LB), B_CS0), B_CS1), B_CS2)",
    },
    "lineage_mutator_recomputed": {
        "label": "Kernel-recomputed MSI-predominant vs rare-lineage microsatellite deletion load Wilcoxon (ED Fig 2b, P = 1.7e-9)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_lineage_mutator_recomputed",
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
    "lineage_dep_recomputed": {
        "label": "Kernel-recomputed predominant-lineage vs rare-lineage MSI WRN dependency Wilcoxon (ED Fig 2c, n = 37 vs 14, P = 1.1e-5)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_lineage_dep_recomputed",
        "premise": 'onco:ElevatedDependenceInCommonLineages("MSI_common", "MSI_uncommon")',
        "aliases": [
            'B_SS = "urn:eigenius:pub:wrn:lineage_wrn_dep_sampleset"',
            'B_CLAIM = "urn:eigenius:pub:wrn:lineage_wrn_dep_plan_yields_main_effect"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_lineage_wrn_dep"',
            "B_OBS = core:Asserts(B_SS)",
            "B_STAT = measurements:lt(measurements:mean_diff_of(B_SS), 0.0)",
            'B_ED = onco:ElevatedDependenceInCommonLineages("MSI_common", "MSI_uncommon")',
            "B_CS = app(declared(B_CLAIM, B_OBS -> B_STAT), observed(B_SS, B_OBS))",
        ],
        "cert": "app(declared(B_BRIDGE, B_STAT -> B_ED), B_CS)",
    },
    "refine_recomputed": {
        "label": "Kernel-recomputed Spearman correlation between MS deletion load and WRN dependency across all MSI lines (ED Fig 2c, n = 51)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_refine_recomputed",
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
    "refine_common_recomputed": {
        "label": "Kernel-recomputed Spearman correlation between MS deletions and WRN dependency in MSI-predominant lineages (ED Fig 2d, n = 37, rho = -0.57)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_refine_common_recomputed",
        "premise": 'onco:DependencyCorrelatesWithMutatorLoad("WRN", "MSI_common")',
        "aliases": [
            'B_SS = "urn:eigenius:pub:wrn:wrn_corr_common_sampleset"',
            'B_CLAIM = "urn:eigenius:pub:wrn:wrn_corr_common_plan_yields_main_effect"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_mutator_load_common"',
            "B_OBS = core:Asserts(B_SS)",
            "B_STAT = measurements:lt(measurements:spearman_rho(B_SS), 0.0)",
            'B_DC = onco:DependencyCorrelatesWithMutatorLoad("WRN", "MSI_common")',
            "B_CS = app(declared(B_CLAIM, B_OBS -> B_STAT), observed(B_SS, B_OBS))",
        ],
        "cert": "app(declared(B_BRIDGE, B_STAT -> B_DC), B_CS)",
    },
    "val_recomputed": {
        "label": "Kernel-recomputed competitive-growth two-way ANOVAs in KM12 (P = 2.74e-19) & OVK18 (P = 1.2e-7, ED Fig 3b)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_val_recomputed",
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
        "label": "Declared helicase-dead K577M non-rescue readout (Fig 2c) + Swanson 2004 [14] structure-function deduction",
        "tier": "experimental_design_deduction",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_helicase_required",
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
        "label": "Wrapped-R lme4 random-slope mixed-model LRT & negative Dox slope on KM12 shWRN1 xenografts (Fig 2d, 73 obs, P = 0.048)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_vivo",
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
        "label": "C911 seed-matched shRNA control deduction in KM12 xenografts (Fig 2d) + Buehler 2012 [16]",
        "tier": "experimental_design_deduction",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_vivo_ontarget",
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
        "label": "Kernel-recomputed EdU S-phase two-way ANOVAs across KM12, SW48, and OVK18 (ED Fig 4b)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_cellcycle_recomputed",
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
        "label": "Kernel-recomputed Annexin V / PI total-apoptosis two-way ANOVAs across KM12, SW48, and OVK18 (ED Fig 4c)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_apoptosis_recomputed",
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
    "gsea_rnaseq": {
        "label": "Wrapped-R limma-voom + fgsea Hallmark mRNA-seq GSEA on WRN-silenced MSI cells (Fig 3a, GEO GSE126464)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_gsea_transcriptional",
        "premise": 'onco:TranscriptionalDDRResponse("WRN", "MSI")',
        "aliases": [
            'B_FILE = "urn:eigenius:ingest:file:e66c70f32079bc137b6e3849fc71d5cf0d3e42caed3e8b8e7be4a3bc4876daa5"',
            "B_OBS = core:Asserts(B_FILE)",
            'B_P_PROL = "urn:eigenius:pub:wrn:gsea_mech_yields_g2m_e2f"',
            'B_P_APOP = "urn:eigenius:pub:wrn:gsea_mech_yields_apoptosis"',
            'B_P_P53 = "urn:eigenius:pub:wrn:gsea_mech_yields_p53"',
            'B_BR = "urn:eigenius:pub:wrn:bridge_gsea_transcriptional"',
            'B_PROL = onco:DepletesProliferationSignatures("WRN", "MSI")',
            'B_APOP = onco:UpregulatesApoptosisSignatures("WRN", "MSI")',
            'B_P53 = onco:EnrichesP53PathwaySignature("WRN", "MSI")',
            'B_ALL = onco:TranscriptionalDDRResponse("WRN", "MSI")',
            "B_C_PROL = app(declared(B_P_PROL, B_OBS -> B_PROL), observed(B_FILE, B_OBS))",
            "B_C_APOP = app(declared(B_P_APOP, B_OBS -> B_APOP), observed(B_FILE, B_OBS))",
            "B_C_P53 = app(declared(B_P_P53, B_OBS -> B_P53), observed(B_FILE, B_OBS))",
        ],
        "cert": "app(app(app(declared(B_BR, B_PROL -> B_APOP -> B_P53 -> B_ALL), B_C_PROL), B_C_APOP), B_C_P53)",
    },
    "p53_activation_and_gsea": {
        "label": "Wrapped-R emmeans nuclear p-p53(S15) & p21 IF over 175,974 cells (ED Fig 5b/d/f) + Loughery 2014 [17]",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_p53_activation",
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
        "label": "Wrapped-R per-cell nuclear gamma-H2AX intensity emmeans interaction in OVK18 vs ES2 (ED Fig 6c, 32,882 cells)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_dsb_gh2ax",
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
        "label": "Wrapped-R per-cell nuclear phospho-ATM(S1981) foci interaction lm (ED Fig 7b/d, 191,241 cells)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_ddr_signaling",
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
        "label": "Declared telomere PNA-FISH metaphase readout ruling out telomeric fusion/loss defect (Fig 4d-e, ED Fig 8a)",
        "tier": "experimental_design_deduction",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_not_telomere",
        "premise": 'onco:NotViaTelomereDefect("WRN", "MSI")',
        "aliases": [],
        "cert": 'declared("urn:eigenius:pub:wrn:fish_readout", onco:NotViaTelomereDefect("WRN", "MSI"))',
    },
    "coloc_recomputed": {
        "label": "Kernel-recomputed WRN-fibrillarin Pearson colocalization t-test in MSI vs MSS cells (ED Fig 8d, P = 3.2e-8)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_coloc_recomputed",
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
    "rpl22l1_paralog_hit": {
        "label": "Wrapped-R limma moderated-t ranking RPL22L1 #2 genome-wide in Achilles (Q = 4.50e-12) & DRIVE (Q = 1.48e-26, Fig 1c)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_rpl22l1_two_screen",
        "premise": 'onco:SecondDifferentialDependency("RPL22L1", "MSI_two_screen")',
        "aliases": [
            'B_F_ACH = "urn:eigenius:ingest:file:2186669de8ade17bfbf7f2bc3e67e8af59d644800bf793ef103c67a4692eb68b"',
            'B_F_DRV = "urn:eigenius:ingest:file:3f863c296188be1aa8a491ef5489b135a9bfd65266f05d0690225d20fc38254b"',
            'B_P_ACH = "urn:eigenius:pub:wrn:dd_rpl22l1_achilles_yields_result"',
            'B_P_DRV = "urn:eigenius:pub:wrn:dd_rpl22l1_drive_yields_result"',
            'B_BR = "urn:eigenius:pub:wrn:bridge_rpl22l1_two_screen"',
            "B_O_ACH = core:Asserts(B_F_ACH)",
            "B_O_DRV = core:Asserts(B_F_DRV)",
            'B_R_ACH = onco:SecondDifferentialDependency("RPL22L1", "Achilles_MSI")',
            'B_R_DRV = onco:SecondDifferentialDependency("RPL22L1", "DRIVE_MSI")',
            'B_R_TWO = onco:SecondDifferentialDependency("RPL22L1", "MSI_two_screen")',
            "B_C_ACH = app(declared(B_P_ACH, B_O_ACH -> B_R_ACH), observed(B_F_ACH, B_O_ACH))",
            "B_C_DRV = app(declared(B_P_DRV, B_O_DRV -> B_R_DRV), observed(B_F_DRV, B_O_DRV))",
        ],
        "cert": "app(app(declared(B_BR, B_R_ACH -> B_R_DRV -> B_R_TWO), B_C_ACH), B_C_DRV)",
    },
    "paralog_recomputed": {
        "label": "Wrapped-R single-gene-loss linear regression over 1.6 GB DepMap omics container (ED Fig 9a, worst P ~ 1e-58)",
        "tier": "reproduced_external_r",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_paralog",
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
        "label": "Kernel-recomputed FM-HCR plasmid mismatch-repair reactivation t-test in HCT116 Ch3+5 (ED Fig 10a, P = 2.3e-3)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_hcr_recomputed",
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
        "label": "Kernel-recomputed 7-day viability HCT116 Ch3+5 MMR restoration & MLH1-KO re-sensitization crossed ANOVAs (ED Fig 10c, P = 5.7e-20)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_mmr",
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
    "mmr_clonogenic_recomputed": {
        "label": "Kernel-recomputed 15-day clonogenic HCT116 Ch3+5 MMR rescue & MLH1-KO reversal crossed ANOVAs (ED Fig 10f, rescue P = 3.59e-6)",
        "tier": "kernel_recomputed_statistics",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_mmr_clonogenic_recomputed",
        "premise": 'onco:ClonogenicRestorationPartiallyRescues("dMMR", "WRN")',
        "aliases": [
            'B_SS0 = "urn:eigenius:pub:wrn:mmr_clono_rescue_sampleset"',
            'B_SS1 = "urn:eigenius:pub:wrn:mmr_clono_resens1_sampleset"',
            'B_SS2 = "urn:eigenius:pub:wrn:mmr_clono_resens2_sampleset"',
            'B_C0 = "urn:eigenius:pub:wrn:mmr_clono_rescue_plan_yields_main_effect"',
            'B_C1 = "urn:eigenius:pub:wrn:mmr_clono_resens1_plan_yields_main_effect"',
            'B_C2 = "urn:eigenius:pub:wrn:mmr_clono_resens2_plan_yields_main_effect"',
            'B_BRIDGE = "urn:eigenius:pub:wrn:bridge_mmr_clonogenic"',
            "B_OBS0 = core:Asserts(B_SS0)",
            "B_OBS1 = core:Asserts(B_SS1)",
            "B_OBS2 = core:Asserts(B_SS2)",
            "B_K = measurements:lt(measurements:mean_diff_of(B_SS0), 0.0)",
            "B_S = measurements:lt(measurements:mean_diff_of(B_SS1), 0.0)",
            "B_O = measurements:lt(measurements:mean_diff_of(B_SS2), 0.0)",
            'B_CR = onco:ClonogenicRestorationPartiallyRescues("dMMR", "WRN")',
            "B_CS0 = app(declared(B_C0, B_OBS0 -> B_K), observed(B_SS0, B_OBS0))",
            "B_CS1 = app(declared(B_C1, B_OBS1 -> B_S), observed(B_SS1, B_OBS1))",
            "B_CS2 = app(declared(B_C2, B_OBS2 -> B_O), observed(B_SS2, B_OBS2))",
        ],
        "cert": "app(app(app(declared(B_BRIDGE, B_K -> B_S -> B_O -> B_CR), B_CS0), B_CS1), B_CS2)",
    },
    "main_synthesis": {
        "label": "Capstone 6-premise synthesis modus ponens (C-VAL + C-VIVO + D-HELICASE + C-MECH + C-MMR + C-PARALOG -> SyntheticLethal)",
        "tier": "capstone_synthesis",
        "chain_anchor": "urn:eigenius:pub:wrn:concl_main",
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
#   chain       The sentence states a result an evidence thread establishes (CHAIN_READOUTS).
#                   app(declared(readout_claim_k, R -> P_k), <the thread's grounds of R>)
#               R is the proposition the thread establishes that the sentence states: the
#               thread's conclusion by default, or a named intermediate result. The thread is
#               the only branch: the paper argues the sentence from the data, so it is
#               unsupported without the thread. (No sum with the authors ground.)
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

_RM = "app(declared(B_PROG, B_OBS -> B_RM), observed(B_FILE, B_OBS))"
_STAT = {"premise": "B_STAT", "cert": "app(declared(B_READOUT, B_STAT -> P_CLAIM), B_CS)"}
_THREE = {
    "premise": "B_K -> B_S -> B_O",
    "cert": "app(app(app(declared(B_READOUT, B_K -> B_S -> B_O -> P_CLAIM), B_CS0), B_CS1), B_CS2)",
}
_ARREST_AND_APOPTOSIS = {
    "aliases_from": ["main_synthesis"],
    "premise": "M_CA -> M_AA",
    "cert": "app(app(declared(B_READOUT, M_CA -> M_AA -> P_CLAIM), M_C_CA), M_C_AA)",
}

# ordinal -> spec. {} means: R is the conclusion of the thread the sentence is filed under.
# Keys: premise, cert (over the aliases plus B_READOUT and P_CLAIM, the sentence's proposition); aliases_from (threads
# whose alias sets the term uses, default the filed thread); aliases (extra alias lines);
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
CHAIN_READOUTS: dict[int, dict] = {
    # wrn_selective_recomputed. #14 says "in vitro and in vivo": screen result and xenograft.
    14: {
        "aliases_from": ["wrn_selective_recomputed", "main_synthesis"],
        "premise": "B_SE -> M_IVD",
        "cert": "app(app(declared(B_READOUT, B_SE -> M_IVD -> P_CLAIM), app(declared(B_BRIDGE, B_STAT -> B_SE), B_CS)), M_C_IVD)",
    },
    66: {},
    84: dict(_STAT),  # the plan's own readout: 37 MSI vs 91 MSS, MSI-predominant lineages
    # dd_achilles / dd_drive / dd_gdsc_pcr (ED Fig. 1b) / Fig. 1 title (#58)
    50: {}, 51: {}, 52: {},
    58: {
        "aliases_from": [],
        "aliases": [
            'X_ACH_F = "urn:eigenius:ingest:file:2186669de8ade17bfbf7f2bc3e67e8af59d644800bf793ef103c67a4692eb68b"',
            'X_DRV_F = "urn:eigenius:ingest:file:3f863c296188be1aa8a491ef5489b135a9bfd65266f05d0690225d20fc38254b"',
            'X_W_ACH = onco:TopDifferentialDependency("WRN", "Achilles_MSI")',
            'X_W_DRV = onco:TopDifferentialDependency("WRN", "DRIVE_MSI")',
            'X_R_ACH = onco:SecondDifferentialDependency("RPL22L1", "Achilles_MSI")',
            'X_R_DRV = onco:SecondDifferentialDependency("RPL22L1", "DRIVE_MSI")',
            'X_CW_ACH = app(declared("urn:eigenius:pub:wrn:dd_achilles_limma_yields_result", core:Asserts(X_ACH_F) -> X_W_ACH), observed(X_ACH_F, core:Asserts(X_ACH_F)))',
            'X_CW_DRV = app(declared("urn:eigenius:pub:wrn:dd_drive_limma_yields_result", core:Asserts(X_DRV_F) -> X_W_DRV), observed(X_DRV_F, core:Asserts(X_DRV_F)))',
            'X_CR_ACH = app(declared("urn:eigenius:pub:wrn:dd_rpl22l1_achilles_yields_result", core:Asserts(X_ACH_F) -> X_R_ACH), observed(X_ACH_F, core:Asserts(X_ACH_F)))',
            'X_CR_DRV = app(declared("urn:eigenius:pub:wrn:dd_rpl22l1_drive_yields_result", core:Asserts(X_DRV_F) -> X_R_DRV), observed(X_DRV_F, core:Asserts(X_DRV_F)))',
        ],
        "premise": "X_W_ACH -> X_W_DRV -> X_R_ACH -> X_R_DRV",
        "cert": "app(app(app(app(declared(B_READOUT, X_W_ACH -> X_W_DRV -> X_R_ACH -> X_R_DRV -> P_CLAIM), X_CW_ACH), X_CW_DRV), X_CR_ACH), X_CR_DRV)",
    },
    # lineage_dep_recomputed / biomarker_lineage_recomputed / refine_recomputed / refine_common_recomputed
    89: {},
    91: {},
    # The ED Fig. 2 title: greater mutational burden (ED Fig. 2b) and greater WRN dependency (ED Fig. 2a/c).
    96: {
        "aliases_from": [],
        "aliases": [
            'X_MUT = "urn:eigenius:pub:wrn:mutator_load_sampleset"',
            'X_DEP = "urn:eigenius:pub:wrn:wrn_dep_sampleset"',
            'X_LDEP = "urn:eigenius:pub:wrn:lineage_wrn_dep_sampleset"',
            "X_MUT_LT = measurements:lt(measurements:mean_diff_of(X_MUT), 0.0)",
            "X_DEP_LT = measurements:lt(measurements:mean_diff_of(X_DEP), 0.0)",
            "X_LDEP_LT = measurements:lt(measurements:mean_diff_of(X_LDEP), 0.0)",
            'X_C_MUT = app(declared("urn:eigenius:pub:wrn:mutator_load_plan_yields_main_effect", core:Asserts(X_MUT) -> X_MUT_LT), observed(X_MUT, core:Asserts(X_MUT)))',
            'X_C_DEP = app(declared("urn:eigenius:pub:wrn:wrn_dep_plan_yields_main_effect", core:Asserts(X_DEP) -> X_DEP_LT), observed(X_DEP, core:Asserts(X_DEP)))',
            'X_C_LDEP = app(declared("urn:eigenius:pub:wrn:lineage_wrn_dep_plan_yields_main_effect", core:Asserts(X_LDEP) -> X_LDEP_LT), observed(X_LDEP, core:Asserts(X_LDEP)))',
        ],
        "premise": "X_MUT_LT -> X_DEP_LT -> X_LDEP_LT",
        "cert": "app(app(app(declared(B_READOUT, X_MUT_LT -> X_DEP_LT -> X_LDEP_LT -> P_CLAIM), X_C_MUT), X_C_DEP), X_C_LDEP)",
    },
    94: dict(_STAT),
    95: dict(_STAT),
    414: dict(_STAT),
    # val_recomputed: #114 states the two MSI competition-assay effects (ED Fig. 3b)
    114: {
        "premise": "B_K -> B_O",
        "cert": "app(app(declared(B_READOUT, B_K -> B_O -> P_CLAIM), B_CS0), B_CS1)",
    },
    125: {},
    # ontarget_rescue_wt
    122: {
        "premise": "B_RD",
        "cert": "app(declared(B_READOUT, B_RD -> P_CLAIM), app(declared(B_BRIDGE, B_STAT -> B_RD), B_CS))",
    },
    124: {},
    # exo_dispensable_recomputed / helicase_required
    19: {}, 147: {}, 18: {},
    # invivo_xenograft_lme4. #153 is the direct shWRN1 xenograft impairment readout; the Fig. 2 title spans the viability and xenograft results.
    153: {},
    163: {
        "aliases_from": ["main_synthesis"],
        "premise": "M_SVD -> M_IVD",
        "cert": "app(app(declared(B_READOUT, M_SVD -> M_IVD -> P_CLAIM), M_C_SVD), M_C_IVD)",
    },
    # cellcycle_recomputed / apoptosis_recomputed (#189 and #191 are `authors` per ruling)
    187: dict(_THREE), 190: dict(_THREE),
    17: dict(_ARREST_AND_APOPTOSIS), 194: dict(_ARREST_AND_APOPTOSIS), 443: dict(_ARREST_AND_APOPTOSIS),
    # gsea_rnaseq (GEO GSE126464 Hallmark GSEA, Fig. 3a) & p53_activation_and_gsea (ED Fig. 5 IF)
    220: {"premise": "B_PROL", "cert": "app(declared(B_READOUT, B_PROL -> P_CLAIM), B_C_PROL)"},
    221: {"premise": "B_APOP", "cert": "app(declared(B_READOUT, B_APOP -> P_CLAIM), B_C_APOP)"},
    222: {"premise": "B_P53", "cert": "app(declared(B_READOUT, B_P53 -> P_CLAIM), B_C_P53)"},
    223: {"premise": "B_RM", "cert": f"app(declared(B_READOUT, B_RM -> P_CLAIM), {_RM})"},
    226: {"premise": "B_RM", "cert": f"app(declared(B_READOUT, B_RM -> P_CLAIM), {_RM})"},
    233: {}, 252: {},
    # The Fig. 3 title: arrest, apoptosis and the p53 response.
    236: {
        "aliases_from": ["main_synthesis", "p53_activation_and_gsea"],
        "premise": "M_CA -> M_AA -> B_AP",
        "cert": f"app(app(app(declared(B_READOUT, M_CA -> M_AA -> B_AP -> P_CLAIM), M_C_CA), M_C_AA), app(B_CERT1, {_RM}))",
    },
    # p53_modulates_recomputed
    234: {},
    # dsb_gh2ax_recomputed
    16: {}, 296: {}, 324: {},
    # ddr_signaling_recomputed / coloc / rpl22l1_paralog_hit (RPL22L1 rank #2 in Achilles & DRIVE, Fig. 1c)
    340: {}, 365: dict(_STAT),
    382: {},
    # mmr_restoration_recomputed (7-day viability ED Fig. 10c) / mmr_clonogenic_recomputed (15-day clonogenic ED Fig. 10f; #410 is `authors` per ruling) / hcr_recomputed
    405: {"premise": "B_K", "cert": "app(declared(B_READOUT, B_K -> P_CLAIM), B_CS0)"},
    406: {
        "premise": "B_S -> B_O",
        "cert": "app(app(declared(B_READOUT, B_S -> B_O -> P_CLAIM), B_CS1), B_CS2)",
    },
    408: {"premise": "B_RP", "cert": "app(declared(B_READOUT, B_RP -> P_CLAIM), B_CERT_RP)"},
    409: {"premise": "B_K", "cert": "app(declared(B_READOUT, B_K -> P_CLAIM), B_CS0)"},
    411: {}, 423: {}, 399: {},
    # main_synthesis
    20: {},
    # "induces DSBs and activates DSB responses": the two recomputed results, not mech_dsb.
    442: {
        "aliases_from": [],
        "aliases": [
            'X_GH2AX = "urn:eigenius:ingest:file:d8da9e9535f0f863e8ca541c63982804fa1e0fb9e9a9d3d721650c08ef625f95"',
            'X_PATM = "urn:eigenius:ingest:file:9a718df80087dece5ca9c36af2cb647f06913e1a4a54b7dd038a60ba2cc325de"',
            'X_DSB = onco:CausesDSBs("WRN", "MSI")',
            'X_DDR = onco:ActivatesDSBResponse("WRN", "MSI")',
            'X_C_DSB = app(declared("urn:eigenius:pub:wrn:gh2ax_yields_result", core:Asserts(X_GH2AX) -> X_DSB), observed(X_GH2AX, core:Asserts(X_GH2AX)))',
            'X_C_DDR = app(declared("urn:eigenius:pub:wrn:patm_yields_result", core:Asserts(X_PATM) -> X_DDR), observed(X_PATM, core:Asserts(X_PATM)))',
        ],
        "premise": "X_DSB -> X_DDR",
        "cert": "app(app(declared(B_READOUT, X_DSB -> X_DDR -> P_CLAIM), X_C_DSB), X_C_DDR)",
    },
}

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
    141: "lit_wrn_separable", 143: "lit_wrn_separable", 144: "lit_wrn_separable",
    550: "lit_wrn_separable",
    224: "lit_ps15_readout",
    367: "lit_wrn_nucleolar",
}


def expand_premise_aliases(alias_lines: list[str], expr: str) -> str:
    """Expand alias symbols in `premise` for reader UI display without altering ESL output."""
    defs = dict(line.split(" = ", 1) for line in alias_lines)
    out = expr
    for _ in range(4):
        changed = False
        for name, val in defs.items():
            new_out = re.sub(rf"\b{re.escape(name)}\b", lambda _, v=val: v, out)
            if new_out != out:
                out = new_out
                changed = True
        if not changed:
            break
    return out


def expand_term(alias_lines: list[str], cert: str) -> str:
    """The grounds term with every alias it uses substituted, so it can be read as written."""
    defs = dict(line.split(" = ", 1) for line in alias_lines)
    name = re.compile(r"\b[A-Z][A-Za-z0-9]*_[A-Za-z0-9_]*\b|\b[A-Z][A-Z0-9]+\b")
    term = cert
    for _ in range(64):
        nxt = name.sub(lambda m: f"({defs[m.group(0)]})" if m.group(0) in defs and not defs[m.group(0)].startswith('"') else defs.get(m.group(0), m.group(0)), term)
        if nxt == term:
            return term
        term = nxt
    raise ValueError("alias cycle")


def _second_arg(term: str, start: int) -> str:
    """Second argument of the call whose `(` is at `start`."""
    depth, comma, i = 0, None, start
    while True:
        ch = term[i]
        if ch == '"':
            i = term.index('"', i + 1)
        elif ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
            if depth == 0:
                return term[comma + 1 : i]
        elif ch == "," and depth == 1 and comma is None:
            comma = i
        i += 1


def _top_level_arrow(prop: str) -> bool:
    prop = prop.strip()
    while prop.startswith("(") and _closes_at_end(prop):
        prop = prop[1:-1].strip()
    depth = 0
    for i, ch in enumerate(prop):
        depth += ch == "("
        depth -= ch == ")"
        if depth == 0 and prop.startswith("->", i):
            return True
    return False


def _closes_at_end(prop: str) -> bool:
    depth = 0
    for i, ch in enumerate(prop):
        depth += ch == "("
        depth -= ch == ")"
        if depth == 0:
            return i == len(prop) - 1
    return False


def term_shape(alias_lines: list[str], cert: str) -> dict:
    """What a grounds term rests on, read off the term itself.

      declared   IRIs cited by `declared(...)`, in order
      observed   IRIs cited by `observed(...)`
      premises   declared IRIs whose proposition is not an implication: a bare premise taken
                 on an agent's word (a literature claim, a hypothesis, a qualitative readout),
                 as opposed to a declared function applied to something
    """
    term = expand_term(alias_lines, cert)
    declared, observed, premises = [], [], []
    for m in re.finditer(r'\b(declared|observed)\(\s*"(urn:[^"]+)"', term):
        kind, iri = m.group(1), m.group(2)
        bucket = declared if kind == "declared" else observed
        if iri not in bucket:
            bucket.append(iri)
        if kind == "declared" and not _top_level_arrow(_second_arg(term, m.start() + len(kind))):
            if iri not in premises:
                premises.append(iri)
    return {"declared": declared, "observed": observed, "premises": premises}


def shape_status(shape: dict) -> str:
    """Reader status of a grounds term (justification.esl: Computed is
    `app(declared(f), observed(x))`, a reading of the term, never a stored grade).

      no observed leaf                    -> "declared"
      observed leaves, no declaration     -> "observed"
      declared functions over SampleSets  -> "verified"  (shown as Recomputed: the kernel
                                             re-runs the plan on the recorded sample set)
      anything else over observed data    -> "derived"   (an external program over a pinned
                                             file or table, or a bare declared premise
                                             beside the computed limb)
    """
    if not shape["observed"]:
        return "declared"
    if not shape["declared"]:
        return "observed"
    if shape["premises"] or not all(o.endswith("_sampleset") for o in shape["observed"]):
        return "derived"
    return "verified"


def thread_shape(tid: str) -> dict:
    t = PROOF_THREADS[tid]
    return term_shape(t["aliases"], t["cert"])


def is_literature(iri: str) -> bool:
    return iri.startswith("urn:eigenius:pub:wrn:lit:")


def depends_on(tid: str, default_spec: bool, shape: dict) -> list[str]:
    """Thread nodes a chain sentence rests on: the filed thread when the sentence states its
    conclusion, otherwise every thread (the capstone aside, which re-cites all of them) whose
    grounds use one of the declarations the sentence's term uses. A sentence grounded on
    evidence no thread carries depends on none, and no switch in the reader affects it."""
    if default_spec:
        return [tid]
    mine = {d for d in shape["declared"] if not is_literature(d)}
    return [
        t
        for t, spec in PROOF_THREADS.items()
        if spec["tier"] != "capstone_synthesis"
        and mine & {d for d in thread_shape(t)["declared"] if not is_literature(d)}
    ]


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
        51: "dd_drive",
        52: "dd_gdsc_pcr",
        63: "pcr_msi_recomputed",
        65: "dd_drive",
        89: "lineage_dep_recomputed",
        90: "lineage_dep_recomputed",
        91: "biomarker_lineage_recomputed",
        95: "refine_common_recomputed",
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

            if k in CHAIN_READOUTS:
                spec = CHAIN_READOUTS[k]
                prop_aliases = [
                    line
                    for tid in spec.get("aliases_from", [thread_id])
                    for line in PROOF_THREADS[tid]["aliases"]
                ] + spec.get("aliases", [])
                premise = spec.get("premise", thread["premise"])
                cert_expr = spec.get(
                    "cert", f"app(declared(B_READOUT, {premise} -> P_CLAIM), {thread['cert']})"
                )
                kind, decl, source = "chain", f"readout_claim_{k}", "warrant_prose_claim_alignment"
                # No parentheses round the premise: `A -> B -> P` takes A and B in turn.
                prop = f"{premise} -> ({term_k})"
                rationale = f"{where} states the result {premise} of {thread['label']}."
                alias_lines = prop_aliases + [
                    f'B_READOUT = "urn:eigenius:pub:wrn-bridge:{decl}"',
                    f"P_CLAIM = {term_k}",
                ]
                shape = term_shape(alias_lines, cert_expr)
                depends = depends_on(thread_id, not spec, shape)
                assert depends, f"chain claim_{k} has empty depends (orphan chain sentence)!"
                rec.update(
                    ground_kind=kind,
                    readout_curie=f"wrn_bridge:{decl}",
                    status=shape_status(shape),
                    depends=depends,
                    # The thread's tier and anchor describe this sentence only if it rests on it.
                    tier=thread["tier"] if thread_id in depends else None,
                    chain_anchor=thread["chain_anchor"] if thread_id in depends else None,
                    premise=premise,
                    leaves=shape["declared"] + shape["observed"],
                )
            elif k in CITATION_READOUTS:
                wname = CITATION_READOUTS[k]
                label, lit_prop = LIT_WARRANTS[wname]
                warrant_iri = f"urn:eigenius:pub:wrn:lit:{wname}"
                kind, decl, source = "citation", f"citing_claim_{k}", "warrant_prose_claim_alignment"
                prop_aliases = []
                prop = f"({lit_prop}) -> ({term_k})"
                rationale = f"{where} restates the claim imported from reference [{label}] ({wname})."
                alias_lines = [
                    f'L_WARRANT = "{warrant_iri}"',
                    f"L_CLAIM = {lit_prop}",
                    f'L_CITING = "urn:eigenius:pub:wrn-bridge:{decl}"',
                    f"P_CLAIM = {term_k}",
                ]
                cert_expr = "app(declared(L_CITING, L_CLAIM -> P_CLAIM), declared(L_WARRANT, L_CLAIM))"
                rec.update(
                    ground_kind=kind,
                    citing_curie=f"wrn_bridge:{decl}",
                    tier="literature_warrant",
                    chain_anchor=warrant_iri,
                    premise=lit_prop,
                    reference_label=label,
                    depends=[],
                    leaves=[warrant_iri, f"urn:eigenius:pub:wrn-bridge:{decl}"],
                )
            else:
                kind, decl, source = "authors", f"reading_claim_{k}", "warrant_prose_reading"
                prop_aliases = []
                prop = f'core:Asserts("{unit_iri}") -> ({term_k})'
                rationale = f"{where} is the encoder reading of what {uid} states."
                alias_lines, cert_expr = authors_ground(k, unit_iri, term_k)
                rec.update(
                    ground_kind=kind,
                    reading_curie=f"wrn_bridge:{decl}",
                    tier="authors_statement",
                    chain_anchor=None,
                    premise=None,
                    depends=[],
                    leaves=[unit_iri, f"urn:eigenius:pub:wrn-bridge:{decl}"],
                )

            if prop_aliases:
                prop = "alias\n            " + ",\n            ".join(prop_aliases) + f"\n        in\n            {prop}"
            alias_block = ",\n                     ".join(alias_lines)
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
                "status": shape_status(thread_shape(tid)),
                "chain_anchor": t["chain_anchor"],
                "premise": t["premise"],
                # Read off the cert. The hand-set `leaves` lists in PROOF_THREADS name evidence
                # some certs do not use and are not published.
                "leaves": thread_shape(tid)["declared"] + thread_shape(tid)["observed"],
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
        2  # warrant_prose_claim_alignment, warrant_prose_reading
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
    print(f"  Ground kinds:       {dict(sorted(ground_counts.items()))}")
    print(f"  Exempt units:       {len(exempt_unit_records)}")
    print(f"  CompressionRecords: {len(compression_records_meta)}")
    print(f"  Cut sentences:      {len(cut_claim_records)} -> {[c['cnl_ordinal'] for c in cut_claim_records]}")
    for tid, cnt in sorted(thread_counts.items(), key=lambda kv: -kv[1]):
        print(f"    {tid:30s} {cnt:4d}")


if __name__ == "__main__":
    main()
