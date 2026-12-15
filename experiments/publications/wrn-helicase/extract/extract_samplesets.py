#!/usr/bin/env python3
# Copyright 2026 The Eigenius Authors
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
"""Canonical extraction recipes for the WRN Phase-1 SampleSets + program inputs
(Tier 1 pin).

This module is the SINGLE SOURCE OF TRUTH for the numeric arrays inlined as
`stats:sample_set_value` in ../chain/03-phase1-recompute-plans.esl AND for the
wrapped-R RuntimeScript program-input tables under ../programs/ (the lme4
xenograft + KM12-competition inputs, D56). Each recipe states exactly which
pinned slice + column + filter + sort + grouping produces the array, enforces
the slice's sha256 before reading, and supports:

    python3 extract_samplesets.py --check    # re-derive + diff vs the ESL (default)
    python3 extract_samplesets.py --emit      # print ESL-ready arrays (regenerate)

`--check` also pins the lineage the chain records. Each sample set's and input
table's ObservationTrace names an extraction run, and the run's `prov:used` names
pinned files; the check fails unless those are exactly the slices the recipe opens.

The slices live under ../data/slices/ and are gitignored (≈235 MB; see
../data/MANIFEST.md). This script + the structured `bench:extracted_from_*`
provenance fields on each SampleSet are the committed, content-addressed
record; `--check` is the mechanical pin that fails loudly if an inlined
number drifts from the raw data or a slice changes.

The audit step this closes (the only previously-uncommitted link):
    raw checksummed slice  ──[column + filter + sort + group]──>  inlined SampleSet

Tier 2 (follow-up) will lift these recipes into a kernel data-ingestion
institution so the SampleSet becomes a DerivedResource witnessed by the
slice content-hash, rather than an Observed node with a recipe sidecar.
"""

from collections import Counter
import csv
from decimal import Decimal
import hashlib
import json
import os
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
SLICES = os.path.join(HERE, "..", "data", "slices")
ESL = os.path.join(HERE, "..", "chain", "03-phase1-recompute-plans.esl")
VERIFIED_ESL = os.path.join(HERE, "..", "chain", "03a-verified-reductions.esl")
# The program-input tables' traces and the extraction runs they share with 03.
PROVENANCE_ESL = os.path.join(HERE, "..", "chain", "08a-program-provenance.esl")
FILE_IRI = "urn:eigenius:ingest:file:"

# Pin anchors — full sha256 of each slice this extraction depends on.
# (MANIFEST.md carries the truncated forms; these are the enforced values.)
SHA256 = {
    "wrn_supplementary_table_1.csv":
        "eebd460257982a98cf6ce9f14e189ae0c4398a686f4181bc037c5591e87243f2",
    "achilles_18Q4_gene_effect.csv":
        "2186669de8ade17bfbf7f2bc3e67e8af59d644800bf793ef103c67a4692eb68b",
    "achilles_18Q4_sample_info.csv":
        "c5778e66e6c62c94386a39924be50f24086d5f0d5401117b065c3e6d7fbdb498",
    "wrn_sourcedata_EDFig3_MOESM6.xlsx":
        "506d7ac0f2517cb6b1e7277dfb175675044ab4b6fbc4a628f8c9ad843ba41fd6",
    "wrn_sourcedata_EDFig4_MOESM7.xlsx":
        "bba867f2778ee2ad0c7be4bdd4613e8711614da1c9592d32e90a471855178549",
    "wrn_sourcedata_EDFig8_MOESM11.xlsx":
        "a8b533a5b506457878a51941455a717b552b69e63900fbc21f277652b3c1c47a",
    "wrn_sourcedata_EDFig10_MOESM12.xlsx":
        "3fc08ebadbc282ac7bdb4f87d73e704e79e216b611e5357302d17e4e32cdb33c",
    "wrn_sourcedata_Fig2_MOESM3.xlsx":
        "e9c006d12398d87a36801d4d2ecee56a9932c3536d3ba780f1bb6234a560c89e",
}


# Slices opened since the last `_opened_by` call began: what a recipe actually read.
_OPENED = set()


def _verify_sha256(fname):
    """Enforce the pin: the slice on disk must hash to the recorded value."""
    _OPENED.add(fname)
    path = os.path.join(SLICES, fname)
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    got = h.hexdigest()
    if got != SHA256[fname]:
        raise SystemExit(
            f"PIN VIOLATION: {fname}\n  expected sha256 {SHA256[fname]}\n  got      sha256 {got}"
        )
    return path


def _realnum(s):
    """NaN-aware parse. The curated table uses BOTH `NA` (R default) and
    `NaN` (computed float columns); a value is present only if it parses as
    a real number (see recompute-findings.md F2)."""
    s = s.strip()
    if s == "" or s.upper() in ("NA", "NAN"):
        return None
    try:
        return float(s)
    except ValueError:
        return None


def _supp():
    return list(csv.DictReader(open(_verify_sha256("wrn_supplementary_table_1.csv"), newline="")))


def _truthy(s):
    return str(s).strip().upper() in ("TRUE", "T", "1", "YES")


# ── Recipe 1: wrn_dep_sampleset (IID, 37 MSI / 91 MSS) ───────────────────
#   slice  : wrn_supplementary_table_1.csv
#   column : avg_WRN_dep  (curated mean of CRISPR-CERES + RNAi-DEMETER2)
#   filter : common_MSI_lineage = 1 ∧ CCLE_MSI ∈ {MSI, MSS} ∧ value real
#   group  : A = MSI, B = MSS; each sorted ascending
def extract_wrn_dep():
    supp = _supp()

    def grp(label):
        vals = [
            _realnum(r["avg_WRN_dep"])
            for r in supp
            if _truthy(r["common_MSI_lineage"]) and r["CCLE_MSI"].strip() == label
        ]
        return sorted(v for v in vals if v is not None)

    return {"kind": "IID", "group_a": grp("MSI"), "group_b": grp("MSS")}


# ── Recipe (ED Fig 2b): mutator_load_sampleset (Wilcoxon, common vs uncommon) ─
#   slice  : wrn_supplementary_table_1.csv
#   column : ms_deletions_normed
#   filter : CCLE_MSI = MSI; group A = MSI uncommon lineages (common_MSI_lineage
#            falsey, n = 45), group B = MSI common lineages (truthy, n = 54).
#   Group A below group B (uncommon carry FEWER MS-deletions) matches the
#   institution's OneSidedWitnessed → lt(mean_diff_of, 0). Wilcoxon P = 1.7e-9.
def extract_mutator_load():
    supp = _supp()

    def grp(common):
        vals = [
            _realnum(r["ms_deletions_normed"])
            for r in supp
            if r["CCLE_MSI"].strip() == "MSI" and _truthy(r["common_MSI_lineage"]) == common
        ]
        return sorted(v for v in vals if v is not None)

    return {"kind": "IID", "group_a": grp(False), "group_b": grp(True)}


# ── Recipe (ED Fig 8d): coloc_sampleset (t-test, WRN–fibrillarin coloc) ──────
#   slice  : wrn_sourcedata_EDFig8_MOESM11.xlsx, sheet "ED Figure 8d"
#   readout: Pearson's colocalization coefficient (WRN vs fibrillarin), 5 values
#            per cell line. Cols (0-based): 2=SW620(MSS), 3=KM12(MSI),
#            4=SW48(MSI), 5=ES2(MSS), 6=OVK18(MSI); value rows = list rows 1..5.
#   group A = MSI (KM12,SW48,OVK18; n=15) below group B = MSS (SW620,ES2; n=10):
#   WRN is delocalized from nucleoli (lower fibrillarin coloc) in MSI. Two-tailed
#   t-test in the paper; encoded one-sided-witnessed for the directional claim.
def extract_coloc():
    rows = _read_xlsx_cells("wrn_sourcedata_EDFig8_MOESM11.xlsx", sheet=1)

    def col(c):
        return sorted(round(float(rows[r][c]), 6) for r in range(2, 7) if rows[r].get(c) not in (None, ""))

    msi = sorted(col(3) + col(4) + col(6))
    mss = sorted(col(2) + col(5))
    return {"kind": "IID", "group_a": msi, "group_b": mss}


# ── Recipe (ED Fig 10a): hcr_sampleset (t-test, host-cell reactivation) ──────
#   slice  : wrn_sourcedata_EDFig10_MOESM12.xlsx, sheet "ED Fig 10a"
#   readout: flow-cytometric host-cell reactivation (MMR repair of a G:G
#            mismatch), 3 values per condition. Cols (0-based): 4 = HCT116
#            parental (MMR-deficient), 6 = HCT116 Ch3+5 (MMR-restored).
#   group A = parental (low repair; n=3) below group B = Ch3+5 (restored; n=3):
#   restoring MLH1/MSH3 (Ch3+5) restores mismatch repair. Two-tailed t-test.
def extract_hcr():
    rows = _read_xlsx_cells("wrn_sourcedata_EDFig10_MOESM12.xlsx", sheet=1)

    def col(c):
        return sorted(round(float(rows[r][c]), 6) for r in range(3, 6) if rows[r].get(c) not in (None, ""))

    return {"kind": "IID", "group_a": col(4), "group_b": col(6)}


# ── Recipe (ED Fig 4d): apop_shrna_KM12_sampleset (t-test, shRNA apoptosis) ──
#   slice  : wrn_sourcedata_EDFig4_MOESM7.xlsx, sheet "ED Fig 4d" (sheet3)
#   readout: % apoptotic death by shRNA in KM12 (MSI), Day4 + Day8, n=3 each.
#            Cols (0-based): d4 shRFP=1 / shWRN1=3 / shWRN2=4; d8 shRFP=6 /
#            shWRN1=8 / shWRN2=9. KM12 block = list rows 9..11.
#   group A = control shRFP (n=6) below group B = shWRN1+shWRN2 (n=12): WRN
#   knockDOWN (orthogonal to the ED4c CRISPR knockout) raises apoptosis in MSI.
#   The lineage-matched MSS line SW837 (rows 3..5) is the spared negative control
#   (control ~12 vs shWRN ~8.6, NOT elevated) — referenced in the bridge rationale.
def extract_apop_shrna_km12():
    rows = _read_xlsx_cells("wrn_sourcedata_EDFig4_MOESM7.xlsx", sheet=3)

    def col(c):
        return [round(float(rows[r][c]), 6) for r in range(9, 12) if rows[r].get(c) not in (None, "")]

    ctl = sorted(col(1) + col(6))
    wrn = sorted(col(3) + col(4) + col(8) + col(9))
    return {"kind": "IID", "group_a": ctl, "group_b": wrn}


# ── Recipe 2: wrn_corr_sampleset (Paired, 51 (x,y) pairs) ────────────────
#   slice  : wrn_supplementary_table_1.csv
#   columns: x = ms_deletions_normed, y = avg_WRN_dep
#   filter : CCLE_MSI = MSI (ALL lineages) ∧ both x,y real   (n = 51, finding F1)
#   sort   : by x ascending; emitted interleaved [x0, y0, x1, y1, ...]
def extract_wrn_corr():
    supp = _supp()
    pairs = []
    for r in supp:
        if r["CCLE_MSI"].strip() != "MSI":
            continue
        x = _realnum(r["ms_deletions_normed"])
        y = _realnum(r["avg_WRN_dep"])
        if x is not None and y is not None:
            pairs.append((x, y))
    pairs.sort()
    flat = [v for p in pairs for v in p]
    return {"kind": "Paired", "flat": flat, "n_pairs": len(pairs)}


# ── Recipe 3: wrn_recq_sampleset (IID, 32 MSI / 413 MSS) ─────────────────
#   slice  : achilles_18Q4_gene_effect.csv, column "WRN (7486)" (CRISPR-CERES,
#            the Achilles screen only — NOT the curated avg)
#   join   : DepMap_ID → CCLE_name (achilles_18Q4_sample_info.csv) → CCLE_MSI (Supp T1)
#   filter : CCLE_MSI ∈ {MSI, MSS} (ALL lineages) ∧ WRN value real
#   group  : A = MSI, B = MSS; each sorted ascending
def extract_wrn_recq():
    supp = _supp()
    msi_lab = {r["CCLE_ID"].strip(): r["CCLE_MSI"].strip() for r in supp}
    d2c = {
        r["DepMap_ID"].strip(): r["CCLE_name"].strip()
        for r in csv.DictReader(open(_verify_sha256("achilles_18Q4_sample_info.csv"), newline=""))
    }
    path = _verify_sha256("achilles_18Q4_gene_effect.csv")
    with open(path, newline="") as f:
        wi = next(csv.reader(f)).index("WRN (7486)")
    groups = {"MSI": [], "MSS": []}
    with open(path, newline="") as f:
        rd = csv.reader(f)
        next(rd)
        for row in rd:
            ccle = d2c.get(row[0].strip())
            if ccle is None:
                continue
            g = msi_lab.get(ccle)
            if g not in ("MSI", "MSS"):
                continue
            v = _realnum(row[wi])
            if v is not None:
                groups[g].append(v)
    return {"kind": "IID", "group_a": sorted(groups["MSI"]), "group_b": sorted(groups["MSS"])}


# ── Recipe 4: p53_dep_sampleset (IID, 23 p53-intact / 13 p53-impaired) ───
#   slice  : wrn_supplementary_table_1.csv
#   columns: avg_WRN_dep, TP53_status
#   filter : common_MSI_lineage=1 ∧ CCLE_MSI=MSI ∧ avg_WRN_dep real;
#            group A = TP53_proficient (n=23), B = TP53_null (n=13)
#   group  : each sorted ascending (the 1 NA-TP53 line of the 37 dropped)
def extract_p53_dep():
    supp = _supp()

    def grp(status):
        vals = [
            _realnum(r["avg_WRN_dep"])
            for r in supp
            if _truthy(r["common_MSI_lineage"])
            and r["CCLE_MSI"].strip() == "MSI"
            and r["TP53_status"].strip() == status
        ]
        return sorted(v for v in vals if v is not None)

    return {"kind": "IID", "group_a": grp("TP53_proficient"), "group_b": grp("TP53_null")}


# ── Recipe 5: viab_{KM12,OVK18}_sampleset (IID nested, C-VAL competition assay) ─
#   slice  : wrn_sourcedata_EDFig3_MOESM6.xlsx (Nature Source Data, ED Fig 3b)
#   sheet  : "ED Fig 3b" → "Relative ratio" block, Day 10 (Firefly:Renilla /
#            mean-of-negatives, 6 reps per guide)
#   group A: sgWRN1,sgWRN2,sgWRN3 (flat by guide); group B: sgCh2-2,sgCh2-4
#   (pan-essential controls sgPolR2D/sgMYC excluded — "sgWRNs vs neg controls")
def _read_xlsx_cells(fname, sheet=1):
    """Minimal xlsx reader → sheet `sheet` rows as {col_idx: value}. Stdlib only."""
    import xml.etree.ElementTree as ET

    path = _verify_sha256(fname)
    z = zipfile.ZipFile(path)
    ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
    sst = []
    if "xl/sharedStrings.xml" in z.namelist():
        sst = [(n.text or "") for n in ET.fromstring(z.read("xl/sharedStrings.xml")).iter(f"{{{ns}}}t")]

    def colnum(ref):
        m = re.match(r"([A-Z]+)", ref)
        s = 0
        for ch in m.group(1):
            s = s * 26 + (ord(ch) - 64)
        return s - 1

    rows = []
    for row in ET.fromstring(z.read(f"xl/worksheets/sheet{sheet}.xml")).iter(f"{{{ns}}}row"):
        cur = {}
        for c in row.findall(f"{{{ns}}}c"):
            v = c.find(f"{{{ns}}}v")
            if v is None:
                continue
            cur[colnum(c.get("r"))] = sst[int(v.text)] if c.get("t") == "s" else v.text
        rows.append(cur)
    return rows


# ── Recipe 6: cc_{KM12,SW48,OVK18}_sampleset (cell-cycle %S, ED Fig 4b) ──
#   slice  : wrn_sourcedata_EDFig4_MOESM7.xlsx, sheet "ED Fig 4b" (sheet1)
#   layout : 6-row cell-line blocks (block b at rows 6b..6b+5; values 6b+3..+5).
#            S-phase columns per guide: sgCh2-2 c3, sgWRN2 c6, sgWRN3 c9.
#   block  : KM12 b=2, SW48 b=3, OVK18 b=5.
#   group A: sgWRN2,sgWRN3 (3 reps each, flat by guide); group B: sgCh2-2 (3)
# ── Recipe 7: apop_{KM12,SW48,OVK18}_sampleset (total apoptosis, ED Fig 4c) ─
#   slice  : same file, sheet "ED Fig 4c" (sheet2)
#   layout : same 6-row blocks; total-apoptosis columns: sgCh2-2 c4, sgWRN2 c8,
#            sgWRN3 c12.  group A: sgCh2-2 (3); group B: sgWRN2,sgWRN3 (3 each)
#            (control first — WRN loss RAISES apoptosis, so mean_a < mean_b).
def _ed4_block_vals(rows, block, col):
    base = block * 6
    return [round(float(rows[base + 3 + r][col]), 6) for r in range(3)]


def _extract_cc(block):
    rows = _read_xlsx_cells("wrn_sourcedata_EDFig4_MOESM7.xlsx", sheet=1)
    wrn = _ed4_block_vals(rows, block, 6) + _ed4_block_vals(rows, block, 9)  # sgWRN2, sgWRN3
    ctl = _ed4_block_vals(rows, block, 3)  # sgCh2-2
    return {"kind": "IID", "group_a": wrn, "group_b": ctl}


def _extract_apop(block):
    rows = _read_xlsx_cells("wrn_sourcedata_EDFig4_MOESM7.xlsx", sheet=2)
    ctl = _ed4_block_vals(rows, block, 4)  # sgCh2-2 (control first)
    wrn = _ed4_block_vals(rows, block, 8) + _ed4_block_vals(rows, block, 12)  # sgWRN2, sgWRN3
    return {"kind": "IID", "group_a": ctl, "group_b": wrn}


# ── Recipe 8: mmr_{rescue,resens1,resens2}_sampleset (ED Fig 10c, n=6) ────
#   slice  : wrn_sourcedata_EDFig10_MOESM12.xlsx, sheet "ED Fig 10c" (sheet2)
#   readout: relative viability (NORMALIZED rows), shWRN1 (c5) + shWRN2 (c6),
#            6 reps each — the bars the figure's ∗†‡§ symbols mark.
#   blocks : four HCT116 derivatives, each a 16-row block (6 raw, mean,
#            mean-norm, 6 norm) — the normalized per-replicate rows are:
#            ∗ Ch2            rows 10-15 (0-indexed); † Ch3+5+sgCh2-2  rows 26-31
#            ‡ Ch3+5+sgMLH1-1 rows 43-48;             § Ch3+5+sgMLH1-2 rows 59-64
#   model  : crossed `lm(value ~ CL + guide)`; group_a = the lower-viability
#            (MMR-deficient / re-deficient) arm, group_b = the rescued arm.
_ED10C_NORM_ROWS = {
    "star": range(11, 17),  # ∗ HCT116 Ch2
    "dag": range(27, 33),  # † HCT116 Ch3+5+sgCh2-2
    "ddag": range(44, 50),  # ‡ HCT116 Ch3+5+sgMLH1-1
    "sect": range(60, 66),  # § HCT116 Ch3+5+sgMLH1-2
}


def _ed10c_block(key):
    rows = _read_xlsx_cells("wrn_sourcedata_EDFig10_MOESM12.xlsx", sheet=2)
    rr = _ED10C_NORM_ROWS[key]
    w1 = [round(float(rows[ri][5]), 6) for ri in rr]  # shWRN1
    w2 = [round(float(rows[ri][6]), 6) for ri in rr]  # shWRN2
    return w1 + w2


def _extract_mmr(group_a_key, group_b_key):
    return {"kind": "IID", "group_a": _ed10c_block(group_a_key), "group_b": _ed10c_block(group_b_key)}


# ── Recipe 8b: mmr_clono_{rescue,resens1,resens2}_sampleset (ED Fig 10f, n=3) ─
#   slice  : wrn_sourcedata_EDFig10_MOESM12.xlsx, sheet "ED Fig 10f" (sheet3)
#   readout: relative clonogenic staining intensity (normalized to shRFP),
#            shWRN1 (c4) + shWRN2 (c5), 3 biological replicates each.
#   blocks : ∗ Ch2+sgCh2-2 rows 7..9; † Ch3+5+sgCh2-2 rows 17..19;
#            ‡ Ch3+5+sgMLH1-1 rows 27..29; § Ch3+5+sgMLH1-2 rows 37..39.
_ED10F_NORM_ROWS = {
    "star": range(7, 10),
    "dag": range(17, 20),
    "ddag": range(27, 30),
    "sect": range(37, 40),
}


def _ed10f_block(key):
    rows = _read_xlsx_cells("wrn_sourcedata_EDFig10_MOESM12.xlsx", sheet=3)
    rr = _ED10F_NORM_ROWS[key]
    w1 = [round(float(rows[ri][4]), 6) for ri in rr]  # shWRN1
    w2 = [round(float(rows[ri][5]), 6) for ri in rr]  # shWRN2
    return w1 + w2


def _extract_mmr_clono(group_a_key, group_b_key):
    return {"kind": "IID", "group_a": _ed10f_block(group_a_key), "group_b": _ed10f_block(group_b_key)}


# ── Recipe 10: pcr_msi_{achilles,drive}_sampleset (ED Fig 1b, GDSC PCR-MSI) ──
#   slice  : wrn_supplementary_table_1.csv
#   columns: GDSC_MSI ("MSI-H" vs "MSS/MSI-L") x CRISPR_WRN_CERES / DRIVE_WRN_D2
def _extract_pcr_msi(score_col):
    supp = _supp()

    def grp(label):
        vals = [
            _realnum(r[score_col])
            for r in supp
            if r["GDSC_MSI"].strip() == label
        ]
        return sorted(v for v in vals if v is not None)

    return {"kind": "IID", "group_a": grp("MSI-H"), "group_b": grp("MSS/MSI-L")}


# ── Recipe 11: lineage_wrn_dep_sampleset (ED Fig 2c, 37 common vs 14 rare MSI) ─
#   slice  : wrn_supplementary_table_1.csv
#   column : avg_WRN_dep for CCLE_MSI = MSI; group A = common_MSI_lineage (37,
#            more negative = stronger WRN dependency), group B = rare (14).
def extract_lineage_wrn_dep():
    supp = _supp()

    def grp(common):
        vals = [
            _realnum(r["avg_WRN_dep"])
            for r in supp
            if r["CCLE_MSI"].strip() == "MSI" and _truthy(r["common_MSI_lineage"]) == common
        ]
        return sorted(v for v in vals if v is not None)

    return {"kind": "IID", "group_a": grp(True), "group_b": grp(False)}


# ── Recipe 12: biomarker_lineage_precision_sampleset (ED Fig 1d-e, is_WRN_dep) ─
#   slice  : wrn_supplementary_table_1.csv
#   column : is_WRN_dep (0/1 indicator of avg_WRN_dep < -0.5) among CCLE_MSI = MSI;
#            group A = rare-lineage MSI (n=14, 2/14 = 0.143), group B = predominant-
#            lineage MSI (n=37, 27/37 = 0.730). Rare below predominant => lt(mean_diff, 0).
def extract_biomarker_lineage_precision():
    supp = _supp()

    def grp(common):
        vals = [
            _realnum(r["is_WRN_dep"])
            for r in supp
            if r["CCLE_MSI"].strip() == "MSI" and _truthy(r["common_MSI_lineage"]) == common
        ]
        return sorted(v for v in vals if v is not None)

    return {"kind": "IID", "group_a": grp(False), "group_b": grp(True)}


# ── Recipe 13: wrn_corr_common_sampleset (ED Fig 2d, 37 common-lineage pairs) ─
#   slice  : wrn_supplementary_table_1.csv
#   columns: x = ms_deletions_normed, y = avg_WRN_dep
#   filter : CCLE_MSI = MSI ∧ common_MSI_lineage = 1 ∧ both x,y real (n = 37)
def extract_wrn_corr_common():
    supp = _supp()
    pairs = []
    for r in supp:
        if r["CCLE_MSI"].strip() != "MSI" or not _truthy(r["common_MSI_lineage"]):
            continue
        x = _realnum(r["ms_deletions_normed"])
        y = _realnum(r["avg_WRN_dep"])
        if x is not None and y is not None:
            pairs.append((x, y))
    pairs.sort()
    flat = [v for p in pairs for v in p]
    return {"kind": "Paired", "flat": flat, "n_pairs": len(pairs)}


# ── Recipe 9: rescue_{wt,e84a}_sampleset (Fig 2c, KM12 cDNA rescue, n=6) ──
#   slice  : wrn_sourcedata_Fig2_MOESM3.xlsx, sheet "Fig 2c" (sheet2)
#   readout: "Relative ratio" (firefly/renilla, normalized to sgCh2-2=1), rows
#            27-32 (6 biological replicates). sgWRN-EIJ arm column per cDNA
#            background: GFP c5, WRN-WT c12, WRN-E84A c19.
#   model  : two-sample t-test (IID), group A = GFP+sgWRN-EIJ (no-rescue),
#            group B = cDNA+sgWRN-EIJ (rescued). Rescue ⇒ group A below B.
def _fig2c_eij(col):
    rows = _read_xlsx_cells("wrn_sourcedata_Fig2_MOESM3.xlsx", sheet=2)
    return [round(float(rows[ri][col]), 6) for ri in range(27, 33)]


def _extract_rescue(cdna_eij_col):
    return {"kind": "IID", "group_a": _fig2c_eij(5), "group_b": _fig2c_eij(cdna_eij_col)}


def _extract_viab(first_guide_col):
    # ED Fig 3b cell-line blocks: ES2 first-guide col 2, OVK18 11, SW620 20,
    # KM12 29. Day-10 "Relative ratio" Value 1-6 are rows 92..97. Guide order:
    # sgCh2-2,sgCh2-4,sgPolR2D,sgMYC,sgWRN1,sgWRN2,sgWRN3 (offsets 0..6).
    rows = _read_xlsx_cells("wrn_sourcedata_EDFig3_MOESM6.xlsx")

    def vals(offset):
        col = first_guide_col + offset
        return [round(float(rows[ri][col]), 6) for ri in range(92, 98) if rows[ri].get(col) not in (None, "")]

    wrn = vals(4) + vals(5) + vals(6)  # sgWRN1,2,3
    ctl = vals(0) + vals(1)  # sgCh2-2, sgCh2-4
    return {"kind": "IID", "group_a": wrn, "group_b": ctl}


# ── Program-input table: viab_KM12_competition_table (flat per-row) ───────
#   Same pinned slice / same data as wrn:viab_KM12_sampleset (Recipe 5), but
#   reshaped to the flat per-row [value, guide] table the biological-unit lme4
#   RuntimeScript program consumes (programs/invivo/km12-competition-input.json). The
#   guide is the biological replication unit; is_WRN is derived in the R script.
def _extract_viab_table(first_guide_col):
    rows = _read_xlsx_cells("wrn_sourcedata_EDFig3_MOESM6.xlsx")

    def vals(offset):
        col = first_guide_col + offset
        return [round(float(rows[ri][col]), 6) for ri in range(92, 98) if rows[ri].get(col) not in (None, "")]

    # Order matches the JSON: sgWRN guides first (group A), then controls (B).
    guides = [("sgWRN1", 4), ("sgWRN2", 5), ("sgWRN3", 6), ("sgCh2-2", 0), ("sgCh2-4", 1)]
    value, guide = [], []
    for name, off in guides:
        vs = vals(off)
        value += vs
        guide += [name] * len(vs)
    return {"value": value, "guide": guide}


# ── Program-input table: vivo_xenograft_table (Fig 2d, lme4 in-vivo input) ─
#   slice : wrn_sourcedata_Fig2_MOESM3.xlsx, sheet "Fig 2d" (sheet 3)
#   The sheet has four column-blocks (header row 1): shWRN1 at col offsets 0/12,
#   and the shWRN1-C911 seed control at 23/32 (EXCLUDED — not in the lme4 input).
#   Each shWRN1 arm's "Volume" section is 5 per-mouse rows (sheet rows 14..18) of
#   tumor volume (mm^3) across the "Days after randomization" header (row 2).
#   col-0 block = Dox-on (Y, WRN-depleted); col-12 block = Dox-off (N). Each
#   mouse's available (non-empty) timepoints are emitted; Y mice first, then N.
#   This is the random-slope-LRT input (in_vivo_KM12_analysis.R).
def _extract_xenograft():
    rows = _read_xlsx_cells("wrn_sourcedata_Fig2_MOESM3.xlsx", sheet=3)
    volume, day, mouse, dox = [], [], [], []
    for tag, col0 in (("Y", 3), ("N", 15)):
        days = []
        c = col0
        while rows[2].get(c) not in (None, ""):
            days.append(float(rows[2][c]))
            c += 1
        for i, r in enumerate(range(14, 19), start=1):  # 5 mice per arm
            for k, dy in enumerate(days):
                cell = rows[r].get(col0 + k)
                if cell in (None, ""):
                    continue
                volume.append(round(float(cell), 6))
                day.append(dy)
                mouse.append(f"{tag}{i}")
                dox.append(tag)
    return {"volume": volume, "day": day, "mouse": mouse, "dox": dox}


# resource name in the ESL → recipe
RECIPES = {
    "wrn:wrn_dep_sampleset": extract_wrn_dep,
    "wrn:mutator_load_sampleset": extract_mutator_load,
    "wrn:coloc_sampleset": extract_coloc,
    "wrn:hcr_sampleset": extract_hcr,
    "wrn:apop_shrna_KM12_sampleset": extract_apop_shrna_km12,
    "wrn:wrn_corr_sampleset": extract_wrn_corr,
    "wrn:wrn_recq_sampleset": extract_wrn_recq,
    "wrn:p53_dep_sampleset": extract_p53_dep,
    "wrn:viab_KM12_sampleset": lambda: _extract_viab(29),
    "wrn:viab_OVK18_sampleset": lambda: _extract_viab(11),
    "wrn:cc_KM12_sampleset": lambda: _extract_cc(2),
    "wrn:cc_SW48_sampleset": lambda: _extract_cc(3),
    "wrn:cc_OVK18_sampleset": lambda: _extract_cc(5),
    "wrn:apop_KM12_sampleset": lambda: _extract_apop(2),
    "wrn:apop_SW48_sampleset": lambda: _extract_apop(3),
    "wrn:apop_OVK18_sampleset": lambda: _extract_apop(5),
    "wrn:mmr_rescue_sampleset": lambda: _extract_mmr("star", "dag"),
    "wrn:mmr_resens1_sampleset": lambda: _extract_mmr("ddag", "dag"),
    "wrn:mmr_resens2_sampleset": lambda: _extract_mmr("sect", "dag"),
    "wrn:rescue_wt_sampleset": lambda: _extract_rescue(12),
    "wrn:rescue_e84a_sampleset": lambda: _extract_rescue(19),
    "wrn:pcr_msi_achilles_sampleset": lambda: _extract_pcr_msi("CRISPR_WRN_CERES"),
    "wrn:pcr_msi_drive_sampleset": lambda: _extract_pcr_msi("DRIVE_WRN_D2"),
    "wrn:lineage_wrn_dep_sampleset": extract_lineage_wrn_dep,
    "wrn:biomarker_lineage_precision_sampleset": extract_biomarker_lineage_precision,
    "wrn:wrn_corr_common_sampleset": extract_wrn_corr_common,
    "wrn:mmr_clono_rescue_sampleset": lambda: _extract_mmr_clono("star", "dag"),
    "wrn:mmr_clono_resens1_sampleset": lambda: _extract_mmr_clono("ddag", "dag"),
    "wrn:mmr_clono_resens2_sampleset": lambda: _extract_mmr_clono("sect", "dag"),
}


# Program-input tables (JSON, not ESL): resource name → (recipe, json path,
# {derived key → property short-name in the JSON}). These are the wrapped-R
# RuntimeScript inputs (D56); carrying the same tier-1 pins as the SampleSets
# closes the only unpinned data in the WRN encoding. Verified by re-deriving
# each column from the pinned slice and diffing the inlined JSON arrays.
PROGRAMS = os.path.join(HERE, "..", "programs")
INPUT_TABLES = {
    "wrn:viab_KM12_competition_table": (
        lambda: _extract_viab_table(29),
        os.path.join(PROGRAMS, "invivo", "km12-competition-input.json"),
        {"value": "viab_value", "guide": "viab_guide"},
    ),
    "wrn:viab_OVK18_competition_table": (
        lambda: _extract_viab_table(11),
        os.path.join(PROGRAMS, "invivo", "ovk18-competition-input.json"),
        {"value": "viab_value", "guide": "viab_guide"},
    ),
    "wrn:vivo_xenograft_table": (
        _extract_xenograft,
        os.path.join(PROGRAMS, "invivo", "xenograft-input.json"),
        {"volume": "vivo_volume", "day": "vivo_day", "mouse": "vivo_mouse", "dox": "vivo_dox"},
    ),
}


# ── Byte-level checks for `observed_dataset(...)` prose readouts ──────────
# Every prose claim grounded directly on an `observed(file, core:Asserts(file))`
# leaf in `../prose/build_claim_bridges.py` (`CHAIN_READOUTS`) must be listed
# here. `cmd_check()` enforces:
#   1. Completeness: the set of `observed` claim ordinals in `build_claim_bridges.py`
#      equals `set(OBSERVED_PROSE_READOUTS)`.
#   2. Provenance: each check opens exclusively the SHA-256-pinned slice(s) cited by
#      that claim's `observed(...)` leaf.
#   3. Truth: the descriptive count, genotype status, or schema presence asserted by
#      `wrn_prose:claim_<k>` holds in the pinned bytes.

def _check_obs_47():
    rows = [r for r in _supp() if _realnum(r["avg_WRN_dep"]) is not None]
    counts = Counter(r["CCLE_MSI"] for r in rows)
    ok = counts["MSI"] == 51 and counts["MSS"] == 541
    return ok, f"screened MSI={counts['MSI']} (exp 51), MSS={counts['MSS']} (exp 541)"


def _check_obs_48():
    rows = [r for r in _supp() if _realnum(r["avg_WRN_dep"]) is not None]
    counts = Counter(r["CCLE_MSI"] for r in rows)
    ok = counts["indeterminate"] == 3 and (counts["MSI"] + counts["MSS"] == 592)
    return ok, f"screened indeterminate={counts['indeterminate']} excluded from 51+541=592"


def _check_obs_85():
    rare = [
        r for r in _supp()
        if _realnum(r["avg_WRN_dep"]) is not None
        and r["CCLE_MSI"] == "MSI"
        and not _truthy(r["common_MSI_lineage"])
    ]
    return len(rare) == 14, f"rare-lineage screened MSI={len(rare)} (exp 14)"


def _check_obs_86():
    rare = [
        r for r in _supp()
        if _realnum(r["avg_WRN_dep"]) is not None
        and r["CCLE_MSI"] == "MSI"
        and not _truthy(r["common_MSI_lineage"])
    ]
    lin = Counter(r["Lineage"] for r in rare)
    others = {k: v for k, v in lin.items() if k not in ("leukemia", "prostate")}
    ok = (
        len(rare) == 14
        and lin["leukemia"] == 6
        and lin["prostate"] == 2
        and len(others) == 6
        and set(others.values()) == {1}
    )
    return ok, f"leukemia={lin['leukemia']}, prostate={lin['prostate']}, singletons={len(others)}"


def _check_obs_90():
    rare = [
        r for r in _supp()
        if _realnum(r["avg_WRN_dep"]) is not None
        and r["CCLE_MSI"] == "MSI"
        and not _truthy(r["common_MSI_lineage"])
    ]
    n_mmr = sum(1 for r in rare if _truthy(r["MMR_loss"]))
    return len(rare) == 14 and n_mmr == 14, f"rare MSI with MMR_loss={n_mmr}/{len(rare)}"


def _check_obs_259():
    by_id = {r["CCLE_ID"]: r for r in _supp()}
    km12 = by_id.get("KM12_LARGE_INTESTINE", {})
    ok = km12.get("CCLE_MSI") == "MSI" and km12.get("TP53_status") == "TP53_null"
    return ok, f"KM12 CCLE_MSI={km12.get('CCLE_MSI')}, TP53_status={km12.get('TP53_status')}"


def _check_obs_478():
    rows = _supp()
    has_cols = bool(rows) and "ms_deletions_normed" in rows[0] and "frac_deletions_in_ms_regions" in rows[0]
    n_del = sum(1 for r in rows if _realnum(r.get("ms_deletions_normed", "")) is not None)
    n_frac = sum(1 for r in rows if _realnum(r.get("frac_deletions_in_ms_regions", "")) is not None)
    ok = has_cols and n_del == 1330 and n_frac == 1330
    return ok, f"ms_deletions_normed={n_del}, frac_deletions_in_ms_regions={n_frac} rows"


def _check_obs_694():
    rows = _read_xlsx_cells("wrn_sourcedata_Fig2_MOESM3.xlsx", sheet=3)
    arms = {c: rows[1][c] for c in (0, 12, 23, 32)}
    counts = {
        arms[c]: sum(1 for r in rows if str(r.get(c + 1, "")).startswith("Mouse "))
        for c in (0, 12, 23, 32)
    }
    # In shWRN1/Dox(-) (col 12, volume rows 14..18, days in row 2 starting at col 15),
    # 5 mice start and 4 remain at days 15..18 after Mouse 2 drops out after day 12.
    d15_cols, c = [], 15
    while rows[2].get(c) not in (None, ""):
        if float(rows[2][c]) in (15.0, 18.0):
            d15_cols.append(c)
        c += 1
    d15_mice = sum(
        1 for r in range(14, 19) if all(rows[r].get(col) not in (None, "") for col in d15_cols)
    )
    expected = {
        "KM12 shWRN1/Dox(+)": 5,
        "KM12 shWRN1/Dox(-)": 5,
        "KM12 shWRN1-C911/Dox(+)": 4,
        "KM12 shWRN1-C911/Dox(-)": 4,
    }
    ok = counts == expected and len(d15_cols) == 2 and d15_mice == 4
    return ok, f"arm tumors={list(counts.values())} (shWRN1/Dox(-) d15-18={d15_mice})"


OBSERVED_PROSE_READOUTS = {
    259: _check_obs_259,
    478: _check_obs_478,
}

# Prose claims upgraded from bare `O` (`observed_dataset(...)`) to `V+O`
# (`app(verified(thm), observed(cohort))` via `wrn:concl_obs_*` in layer `04`,
# backed by the cohort folds in `03a-verified-reductions.esl`):
VERIFIED_OBS_PROSE_READOUTS = {
    47: ("wrn:concl_obs_screened_counts", _check_obs_47),
    48: ("wrn:concl_obs_indeterminate_excluded", _check_obs_48),
    85: ("wrn:concl_obs_rare_msi_count", _check_obs_85),
    86: ("wrn:concl_obs_rare_msi_partition", _check_obs_86),
    90: ("wrn:concl_obs_rare_msi_mmr_loss", _check_obs_90),
    694: ("wrn:concl_obs_xenograft_arm_counts", _check_obs_694),
}


def extract_screened_cohort_rows():
    """All 680 cell lines in Supplementary Table 1 with a real `avg_WRN_dep` score,
    sorted deterministically by `CCLE_ID`, preserving tri-valued `MMR_loss` (`"1"`, `"0"`, `"NA"`)
    and exact Decimal rational dependency values."""
    rows = [r for r in _supp() if _realnum(r["avg_WRN_dep"]) is not None]
    rows.sort(key=lambda r: r["CCLE_ID"].strip())
    out = []
    for r in rows:
        common_raw = r["common_MSI_lineage"].strip()
        if common_raw not in ("0", "1"):
            raise ValueError(f"unexpected common_MSI_lineage={common_raw!r} on {r['CCLE_ID']!r}")
        mmr_raw = r["MMR_loss"].strip()
        if mmr_raw not in ("0", "1", "NA"):
            raise ValueError(f"unexpected MMR_loss={mmr_raw!r} on {r['CCLE_ID']!r}")
        out.append(
            {
                "ccle_id": r["CCLE_ID"].strip(),
                "ccle_msi": r["CCLE_MSI"].strip(),
                "lineage": r["Lineage"].strip(),
                "common_msi_lineage": common_raw == "1",
                "mmr_loss": mmr_raw,
                "avg_wrn_dep_rat": format(Decimal(r["avg_WRN_dep"].strip()), "f") + "r",
            }
        )
    return out


def extract_xenograft_mouse_rows():
    """All 18 KM12 xenograft mouse rows across the four Fig. 2d treatment arms
    (`shWRN1/Dox(+)`, `shWRN1/Dox(-)`, `shWRN1-C911/Dox(+)`, `shWRN1-C911/Dox(-)`),
    reading each arm's actual mouse labels and dynamically locating its `Volume` block
    (row 14 for the 5-mouse `shWRN1` arms, row 12 for the 4-mouse `shWRN1-C911` arms)."""
    rows = _read_xlsx_cells("wrn_sourcedata_Fig2_MOESM3.xlsx", sheet=3)
    out = []
    for col0, vol_start_col in ((0, 3), (12, 15), (23, 26), (32, 35)):
        arm = rows[1][col0].strip()
        d15_cols = []
        c = vol_start_col
        while rows[2].get(c) not in (None, ""):
            if float(rows[2][c]) in (15.0, 18.0):
                d15_cols.append(c)
            c += 1
        mouse_labels = [
            str(r.get(col0 + 1)).strip()
            for r in rows
            if str(r.get(col0 + 1, "")).startswith("Mouse ")
        ]
        vol_rows = [
            r_idx for r_idx, r in enumerate(rows) if str(r.get(col0, "")).strip() == "Volume"
        ]
        if len(vol_rows) != 1:
            raise ValueError(f"expected unique 'Volume' header in col {col0} for {arm!r}, got {vol_rows}")
        vol_start_row = vol_rows[0]
        for idx, mouse_label in enumerate(mouse_labels):
            vol_row = rows[vol_start_row + idx]
            vol_label = str(vol_row.get(col0 + 2, "")).strip().lower()
            expected_prefix = f"mouse {idx + 1} tumor volume"
            if not vol_label.startswith(expected_prefix):
                raise ValueError(
                    f"volume row mismatch in {arm!r} row {vol_start_row + idx}: "
                    f"expected {expected_prefix!r}, got {vol_label!r}"
                )
            active_d15_18 = bool(d15_cols) and all(
                vol_row.get(dc) not in (None, "") for dc in d15_cols
            )
            out.append(
                {
                    "arm": arm,
                    "mouse_label": mouse_label,
                    "active_d15_18": active_d15_18,
                }
            )
    return out


def _esl_str(s):
    return json.dumps(s)


def build_verified_reductions_esl():
    """Deterministically generate `chain/03a-verified-reductions.esl` from the SHA-256-pinned slices."""
    screened = extract_screened_cohort_rows()
    mice = extract_xenograft_mouse_rows()

    lines = [
        "// WRN verified formal-proof judgements & observed cohort tables (`03a-verified-reductions.esl`).",
        "//",
        "// GENERATED DETERMINISTICALLY by `extract/extract_samplesets.py --emit-verified`",
        "// and verified byte-for-byte against the SHA-256-pinned slices by `--check`.",
        "//",
        "// Loads immediately AFTER `03-phase1-recompute-plans.esl` and BEFORE",
        "// `04-phase1-recompute-conclusions.esl`, committing:",
        "//   1. Pure `Verified` (`V`) theorems checked by `eigentt:logic_kernel`:",
        "//      - `wrn:thm_full_explanation_zero_residual`: universal rational subtraction cancellation",
        "//        (`forall m_msi m_mss => m_msi = m_mss -> m_msi - m_mss = 0r`, ED Fig. 9a `#392`).",
        "//      - `wrn:thm_wrn_domains_disjoint` (`V-STRUCT`): WRN E84A (aa 84 in exonuclease [38, 236])",
        "//        and K577M (aa 577 in helicase [500, 859]) sit in strictly disjoint intervals (236 < 500)",
        "//        and are provably distinct (`eigentt:J` + `eigentt:field` + `eigentt:apart`).",
        "//      - `wrn:thm_pair_separable_dissection`: constructive pairing theorem joining `V-STRUCT` with",
        "//        Swanson et al. (2004) [14] into `wrn:SeparableMutantDissection('WRN')` (`L-SEPARABLE`, `V+D`).",
        "//   2. Typed `Observed` cohort snapshots + pure `Verified` `eigentt:reduce` fold theorems (`V+O`):",
        "//      - `wrn:supp1_screened_cohort` (`680` screened cell lines from Supplementary Table 1, traced to",
        "//        `wrnact:supp_table1_sample_extraction` -> `OBS-MSI`) and verified reduction theorems for:",
        "//          * `51` MSI and `541` MSS unique screened lines (`V-COHORT`, `#47`);",
        "//          * `3` indeterminate screened lines excluded from `51 + 541 = 592` (`#48`);",
        "//          * `14` rare-lineage MSI lines (`#85`) partitioned into `6` leukemia, `2` prostate, and",
        "//            `6` singleton lineages (`#86`), with `14 / 14` carrying `MMR_loss = \"1\"` (`#90`);",
        "//          * exact rational biomarker PPV `27/37 >= 0.70r` and sensitivity `27/27 >= 0.90r`",
        "//            in MSI-predominant lineages (`D-BM` / `D-BM-LIN` `V+O+D` branch).",
        "//      - `wrn:fig2d_xenograft_cohort` (`18` KM12 xenograft mice from Fig. 2 Source Data `MOESM3`",
        "//        sheet `Fig 2d`, traced to `wrnact:sourcedata_fig2_extraction`) and verified arm-count",
        "//        reduction `5, 5 (4 at d15-18), 4, 4` (`#694`).",
        "",
        'namespace core          = "urn:eigenius:core";',
        'namespace logic         = "urn:eigenius:logic";',
        'namespace rat           = "urn:eigenius:rational";',
        'namespace eigentt       = "urn:eigenius:eigentt";',
        'namespace prov          = "urn:eigenius:prov";',
        'namespace agent         = "urn:eigenius:prov:agent";',
        'namespace justification = "urn:eigenius:justification";',
        'namespace onco          = "urn:eigenius:benchmark:onco";',
        'namespace litclaim      = "urn:eigenius:pub:wrn:litclaim";',
        'namespace wrn           = "urn:eigenius:pub:wrn";',
        'namespace wrnact        = "urn:eigenius:pub:wrn:activity";',
        "",
        "// ════════════════════════════════════════════════════════════════════",
        "// 1. Pure Verified (`V`): Zero-residual dependency difference (#392)",
        "// ════════════════════════════════════════════════════════════════════",
        "",
        "def wrn:ZeroResidualIfEqualMeans : Prop =",
        "    forall (m_msi : core:rational, m_mss : core:rational) =>",
        "        eigentt:Eq(core:rational, m_msi, m_mss) ->",
        "        eigentt:Eq(core:rational, rat:sub(m_msi, m_mss), 0r);",
        "",
        "resource wrn:thm_full_explanation_zero_residual : justification:Declaration {",
        '    core:description = "If loss of a single gene equalized mean WRN dependency between MSI and MSS cohorts (m_msi = m_mss), the residual dependency difference m_msi - m_mss would equal 0r (ED Fig. 9a baseline identity).";',
        "    prov:was_attributed_to = agent:eigenius_core_team;",
        "    eigentt:proposition = type_expr(wrn:ZeroResidualIfEqualMeans);",
        "    justification:proof_judgement =",
        "        holds( eigentt:logic_kernel,",
        "               type_expr(",
        "                   fun (m_msi : core:rational, m_mss : core:rational, h : eigentt:Eq(core:rational, m_msi, m_mss)) =>",
        "                       eigentt:J(core:rational,",
        "                           fun (x : core:rational, y : core:rational, q : eigentt:Eq(core:rational, x, y)) =>",
        "                               eigentt:Eq(core:rational, rat:sub(x, y), 0r),",
        "                           fun (z : core:rational) => eigentt:refl(0r),",
        "                           m_msi, m_mss, h)",
        "               ),",
        "               type_expr(wrn:ZeroResidualIfEqualMeans) );",
        "}",
        "",
        "// ════════════════════════════════════════════════════════════════════",
        "// 2. Pure Verified (`V`) + `V+D`: WRN catalytic domain disjointness (V-STRUCT, L-SEPARABLE)",
        "// ════════════════════════════════════════════════════════════════════",
        "",
        "class wrn:CatalyticInterval {",
        '    description = "1-based inclusive amino-acid residue interval or point-mutant locus on canonical human WRN (UniProt Q14191, 1,432 aa).";',
        "    requires wrn:protein_accession, wrn:start_aa, wrn:end_aa;",
        "    recommends wrn:ref_aa, wrn:alt_aa;",
        "}",
        "property wrn:protein_accession : core:string {",
        '    description = "Canonical protein reference accession (UniProt Q14191).";',
        "    domain wrn:CatalyticInterval;",
        "}",
        "property wrn:start_aa : core:integer {",
        '    description = "1-based inclusive start residue position.";',
        "    domain wrn:CatalyticInterval;",
        "}",
        "property wrn:end_aa : core:integer {",
        '    description = "1-based inclusive end residue position.";',
        "    domain wrn:CatalyticInterval;",
        "}",
        "property wrn:ref_aa : core:string {",
        '    description = "Wild-type amino-acid state.";',
        "    domain wrn:CatalyticInterval;",
        "}",
        "property wrn:alt_aa : core:string {",
        '    description = "Mutant amino-acid state.";',
        "    domain wrn:CatalyticInterval;",
        "}",
        "",
        "resource wrn:dom_wrn_exo_interval : wrn:CatalyticInterval {",
        '    core:short_name = "WRN_exo_38_236";',
        '    core:description = "WRN 3\'-5\' exonuclease catalytic domain interval (aa 38-236 on Q14191).";',
        '    wrn:protein_accession = "Q14191";',
        "    wrn:start_aa = 38;",
        "    wrn:end_aa = 236;",
        "}",
        "resource wrn:dom_wrn_hel_interval : wrn:CatalyticInterval {",
        '    core:short_name = "WRN_hel_500_859";',
        '    core:description = "WRN ATPase / 3\'-5\' RecQ helicase core domain interval (aa 500-859 on Q14191).";',
        '    wrn:protein_accession = "Q14191";',
        "    wrn:start_aa = 500;",
        "    wrn:end_aa = 859;",
        "}",
        "resource wrn:mut_wrn_e84a : wrn:CatalyticInterval {",
        '    core:short_name = "WRN_E84A";',
        '    core:description = "Exonuclease-dead WRN point mutant p.Glu84Ala (aa 84 on Q14191).";',
        '    wrn:protein_accession = "Q14191";',
        "    wrn:start_aa = 84;",
        "    wrn:end_aa = 84;",
        '    wrn:ref_aa = "Glu";',
        '    wrn:alt_aa = "Ala";',
        "}",
        "resource wrn:mut_wrn_k577m : wrn:CatalyticInterval {",
        '    core:short_name = "WRN_K577M";',
        '    core:description = "Walker-A helicase-dead WRN point mutant p.Lys577Met (aa 577 on Q14191).";',
        '    wrn:protein_accession = "Q14191";',
        "    wrn:start_aa = 577;",
        "    wrn:end_aa = 577;",
        '    wrn:ref_aa = "Lys";',
        '    wrn:alt_aa = "Met";',
        "}",
        "",
        "def wrn:interval_contains_b(dom : wrn:CatalyticInterval, site : wrn:CatalyticInterval) : core:boolean =",
        "    rat:bool_and(",
        "        rat:str_eq_b(eigentt:field(dom, wrn:protein_accession), eigentt:field(site, wrn:protein_accession)),",
        "        rat:bool_and(",
        "            rat:int_le_b(eigentt:field(dom, wrn:start_aa), eigentt:field(site, wrn:start_aa)),",
        "            rat:int_le_b(eigentt:field(site, wrn:end_aa), eigentt:field(dom, wrn:end_aa))));",
        "",
        "def wrn:intervals_strictly_disjoint_b(d1 : wrn:CatalyticInterval, d2 : wrn:CatalyticInterval) : core:boolean =",
        "    rat:bool_and(",
        "        rat:str_eq_b(eigentt:field(d1, wrn:protein_accession), eigentt:field(d2, wrn:protein_accession)),",
        "        rat:int_lt_b(eigentt:field(d1, wrn:end_aa), eigentt:field(d2, wrn:start_aa)));",
        "",
        "data wrn:CatalyticDomainsDisjoint : core:string -> Prop {",
        "    mk_wrn_catalytic_disjoint :",
        "        eigentt:Eq(core:boolean, wrn:interval_contains_b(wrn:dom_wrn_exo_interval, wrn:mut_wrn_e84a), true) ->",
        "        eigentt:Eq(core:boolean, wrn:interval_contains_b(wrn:dom_wrn_hel_interval, wrn:mut_wrn_k577m), true) ->",
        "        eigentt:Eq(core:boolean, wrn:intervals_strictly_disjoint_b(wrn:dom_wrn_exo_interval, wrn:dom_wrn_hel_interval), true) ->",
        "        (eigentt:Eq(wrn:CatalyticInterval, wrn:mut_wrn_e84a, wrn:mut_wrn_k577m) -> logic:False) ->",
        '        wrn:CatalyticDomainsDisjoint("WRN"),',
        "}",
        "",
        "resource wrn:thm_wrn_domains_disjoint : justification:Declaration {",
        '    core:description = "WRN point mutants E84A (aa 84 in exonuclease domain [38, 236]) and K577M (aa 577 in helicase domain [500, 859]) occupy strictly disjoint sequence intervals (236 < 500) on Q14191 and are provably distinct alleles.";',
        "    prov:was_attributed_to = agent:eigenius_core_team;",
        '    eigentt:proposition = type_expr(wrn:CatalyticDomainsDisjoint("WRN"));',
        "    justification:proof_judgement =",
        "        holds( eigentt:logic_kernel,",
        "               type_expr(",
        "                   mk_wrn_catalytic_disjoint(",
        "                       eigentt:refl(true),",
        "                       eigentt:refl(true),",
        "                       eigentt:refl(true),",
        "                       fun (p : eigentt:Eq(wrn:CatalyticInterval, wrn:mut_wrn_e84a, wrn:mut_wrn_k577m)) =>",
        "                           eigentt:apart(core:integer, 84, 577,",
        "                               eigentt:J(wrn:CatalyticInterval,",
        "                                   fun (x : wrn:CatalyticInterval, y : wrn:CatalyticInterval, q : eigentt:Eq(wrn:CatalyticInterval, x, y)) =>",
        "                                       eigentt:Eq(core:integer, eigentt:field(x, wrn:start_aa), eigentt:field(y, wrn:start_aa)),",
        "                                   fun (z : wrn:CatalyticInterval) => eigentt:refl(eigentt:field(z, wrn:start_aa)),",
        "                                   wrn:mut_wrn_e84a, wrn:mut_wrn_k577m, p)))",
        "               ),",
        '               type_expr(wrn:CatalyticDomainsDisjoint("WRN")) );',
        "}",
        "",
        "data wrn:SeparableMutantDissection : core:string -> Prop {",
        "    mk_separable_mutant_dissection :",
        "        forall (g : core:string) =>",
        "        wrn:CatalyticDomainsDisjoint(g) ->",
        "        litclaim:WRNActivitiesSeparable(g) ->",
        "        wrn:SeparableMutantDissection(g),",
        "}",
        "",
        "resource wrn:thm_pair_separable_dissection : justification:Declaration {",
        '    core:description = "Constructive pairing of verified WRN exonuclease/helicase domain disjointness (E84A in [38, 236] != K577M in [500, 859]) with Swanson et al. (2004) [14] biochemical separability.";',
        "    prov:was_attributed_to = agent:eigenius_core_team;",
        "    eigentt:proposition = type_expr(",
        '        wrn:CatalyticDomainsDisjoint("WRN") ->',
        '        litclaim:WRNActivitiesSeparable("WRN") ->',
        '        wrn:SeparableMutantDissection("WRN"));',
        "    justification:proof_judgement =",
        "        holds( eigentt:logic_kernel,",
        "               type_expr(",
        '                   fun (d : wrn:CatalyticDomainsDisjoint("WRN"), s : litclaim:WRNActivitiesSeparable("WRN")) =>',
        '                       mk_separable_mutant_dissection("WRN", d, s)',
        "               ),",
        "               type_expr(",
        '                   wrn:CatalyticDomainsDisjoint("WRN") ->',
        '                   litclaim:WRNActivitiesSeparable("WRN") ->',
        '                   wrn:SeparableMutantDissection("WRN")) );',
        "}",
        "",
        "// ════════════════════════════════════════════════════════════════════",
        "// 3. Observed Screened Cohort (680 lines from Supplementary Table 1) + Verified Folds (`V+O`)",
        "// ════════════════════════════════════════════════════════════════════",
        "",
        "class wrn:ScreenedCellLineRow {",
        '    description = "One screened cancer cell line row from Supplementary Table 1 with non-missing avg_WRN_dep.";',
        "    requires wrn:row_ccle_id, wrn:row_ccle_msi, wrn:row_lineage, wrn:row_common_msi_lineage, wrn:row_mmr_loss, wrn:row_avg_wrn_dep;",
        "}",
        "property wrn:row_ccle_id : core:string { description = \"CCLE_ID cell-line identifier.\"; domain wrn:ScreenedCellLineRow; }",
        "property wrn:row_ccle_msi : core:string { description = \"CCLE NGS MSI call (MSI, MSS, indeterminate, or NA).\"; domain wrn:ScreenedCellLineRow; }",
        "property wrn:row_lineage : core:string { description = \"Tissue lineage annotation in Supplementary Table 1.\"; domain wrn:ScreenedCellLineRow; }",
        "property wrn:row_common_msi_lineage : core:boolean { description = \"Whether the line belongs to an MSI-predominant lineage (colorectal, endometrial, gastric, ovarian).\"; domain wrn:ScreenedCellLineRow; }",
        "property wrn:row_mmr_loss : core:string { description = \"Mismatch-repair deficiency annotation in Supplementary Table 1 (1, 0, or NA).\"; domain wrn:ScreenedCellLineRow; }",
        "property wrn:row_avg_wrn_dep : core:rational { description = \"Exact rational curated average WRN dependency score (avg_WRN_dep).\"; domain wrn:ScreenedCellLineRow; }",
        "",
        "class wrn:ScreenedCohort {",
        '    description = "Complete screened cell-line cohort extracted deterministically from SHA-256-pinned Supplementary Table 1.";',
        "    requires wrn:cohort_rows;",
        "}",
        "property wrn:cohort_rows : core:resource_array {",
        '    description = "Ordered rows of the screened cell-line cohort.";',
        "    class_types wrn:ScreenedCellLineRow;",
        "    domain wrn:ScreenedCohort;",
        "}",
        "",
    ]

    row_curies = []
    for idx, r in enumerate(screened, start=1):
        curie = f"wrn:supp1_row_{idx:04d}"
        row_curies.append(curie)
        b_common = "true" if r["common_msi_lineage"] else "false"
        s_mmr = _esl_str(r["mmr_loss"])
        lines.append(
            f"resource {curie} : wrn:ScreenedCellLineRow {{ "
            f"wrn:row_ccle_id = {_esl_str(r['ccle_id'])}; "
            f"wrn:row_ccle_msi = {_esl_str(r['ccle_msi'])}; "
            f"wrn:row_lineage = {_esl_str(r['lineage'])}; "
            f"wrn:row_common_msi_lineage = {b_common}; "
            f"wrn:row_mmr_loss = {s_mmr}; "
            f"wrn:row_avg_wrn_dep = {r['avg_wrn_dep_rat']}; }}"
        )

    lines += [
        "",
        "resource wrn:supp1_screened_cohort : wrn:ScreenedCohort {",
        '    core:short_name = "supp1_screened_cohort";',
        '    core:description = "All 680 cancer cell lines represented in Achilles and/or DRIVE (`avg_WRN_dep` non-NA) in Supplementary Table 1.";',
        "    wrn:cohort_rows = [",
    ]
    for i in range(0, len(row_curies), 8):
        chunk = ", ".join(row_curies[i : i + 8])
        suffix = "," if i + 8 < len(row_curies) else ""
        lines.append(f"        {chunk}{suffix}")
    lines += [
        "    ];",
        "}",
        "",
        "data wrn:RecordedScreenedCohort : wrn:ScreenedCohort -> Prop { }",
        "",
        "resource wrn:obs_supp1_screened_cohort : justification:Declaration {",
        '    core:short_name = "obs_supp1_screened_cohort";',
        '    core:description = "Observed 680-line screened cohort extracted from SHA-256-pinned Supplementary Table 1.";',
        "    prov:was_attributed_to = wrn:authors;",
        "    eigentt:proposition = type_expr(wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort));",
        "}",
        "resource wrn:obs_supp1_screened_cohort_trace : prov:ObservationTrace {",
        "    prov:resource = wrn:obs_supp1_screened_cohort;",
        "    prov:was_generated_by = wrnact:supp_table1_sample_extraction;",
        '    prov:timestamp = "2026-12-14T00:00:00Z";',
        "}",
        "",
        "// ── Pure fold functions over `wrn:ScreenedCohort` ────────────────────",
        "",
        "def wrn:count_screened_by_msi(c : wrn:ScreenedCohort, status : core:string) : core:rational =",
        "    eigentt:reduce(",
        "        fun (acc : core:rational, r : wrn:ScreenedCellLineRow) =>",
        "            rat:add(",
        "                acc,",
        "                rat:ite(",
        "                    core:rational,",
        "                    rat:str_eq_b(eigentt:field(r, wrn:row_ccle_msi), status),",
        "                    1r,",
        "                    0r)),",
        "        0r,",
        "        eigentt:field(c, wrn:cohort_rows));",
        "",
        "def wrn:count_rare_msi(c : wrn:ScreenedCohort) : core:rational =",
        "    eigentt:reduce(",
        "        fun (acc : core:rational, r : wrn:ScreenedCellLineRow) =>",
        "            rat:add(",
        "                acc,",
        "                rat:ite(",
        "                    core:rational,",
        "                    rat:bool_and(",
        '                        rat:str_eq_b(eigentt:field(r, wrn:row_ccle_msi), "MSI"),',
        "                        rat:bool_not(eigentt:field(r, wrn:row_common_msi_lineage))),",
        "                    1r,",
        "                    0r)),",
        "        0r,",
        "        eigentt:field(c, wrn:cohort_rows));",
        "",
        "def wrn:count_rare_msi_lineage(c : wrn:ScreenedCohort, lin : core:string) : core:rational =",
        "    eigentt:reduce(",
        "        fun (acc : core:rational, r : wrn:ScreenedCellLineRow) =>",
        "            rat:add(",
        "                acc,",
        "                rat:ite(",
        "                    core:rational,",
        "                    rat:bool_and(",
        '                        rat:str_eq_b(eigentt:field(r, wrn:row_ccle_msi), "MSI"),',
        "                        rat:bool_and(",
        "                            rat:bool_not(eigentt:field(r, wrn:row_common_msi_lineage)),",
        "                            rat:str_eq_b(eigentt:field(r, wrn:row_lineage), lin))),",
        "                    1r,",
        "                    0r)),",
        "        0r,",
        "        eigentt:field(c, wrn:cohort_rows));",
        "",
        "def wrn:count_rare_msi_other(c : wrn:ScreenedCohort) : core:rational =",
        "    eigentt:reduce(",
        "        fun (acc : core:rational, r : wrn:ScreenedCellLineRow) =>",
        "            rat:add(",
        "                acc,",
        "                rat:ite(",
        "                    core:rational,",
        "                    rat:bool_and(",
        '                        rat:str_eq_b(eigentt:field(r, wrn:row_ccle_msi), "MSI"),',
        "                        rat:bool_and(",
        "                            rat:bool_not(eigentt:field(r, wrn:row_common_msi_lineage)),",
        "                            rat:bool_and(",
        '                                rat:bool_not(rat:str_eq_b(eigentt:field(r, wrn:row_lineage), "leukemia")),',
        '                                rat:bool_not(rat:str_eq_b(eigentt:field(r, wrn:row_lineage), "prostate"))))),',
        "                    1r,",
        "                    0r)),",
        "        0r,",
        "        eigentt:field(c, wrn:cohort_rows));",
        "",
        "def wrn:count_rare_msi_mmr_loss(c : wrn:ScreenedCohort) : core:rational =",
        "    eigentt:reduce(",
        "        fun (acc : core:rational, r : wrn:ScreenedCellLineRow) =>",
        "            rat:add(",
        "                acc,",
        "                rat:ite(",
        "                    core:rational,",
        "                    rat:bool_and(",
        '                        rat:str_eq_b(eigentt:field(r, wrn:row_ccle_msi), "MSI"),',
        "                        rat:bool_and(",
        "                            rat:bool_not(eigentt:field(r, wrn:row_common_msi_lineage)),",
        '                            rat:str_eq_b(eigentt:field(r, wrn:row_mmr_loss), "1"))),',
        "                    1r,",
        "                    0r)),",
        "        0r,",
        "        eigentt:field(c, wrn:cohort_rows));",
        "",
        "def wrn:count_predominant_by_msi(c : wrn:ScreenedCohort, status : core:string) : core:rational =",
        "    eigentt:reduce(",
        "        fun (acc : core:rational, r : wrn:ScreenedCellLineRow) =>",
        "            rat:add(",
        "                acc,",
        "                rat:ite(",
        "                    core:rational,",
        "                    rat:bool_and(",
        "                        eigentt:field(r, wrn:row_common_msi_lineage),",
        "                        rat:str_eq_b(eigentt:field(r, wrn:row_ccle_msi), status)),",
        "                    1r,",
        "                    0r)),",
        "        0r,",
        "        eigentt:field(c, wrn:cohort_rows));",
        "",
        "def wrn:count_predominant_strong_dep(c : wrn:ScreenedCohort, status : core:string) : core:rational =",
        "    eigentt:reduce(",
        "        fun (acc : core:rational, r : wrn:ScreenedCellLineRow) =>",
        "            rat:add(",
        "                acc,",
        "                rat:ite(",
        "                    core:rational,",
        "                    rat:bool_and(",
        "                        eigentt:field(r, wrn:row_common_msi_lineage),",
        "                        rat:bool_and(",
        "                            rat:str_eq_b(eigentt:field(r, wrn:row_ccle_msi), status),",
        "                            rat:lt_b(eigentt:field(r, wrn:row_avg_wrn_dep), -0.5r))),",
        "                    1r,",
        "                    0r)),",
        "        0r,",
        "        eigentt:field(c, wrn:cohort_rows));",
        "",
        "// ── Verified Screened Cohort Reduction Theorems ──────────────────────",
        "",
        "data wrn:ScreenedCohortCounts : wrn:ScreenedCohort -> core:rational -> core:rational -> Prop {",
        "    mk_screened_cohort_counts :",
        "        forall (c : wrn:ScreenedCohort, n_msi : core:rational, n_mss : core:rational) =>",
        "        wrn:RecordedScreenedCohort(c) ->",
        '        eigentt:Eq(core:rational, wrn:count_screened_by_msi(c, "MSI"), n_msi) ->',
        '        eigentt:Eq(core:rational, wrn:count_screened_by_msi(c, "MSS"), n_mss) ->',
        "        wrn:ScreenedCohortCounts(c, n_msi, n_mss),",
        "}",
        "",
        "resource wrn:thm_screened_msi_mss_counts : justification:Declaration {",
        '    core:description = "Folding the 680-line screened cohort yields exactly 51 unique MSI cell lines and 541 unique MSS cell lines (#47, V-COHORT).";',
        "    prov:was_attributed_to = agent:eigenius_core_team;",
        "    eigentt:proposition = type_expr(",
        "        wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort) ->",
        "        wrn:ScreenedCohortCounts(wrn:supp1_screened_cohort, 51r, 541r));",
        "    justification:proof_judgement =",
        "        holds( eigentt:logic_kernel,",
        "               type_expr(",
        "                   fun (obs : wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort)) =>",
        "                       mk_screened_cohort_counts(",
        "                           wrn:supp1_screened_cohort, 51r, 541r, obs,",
        "                           eigentt:refl(51r), eigentt:refl(541r))",
        "               ),",
        "               type_expr(",
        "                   wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort) ->",
        "                   wrn:ScreenedCohortCounts(wrn:supp1_screened_cohort, 51r, 541r)) );",
        "}",
        "",
        "data wrn:IndeterminateExcludedFromTotals : wrn:ScreenedCohort -> core:rational -> core:rational -> Prop {",
        "    mk_indeterminate_excluded :",
        "        forall (c : wrn:ScreenedCohort, n_indet : core:rational, n_classified : core:rational) =>",
        "        wrn:RecordedScreenedCohort(c) ->",
        '        eigentt:Eq(core:rational, wrn:count_screened_by_msi(c, "indeterminate"), n_indet) ->',
        '        eigentt:Eq(core:rational, rat:add(wrn:count_screened_by_msi(c, "MSI"), wrn:count_screened_by_msi(c, "MSS")), n_classified) ->',
        "        wrn:IndeterminateExcludedFromTotals(c, n_indet, n_classified),",
        "}",
        "",
        "resource wrn:thm_indeterminate_excluded : justification:Declaration {",
        '    core:description = "Folding the 680-line screened cohort confirms 3 indeterminate lines are excluded from the 51 + 541 = 592 MSI/MSS totals (#48).";',
        "    prov:was_attributed_to = agent:eigenius_core_team;",
        "    eigentt:proposition = type_expr(",
        "        wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort) ->",
        "        wrn:IndeterminateExcludedFromTotals(wrn:supp1_screened_cohort, 3r, 592r));",
        "    justification:proof_judgement =",
        "        holds( eigentt:logic_kernel,",
        "               type_expr(",
        "                   fun (obs : wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort)) =>",
        "                       mk_indeterminate_excluded(",
        "                           wrn:supp1_screened_cohort, 3r, 592r, obs,",
        "                           eigentt:refl(3r), eigentt:refl(592r))",
        "               ),",
        "               type_expr(",
        "                   wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort) ->",
        "                   wrn:IndeterminateExcludedFromTotals(wrn:supp1_screened_cohort, 3r, 592r)) );",
        "}",
        "",
        "data wrn:RareMsiCohortCount : wrn:ScreenedCohort -> core:rational -> Prop {",
        "    mk_rare_msi_count :",
        "        forall (c : wrn:ScreenedCohort, n_rare : core:rational) =>",
        "        wrn:RecordedScreenedCohort(c) ->",
        "        eigentt:Eq(core:rational, wrn:count_rare_msi(c), n_rare) ->",
        "        wrn:RareMsiCohortCount(c, n_rare),",
        "}",
        "",
        "resource wrn:thm_rare_msi_count : justification:Declaration {",
        '    core:description = "Folding the 680-line screened cohort identifies exactly 14 MSI cell lines from rare MSI lineages (#85).";',
        "    prov:was_attributed_to = agent:eigenius_core_team;",
        "    eigentt:proposition = type_expr(",
        "        wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort) ->",
        "        wrn:RareMsiCohortCount(wrn:supp1_screened_cohort, 14r));",
        "    justification:proof_judgement =",
        "        holds( eigentt:logic_kernel,",
        "               type_expr(",
        "                   fun (obs : wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort)) =>",
        "                       mk_rare_msi_count(wrn:supp1_screened_cohort, 14r, obs, eigentt:refl(14r))",
        "               ),",
        "               type_expr(",
        "                   wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort) ->",
        "                   wrn:RareMsiCohortCount(wrn:supp1_screened_cohort, 14r)) );",
        "}",
        "",
        "data wrn:RareMsiLineagePartition : wrn:ScreenedCohort -> core:rational -> core:rational -> core:rational -> Prop {",
        "    mk_rare_msi_partition :",
        "        forall (c : wrn:ScreenedCohort, n_leuk : core:rational, n_prost : core:rational, n_other : core:rational) =>",
        "        wrn:RecordedScreenedCohort(c) ->",
        '        eigentt:Eq(core:rational, wrn:count_rare_msi_lineage(c, "leukemia"), n_leuk) ->',
        '        eigentt:Eq(core:rational, wrn:count_rare_msi_lineage(c, "prostate"), n_prost) ->',
        '        eigentt:Eq(core:rational, wrn:count_rare_msi_lineage(c, "soft tissue"), 1r) ->',
        '        eigentt:Eq(core:rational, wrn:count_rare_msi_lineage(c, "kidney"), 1r) ->',
        '        eigentt:Eq(core:rational, wrn:count_rare_msi_lineage(c, "lung"), 1r) ->',
        '        eigentt:Eq(core:rational, wrn:count_rare_msi_lineage(c, "skin"), 1r) ->',
        '        eigentt:Eq(core:rational, wrn:count_rare_msi_lineage(c, "breast"), 1r) ->',
        '        eigentt:Eq(core:rational, wrn:count_rare_msi_lineage(c, "urinary tract"), 1r) ->',
        "        eigentt:Eq(core:rational, wrn:count_rare_msi_other(c), n_other) ->",
        "        wrn:RareMsiLineagePartition(c, n_leuk, n_prost, n_other),",
        "}",
        "",
        "resource wrn:thm_rare_msi_partition : justification:Declaration {",
        '    core:description = "The 14 rare-lineage MSI lines partition into 6 leukemia, 2 prostate, and 6 single-model lineages (soft tissue, kidney, lung, skin, breast, urinary tract; #86).";',
        "    prov:was_attributed_to = agent:eigenius_core_team;",
        "    eigentt:proposition = type_expr(",
        "        wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort) ->",
        "        wrn:RareMsiLineagePartition(wrn:supp1_screened_cohort, 6r, 2r, 6r));",
        "    justification:proof_judgement =",
        "        holds( eigentt:logic_kernel,",
        "               type_expr(",
        "                   fun (obs : wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort)) =>",
        "                       mk_rare_msi_partition(",
        "                           wrn:supp1_screened_cohort, 6r, 2r, 6r, obs,",
        "                           eigentt:refl(6r), eigentt:refl(2r),",
        "                           eigentt:refl(1r), eigentt:refl(1r), eigentt:refl(1r),",
        "                           eigentt:refl(1r), eigentt:refl(1r), eigentt:refl(1r),",
        "                           eigentt:refl(6r))",
        "               ),",
        "               type_expr(",
        "                   wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort) ->",
        "                   wrn:RareMsiLineagePartition(wrn:supp1_screened_cohort, 6r, 2r, 6r)) );",
        "}",
        "",
        "data wrn:AllRareMsiHaveMmrLoss : wrn:ScreenedCohort -> core:rational -> Prop {",
        "    mk_all_rare_msi_mmr_loss :",
        "        forall (c : wrn:ScreenedCohort, n_rare : core:rational) =>",
        "        wrn:RecordedScreenedCohort(c) ->",
        "        eigentt:Eq(core:rational, wrn:count_rare_msi(c), n_rare) ->",
        "        eigentt:Eq(core:rational, wrn:count_rare_msi_mmr_loss(c), n_rare) ->",
        "        wrn:AllRareMsiHaveMmrLoss(c, n_rare),",
        "}",
        "",
        "resource wrn:thm_rare_msi_mmr_loss : justification:Declaration {",
        '    core:description = "All 14 / 14 rare-lineage screened MSI cell lines carry events predictive of MMR deficiency (MMR_loss = 1 in Supplementary Table 1; #90).";',
        "    prov:was_attributed_to = agent:eigenius_core_team;",
        "    eigentt:proposition = type_expr(",
        "        wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort) ->",
        "        wrn:AllRareMsiHaveMmrLoss(wrn:supp1_screened_cohort, 14r));",
        "    justification:proof_judgement =",
        "        holds( eigentt:logic_kernel,",
        "               type_expr(",
        "                   fun (obs : wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort)) =>",
        "                       mk_all_rare_msi_mmr_loss(",
        "                           wrn:supp1_screened_cohort, 14r, obs,",
        "                           eigentt:refl(14r), eigentt:refl(14r))",
        "               ),",
        "               type_expr(",
        "                   wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort) ->",
        "                   wrn:AllRareMsiHaveMmrLoss(wrn:supp1_screened_cohort, 14r)) );",
        "}",
        "",
        "// ── Verified Exact-Rational Biomarker PPV & Sensitivity Bounds (`D-BM` V+O+D) ─",
        "",
        "data wrn:PredominantLineageBiomarkerBounds : wrn:ScreenedCohort -> core:rational -> core:rational -> Prop {",
        "    mk_predominant_biomarker_bounds :",
        "        forall (c : wrn:ScreenedCohort, min_ppv : core:rational, min_sens : core:rational) =>",
        "        wrn:RecordedScreenedCohort(c) ->",
        "        rat:Le(min_ppv,",
        '            rat:div(wrn:count_predominant_strong_dep(c, "MSI"), wrn:count_predominant_by_msi(c, "MSI"))) ->',
        "        rat:Le(min_sens,",
        '            rat:div(wrn:count_predominant_strong_dep(c, "MSI"),',
        '                rat:add(wrn:count_predominant_strong_dep(c, "MSI"), wrn:count_predominant_strong_dep(c, "MSS")))) ->',
        "        wrn:PredominantLineageBiomarkerBounds(c, min_ppv, min_sens),",
        "}",
        "",
        "resource wrn:thm_biomarker_ppv_sens_verified : justification:Declaration {",
        '    core:description = "In MSI-predominant lineages (37 MSI, 91 MSS), threshold avg_WRN_dep < -0.5r achieves exact rational PPV = 27/37 >= 0.70r and sensitivity = 27/27 = 1r >= 0.90r.";',
        "    prov:was_attributed_to = agent:eigenius_core_team;",
        "    eigentt:proposition = type_expr(",
        "        wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort) ->",
        "        wrn:PredominantLineageBiomarkerBounds(wrn:supp1_screened_cohort, 0.70r, 0.90r));",
        "    justification:proof_judgement =",
        "        holds( eigentt:logic_kernel,",
        "               type_expr(",
        "                   fun (obs : wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort)) =>",
        "                       mk_predominant_biomarker_bounds(",
        "                           wrn:supp1_screened_cohort, 0.70r, 0.90r, obs,",
        "                           eigentt:refl(true), eigentt:refl(true))",
        "               ),",
        "               type_expr(",
        "                   wrn:RecordedScreenedCohort(wrn:supp1_screened_cohort) ->",
        "                   wrn:PredominantLineageBiomarkerBounds(wrn:supp1_screened_cohort, 0.70r, 0.90r)) );",
        "}",
        "",
        "resource wrn:bridge_biomarker_verified : justification:Declaration {",
        "    prov:was_attributed_to  = wrn:authors;",
        "    prov:had_primary_source = wrn:warrant_program_reproducibility;",
        '    prov:rationale   = "Exact rational verification over the observed predominant-lineage cohort (PPV = 27/37 >= 0.70r, sensitivity = 27/27 >= 0.90r at avg_WRN_dep < -0.5r) establishes MSI as a strong predictive biomarker for WRN dependency (ED Fig. 1d-e).";',
        "    eigentt:proposition = type_expr(",
        "        wrn:PredominantLineageBiomarkerBounds(wrn:supp1_screened_cohort, 0.70r, 0.90r) ->",
        '        onco:StrongBiomarker("MSI", "WRN_dependency"));',
        "}",
        "resource wrn:bridge_biomarker_verified_trace : prov:DeclarationTrace {",
        "    prov:resource           = wrn:bridge_biomarker_verified;",
        "    prov:was_attributed_to  = wrn:authors;",
        "    prov:had_primary_source = wrn:warrant_program_reproducibility;",
        '    prov:timestamp          = "2026-12-14T00:00:00Z";',
        "}",
        "",
        "// ════════════════════════════════════════════════════════════════════",
        "// 4. Observed Fig. 2d Xenograft Mouse Cohort (18 tumors, MOESM3) + Verified Fold (`V+O` #694)",
        "// ════════════════════════════════════════════════════════════════════",
        "",
        "class wrn:XenograftTumorRow {",
        '    description = "One KM12 xenograft tumor row in Fig. 2d Source Data (MOESM3 sheet 3).";',
        "    requires wrn:tumor_arm, wrn:tumor_mouse_label, wrn:tumor_active_d15_18;",
        "}",
        "property wrn:tumor_arm : core:string { description = \"Treatment arm header in Fig. 2d Source Data.\"; domain wrn:XenograftTumorRow; }",
        "property wrn:tumor_mouse_label : core:string { description = \"Within-arm mouse identifier.\"; domain wrn:XenograftTumorRow; }",
        "property wrn:tumor_active_d15_18 : core:boolean { description = \"Whether tumor volume measurements remain present through days 15-18.\"; domain wrn:XenograftTumorRow; }",
        "",
        "class wrn:XenograftCohort {",
        '    description = "All 18 KM12 xenograft tumors across the four treatment arms of Fig. 2d (MOESM3).";',
        "    requires wrn:xenograft_rows;",
        "}",
        "property wrn:xenograft_rows : core:resource_array {",
        '    description = "Ordered mouse rows across the four Fig. 2d xenograft arms.";',
        "    class_types wrn:XenograftTumorRow;",
        "    domain wrn:XenograftCohort;",
        "}",
        "",
    ]

    mouse_curies = []
    for idx, m in enumerate(mice, start=1):
        curie = f"wrn:fig2d_mouse_{idx:02d}"
        mouse_curies.append(curie)
        b_act = "true" if m["active_d15_18"] else "false"
        lines.append(
            f"resource {curie} : wrn:XenograftTumorRow {{ "
            f"wrn:tumor_arm = {_esl_str(m['arm'])}; "
            f"wrn:tumor_mouse_label = {_esl_str(m['mouse_label'])}; "
            f"wrn:tumor_active_d15_18 = {b_act}; }}"
        )

    lines += [
        "",
        "resource wrn:fig2d_xenograft_cohort : wrn:XenograftCohort {",
        '    core:short_name = "fig2d_xenograft_cohort";',
        '    core:description = "All 18 KM12 xenograft tumors across the four shWRN1 / shWRN1-C911 +/- Dox arms of Fig. 2d.";',
        f"    wrn:xenograft_rows = [{', '.join(mouse_curies)}];",
        "}",
        "",
        "data wrn:RecordedXenograftCohort : wrn:XenograftCohort -> Prop { }",
        "",
        "resource wrn:obs_fig2d_xenograft_cohort : justification:Declaration {",
        '    core:short_name = "obs_fig2d_xenograft_cohort";',
        '    core:description = "Observed 18-mouse KM12 xenograft cohort extracted from SHA-256-pinned Fig. 2 Source Data (MOESM3 sheet Fig 2d).";',
        "    prov:was_attributed_to = wrn:authors;",
        "    eigentt:proposition = type_expr(wrn:RecordedXenograftCohort(wrn:fig2d_xenograft_cohort));",
        "}",
        "resource wrn:obs_fig2d_xenograft_cohort_trace : prov:ObservationTrace {",
        "    prov:resource = wrn:obs_fig2d_xenograft_cohort;",
        "    prov:was_generated_by = wrnact:sourcedata_fig2_extraction;",
        '    prov:timestamp = "2026-12-14T00:00:00Z";',
        "}",
        "",
        "def wrn:count_xenograft_arm(c : wrn:XenograftCohort, arm : core:string) : core:rational =",
        "    eigentt:reduce(",
        "        fun (acc : core:rational, r : wrn:XenograftTumorRow) =>",
        "            rat:add(",
        "                acc,",
        "                rat:ite(",
        "                    core:rational,",
        "                    rat:str_eq_b(eigentt:field(r, wrn:tumor_arm), arm),",
        "                    1r,",
        "                    0r)),",
        "        0r,",
        "        eigentt:field(c, wrn:xenograft_rows));",
        "",
        "def wrn:count_xenograft_arm_d15_18(c : wrn:XenograftCohort, arm : core:string) : core:rational =",
        "    eigentt:reduce(",
        "        fun (acc : core:rational, r : wrn:XenograftTumorRow) =>",
        "            rat:add(",
        "                acc,",
        "                rat:ite(",
        "                    core:rational,",
        "                    rat:bool_and(",
        "                        rat:str_eq_b(eigentt:field(r, wrn:tumor_arm), arm),",
        "                        eigentt:field(r, wrn:tumor_active_d15_18)),",
        "                    1r,",
        "                    0r)),",
        "        0r,",
        "        eigentt:field(c, wrn:xenograft_rows));",
        "",
        "data wrn:XenograftArmCounts : wrn:XenograftCohort -> core:rational -> core:rational -> core:rational -> core:rational -> core:rational -> Prop {",
        "    mk_xenograft_arm_counts :",
        "        forall (c : wrn:XenograftCohort, n_dox_neg : core:rational, n_dox_neg_d15 : core:rational, n_dox_pos : core:rational, n_c911_neg : core:rational, n_c911_pos : core:rational) =>",
        "        wrn:RecordedXenograftCohort(c) ->",
        '        eigentt:Eq(core:rational, wrn:count_xenograft_arm(c, "KM12 shWRN1/Dox(-)"), n_dox_neg) ->',
        '        eigentt:Eq(core:rational, wrn:count_xenograft_arm_d15_18(c, "KM12 shWRN1/Dox(-)"), n_dox_neg_d15) ->',
        '        eigentt:Eq(core:rational, wrn:count_xenograft_arm(c, "KM12 shWRN1/Dox(+)"), n_dox_pos) ->',
        '        eigentt:Eq(core:rational, wrn:count_xenograft_arm(c, "KM12 shWRN1-C911/Dox(-)"), n_c911_neg) ->',
        '        eigentt:Eq(core:rational, wrn:count_xenograft_arm(c, "KM12 shWRN1-C911/Dox(+)"), n_c911_pos) ->',
        "        wrn:XenograftArmCounts(c, n_dox_neg, n_dox_neg_d15, n_dox_pos, n_c911_neg, n_c911_pos),",
        "}",
        "",
        "resource wrn:thm_xenograft_arm_counts : justification:Declaration {",
        '    core:description = "Folding the 18-mouse Fig. 2d xenograft cohort verifies n = 5 (4 at d15-18), 5, 4, 4 across shWRN1/Dox(-), shWRN1/Dox(+), shWRN1-C911/Dox(-), and shWRN1-C911/Dox(+) (#694).";',
        "    prov:was_attributed_to = agent:eigenius_core_team;",
        "    eigentt:proposition = type_expr(",
        "        wrn:RecordedXenograftCohort(wrn:fig2d_xenograft_cohort) ->",
        "        wrn:XenograftArmCounts(wrn:fig2d_xenograft_cohort, 5r, 4r, 5r, 4r, 4r));",
        "    justification:proof_judgement =",
        "        holds( eigentt:logic_kernel,",
        "               type_expr(",
        "                   fun (obs : wrn:RecordedXenograftCohort(wrn:fig2d_xenograft_cohort)) =>",
        "                       mk_xenograft_arm_counts(",
        "                           wrn:fig2d_xenograft_cohort, 5r, 4r, 5r, 4r, 4r, obs,",
        "                           eigentt:refl(5r), eigentt:refl(4r), eigentt:refl(5r),",
        "                           eigentt:refl(4r), eigentt:refl(4r))",
        "               ),",
        "               type_expr(",
        "                   wrn:RecordedXenograftCohort(wrn:fig2d_xenograft_cohort) ->",
        "                   wrn:XenograftArmCounts(wrn:fig2d_xenograft_cohort, 5r, 4r, 5r, 4r, 4r)) );",
        "}",
        "",
    ]
    return "\n".join(lines)


def _observed_bridge_targets():
    """Return `{ordinal: {sha256, ...}}` for every `observed` readout in `build_claim_bridges.py`."""
    prose_dir = os.path.join(HERE, "..", "prose")
    if prose_dir not in sys.path:
        sys.path.insert(0, prose_dir)
    import build_claim_bridges as bcb

    out = {}
    for k, val in bcb.CHAIN_READOUTS.items():
        if val is None:
            continue
        alts = val if isinstance(val, tuple) else (val,)
        obs_shas = {
            res.curie.split(":", 1)[1]
            for alt in alts
            for res in alt
            if getattr(res, "kind", None) == "observed" and res.curie.startswith("file:")
        }
        if obs_shas:
            out[k] = obs_shas
    return out


def _inlined_json_columns(path, columns):
    """Read the named `urn:eigenius:pub:wrn:<col>` arrays from a program-input
    JSON document (single resource), rounding floats to match the recipe."""
    doc = json.load(open(path))
    res = doc[0] if isinstance(doc, list) else doc
    out = {}
    for col in columns:
        raw = res[f"urn:eigenius:pub:wrn:{col}"]
        out[col] = [round(x, 6) if isinstance(x, float) else x for x in raw]
    return out


def _derived_flat(result):
    if result["kind"] == "Paired":
        return result["flat"]
    return result["group_a"] + result["group_b"]


def _inlined_flat(resource):
    """Parse the floats inside a resource's stats:sample_set_value(...) block."""
    text = open(ESL).read()
    start = text.index(f"resource {resource} ")
    sv = text.index("sample_set_value", start)
    end = text.index("BiologicalReplication", sv)
    return [float(x) for x in re.findall(r"-?\d+\.\d+", text[sv:end])]


def _fmt(vals, indent):
    out, row = [], []
    pad = " " * indent
    for v in vals:
        row.append(f"{v:.6f}")
        if len(row) == 8:
            out.append(pad + ", ".join(row) + ",")
            row = []
    if row:
        out.append(pad + ", ".join(row) + ",")
    return "\n".join(out)


def _opened_by(recipe):
    """Run a recipe; return its result and the sha256 of every slice it opened."""
    _OPENED.clear()
    result = recipe()
    return result, {SHA256[fname] for fname in _OPENED}


def _conclusion_observed_sources(chain):
    """Map each `wrn:concl_*` in `04-phase1-recompute-conclusions.esl` to the union of
    SHA-256 slice hashes (`prov:used`) of every `observed(...)` leaf in its certificate."""
    concl_esl = os.path.join(HERE, "..", "chain", "04-phase1-recompute-conclusions.esl")
    text = open(concl_esl, encoding="utf-8").read()
    out = {}
    for m in re.finditer(
        r"^resource (wrn:\w+) : justification:Conclusion \{(.*?)\n\}",
        text,
        re.M | re.S,
    ):
        concl, body = m.group(1), m.group(2)
        aliases = {
            am.group(1): f"wrn:{am.group(2)}"
            for am in re.finditer(r'\b(\w+)\s*=\s*"urn:eigenius:pub:wrn:(\w+)"', body)
        }
        obs_curies = set()
        for om in re.finditer(
            r'\bobserved\(\s*(?:"urn:eigenius:pub:wrn:(\w+)"|(\w+))\s*,', body
        ):
            if om.group(1):
                obs_curies.add(f"wrn:{om.group(1)}")
            elif om.group(2) in aliases:
                obs_curies.add(aliases[om.group(2)])
        shas = set()
        for obs in obs_curies:
            shas |= chain.get(obs, set())
        out[concl] = shas
    return out
def _verified_obs_bridge_targets():
    """Return `{ordinal: curie}` for `V+O` cohort conclusions cited in `build_claim_bridges.py`."""
    prose_dir = os.path.join(HERE, "..", "prose")
    if prose_dir not in sys.path:
        sys.path.insert(0, prose_dir)
    import build_claim_bridges as bcb

    out = {}
    for k in VERIFIED_OBS_PROSE_READOUTS:
        val = bcb.CHAIN_READOUTS.get(k)
        if isinstance(val, list) and len(val) == 1 and getattr(val[0], "kind", None) == "conclusion":
            out[k] = val[0].curie
    return out


def _chain_sources():
    """Resource → the sha256 of every file the chain says it was extracted from.

    Read the way the lineage export reads it: the resource's ObservationTrace names a run
    (`prov:was_generated_by`) and the run names the files (`prov:used`)."""
    verified_text = open(VERIFIED_ESL).read() if os.path.exists(VERIFIED_ESL) else ""
    text = open(PROVENANCE_ESL).read() + open(ESL).read() + verified_text
    used = {}
    for m in re.finditer(r"^resource (wrnact:\w+) : prov:Activity \{(.*?)\n\}", text, re.M | re.S):
        files = re.search(r"prov:used\s*=\s*\[(.*?)\]", m.group(2), re.S)
        used[m.group(1)] = set(re.findall(re.escape(FILE_IRI) + r"([0-9a-f]{64})", files.group(1))) if files else set()
    sources = {}
    for m in re.finditer(r"^resource \S+ : prov:ObservationTrace \{(.*?)\n\}", text, re.M | re.S):
        resource = re.search(r"prov:resource\s*=\s*(wrn:\w+);", m.group(1))
        run = re.search(r"prov:was_generated_by\s*=\s*(wrnact:\w+);", m.group(1))
        if resource and run:
            sources[resource.group(1)] = used.get(run.group(1), set())
    return sources


def _lineage_verdict(resource, opened, chain):
    """"" when the chain's extraction run names exactly the slices the recipe opened."""
    recorded = chain.get(resource, set())
    if recorded == opened:
        return ""
    names = {sha: fname for fname, sha in SHA256.items()}
    show = lambda shas: sorted(names.get(s, s[:12]) for s in shas) or ["nothing"]
    return f"chain prov:used names {show(recorded)}, recipe opens {show(opened)}"


def cmd_check():
    ok = True
    chain = _chain_sources()
    for resource, recipe in RECIPES.items():
        result, opened = _opened_by(recipe)
        derived = [round(x, 6) for x in _derived_flat(result)]
        inlined = [round(x, 6) for x in _inlined_flat(resource)]
        same = derived == inlined
        lineage = _lineage_verdict(resource, opened, chain)
        ok = ok and same and not lineage
        print(
            f"  {resource:<28} derived={len(derived):>3} inlined={len(inlined):>3}  "
            f"{'IDENTICAL' if same else 'DRIFT ✗'}  {'LINEAGE ✗ ' + lineage if lineage else 'lineage ok'}"
        )
    for resource, (recipe, path, colmap) in INPUT_TABLES.items():
        derived, opened = _opened_by(recipe)
        inlined = _inlined_json_columns(path, colmap.values())
        lineage = _lineage_verdict(resource, opened, chain)
        ok = ok and not lineage
        for key, col in colmap.items():
            d = [round(x, 6) if isinstance(x, float) else x for x in derived[key]]
            same = d == inlined[col]
            ok = ok and same
            print(
                f"  {resource + '.' + col:<44} derived={len(d):>3} inlined={len(inlined[col]):>3}  "
                f"{'IDENTICAL' if same else 'DRIFT ✗'}  {'LINEAGE ✗ ' + lineage if lineage else 'lineage ok'}"
            )
    # Verified cohort tables & reductions (`03a-verified-reductions.esl`):
    expected_verified, _ = _opened_by(build_verified_reductions_esl)
    actual_verified = open(VERIFIED_ESL).read() if os.path.exists(VERIFIED_ESL) else ""
    v_same = actual_verified == expected_verified
    ok = ok and v_same
    print(
        f"  {'03a-verified-reductions.esl':<44} lines={len(expected_verified.splitlines()):>4}  "
        f"{'IDENTICAL' if v_same else 'DRIFT ✗ (re-run --emit-verified)'}"
    )
    for obs_res, recipe in (
        ("wrn:obs_supp1_screened_cohort", extract_screened_cohort_rows),
        ("wrn:obs_fig2d_xenograft_cohort", extract_xenograft_mouse_rows),
    ):
        rows_out, opened = _opened_by(recipe)
        lineage = _lineage_verdict(obs_res, opened, chain)
        ok = ok and not lineage
        print(
            f"  {obs_res:<44} rows={len(rows_out):>4}  "
            f"{'LINEAGE ✗ ' + lineage if lineage else 'lineage ok'}"
        )

    bridge_obs = _observed_bridge_targets()
    if set(bridge_obs) != set(OBSERVED_PROSE_READOUTS):
        missing = sorted(set(bridge_obs) - set(OBSERVED_PROSE_READOUTS))
        stale = sorted(set(OBSERVED_PROSE_READOUTS) - set(bridge_obs))
        print(f"  OBSERVED_PROSE_READOUTS COVERAGE ✗ missing={missing} stale={stale}")
        ok = False
    for k, fn in sorted(OBSERVED_PROSE_READOUTS.items()):
        (holds, detail), opened = _opened_by(fn)
        expected_shas = bridge_obs.get(k, set())
        prov_ok = opened == expected_shas
        ok = ok and holds and prov_ok
        print(
            f"  {'wrn_prose:claim_' + str(k):<28} {detail:<52} "
            f"{'VERIFIED' if holds else 'MISMATCH ✗'}  "
            f"{'slice ok' if prov_ok else f'SLICE ✗ opened={opened} cited={expected_shas}'}"
        )

    vo_targets = _verified_obs_bridge_targets()
    concl_sources = _conclusion_observed_sources(chain)
    for k, (exp_curie, fn) in sorted(VERIFIED_OBS_PROSE_READOUTS.items()):
        (holds, detail), opened = _opened_by(fn)
        got_curie = vo_targets.get(k)
        target_ok = got_curie == exp_curie
        expected_shas = concl_sources.get(got_curie or "", set())
        prov_ok = bool(opened) and opened == expected_shas
        ok = ok and holds and target_ok and prov_ok
        print(
            f"  {'wrn_prose:claim_' + str(k) + ' (V+O)':<28} {detail:<52} "
            f"{'VERIFIED' if holds else 'MISMATCH ✗'}  "
            f"{'concl ok' if target_ok else f'CONCL ✗ got={got_curie} exp={exp_curie}'}  "
            f"{'slice ok' if prov_ok else f'SLICE ✗ opened={opened} cited={expected_shas}'}"
        )
    if not ok:
        raise SystemExit(
            "FAIL: an inlined SampleSet/input array or observed prose readout drifted from the pinned slices, "
            "or an extraction run's prov:used does not name the slices its recipe opens"
        )
    print(
        "OK: all inlined SampleSets, program inputs, and observed prose readouts reproduce from the pinned slices, "
        "and each extraction run's prov:used names the slices its recipe opens"
    )


def cmd_emit():
    for resource, recipe in RECIPES.items():
        r = recipe()
        print(f"// {resource}")
        if r["kind"] == "Paired":
            print(_fmt(r["flat"], 12))
        else:
            print(f"// group_a (n={len(r['group_a'])}):")
            print(_fmt(r["group_a"], 12))
            print(f"// group_b (n={len(r['group_b'])}):")
            print(_fmt(r["group_b"], 12))
        print()


def cmd_emit_verified():
    content = build_verified_reductions_esl()
    with open(VERIFIED_ESL, "w", encoding="utf-8") as f:
        f.write(content)
    print(f"Wrote {VERIFIED_ESL} ({len(content.splitlines())} lines)")


if __name__ == "__main__":
    mode = sys.argv[1] if len(sys.argv) > 1 else "--check"
    if mode == "--emit":
        cmd_emit()
    elif mode == "--emit-verified":
        cmd_emit_verified()
    elif mode == "--check":
        cmd_check()
    else:
        raise SystemExit(f"usage: {sys.argv[0]} [--check|--emit|--emit-verified]")
