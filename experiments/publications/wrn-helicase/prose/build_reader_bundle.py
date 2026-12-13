#!/usr/bin/env python3
"""Build `website/public/data/wrn-epistemic-reader.json` from the verified WRN stack.

Extracts 100% real empirical measurements, volcano statistics, SampleSet arrays,
per-cell microscopy summaries, xenograft trajectories, EigenTT/ESL claims,
D103 Compression/Exemption records, recompute audit findings, and the
6-stage / 36-node multi-lane counterfactual argument graph.
"""

from __future__ import annotations

import csv
import json
import math
import re
import urllib.parse
from pathlib import Path

PROSE_DIR = Path(__file__).resolve().parent
PUB_DIR = PROSE_DIR.parent
REPO_ROOT = PUB_DIR.parent.parent.parent
SLICES_DIR = PUB_DIR / "data" / "slices"
CHAIN_DIR = PUB_DIR / "chain"

GROUNDING_INDEX_JSON = PROSE_DIR / "grounding-index.json"
PROSE_CLAIMS_ESL = PROSE_DIR / "wrn-prose-claims.esl"
DOC_PANELS_ESL = PROSE_DIR / "wrn-doc-panels.esl"
PLANS_ESL = CHAIN_DIR / "03-phase1-recompute-plans.esl"
PROG_INPUTS_ESL = PROSE_DIR / "wrn-program-inputs.esl"
WORDNET_DIR = REPO_ROOT / "wordnet-chain"
UMLS_DIR = REPO_ROOT / "umls-chain"
HPO_JSON = REPO_ROOT / "references" / "hpo" / "hp.json"

OUT_WEBSITE_JSON = REPO_ROOT / "website" / "public" / "data" / "wrn-epistemic-reader.json"

LEXICON_TOKEN_RE = re.compile(
    r"\b(?:C\d{7,8}|HP_\d{7}|(?:deg_|std_)?[nvasr]\d{8}(?:_[a-z0-9_]+)?|(?:ni|class|unk|panel)_[a-z0-9_]+)\b"
)


def safe_float(val: str | None) -> float | None:
    if val is None:
        return None
    s = val.strip()
    if not s or s in {"NA", "NaN", "nan", "Inf", "-Inf"}:
        return None
    try:
        v = float(s)
        return v if math.isfinite(v) else None
    except ValueError:
        return None


def mean(xs: list[float]) -> float:
    return sum(xs) / len(xs) if xs else 0.0


def median(xs: list[float]) -> float:
    if not xs:
        return 0.0
    s = sorted(xs)
    n = len(s)
    mid = n // 2
    return s[mid] if n % 2 == 1 else 0.5 * (s[mid - 1] + s[mid])


def quantile(xs: list[float], q: float) -> float:
    if not xs:
        return 0.0
    s = sorted(xs)
    pos = (len(s) - 1) * q
    lo = int(math.floor(pos))
    hi = int(math.ceil(pos))
    if lo == hi:
        return s[lo]
    return s[lo] + (s[hi] - s[lo]) * (pos - lo)


def welch_neg_log10_p(a: list[float], b: list[float]) -> float:
    """-log10 P of a per-gene Welch test, normal approximation. The volcano plots use it for every gene."""
    na, nb = len(a), len(b)
    if na < 3 or nb < 3:
        return 0.0
    ma, mb = mean(a), mean(b)
    va = sum((x - ma) ** 2 for x in a) / (na - 1)
    vb = sum((x - mb) ** 2 for x in b) / (nb - 1)
    se = math.sqrt(va / na + vb / nb)
    if se <= 1e-12:
        return 0.0
    t = abs(ma - mb) / se
    # Complementary error function tail approximation for |t|
    p = math.erfc(t / math.sqrt(2.0))
    if p <= 1e-300:
        return 30.0
    return round(-math.log10(p), 2)


def volcano_subtitle(points: list[dict], every: int, limma_q: str) -> str:
    """Say what the plot shows: the display statistic, the group sizes, the sampling, and the paper's test."""
    wrn = next(p for p in points if p["is_wrn"])
    return (
        f"Per-gene Welch test, MSI (n = {wrn['n_msi']}) vs MSS (n = {wrn['n_mss']}); {len(points)} genes shown "
        f"(every {every}th plus named genes). The paper's limma moderated-t test over all genes ranks WRN first, "
        f"Q = {limma_q} (reproduced)."
    )


def load_supp_table_1() -> tuple[dict[str, dict], list[dict]]:
    by_ccle: dict[str, dict] = {}
    rows: list[dict] = []
    with (SLICES_DIR / "wrn_supplementary_table_1.csv").open() as f:
        for r in csv.DictReader(f):
            ccle = r["CCLE_ID"].strip()
            by_ccle[ccle] = r
            rows.append(r)
    return by_ccle, rows


def load_achilles_volcano_and_recq(supp_by_ccle: dict[str, dict]) -> tuple[list[dict], list[dict]]:
    """Compute real MSI-vs-MSS gene-effect deltas from `achilles_18Q4_gene_effect.csv`."""
    depmap_to_ccle: dict[str, str] = {}
    with (SLICES_DIR / "achilles_18Q4_sample_info.csv").open() as f:
        for r in csv.DictReader(f):
            did = r.get("DepMap_ID", "").strip()
            cname = r.get("CCLE_name", "").strip()
            if did and cname:
                depmap_to_ccle[did] = cname

    highlight_genes = {
        "WRN",
        "RPL22L1",
        "RECQL",
        "BLM",
        "RECQL4",
        "RECQL5",
        "TP53",
        "MDM2",
        "BRAF",
        "KRAS",
        "PIK3CA",
        "POLE",
        "MLH1",
        "MSH2",
        "MSH6",
        "PMS2",
        "ATR",
        "ATM",
        "CHEK1",
        "CHEK2",
        "PARP1",
        "BRCA1",
        "BRCA2",
        "EXO1",
        "FEN1",
        "RAD51",
        "WEE1",
        "CTNNB1",
        "ERBB2",
        "MYC",
        "POLR2D",
    }

    with (SLICES_DIR / "achilles_18Q4_gene_effect.csv").open() as f:
        reader = csv.reader(f)
        header = next(reader)
        col_symbols = [c.split(" (")[0].strip() for c in header[1:]]

        # Keep every 220th background gene + all highlight genes so we scan in ~1.2s (stated in the plot subtitle)
        keep_indices: list[tuple[int, str]] = []
        for idx, sym in enumerate(col_symbols):
            if sym in highlight_genes or idx % 220 == 0:
                keep_indices.append((idx + 1, sym))

        msi_vals: dict[str, list[float]] = {sym: [] for _, sym in keep_indices}
        mss_vals: dict[str, list[float]] = {sym: [] for _, sym in keep_indices}

        for row in reader:
            if not row:
                continue
            ccle = depmap_to_ccle.get(row[0].strip())
            if not ccle or ccle not in supp_by_ccle:
                continue
            msi_status = supp_by_ccle[ccle].get("CCLE_MSI", "").strip()
            if msi_status not in {"MSI", "MSS"}:
                continue
            bucket = msi_vals if msi_status == "MSI" else mss_vals
            for col_i, sym in keep_indices:
                if col_i < len(row):
                    v = safe_float(row[col_i])
                    if v is not None:
                        bucket[sym].append(v)

    volcano: list[dict] = []
    # One statistic for every gene. The paper's limma Q for WRN (F5: 4.81e-24) goes in WRN's tooltip only.
    for _, sym in keep_indices:
        a, b = msi_vals[sym], mss_vals[sym]
        if len(a) < 5 or len(b) < 20:
            continue
        delta = round(mean(a) - mean(b), 4)
        neg_log = welch_neg_log10_p(a, b)
        volcano.append(
            {
                "gene": sym,
                "delta": delta,
                "negLogP": neg_log,
                "qLabel": f"-log10(P) = {neg_log:.1f}" + ("; limma moderated-t Q = 4.81e-24, rank 1 genome-wide" if sym == "WRN" else ""),
                "n_msi": len(a),
                "n_mss": len(b),
                "highlight": sym in {"WRN", "RPL22L1", "BLM", "RECQL", "RECQL4", "RECQL5", "TP53"},
                "is_wrn": sym == "WRN",
            }
        )
    volcano.sort(key=lambda x: (not x["is_wrn"], -x["negLogP"]))

    recq_order = ["WRN", "RECQL", "BLM", "RECQL4", "RECQL5"]
    recq_summary: list[dict] = []
    for sym in recq_order:
        a, b = msi_vals.get(sym, []), mss_vals.get(sym, [])
        if not a or not b:
            continue
        recq_summary.append(
            {
                "gene": sym,
                "msi": {
                    "n": len(a),
                    "min": round(min(a), 3),
                    "q25": round(quantile(a, 0.25), 3),
                    "median": round(median(a), 3),
                    "mean": round(mean(a), 3),
                    "q75": round(quantile(a, 0.75), 3),
                    "max": round(max(a), 3),
                    "sample_points": [round(v, 3) for v in sorted(a)],
                },
                "mss": {
                    "n": len(b),
                    "min": round(min(b), 3),
                    "q25": round(quantile(b, 0.25), 3),
                    "median": round(median(b), 3),
                    "mean": round(mean(b), 3),
                    "q75": round(quantile(b, 0.75), 3),
                    "max": round(max(b), 3),
                },
            }
        )
    return volcano, recq_summary


def load_drive_volcano(supp_by_ccle: dict[str, dict]) -> list[dict]:
    """Compute real MSI-vs-MSS DEMETER2 deltas from `drive_D2_DRIVE_gene_dep_scores.csv`."""
    highlight_genes = {
        "WRN",
        "RPL22L1",
        "RECQL",
        "BLM",
        "RECQL4",
        "RECQL5",
        "TP53",
        "MDM2",
        "BRAF",
        "KRAS",
        "PIK3CA",
        "POLE",
        "MLH1",
        "MSH2",
        "PARP1",
        "ATR",
        "ATM",
    }
    volcano: list[dict] = []
    with (SLICES_DIR / "drive_D2_DRIVE_gene_dep_scores.csv").open() as f:
        reader = csv.reader(f)
        header = [c.strip().strip('"') for c in next(reader)]
        msi_cols: list[int] = []
        mss_cols: list[int] = []
        for idx, ccle in enumerate(header[1:], start=1):
            if ccle in supp_by_ccle:
                st = supp_by_ccle[ccle].get("CCLE_MSI", "").strip()
                if st == "MSI":
                    msi_cols.append(idx)
                elif st == "MSS":
                    mss_cols.append(idx)

        for row_idx, row in enumerate(reader):
            if not row:
                continue
            sym = row[0].strip().strip('"').split(" (")[0].strip()
            if sym not in highlight_genes and row_idx % 110 != 0:
                continue
            a = [v for i in msi_cols if i < len(row) and (v := safe_float(row[i])) is not None]
            b = [v for i in mss_cols if i < len(row) and (v := safe_float(row[i])) is not None]
            if len(a) < 5 or len(b) < 20:
                continue
            delta = round(mean(a) - mean(b), 4)
            neg_log = welch_neg_log10_p(a, b)
            volcano.append(
                {
                    "gene": sym,
                    "delta": delta,
                    "negLogP": neg_log,
                    "qLabel": f"-log10(P) = {neg_log:.1f}" + ("; limma moderated-t Q = 1.46e-45, rank 1 genome-wide" if sym == "WRN" else ""),
                    "n_msi": len(a),
                    "n_mss": len(b),
                    "highlight": sym in {"WRN", "RPL22L1", "BLM", "RECQL", "RECQL4", "RECQL5", "TP53"},
                    "is_wrn": sym == "WRN",
                }
            )
    volcano.sort(key=lambda x: (not x["is_wrn"], -x["negLogP"]))
    return volcano


def parse_samplesets(esl_text: str) -> dict[str, dict]:
    """Parse all 21 `stats:SampleSetResource` definitions from `03-phase1-recompute-plans.esl`."""
    out: dict[str, dict] = {}
    block_re = re.compile(
        r"^resource\s+(wrn:[A-Za-z0-9_]+_sampleset)\s*:\s*stats:SampleSetResource\s*\{(.*?)\n\}",
        re.M | re.S,
    )
    for m in block_re.finditer(esl_text):
        curie = m.group(1)
        body = m.group(2)

        def gs(prop: str) -> str:
            pm = re.search(rf'{re.escape(prop)}\s*=\s*"((?:\\.|[^"])*)"', body)
            return pm.group(1) if pm else ""

        ctor_m = re.search(r"stats:sample_set_value\s*=\s*stats:(\w+)\((.*)\)\s*;", body, re.S)
        ctor = ctor_m.group(1) if ctor_m else "Unknown"
        inner = ctor_m.group(2) if ctor_m else ""
        arrays = [
            [float(x) for x in re.findall(r"-?\d+(?:\.\d+)?", arr)]
            for arr in re.findall(r"\[([^\]]*)\]", inner)
        ]
        entry: dict = {
            "curie": curie,
            "iri": f"urn:eigenius:pub:wrn:{curie.split(':', 1)[1]}",
            "kind": ctor,
            "slice": gs("bench:extracted_from_slice"),
            "sha256": gs("bench:extracted_from_sha256"),
            "columns": gs("bench:extraction_columns"),
            "filter": gs("bench:extraction_filter"),
            "recipe": gs("bench:extraction_recipe"),
        }
        if ctor == "Paired" and arrays:
            flat = arrays[0]
            entry["pairs"] = [
                {"x": round(flat[i], 3), "y": round(flat[i + 1], 4)}
                for i in range(0, len(flat) - 1, 2)
            ]
            entry["n_total"] = len(entry["pairs"])
        elif len(arrays) >= 2:
            entry["group_a"] = [round(v, 5) for v in arrays[0]]
            entry["group_b"] = [round(v, 5) for v in arrays[1]]
            if len(arrays) >= 4:
                entry["sizes_a"] = [int(v) for v in arrays[2]]
                entry["sizes_b"] = [int(v) for v in arrays[3]]
            entry["n_a"] = len(entry["group_a"])
            entry["n_b"] = len(entry["group_b"])
            entry["mean_a"] = round(mean(entry["group_a"]), 4)
            entry["mean_b"] = round(mean(entry["group_b"]), 4)
        out[curie] = entry
    return out


def parse_xenograft_and_km12_tables(esl_text: str) -> tuple[list[dict], list[dict]]:
    """Extract Fig 2d mouse tumor curves & ED Fig 3b KM12 guide table from `wrn-program-inputs.esl`."""
    days = [float(x) for x in re.findall(r"-?\d+(?:\.\d+)?", re.search(r"wrn:vivo_day\s*=\s*\[([^\]]+)\]", esl_text).group(1))]
    dox = re.findall(r'"([^"]+)"', re.search(r"wrn:vivo_dox\s*=\s*\[([^\]]+)\]", esl_text).group(1))
    mice = re.findall(r'"([^"]+)"', re.search(r"wrn:vivo_mouse\s*=\s*\[([^\]]+)\]", esl_text).group(1))
    vols = [float(x) for x in re.findall(r"-?\d+(?:\.\d+)?", re.search(r"wrn:vivo_volume\s*=\s*\[([^\]]+)\]", esl_text).group(1))]

    by_mouse: dict[str, dict] = {}
    for d, dx, ms, vl in zip(days, dox, mice, vols):
        rec = by_mouse.setdefault(
            ms,
            {"mouse": ms, "dox": dx == "Y", "arm": "shWRN1 + Dox" if dx == "Y" else "shWRN1 - Dox", "points": []},
        )
        rec["points"].append({"day": int(d), "volume": round(vl, 1)})

    guides = re.findall(r'"([^"]+)"', re.search(r"wrn:viab_guide\s*=\s*\[([^\]]+)\]", esl_text).group(1))
    vvals = [float(x) for x in re.findall(r"-?\d+(?:\.\d+)?", re.search(r"wrn:viab_value\s*=\s*\[([^\]]+)\]", esl_text).group(1))]
    by_guide: dict[str, list[float]] = {}
    for g, v in zip(guides, vvals):
        by_guide.setdefault(g, []).append(round(v, 4))
    km12_guides = [
        {
            "guide": g,
            "is_wrn": g.startswith("sgWRN"),
            "mean": round(mean(vs), 4),
            "replicates": vs,
        }
        for g, vs in by_guide.items()
    ]
    return list(by_mouse.values()), km12_guides


def summarize_per_cell_csv(filename: str) -> dict:
    """Summarize per-cell immunofluorescence CSV by `(readout, cell_line, condition)`."""
    buckets: dict[tuple[str, str, str], list[float]] = {}
    total_cells = 0
    with (SLICES_DIR / filename).open() as f:
        reader = csv.DictReader(f)
        for row in reader:
            v = safe_float(row.get("value"))
            if v is None:
                continue
            total_cells += 1
            key = (row["readout"], row["cell_line"], row["condition"])
            buckets.setdefault(key, []).append(v)

    groups = []
    for (readout, line, cond), vals in sorted(buckets.items()):
        groups.append(
            {
                "readout": readout,
                "cell_line": line,
                "condition": cond,
                "n_cells": len(vals),
                "mean": round(mean(vals), 3),
                "median": round(median(vals), 3),
                "q25": round(quantile(vals, 0.25), 3),
                "q75": round(quantile(vals, 0.75), 3),
            }
        )
    return {"total_cells": total_cells, "groups": groups}


# ── Recomputation findings (re-derived 2026-12-09; ../docs/07-prose-encoding-and-reader-review.md §5) ──
# `status` is one of: paper_error (the published text is wrong), question (the numbers reproduce, the
# analysis or wording is open to question), reproduces (no discrepancy). Every number below is printed
# by ../recompute/run.sh.

DISCREPANCIES: list[dict] = [
    {
        "id": "F1",
        "code": "F1 · ED Fig. 2c Sample Size & P",
        "title": "All-MSI correlation: paper reports n = 54, P < 2.2e-16; the data give n = 51, exact P = 1.7e-9",
        "severity": "Paper error · conclusion unchanged",
        "status": "paper_error",
        "primary_unit": "wdoc:u0049",
        "related_units": ["wdoc:u0049", "wdoc:u0058", "wdoc:u0018"],
        "thread_id": "refine_recomputed",
        "published_prose": "Main text (Extended Data Fig. 2c): WRN dependency correlated with microsatellite deletions within all MSI cell lines, Spearman's rho = -0.74, n = 54, P < 2.2e-16.",
        "recomputed_grounding": "Supplementary Table 1 has 51 MSI lines with a WRN dependency score; the main text itself counts 51 (37 from MSI-predominant lineages + 14 others). rho = -0.741 reproduces. R's cor.test returns P = 0 because its AS 89 Edgeworth series turns negative beyond rho = -0.735; the exact permutation P is 1.7e-9 (importance sampling). The 54 equals the ED Fig. 2b count of MSI lines from MSI-predominant lineages, which includes 17 unscreened lines. ED Fig. 2b also gives MSS n = 541 (screened lines) while the deposited plot code applies no screening filter (1,218 MSS lines), and names a signed-rank test where the code runs the rank-sum test.",
        "sampleset_curie": "wrn:wrn_corr_sampleset",
        "finding_anchor": "experiments/publications/wrn-helicase/docs/07-prose-encoding-and-reader-review.md#5-corrections-to-the-recompute-findings-docs03-recompute-findingsmd-and-the-readers-discrepancy-lens",
    },
    {
        "id": "F4",
        "code": "F4 · ED Fig. 3b Error Term",
        "title": "Competition assay: the ANOVA tests WRN against well-to-well, not guide-to-guide, variation",
        "severity": "Statistics question · all P values reproduce",
        "status": "question",
        "primary_unit": "wdoc:u0065",
        "related_units": ["wdoc:u0065", "wdoc:u0073", "wdoc:u0075", "wdoc:u0455"],
        "thread_id": "val_recomputed",
        "published_prose": "ED Fig. 3b: two-way ANOVA between sgWRNs and negative controls at day 10, P = 0.37 (ES2), 1.2e-7 (OVK18), 0.23 (SW620), 2.7e-19 (KM12); n = 6 biological replicates. Methods: transduction in sextuplicate; experiment performed thrice.",
        "recomputed_grounding": "All four P values reproduce from MOESM6 with the authors' model lm(value ~ is_WRN + guide). With the five guides as fixed effects, the error term is the variation among the six wells within a guide (25 df). Testing WRN against the variation between guides (guide as a random effect, F(1, 3)) gives P = 5.0e-4 for KM12 and 0.011 for OVK18 (ES2 0.54, SW620 0.45). The chain's likelihood-ratio test with guide as a random effect (KM12 P = 2.15e-6) uses a chi-squared reference that overstates the evidence with five guides. The KM12 effect holds under every model.",
        "sampleset_curie": "wrn:viab_KM12_sampleset",
        "finding_anchor": "experiments/publications/wrn-helicase/docs/07-prose-encoding-and-reader-review.md#5-corrections-to-the-recompute-findings-docs03-recompute-findingsmd-and-the-readers-discrepancy-lens",
    },
    {
        "id": "F7",
        "code": "F7 · ED Fig. 5 Reproduces",
        "title": "p21 and phospho-p53 immunofluorescence: every legend value reproduces",
        "severity": "Reproduces · no discrepancy",
        "status": "reproduces",
        "primary_unit": "wdoc:u0140",
        "related_units": ["wdoc:u0140", "wdoc:u0160", "wdoc:u0163"],
        "thread_id": "p53_activation_and_gsea",
        "published_prose": "ED Fig. 5b/d/f: mean log fold-change of nuclear phospho-p53(S15) 0.059 (OVK18), -0.037 (ES2); p21 0.13 (SW48), -0.016 (SW620), -0.032 (KM12), 0.157 (OVK18), -0.010 (ES2). The legend states 'KM12 is a p53-impaired MSI cell line'.",
        "recomputed_grounding": "Per-cell log10 intensity from MOESM8 reproduces all seven fold-changes and every per-guide cell count in panels b, d and f. An earlier version of this lens reported KM12's p21 value of -0.074 as a finding the paper missed; -0.074 is the legend's -0.032 in natural log, and the legend already identifies KM12 as p53-impaired.",
        "sampleset_curie": None,
        "finding_anchor": "experiments/publications/wrn-helicase/docs/07-prose-encoding-and-reader-review.md#5-corrections-to-the-recompute-findings-docs03-recompute-findingsmd-and-the-readers-discrepancy-lens",
    },
    {
        "id": "F14b",
        "code": "F14b · ED Fig. 6 Pan-Nuclear gamma-H2AX",
        "title": "gamma-H2AX in KM12 and SW48 rises as pan-nuclear staining, not as more discrete foci",
        "severity": "Wording question · data match the Methods",
        "status": "question",
        "primary_unit": "wdoc:u0203",
        "related_units": ["wdoc:u0203", "wdoc:u0209", "wdoc:u0409"],
        "thread_id": "dsb_gh2ax_recomputed",
        "published_prose": "Main text: WRN silencing in MSI but not MSS cells 'substantially increased \u0263H2AX and 53BP1 foci' (Extended Data Figs. 6a-h). Methods: cells with mean signal intensity of 12000 or higher (for \u0263H2AX) are scored as pan-nuclear.",
        "recomputed_grounding": "MOESM9 marks pan-nuclear cells exactly at the 12,000 threshold. Pan-nuclear cells rise from 12.6% to 52.0% / 48.1% in KM12 and from 0.7% to 33.5% / 13.5% in SW48, while discrete foci per non-pan-nuclear cell do not rise (KM12 3.93 -> 3.07 / 3.43; SW48 2.89 -> 2.85 / 2.72). Discrete gamma-H2AX foci rise in OVK18 (1.63 -> 2.53 / 2.30), and Apple-53BP1 foci rise in KM12 (2.68 -> 5.09 / 4.95) and OVK18 (1.67 -> 3.46 / 3.14). The ED Fig. 6c legend gives 6,429 ES2 sgCh2-2 cells; MOESM9 counts 6,426. An earlier version of this lens reported a sign inversion; that came from our own reanalysis dropping pan-nuclear cells.",
        "sampleset_curie": None,
        "finding_anchor": "experiments/publications/wrn-helicase/docs/07-prose-encoding-and-reader-review.md#5-corrections-to-the-recompute-findings-docs03-recompute-findingsmd-and-the-readers-discrepancy-lens",
    },
    {
        "id": "F3",
        "code": "F3 · ED Fig. 10 Legend",
        "title": "ED Fig. 10 legend: panel letters repeat 'c', and the shWRN-only test subset is unstated",
        "severity": "Paper error · all P values reproduce",
        "status": "paper_error",
        "primary_unit": "wdoc:u0259",
        "related_units": ["wdoc:u0259", "wdoc:u0274", "wdoc:u0275"],
        "thread_id": "mmr_restoration_recomputed",
        "published_prose": "ED Fig. 10 legend: a, b, c (viability; two-way ANOVA P = 5.7e-20, 3.3e-12, 1.6e-16), c (immunoblot), d (clonogenic assay), e (staining intensity; P = 3.6e-6, 8.5e-8, 2.8e-8); 'For b-f, representative data from one experiment are shown.'",
        "recomputed_grounding": "All six P values reproduce from MOESM12 with lm(value ~ CL + guide) on shWRN1 and shWRN2 values normalized to shRFP; with all five shRNAs the viability contrasts give 7.2e-5, 3.5e-4 and 2.6e-8. The figure, main text and Methods letter the panels a-f (viability c, staining f), so the legend's second c, d and e should read d, e and f. The figure's brackets show the shWRN subset; the legend does not state it. MOESM12 labels the third shRNA 'shRPL6' where the paper says shRPS6, and the Nature legend of ED Fig. 10a says Student's t-test where the code runs Welch's, which gives the published values. An earlier version of this lens called sheet 'ED Fig 10f' corrupted; our parser had dropped the exponents.",
        "sampleset_curie": "wrn:mmr_rescue_sampleset",
        "finding_anchor": "experiments/publications/wrn-helicase/docs/07-prose-encoding-and-reader-review.md#5-corrections-to-the-recompute-findings-docs03-recompute-findingsmd-and-the-readers-discrepancy-lens",
    },
]


# ── 28-Node Hierarchical Argument Graph with Multi-Lane Counterfactuals ──────

STAGE_DEFS: list[dict] = [
    {"id": "stage1", "order": 1, "title": "Stage 1 · Computational Discovery", "subtitle": "CRISPR & RNAi screens, MSI biomarker & mutator load"},
    {"id": "stage2", "order": 2, "title": "Stage 2 · Validation & Catalytic Domain", "subtitle": "Multi-assay viability, sgWRN-EIJ rescue & helicase requirement"},
    {"id": "stage3", "order": 3, "title": "Stage 3 · In Vivo & Patient Organoid", "subtitle": "KM12 shWRN1 xenografts, C911 seed control & CRC organoid"},
    {"id": "stage4", "order": 4, "title": "Stage 4 · Lethal Mechanism", "subtitle": "Cell-cycle arrest, apoptosis, p53 DDR, diffuse DSBs & non-telomeric FISH"},
    {"id": "stage5", "order": 5, "title": "Stage 5 · Causal Specificity", "subtitle": "Paralog/POLE exclusion & HCT116 Ch3+5 MMR restoration"},
    {"id": "stage6", "order": 6, "title": "Stage 6 · Therapeutic Synthesis", "subtitle": "6-premise modus ponens & D103 compression gate"},
]

NODE_SPECS: dict[str, dict] = {
    "lit_synthetic_lethality": {
        "code": "L-SL",
        "title": "Synthetic Lethality Literature Warrant [1]",
        "stage": "stage1",
        "plot_id": None,
        "metrics": [
            {"label": "SL Precedent", "value": "Ref [1] (Hartwell 1997)"},
            {"label": "Imported Claim", "value": "SyntheticLethalityExploitable"},
            {"label": "CiTO Role", "value": "Literature Warrant"},
        ],
        "lanes": [
            {
                "id": "lane_lit_sl",
                "label": "Lane 1 · CiTO Background Literature Warrant ([1])",
                "warrants": [
                    {
                        "id": "w_lit_sl",
                        "label": "wrnlit:lit_synthetic_lethality",
                        "desc": "Hartwell et al. 1997 [1]: synthetic lethality is exploitable for anticancer therapy",
                    }
                ],
                "requires": [],
            }
        ],
    },
    "h1_msi_vulnerability": {
        "code": "H1-MSI",
        "title": "Declared MSI Vulnerability Hypothesis (H1)",
        "stage": "stage1",
        "plot_id": None,
        "metrics": [
            {"label": "Target Context", "value": "dMMR / MSI Cancers"},
            {"label": "Hypothesis", "value": "wrn:h1 (Declared)"},
            {"label": "Proposition", "value": "SelectivelyEssential"},
        ],
        "lanes": [
            {
                "id": "lane_h1",
                "label": "Lane 1 · Declared Study Hypothesis (wrn:h1)",
                "warrants": [
                    {
                        "id": "w_h1",
                        "label": "wrn:h1",
                        "desc": "Declared study hypothesis: dMMR/MSI creates a selective synthetic-lethal genetic dependency",
                    },
                ],
                "requires": ["lit_synthetic_lethality"],
            }
        ],
    },
    "msi_classification_and_omics": {
        "code": "OBS-MSI",
        "title": "Pinned Supplementary Table 1 Cohort",
        "stage": "stage1",
        "plot_id": "ngs_msi_scatter",
        "metrics": [
            {"label": "Screened MSI", "value": "51 unique"},
            {"label": "Screened MSS", "value": "541 unique"},
            {"label": "Supp Table 1", "value": "1,415 lines"},
        ],
        "lanes": [
            {
                "id": "lane_obs_msi",
                "label": "Lane 1 · Pinned Supplementary Table 1 MSI & MMR Annotations",
                "warrants": [{"id": "w_ds_supp1", "label": "wrn:ds_supp1", "desc": "Pinned Supplementary Table 1 cell-line MSI, MMR-loss, and dependency table (sha256:eebd4602...)"}],
                "requires": [],
            }
        ],
    },
    "dd_achilles": {
        "code": "D-ACH",
        "title": "Achilles CRISPR Screen (#1 WRN)",
        "stage": "stage1",
        "plot_id": "volcano_achilles",
        "metrics": [
            {"label": "limma Q-val", "value": "4.81e-24"},
            {"label": "Rank", "value": "#1 WRN"},
            {"label": "Cell Lines", "value": "517 (CRISPR)"},
        ],
        "lanes": [
            {
                "id": "lane_dd_ach",
                "label": "Lane 1 · Wrapped-R limma Moderated-t (Project Achilles 18Q4)",
                "warrants": [
                    {"id": "w_dd_achilles", "label": "wrn:dd_achilles_limma_yields_result", "desc": "limma::eBayes over pinned 179 MB CERES matrix (WRN #1, Q = 4.81e-24)"},
                ],
                "requires": ["msi_classification_and_omics"],
            }
        ],
    },
    "dd_drive": {
        "code": "D-DRV",
        "title": "Project DRIVE RNAi Screen (#1 WRN)",
        "stage": "stage1",
        "plot_id": "volcano_drive",
        "metrics": [
            {"label": "limma Q-val", "value": "1.46e-45"},
            {"label": "Rank", "value": "#1 WRN"},
            {"label": "Cell Lines", "value": "398 (RNAi)"},
        ],
        "lanes": [
            {
                "id": "lane_dd_drv",
                "label": "Lane 1 · Wrapped-R limma Moderated-t (Project DRIVE DEMETER2)",
                "warrants": [
                    {"id": "w_dd_drive", "label": "wrn:dd_drive_limma_yields_result", "desc": "limma::eBayes over pinned 56 MB DEMETER2 matrix (WRN #1, Q = 1.46e-45)"},
                ],
                "requires": ["msi_classification_and_omics"],
            }
        ],
    },
    "dd_gdsc_pcr": {
        "code": "D-GDSC",
        "title": "Two-Screen GDSC PCR-MSI limma (#1 WRN)",
        "stage": "stage1",
        "plot_id": "volcano_achilles",
        "metrics": [
            {"label": "Achilles PCR Q", "value": "4.66e-20 (#1, 19 vs 292)"},
            {"label": "DRIVE PCR Q", "value": "3.66e-28 (#1, 23 vs 253)"},
            {"label": "Caption Note", "value": "292/253 vs 291/252"},
        ],
        "lanes": [
            {
                "id": "lane_dd_gdsc",
                "label": "Lane 1 · Wrapped-R limma Moderated-t Under GDSC Multiplex-PCR MSI (ED Fig 1b)",
                "warrants": [
                    {"id": "w_dd_gdsc_ach", "label": "wrn:dd_gdsc_limma_yields_result", "desc": "Achilles CERES limma moderated-t on GDSC PCR MSI-H vs MSS/MSI-L (WRN #1, Q = 4.66e-20)"},
                    {"id": "w_dd_gdsc_drv", "label": "wrn:dd_gdsc_drive_limma_yields_result", "desc": "DRIVE DEMETER2 limma moderated-t on GDSC PCR MSI-H vs MSS/MSI-L (WRN #1, Q = 3.66e-28)"},
                    {"id": "w_bridge_dd_gdsc", "label": "wrn:bridge_dd_gdsc_two_screen", "desc": "Two-screen PCR-MSI top-dependency concordance -> TopDifferentialDependency(WRN, GDSC_PCR_two_screen)"},
                ],
                "requires": ["msi_classification_and_omics"],
            }
        ],
    },
    "pcr_msi_recomputed": {
        "code": "D-PCR",
        "title": "GDSC PCR-MSI Two-Screen Wilcoxons",
        "stage": "stage1",
        "plot_id": "wrn_dep_msi_mss",
        "metrics": [
            {"label": "Achilles PCR P", "value": "4.7e-8 (19 vs 292)"},
            {"label": "DRIVE PCR P", "value": "7.0e-6 (23 vs 253)"},
            {"label": "Engine", "value": "In-Kernel RankBased"},
        ],
        "lanes": [
            {
                "id": "lane_pcr_wilcox",
                "label": "Lane 1 · In-Kernel RankBased SAPs on GDSC PCR MSI-H vs MSS/MSI-L (ED Fig 1b)",
                "warrants": [
                    {"id": "w_pcr_msi_plans", "label": "wrn:pcr_msi_achilles_plan + drive_plan", "desc": "Kernel Wilcoxon SAPs on GDSC PCR MSI-H vs MSS/MSI-L in Achilles and DRIVE"},
                    {"id": "w_bridge_pcr_sel", "label": "wrn:bridge_pcr_msi_selective", "desc": "Two-screen PCR MSI Wilcoxon concordance -> SelectivelyEssential(WRN, MSI_PCR)"},
                ],
                "requires": ["msi_classification_and_omics"],
            }
        ],
    },
    "wrn_selective_recomputed": {
        "code": "C-WRN",
        "title": "WRN Selectively Essential in MSI",
        "stage": "stage1",
        "plot_id": "wrn_dep_msi_mss",
        "metrics": [
            {"label": "MSI Cohort", "value": "n = 37 (mean -0.92)"},
            {"label": "MSS Cohort", "value": "n = 91 (mean -0.07)"},
            {"label": "Wilcoxon P", "value": "8.9e-15 (ED Fig 2a)"},
        ],
        "lanes": [
            {
                "id": "lane_cwrn_screens",
                "label": "Lane 1 · Orthogonal Two-Screen Replication (05-phase1-discovery)",
                "warrants": [{"id": "w_discovery_rule", "label": "wrn:discovery_rule", "desc": "Top differential hit in independent CRISPR + RNAi screens -> SelectivelyEssential"}],
                "requires": ["dd_achilles", "dd_drive"],
            },
            {
                "id": "lane_cwrn_wilcoxon",
                "label": "Lane 2 · In-Kernel NGS MSI Wilcoxon Rank-Sum SAP (ED Fig 2a)",
                "warrants": [
                    {"id": "w_wrn_dep_plan", "label": "wrn:wrn_dep_plan", "desc": "Kernel RankBased SAP over wrn_dep_sampleset (37 MSI vs 91 MSS)"},
                    {"id": "w_bridge_msi_sel", "label": "wrn:bridge_msi_selective", "desc": "Domain bridge: mean(MSI) < mean(MSS) -> SelectivelyEssential(WRN, MSI)"},
                ],
                "requires": ["msi_classification_and_omics"],
            },
            {
                "id": "lane_cwrn_pcr",
                "label": "Lane 3 · GDSC Multiplex-PCR MSI Replication (ED Fig 1b)",
                "warrants": [
                    {"id": "w_cwrn_pcr_gate", "label": "wrn:concl_dd_gdsc_two_screen + concl_pcr_msi_recomputed", "desc": "Orthogonal PCR-based MSI phenotyping confirms WRN #1 and selective essentiality"},
                ],
                "requires": ["dd_gdsc_pcr", "pcr_msi_recomputed"],
            },
        ],
    },
    "recq_recomputed": {
        "code": "D-RECQ",
        "title": "Only MSI-Selective RecQ Helicase",
        "stage": "stage1",
        "plot_id": "recq_paralog_box",
        "metrics": [
            {"label": "WRN (MSI/MSS)", "value": "32 vs 413"},
            {"label": "Other RecQs", "value": "BLM, RECQL, 4, 5"},
            {"label": "Selectivity", "value": "WRN unique"},
        ],
        "lanes": [
            {
                "id": "lane_recq",
                "label": "Lane 1 · Kernel RecQ Wilcoxon + Uniqueness Rule",
                "warrants": [
                    {"id": "w_recq_plan", "label": "wrn:wrn_recq_plan", "desc": "Kernel Wilcoxon SAP on Achilles RecQ family (32 MSI vs 413 MSS)"},
                    {"id": "w_recq_rule", "label": "wrn:recq_uniqueness_rule", "desc": "Non-selectivity of BLM, RECQL, RECQL4, RECQL5"},
                ],
                "requires": ["msi_classification_and_omics"],
            }
        ],
    },
    "biomarker_recomputed": {
        "code": "D-BIOM",
        "title": "MSI Strong Biomarker (PPV & Sens.)",
        "stage": "stage1",
        "plot_id": "wrn_dep_msi_mss",
        "metrics": [
            {"label": "PPV (Lineage)", "value": "0.73 (27/37)"},
            {"label": "Sensitivity", "value": "1.00 (27/27)"},
            {"label": "Threshold", "value": "dep <= -0.5"},
        ],
        "lanes": [
            {
                "id": "lane_biomarker",
                "label": "Lane 1 · Kernel ClassificationAnalysisPlan (ED Fig 1d-e)",
                "warrants": [
                    {"id": "w_biom_plan", "label": "wrn:biomarker_plan", "desc": "In-kernel classifier over wrn_dep_sampleset (PPV >= 0.70, Sens >= 0.90)"},
                    {"id": "w_bridge_biom", "label": "wrn:bridge_biomarker", "desc": "PPV >= 0.70 & sensitivity >= 0.90 -> StrongBiomarker(MSI, WRN_dependency)"},
                ],
                "requires": ["wrn_selective_recomputed"],
            }
        ],
    },
    "biomarker_lineage_recomputed": {
        "code": "D-BLIN",
        "title": "Lineage Scope Improves MSI Biomarker PPV",
        "stage": "stage1",
        "plot_id": "wrn_dep_msi_mss",
        "metrics": [
            {"label": "Predominant PPV", "value": "0.73 (27/37)"},
            {"label": "Rare MSI PPV", "value": "0.14 (2/14)"},
            {"label": "Wilcoxon P", "value": "1.8e-4"},
        ],
        "lanes": [
            {
                "id": "lane_biomarker_lineage",
                "label": "Lane 1 · Kernel Lineage-Delineation Precision Wilcoxon (ED Fig 1d-e)",
                "warrants": [
                    {"id": "w_biom_lineage_plan", "label": "wrn:biomarker_lineage_precision_plan", "desc": "Kernel Wilcoxon SAP comparing WRN-dependent rate in rare-lineage (2/14) vs predominant-lineage (27/37) MSI"},
                    {"id": "w_bridge_biom_lin", "label": "wrn:bridge_biomarker_lineage", "desc": "PPV, sensitivity & lineage contrast -> LineageDelineationImprovesBiomarker"},
                ],
                "requires": ["biomarker_recomputed"],
            }
        ],
    },
    "lineage_mutator_recomputed": {
        "code": "D-LIN",
        "title": "Predominant Lineages: Higher MS Indel Load",
        "stage": "stage1",
        "plot_id": "spearman_mutator_scatter",
        "metrics": [
            {"label": "Indel Wilcoxon P", "value": "1.7e-9 (54 vs 45)"},
            {"label": "Common MSI", "value": "n = 54 lines"},
            {"label": "Rare MSI", "value": "n = 45 (0.56x indels)"},
        ],
        "lanes": [
            {
                "id": "lane_lineage",
                "label": "Lane 1 · Kernel Wilcoxon on MS Deletions Across MSI Lineages (ED Fig 2b)",
                "warrants": [
                    {"id": "w_mutload_plan", "label": "wrn:mutator_load_plan", "desc": "Wilcoxon SAP comparing common vs rare MSI lineage deletion counts (P = 1.7e-9)"},
                    {"id": "w_bridge_lin_mut", "label": "wrn:bridge_lineage_mutator", "desc": "Higher MS deletions -> ElevatedMutatorLoadInCommonLineages"},
                ],
                "requires": ["msi_classification_and_omics"],
            }
        ],
    },
    "lineage_dep_recomputed": {
        "code": "D-LDEP",
        "title": "Predominant Lineages: Stronger WRN Dep.",
        "stage": "stage1",
        "plot_id": "spearman_mutator_scatter",
        "metrics": [
            {"label": "Predominant MSI", "value": "n = 37 (mean -0.92)"},
            {"label": "Rare-Lineage MSI", "value": "n = 14 (mean -0.21)"},
            {"label": "Wilcoxon P", "value": "1.13e-5"},
        ],
        "lanes": [
            {
                "id": "lane_lineage_dep",
                "label": "Lane 1 · Kernel Wilcoxon on Predominant vs Rare-Lineage MSI WRN Dependency (ED Fig 2c)",
                "warrants": [
                    {"id": "w_lindep_plan", "label": "wrn:lineage_wrn_dep_plan", "desc": "Wilcoxon SAP comparing predominant-lineage (n = 37) vs rare-lineage (n = 14) MSI WRN dependency (P = 1.13e-5)"},
                    {"id": "w_bridge_lin_dep", "label": "wrn:bridge_lineage_wrn_dep", "desc": "Stronger WRN depletion -> ElevatedDependenceInCommonLineages"},
                ],
                "requires": ["lineage_mutator_recomputed"],
            }
        ],
    },
    "refine_recomputed": {
        "code": "D-REFINE",
        "title": "All-MSI WRN Dep. Tracks MS Deletions",
        "stage": "stage1",
        "plot_id": "spearman_mutator_scatter",
        "discrepancy_id": "F1",
        "metrics": [
            {"label": "Spearman rho", "value": "-0.741 (n = 51)"},
            {"label": "Exact Perm. P", "value": "1.7e-9"},
            {"label": "Audit Flag", "value": "F1 (n=54 in paper)"},
        ],
        "lanes": [
            {
                "id": "lane_refine",
                "label": "Lane 1 · Kernel Spearman Rank Correlation Across All Screened MSI Lines (ED Fig 2c)",
                "warrants": [
                    {"id": "w_corr_plan", "label": "wrn:wrn_corr_plan", "desc": "Kernel Spearman SAP over 51 paired (ms_deletions, avg_WRN_dep) MSI lines (rho = -0.741)"},
                    {"id": "w_bridge_mut", "label": "wrn:bridge_mutator_load", "desc": "rho < 0 -> DependencyCorrelatesWithMutatorLoad(WRN, MSI)"},
                ],
                "requires": ["lineage_mutator_recomputed"],
            }
        ],
    },
    "refine_common_recomputed": {
        "code": "D-REFC",
        "title": "Predominant-MSI Spearman Correlation",
        "stage": "stage1",
        "plot_id": "spearman_mutator_scatter",
        "metrics": [
            {"label": "Spearman rho", "value": "-0.566 (n = 37)"},
            {"label": "Two-sided P", "value": "3.3e-4"},
            {"label": "Cohort", "value": "CRC/Endo/Gast/Ov"},
        ],
        "lanes": [
            {
                "id": "lane_refine_common",
                "label": "Lane 1 · Kernel Spearman Rank Correlation in MSI-Predominant Lineages (ED Fig 2d)",
                "warrants": [
                    {"id": "w_corr_common_plan", "label": "wrn:wrn_corr_common_plan", "desc": "Kernel Spearman SAP restricted to 37 predominant-lineage MSI lines (rho = -0.566, P = 3.3e-4)"},
                    {"id": "w_bridge_mut_common", "label": "wrn:bridge_mutator_load_common", "desc": "rho < 0 -> DependencyCorrelatesWithMutatorLoad(WRN, MSI_common)"},
                ],
                "requires": ["lineage_dep_recomputed"],
            }
        ],
    },
    "val_recomputed": {
        "code": "C-VAL",
        "title": "Wet-Lab Selective Viability Impairment",
        "stage": "stage2",
        "plot_id": "viab_km12_dual_sap",
        "discrepancy_id": "F4",
        "metrics": [
            {"label": "Two-way ANOVA P", "value": "2.74e-19 (KM12)"},
            {"label": "Guide-level F P", "value": "5.0e-4 (KM12)"},
            {"label": "OVK18 P", "value": "1.2e-7 / guide-level 0.011"},
        ],
        "lanes": [
            {
                "id": "lane_val_nested",
                "label": "Lane 1 · Published Two-Way ANOVA, Guide Fixed (ED Fig 3b)",
                "warrants": [
                    {"id": "w_viab_nested", "label": "wrn:viab_KM12_plan + OVK18_plan", "desc": "Kernel two-way ANOVA (is_WRN + guide) over 3 sgWRN + 2 sgCh2 x 6 wells"},
                    {"id": "w_bridge_viab", "label": "wrn:bridge_viability", "desc": "KM12 & OVK18 viability loss -> SelectiveViabilityDependence"},
                ],
                "requires": ["wrn_selective_recomputed"],
            },
            {
                "id": "lane_val_bio_lme4",
                "label": "Lane 2 · lme4 Likelihood-Ratio Test, Guide Random (Finding F4)",
                "warrants": [
                    {"id": "w_viab_bio_lme4", "label": "wrn:viab_KM12_bio_lme4_yields_result", "desc": "lmer(value ~ is_WRN + (1|guide)) LRT on ML fits (P = 2.15e-6); chi-squared overstates the evidence with 5 guides (F(1,3): P = 5.0e-4)"},
                ],
                "requires": ["wrn_selective_recomputed"],
            },
        ],
    },
    "ontarget_rescue_wt": {
        "code": "D-ONTARGET",
        "title": "On-Target Rescue by Wild-Type WRN cDNA",
        "stage": "stage2",
        "plot_id": "cdna_rescue_fig2c",
        "metrics": [
            {"label": "GFP + EIJ", "value": "0.407 rel. viab."},
            {"label": "WT cDNA + EIJ", "value": "0.685 rel. viab."},
            {"label": "t-test P", "value": "2.4e-7 (n = 6)"},
        ],
        "lanes": [
            {
                "id": "lane_ontarget",
                "label": "Lane 1 · Kernel Rescue t-test + sgWRN-EIJ/sgWRN2 Specificity Rule",
                "warrants": [
                    {"id": "w_rescue_wt_plan", "label": "wrn:rescue_wt_plan", "desc": "Two-sample t-test on Fig 2c KM12 sgWRN-EIJ rescue (n = 6)"},
                    {"id": "w_ontarget_rule", "label": "wrn:ontarget_rule", "desc": "EIJ-spared WT cDNA rescues sgWRN-EIJ but not sgWRN2 -> OnTarget"},
                ],
                "requires": ["val_recomputed"],
            }
        ],
    },
    "exo_dispensable_recomputed": {
        "code": "D-EXO",
        "title": "Exonuclease Activity Dispensable (E84A)",
        "stage": "stage2",
        "plot_id": "cdna_rescue_fig2c",
        "metrics": [
            {"label": "GFP + EIJ", "value": "0.407 rel. viab."},
            {"label": "E84A + EIJ", "value": "0.802 rel. viab."},
            {"label": "t-test P", "value": "3.4e-6 (rescues)"},
        ],
        "lanes": [
            {
                "id": "lane_exo",
                "label": "Lane 1 · Kernel E84A Rescue t-test + Swanson 2004 [14]",
                "warrants": [
                    {"id": "w_rescue_e84a_plan", "label": "wrn:rescue_e84a_plan", "desc": "Kernel t-test confirming exonuclease-dead E84A rescues viability"},
                    {"id": "w_lit_sep", "label": "wrnlit:lit_wrn_separable", "desc": "Swanson et al. 2004 [14]: E84A & K577M catalytically separable"},
                    {"id": "w_exo_rule", "label": "wrn:exo_rule", "desc": "Exonuclease-dead rescue -> DispensableActivity(WRN, exonuclease)"},
                ],
                "requires": ["ontarget_rescue_wt"],
            }
        ],
    },
    "helicase_required": {
        "code": "D-HELICASE",
        "title": "Helicase Activity Required (K577M Fails)",
        "stage": "stage2",
        "plot_id": "cdna_rescue_fig2c",
        "metrics": [
            {"label": "GFP + EIJ", "value": "0.407 rel. viab."},
            {"label": "K577M + EIJ", "value": "0.370 (fails)"},
            {"label": "t-test P", "value": "0.13 (n.s. null)"},
        ],
        "lanes": [
            {
                "id": "lane_helicase",
                "label": "Lane 1 · Measured K577M Non-Rescue + Swanson 2004 [14]",
                "warrants": [
                    {"id": "w_fail_k577m", "label": "wrn:va_fail_k577m", "desc": "Helicase-dead K577M fails to rescue KM12 from sgWRN-EIJ (P = 0.13)"},
                    {"id": "w_lit_sep", "label": "wrnlit:lit_wrn_separable", "desc": "Swanson et al. 2004 [14]: E84A & K577M catalytically separable"},
                    {"id": "w_helicase_rule", "label": "wrn:helicase_rule", "desc": "Helicase-dead non-rescue -> RequiresActivity(WRN, helicase)"},
                ],
                "requires": ["ontarget_rescue_wt"],
            }
        ],
    },
    "invivo_xenograft_lme4": {
        "code": "C-VIVO",
        "title": "In Vivo KM12 shWRN1 Xenograft",
        "stage": "stage3",
        "plot_id": "xenograft_fig2d",
        "metrics": [
            {"label": "lme4 Day:Dox P", "value": "0.0485 (73 obs)"},
            {"label": "Day:Dox Slope", "value": "-29.4 mm^3/day"},
            {"label": "Mice", "value": "5 +Dox vs 5 -Dox"},
        ],
        "lanes": [
            {
                "id": "lane_vivo",
                "label": "Lane 1 · Wrapped-R lme4 Random-Slope LRT & Sign Gate (Fig 2d)",
                "warrants": [
                    {"id": "w_vivo_lme4", "label": "wrn:vivo_lme4_yields_result", "desc": "lmer(Volume ~ Day*Dox + (0+Day|Mouse)) LRT P = 0.0485 & slope -29.4 mm^3/day < 0"},
                ],
                "requires": ["val_recomputed"],
            }
        ],
    },
    "invivo_seed_control": {
        "code": "D-C911",
        "title": "In Vivo C911 Seed-Matched Control",
        "stage": "stage3",
        "plot_id": None,
        "metrics": [
            {"label": "Control", "value": "shWRN1-C911"},
            {"label": "Mutated nt", "value": "Positions 9-11"},
            {"label": "Tumor Growth", "value": "Inert (no arrest)"},
        ],
        "lanes": [
            {
                "id": "lane_c911",
                "label": "Lane 1 · Buehler 2012 [16] C911 Seed-Control Deduction",
                "warrants": [
                    {"id": "w_lit_c911", "label": "wrnlit:lit_c911_design", "desc": "Buehler et al. 2012 [16]: C911 isolates seed off-targets"},
                    {"id": "w_vivo_seed", "label": "wrn:vivo_seed_control", "desc": "shWRN1-C911 inert in KM12 xenografts -> OnTarget in vivo"},
                ],
                "requires": ["invivo_xenograft_lme4"],
            }
        ],
    },
    "cellcycle_recomputed": {
        "code": "C-ARREST",
        "title": "MSI-Selective Cell-Cycle Arrest (EdU)",
        "stage": "stage4",
        "plot_id": "ed4_cellcycle_apop",
        "metrics": [
            {"label": "KM12 S-Phase", "value": "55.5% -> 32.9%"},
            {"label": "SW48 S-Phase", "value": "45.6% -> 28.4%"},
            {"label": "OVK18 S-Phase", "value": "50.3% -> 25.0%"},
        ],
        "lanes": [
            {
                "id": "lane_cc",
                "label": "Lane 1 · Kernel Nested ANOVAs Across 3 MSI Lines (ED Fig 4b)",
                "warrants": [
                    {"id": "w_cc_plans", "label": "wrn:cc_KM12/SW48/OVK18_plan", "desc": "3 in-kernel nested ANOVAs on EdU+ S-phase proportions"},
                    {"id": "w_bridge_cc", "label": "wrn:bridge_cellcycle", "desc": "3-line S-phase depletion -> CausesCellCycleArrest(WRN, MSI)"},
                ],
                "requires": ["dsb_gh2ax_recomputed"],
            }
        ],
    },
    "apoptosis_recomputed": {
        "code": "C-APOP",
        "title": "MSI-Selective Apoptosis (Annexin V / PI)",
        "stage": "stage4",
        "plot_id": "ed4_cellcycle_apop",
        "metrics": [
            {"label": "KM12 Death", "value": "12.9% -> 40.3%"},
            {"label": "OVK18 Death", "value": "11.1% -> 38.4%"},
            {"label": "shRNA KM12", "value": "12.3% -> 35.1%"},
        ],
        "lanes": [
            {
                "id": "lane_apop_crispr",
                "label": "Lane 1 · Kernel CRISPR Annexin V Nested ANOVAs (ED Fig 4c)",
                "warrants": [
                    {"id": "w_apop_plans", "label": "wrn:apop_KM12/SW48/OVK18_plan", "desc": "3 in-kernel nested ANOVAs on Annexin V / PI apoptotic cells"},
                    {"id": "w_bridge_apop", "label": "wrn:bridge_apoptosis", "desc": "3-line apoptosis rise -> CausesApoptosis(WRN, MSI)"},
                ],
                "requires": ["dsb_gh2ax_recomputed"],
            },
            {
                "id": "lane_apop_shrna",
                "label": "Lane 2 · Orthogonal shRNA Apoptosis SAP (ED Fig 4d, Finding F13)",
                "warrants": [
                    {"id": "w_apop_shrna", "label": "wrn:apop_shrna_KM12_plan", "desc": "Cas9-independent shWRN apoptosis confirmation in KM12"},
                ],
                "requires": ["dsb_gh2ax_recomputed"],
            },
        ],
    },
    "gsea_rnaseq": {
        "code": "C-GSEA",
        "title": "mRNA-seq Hallmark GSEA (G2M/E2F, Apop, p53)",
        "stage": "stage4",
        "plot_id": "gsea_fig3a",
        "metrics": [
            {"label": "G2M / E2F NES", "value": "-3.53 / -3.44 (2e-49)"},
            {"label": "APOPTOSIS NES", "value": "+1.78 (padj 6.0e-4)"},
            {"label": "P53_PATHWAY NES", "value": "+2.89 (padj 9.9e-21)"},
        ],
        "lanes": [
            {
                "id": "lane_gsea_rnaseq",
                "label": "Lane 1 · Wrapped-R limma-voom + fgsea Over GEO GSE126464 (Fig 3a)",
                "warrants": [
                    {"id": "w_gsea_prol", "label": "wrn:gsea_mech_yields_g2m_e2f", "desc": "G2M_CHECKPOINT (NES -3.53) & E2F_TARGETS (NES -3.44) depleted at padj < 0.05"},
                    {"id": "w_gsea_apop", "label": "wrn:gsea_mech_yields_apoptosis", "desc": "HALLMARK_APOPTOSIS enriched (NES +1.78, padj = 6.0e-4 < 0.05)"},
                    {"id": "w_gsea_p53", "label": "wrn:gsea_mech_yields_p53", "desc": "HALLMARK_P53_PATHWAY enriched (NES +2.89, padj = 9.9e-21 < 0.05)"},
                    {"id": "w_bridge_gsea", "label": "wrn:bridge_gsea_transcriptional", "desc": "3-arm Hallmark GSEA -> TranscriptionalDDRResponse(WRN, MSI)"},
                ],
                "requires": ["ddr_signaling_recomputed"],
            }
        ],
    },
    "p53_activation_and_gsea": {
        "code": "C-P53",
        "title": "p-p53(S15) & p21 Nuclear IF Activation",
        "stage": "stage4",
        "plot_id": "ed5_p53_if",
        "discrepancy_id": "F7",
        "metrics": [
            {"label": "p-p53 ln FC", "value": "+0.155 (P = 7e-69)"},
            {"label": "p21 ln FC", "value": "+0.310 (SW48/OVK18)"},
            {"label": "Scored Cells", "value": "175,974 cells"},
        ],
        "lanes": [
            {
                "id": "lane_p53_if",
                "label": "Lane 1 · Wrapped-R emmeans (175,974 Cells, ED Fig 5) + Loughery 2014 [17]",
                "warrants": [
                    {"id": "w_if_ed5", "label": "wrn:if_ed5_yields_result", "desc": "Per-cell p-p53(S15) & p21 lsmeans contrasts in TP53-WT MSI lines (ED Fig 5b/d/f)"},
                    {"id": "w_lit_ps15", "label": "wrnlit:lit_ps15_readout", "desc": "Loughery et al. 2014 [17]: p-p53(Ser15) marks p53 activation"},
                    {"id": "w_p53_rule", "label": "wrn:p53_activation_rule", "desc": "Marker rise + Ser15 readout -> ActivatesP53Response(WRN, MSI)"},
                ],
                "requires": ["ddr_signaling_recomputed"],
            }
        ],
    },
    "p53_modulates_recomputed": {
        "code": "D-TP53",
        "title": "TP53 Modulates But Does Not Abolish Dependence",
        "stage": "stage4",
        "plot_id": "ed5_p53_if",
        "metrics": [
            {"label": "TP53-WT MSI", "value": "n = 23 (more sens.)"},
            {"label": "TP53-Mut MSI", "value": "n = 13 (still dep.)"},
            {"label": "Wilcoxon P", "value": "0.020"},
        ],
        "lanes": [
            {
                "id": "lane_tp53_mod",
                "label": "Lane 1 · Kernel Wilcoxon Stratified by Functional TP53 (ED Fig 5g)",
                "warrants": [{"id": "w_p53_dep_plan", "label": "wrn:p53_dep_plan", "desc": "Wilcoxon SAP comparing TP53-WT vs TP53-mutant MSI WRN dependency"}],
                "requires": ["wrn_selective_recomputed"],
            }
        ],
    },
    "dsb_gh2ax_recomputed": {
        "code": "C-DSB",
        "title": "MSI-Selective Double-Strand DNA Breaks",
        "stage": "stage4",
        "plot_id": "ed6_dsb_foci",
        "discrepancy_id": "F14b",
        "metrics": [
            {"label": "gH2AX Int. P", "value": "2.7e-39 (32.9k cells)"},
            {"label": "gH2AX Pan-Nuclear", "value": "KM12 13% -> 52% / 48%"},
            {"label": "53BP1 Foci P", "value": "2.6e-142 (39.2k cells)"},
        ],
        "lanes": [
            {
                "id": "lane_dsb_gh2ax_int",
                "label": "Lane 1 · Wrapped-R gamma-H2AX Intensity emmeans (ED Fig 6c)",
                "warrants": [{"id": "w_gh2ax_int", "label": "wrn:gh2ax_yields_result", "desc": "OVK18 +0.144 vs ES2 +0.055 log10 FC (32,882 cells)"}],
                "requires": [],
            },
            {
                "id": "lane_dsb_gh2ax_foci",
                "label": "Lane 2 · gamma-H2AX Foci lm, Pan-Nuclear Cells at an Imputed Ceiling (ED Fig 6a/d)",
                "warrants": [{"id": "w_gh2ax_foci", "label": "wrn:gh2ax_foci_yields_result", "desc": "Condition x MSI +7.3 foci when pan-nuclear cells are assigned a ceiling count (our imputation; the paper plots them as a separate category; 94,791 cells)"}],
                "requires": [],
            },
            {
                "id": "lane_dsb_53bp1",
                "label": "Lane 3 · Wrapped-R Apple-53BP1 Foci lm (ED Fig 6f/h)",
                "warrants": [{"id": "w_53bp1_foci", "label": "wrn:foci_dsb_yields_result", "desc": "2.08x MSI vs 1.04x MSS Apple-53BP1 foci (39,249 cells)"}],
                "requires": [],
            },
        ],
    },
    "ddr_signaling_recomputed": {
        "code": "C-DDR",
        "title": "Apical phospho-ATM(S1981) Signaling",
        "stage": "stage4",
        "plot_id": "ed6_dsb_foci",
        "metrics": [
            {"label": "pATM MSI Fold", "value": "1.74x foci"},
            {"label": "pATM MSS Fold", "value": "1.11x foci"},
            {"label": "Scored Cells", "value": "191,241 cells"},
        ],
        "lanes": [
            {
                "id": "lane_patm",
                "label": "Lane 1 · Wrapped-R phospho-ATM(S1981) Interaction lm (ED Fig 7b/d)",
                "warrants": [{"id": "w_patm", "label": "wrn:patm_yields_result", "desc": "Per-cell nuclear pATM foci across colon & ovarian panels"}],
                "requires": ["dsb_gh2ax_recomputed"],
            }
        ],
    },
    "not_telomere_fish": {
        "code": "R-TELO",
        "title": "Rejected: Not a Telomeric Fusion/Loss Defect",
        "stage": "stage4",
        "is_rejected_hypothesis": True,
        "plot_id": None,
        "metrics": [
            {"label": "Assay", "value": "Telomere PNA-FISH"},
            {"label": "Metaphases", "value": "30-60 / cond."},
            {"label": "Telomere Loss", "value": "None observed"},
        ],
        "lanes": [
            {
                "id": "lane_fish",
                "label": "Lane 1 · Metaphase Telomere PNA-FISH Readout (Fig 4d-e, ED Fig 8a)",
                "warrants": [{"id": "w_fish", "label": "wrn:fish_readout", "desc": "Diffuse chromosomal fragmentation without telomeric fusions"}],
                "requires": ["dsb_gh2ax_recomputed"],
            }
        ],
    },
    "coloc_recomputed": {
        "code": "D-COLOC",
        "title": "WRN Dispersed to Nucleoplasm in MSI",
        "stage": "stage4",
        "plot_id": "ed8_nucleolar_coloc",
        "metrics": [
            {"label": "MSI Coloc r", "value": "0.36 (n = 15)"},
            {"label": "MSS Coloc r", "value": "0.69 (n = 10)"},
            {"label": "t-test P", "value": "3.2e-8"},
        ],
        "lanes": [
            {
                "id": "lane_coloc",
                "label": "Lane 1 · Kernel WRN-Fibrillarin Colocalization t-test (ED Fig 8d)",
                "warrants": [
                    {"id": "w_coloc_plan", "label": "wrn:coloc_plan", "desc": "Two-sample t-test on weighted Pearson colocalization coefficients"},
                    {"id": "w_bridge_coloc", "label": "wrn:bridge_coloc", "desc": "mean(MSI) < mean(MSS) -> ReducedNucleolarColocalization(WRN, MSI)"},
                ],
                "requires": [],
            }
        ],
    },
    "rpl22l1_paralog_hit": {
        "code": "D-RPL22L1",
        "title": "RPL22L1 Ranked #2 Dependency in MSI",
        "stage": "stage5",
        "plot_id": "volcano_achilles",
        "metrics": [
            {"label": "Achilles Rank/Q", "value": "#2 (Q = 4.50e-12)"},
            {"label": "DRIVE Rank/Q", "value": "#2 (Q = 1.48e-26)"},
            {"label": "Mechanism", "value": "RPL22 Paralog [11]"},
        ],
        "lanes": [
            {
                "id": "lane_rpl22l1",
                "label": "Lane 1 · Wrapped-R Two-Screen limma Ranking RPL22L1 #2 (Fig 1c)",
                "warrants": [
                    {"id": "w_rpl22l1_ach", "label": "wrn:dd_rpl22l1_achilles_yields_result", "desc": "Achilles CRISPR-CERES limma ranks RPL22L1 #2 genome-wide (Q = 4.50e-12)"},
                    {"id": "w_rpl22l1_drv", "label": "wrn:dd_rpl22l1_drive_yields_result", "desc": "DRIVE RNAi-DEMETER2 limma ranks RPL22L1 #2 genome-wide (Q = 1.48e-26)"},
                    {"id": "w_bridge_rpl22l1", "label": "wrn:bridge_rpl22l1_two_screen", "desc": "Two-screen rank #2 concordance -> SecondDifferentialDependency(RPL22L1, MSI_two_screen)"},
                ],
                "requires": ["msi_classification_and_omics"],
            }
        ],
    },
    "paralog_recomputed": {
        "code": "R-PARALOG",
        "title": "Rejected: Gene / Paralog Co-Loss Confound",
        "stage": "stage5",
        "is_rejected_hypothesis": True,
        "plot_id": "recq_paralog_box",
        "metrics": [
            {"label": "Baseline beta", "value": "-0.667 (P=4.4e-60)"},
            {"label": "Controlled P", "value": "<= 1.0e-58"},
            {"label": "Omics Bundle", "value": "1.6 GB .rds"},
        ],
        "lanes": [
            {
                "id": "lane_paralog",
                "label": "Lane 1 · Wrapped-R Single-Gene-Loss Regression (ED Fig 9a)",
                "warrants": [{"id": "w_paralog_ctrl", "label": "wrn:paralog_ctrl_yields_result", "desc": "lm(avg_WRN_dep ~ MSI + gene_loss) across DepMap 18Q4 omics"}],
                "requires": ["msi_classification_and_omics"],
            }
        ],
    },
    "hcr_recomputed": {
        "code": "D-HCR",
        "title": "Ch3+5 Restores Functional MMR Activity",
        "stage": "stage5",
        "plot_id": "ed10_mmr_rescue",
        "metrics": [
            {"label": "Parental HCT116", "value": "1.9% reporter"},
            {"label": "HCT116 Ch3+5", "value": "35.8% reporter"},
            {"label": "t-test P", "value": "2.3e-3"},
        ],
        "lanes": [
            {
                "id": "lane_hcr",
                "label": "Lane 1 · Kernel FM-HCR Mismatch Reporter t-test (ED Fig 10a)",
                "warrants": [
                    {"id": "w_hcr_plan", "label": "wrn:hcr_plan", "desc": "Kernel t-test on plasmid mismatch-repair reactivation"},
                    {"id": "w_bridge_hcr", "label": "wrn:bridge_hcr", "desc": "Reporter reactivation -> MMRRestorationRestoresRepair(HCT116, Ch3plus5)"},
                ],
                "requires": [],
            }
        ],
    },
    "mmr_restoration_recomputed": {
        "code": "C-MMR",
        "title": "dMMR Contributes Partially (7d Viability)",
        "stage": "stage5",
        "plot_id": "ed10_mmr_rescue",
        "discrepancy_id": "F3",
        "metrics": [
            {"label": "7d Rescue P", "value": "5.74e-20 (viab 0.71)"},
            {"label": "sgMLH1-1 P", "value": "3.26e-12"},
            {"label": "sgMLH1-2 P", "value": "1.59e-16"},
        ],
        "lanes": [
            {
                "id": "lane_mmr",
                "label": "Lane 1 · Kernel 7-Day Viability 3-Contrast Crossed ANOVAs + Partial-Rescue Rule (ED Fig 10c)",
                "warrants": [
                    {"id": "w_mmr_plans", "label": "wrn:mmr_rescue/resens1/resens2_plan", "desc": "3 crossed two-way ANOVAs on 7-day viability of HCT116 Ch3+5 & MLH1-KO derivatives"},
                    {"id": "w_mmr_rule", "label": "wrn:mmr_rule", "desc": "Modest rescue (~0.71) + MLH1-KO reversal -> dMMR contributes partially"},
                ],
                "requires": ["hcr_recomputed"],
            },
        ],
    },
    "mmr_clonogenic_recomputed": {
        "code": "C-CLONO",
        "title": "15-Day Clonogenic MMR Partial Rescue",
        "stage": "stage5",
        "plot_id": "ed10f_clonogenic_rescue",
        "metrics": [
            {"label": "Ch3+5 Rescue P", "value": "3.59e-6 (modest)"},
            {"label": "sgMLH1-1 P", "value": "8.47e-8"},
            {"label": "sgMLH1-2 P", "value": "2.83e-8"},
        ],
        "lanes": [
            {
                "id": "lane_mmr_clono",
                "label": "Lane 1 · Kernel 15-Day Clonogenic 3-Contrast Crossed ANOVAs (ED Fig 10e-f)",
                "warrants": [
                    {"id": "w_mmr_clono_plans", "label": "wrn:mmr_clono_rescue/resens1/resens2_plan", "desc": "3 crossed two-way ANOVAs on 15-day clonogenic colony staining (rescue P = 3.59e-6; MLH1-KO P = 8.47e-8 & 2.83e-8)"},
                    {"id": "w_bridge_mmr_clono", "label": "wrn:bridge_mmr_clonogenic", "desc": "3-contrast clonogenic pattern -> ClonogenicRestorationPartiallyRescues(dMMR, WRN)"},
                ],
                "requires": ["hcr_recomputed"],
            }
        ],
    },
    "main_synthesis": {
        "code": "C-MAIN",
        "title": "WRN Helicase Is Synthetic-Lethal in MSI Cancers",
        "stage": "stage6",
        "plot_id": "volcano_achilles",
        "metrics": [
            {"label": "Premises", "value": "6 Phase Proofs"},
            {"label": "Compressions", "value": "24 D103 Gates"},
            {"label": "Target Domain", "value": "WRN Helicase"},
        ],
        "lanes": [
            {
                "id": "lane_synthesis",
                "label": "Lane 1 · 6-Premise Modus Ponens Synthesis (09-phase5-synthesis.esl)",
                "warrants": [{"id": "w_synthesis_rule", "label": "wrn:synthesis_rule", "desc": "C-VAL ^ C-VIVO ^ D-HELICASE ^ C-MECH ^ C-MMR ^ R-PARALOG -> SyntheticLethal(WRN, MSI)"}],
                "requires": [
                    "val_recomputed",
                    "invivo_xenograft_lme4",
                    "helicase_required",
                    "cellcycle_recomputed",
                    "apoptosis_recomputed",
                    "mmr_restoration_recomputed",
                    "paralog_recomputed",
                ],
            }
        ],
    },
}


def build_plots(
    supp_rows: list[dict],
    volcano_ach: list[dict],
    volcano_drv: list[dict],
    recq_summary: list[dict],
    samplesets: dict[str, dict],
    xenograft_mice: list[dict],
    km12_guides: list[dict],
    if_ed5_summary: dict,
    gh2ax_int_summary: dict,
    foci_53bp1_summary: dict,
    patm_summary: dict,
) -> dict[str, dict]:
    """Assemble real empirical plot specifications keyed by `plot_id`."""
    # 1. NGS deletion count vs MS deletion fraction (Fig 1b)
    ngs_points = []
    for idx, r in enumerate(supp_rows):
        x = safe_float(r.get("ms_deletions_normed"))
        y = safe_float(r.get("frac_deletions_in_ms_regions"))
        st = r.get("CCLE_MSI", "").strip()
        if x is None or y is None:
            continue
        # Include all MSI/indeterminate + strided MSS so JSON stays compact (~220 points)
        if st != "MSS" or idx % 6 == 0:
            ngs_points.append(
                {
                    "line": r["CCLE_ID"].split("_")[0],
                    "lineage": r.get("Lineage", ""),
                    "msi": st,
                    "x": round(x, 1),
                    "y": round(y, 4),
                }
            )

    # 2. Spearman 51 MSI lines (ED Fig 2c)
    spearman_pts = []
    for r in supp_rows:
        if r.get("CCLE_MSI", "").strip() != "MSI":
            continue
        x = safe_float(r.get("ms_deletions_normed"))
        y = safe_float(r.get("avg_WRN_dep"))
        if x is not None and y is not None:
            spearman_pts.append(
                {
                    "line": r["CCLE_ID"].split("_")[0],
                    "lineage": r.get("Lineage", ""),
                    "common": r.get("common_MSI_lineage", "").strip() == "1",
                    "tp53": r.get("TP53_status", ""),
                    "x": round(x, 1),
                    "y": round(y, 4),
                }
            )
    spearman_pts.sort(key=lambda p: p["x"])

    # 3. Common-lineage MSI vs MSS WRN dependency (37 vs 91)
    msi_dep_pts = []
    for r in supp_rows:
        st = r.get("CCLE_MSI", "").strip()
        y = safe_float(r.get("avg_WRN_dep"))
        if y is None or st not in {"MSI", "MSS"}:
            continue
        if r.get("common_MSI_lineage", "").strip() == "1":
            msi_dep_pts.append(
                {
                    "line": r["CCLE_ID"].split("_")[0],
                    "lineage": r.get("Lineage", ""),
                    "group": st,
                    "val": round(y, 4),
                }
            )

    # 4. Fig 2c rescue groups (GFP, WT, E84A from SampleSets + K577M summary from Fig 2c)
    wt_ss = samplesets["wrn:rescue_wt_sampleset"]
    e84a_ss = samplesets["wrn:rescue_e84a_sampleset"]

    # 5. ED Fig 4b/c cell-cycle & apoptosis groups
    ed4_groups = []
    for label, curie, kind_tag in [
        ("KM12 Ctrl S%", "wrn:cc_KM12_sampleset", "group_b"),
        ("KM12 sgWRN S%", "wrn:cc_KM12_sampleset", "group_a"),
        ("OVK18 Ctrl S%", "wrn:cc_OVK18_sampleset", "group_b"),
        ("OVK18 sgWRN S%", "wrn:cc_OVK18_sampleset", "group_a"),
        ("KM12 Ctrl Death%", "wrn:apop_KM12_sampleset", "group_a"),
        ("KM12 sgWRN Death%", "wrn:apop_KM12_sampleset", "group_b"),
    ]:
        vals = samplesets[curie][kind_tag]
        ed4_groups.append({"label": label, "mean": round(mean(vals), 2), "values": vals})

    # 6. ED Fig 10c 7-day viability & ED Fig 10f 15-day clonogenic MMR restoration + MLH1-KO re-sensitization
    mmr_resc = samplesets["wrn:mmr_rescue_sampleset"]
    mmr_r1 = samplesets["wrn:mmr_resens1_sampleset"]
    mmr_r2 = samplesets["wrn:mmr_resens2_sampleset"]
    clono_resc = samplesets["wrn:mmr_clono_rescue_sampleset"]
    clono_r1 = samplesets["wrn:mmr_clono_resens1_sampleset"]
    clono_r2 = samplesets["wrn:mmr_clono_resens2_sampleset"]

    return {
        "volcano_achilles": {
            "kind": "volcano",
            "title": "Fig. 1c · Project Achilles CRISPR-CERES (MSI vs. MSS)",
            "subtitle": volcano_subtitle(volcano_ach, 220, "4.81e-24"),
            "x_label": "Mean CERES Dependency Difference (MSI - MSS)",
            "y_label": "-log10 P (Welch test, normal approx.)",
            "sha256": "2186669de8ade17bfbf7f2bc3e67e8af59d644800bf793ef103c67a4692eb68b",
            "source_file": "data/slices/achilles_18Q4_gene_effect.csv",
            "points": volcano_ach,
        },
        "volcano_drive": {
            "kind": "volcano",
            "title": "Fig. 1c · Project DRIVE RNAi DEMETER2 (MSI vs. MSS)",
            "subtitle": volcano_subtitle(volcano_drv, 110, "1.46e-45"),
            "x_label": "Mean DEMETER2 Dependency Difference (MSI - MSS)",
            "y_label": "-log10 P (Welch test, normal approx.)",
            "sha256": "3f863c296188be1aa8a491ef5489b135a9bfd65266f05d0690225d20fc38254b",
            "source_file": "data/slices/drive_D2_DRIVE_gene_dep_scores.csv",
            "points": volcano_drv,
        },
        "ngs_msi_scatter": {
            "kind": "scatter",
            "title": "Fig. 1b · CCLE Phase II NGS Microsatellite Classification",
            "subtitle": "Normalized microsatellite deletion count vs. fraction of deletions in MS regions",
            "x_label": "Normalized MS Deletions",
            "y_label": "Fraction in MS Regions",
            "sha256": "eebd460257982a98cf6ce9f14e189ae0c4398a686f4181bc037c5591e87243f2",
            "source_file": "data/slices/wrn_supplementary_table_1.csv",
            "points": ngs_points,
        },
        "wrn_dep_msi_mss": {
            "kind": "grouped_strip",
            "title": "ED Fig. 1d-e / 2a · WRN Dependency in MSI-Predominant Lineages",
            "subtitle": "37 MSI vs. 91 MSS lines (CRC, endometrial, gastric, ovarian); threshold -0.5 -> PPV 0.73, Sens 1.00",
            "y_label": "Aggregate WRN Dependency Score",
            "threshold": -0.5,
            "sha256": "eebd460257982a98cf6ce9f14e189ae0c4398a686f4181bc037c5591e87243f2",
            "source_file": "data/slices/wrn_supplementary_table_1.csv",
            "groups": [
                {
                    "label": "MSI (n=37)",
                    "color": "verified",
                    "points": [{"name": p["line"], "sub": p["lineage"], "val": p["val"]} for p in msi_dep_pts if p["group"] == "MSI"],
                },
                {
                    "label": "MSS (n=91)",
                    "color": "observed",
                    "points": [{"name": p["line"], "sub": p["lineage"], "val": p["val"]} for p in msi_dep_pts if p["group"] == "MSS"],
                },
            ],
        },
        "recq_paralog_box": {
            "kind": "recq_box",
            "title": "ED Fig. 1c · RecQ DNA Helicase Family Specificity (Achilles CERES)",
            "subtitle": "WRN is the sole MSI-selective dependency among all five human RecQ helicases",
            "y_label": "CERES Gene-Effect Score",
            "sha256": "2186669de8ade17bfbf7f2bc3e67e8af59d644800bf793ef103c67a4692eb68b",
            "source_file": "data/slices/achilles_18Q4_gene_effect.csv",
            "paralogs": recq_summary,
        },
        "spearman_mutator_scatter": {
            "kind": "scatter",
            "title": "ED Fig. 2c · WRN Dependency vs. MS Deletion Load (Audit Finding F1)",
            "subtitle": "Spearman rho = -0.74 across n = 51 MSI lines, exact P = 1.7e-9 (paper: n = 54, P < 2.2e-16)",
            "x_label": "Normalized MS Deletions",
            "y_label": "Aggregate WRN Dependency",
            "sha256": "eebd460257982a98cf6ce9f14e189ae0c4398a686f4181bc037c5591e87243f2",
            "source_file": "data/slices/wrn_supplementary_table_1.csv",
            "points": spearman_pts,
        },
        "viab_km12_dual_sap": {
            "kind": "grouped_strip",
            "title": "ED Fig. 3b · KM12 Competitive Growth by sgRNA (Audit Finding F4)",
            "subtitle": "5 guides x 6 wells: authors' two-way ANOVA P = 2.74e-19; WRN tested against guide-to-guide variation P = 5.0e-4",
            "y_label": "Relative Viability, Day 10 (Control Mean = 1)",
            "threshold": 1.0,
            "sha256": "506d7ac0f2517cb6b1e7277dfb175675044ab4b6fbc4a628f8c9ad843ba41fd6",
            "source_file": "data/slices/wrn_sourcedata_EDFig3_MOESM6.xlsx",
            "groups": [
                {
                    "label": g["guide"],
                    "color": "verified" if g["is_wrn"] else "observed",
                    "points": [{"name": f"{g['guide']} rep {i+1}", "sub": "WRN KO" if g["is_wrn"] else "Chr2 Ctrl", "val": v} for i, v in enumerate(g["replicates"])],
                }
                for g in km12_guides
            ],
        },
        "cdna_rescue_fig2c": {
            "kind": "grouped_strip",
            "title": "Fig. 2c · KM12 sgWRN-EIJ Catalytic-Domain Rescue",
            "subtitle": "WT (P = 2.4e-7) and exonuclease-dead E84A (P = 3.4e-6) rescue; helicase-dead K577M fails (mean 0.37, P = 0.13)",
            "y_label": "Relative Viability (Day 9)",
            "sha256": "e9c006d12398d87a36801d4d2ecee56a9932c3536d3ba780f1bb6234a560c89e",
            "source_file": "data/slices/wrn_sourcedata_Fig2_MOESM3.xlsx",
            "groups": [
                {
                    "label": "GFP + EIJ",
                    "color": "derived",
                    "points": [{"name": f"GFP rep {i+1}", "sub": "No rescue", "val": v} for i, v in enumerate(wt_ss["group_a"])],
                },
                {
                    "label": "WT cDNA",
                    "color": "verified",
                    "points": [{"name": f"WT rep {i+1}", "sub": "Rescues (P=2.4e-7)", "val": v} for i, v in enumerate(wt_ss["group_b"])],
                },
                {
                    "label": "E84A (Exo-)",
                    "color": "verified",
                    "points": [{"name": f"E84A rep {i+1}", "sub": "Rescues (P=3.4e-6)", "val": v} for i, v in enumerate(e84a_ss["group_b"])],
                },
                {
                    "label": "K577M (Hel-)",
                    "color": "declared",
                    "points": [{"name": "K577M mean (n=6)", "sub": "Fails (P=0.13 n.s.)", "val": 0.37}],
                },
            ],
        },
        "xenograft_fig2d": {
            "kind": "trajectories",
            "title": "Fig. 2d · KM12 Inducible shWRN1 Xenograft Growth (10 Mice, 73 Obs.)",
            "subtitle": "Random-slope mixed model lmer(Volume ~ Day*Dox + (0+Day|Mouse)) LRT P = 0.048",
            "x_label": "Days After Doxycycline Randomization",
            "y_label": "Tumor Volume (mm^3)",
            "sha256": "e9c006d12398d87a36801d4d2ecee56a9932c3536d3ba780f1bb6234a560c89e",
            "source_file": "data/slices/wrn_sourcedata_Fig2_MOESM3.xlsx",
            "series": xenograft_mice,
        },
        "ed4_cellcycle_apop": {
            "kind": "grouped_strip",
            "title": "ED Fig. 4b-c · EdU S-Phase Depletion & Annexin V Apoptosis",
            "subtitle": "Kernel-recomputed nested ANOVAs across MSI cell lines KM12 & OVK18",
            "y_label": "Cell Fraction (%)",
            "sha256": "bba867f2778ee2ad0c7be4bdd4613e8711614da1c9592d32e90a471855178549",
            "source_file": "data/slices/wrn_sourcedata_EDFig4_MOESM7.xlsx",
            "groups": [
                {
                    "label": g["label"],
                    "color": "verified" if "sgWRN" in g["label"] else "observed",
                    "points": [{"name": f"{g['label']} #{i+1}", "sub": f"mean {g['mean']}%", "val": v} for i, v in enumerate(g["values"])],
                }
                for g in ed4_groups
            ],
        },
        "ed5_p53_if": {
            "kind": "cell_summary_bars",
            "title": "ED Fig. 5b/d/f · Per-Cell phospho-p53(S15) & p21 IF (175,974 Cells, Finding F7)",
            "subtitle": "p21 rises in SW48 and OVK18 (log10 FC +0.134, +0.157) but not in p53-impaired KM12 (-0.032), as the legend reports",
            "y_label": "Mean Nuclear Intensity",
            "sha256": "8d26fbb8aafb610a4952c6281b4088b41bb1ffc6d3318b16c7f7ca164c86c519",
            "source_file": "data/slices/if_ed5_long.csv",
            "summary": if_ed5_summary,
        },
        "ed6_dsb_foci": {
            "kind": "cell_summary_bars",
            "title": "ED Fig. 6 & 7 · Per-Cell Apple-53BP1, gamma-H2AX & pATM DSB Markers",
            "subtitle": "39,249 cells (53BP1 foci, P = 2.6e-142) + 32,882 cells (gamma-H2AX) + 191,241 cells (pATM)",
            "y_label": "Mean Nuclear Foci / Intensity",
            "sha256": "1ba6dc6f78b10cee9ebc25287cc35170fffc11c357e6f371469395bfc14e9b83",
            "source_file": "data/slices/foci_53bp1_long.csv",
            "summary": {
                "total_cells": foci_53bp1_summary["total_cells"] + gh2ax_int_summary["total_cells"] + patm_summary["total_cells"],
                "groups": foci_53bp1_summary["groups"] + patm_summary["groups"][:6],
            },
        },
        "ed8_nucleolar_coloc": {
            "kind": "grouped_strip",
            "title": "ED Fig. 8d · WRN-Fibrillarin Nucleolar Colocalization",
            "subtitle": "MSI cells disperse WRN from nucleoli into the nucleoplasm (MSI 0.36 vs. MSS 0.69, P = 3.2e-8)",
            "y_label": "Weighted Pearson Colocalization (r)",
            "sha256": "a8b533a5b506457878a51941455a717b552b69e63900fbc21f277652b3c1c47a",
            "source_file": "data/slices/wrn_sourcedata_EDFig8_MOESM11.xlsx",
            "groups": [
                {
                    "label": "MSI (n=15)",
                    "color": "verified",
                    "points": [{"name": f"MSI field {i+1}", "sub": "Dispersed", "val": v} for i, v in enumerate(samplesets["wrn:coloc_sampleset"]["group_a"])],
                },
                {
                    "label": "MSS (n=10)",
                    "color": "observed",
                    "points": [{"name": f"MSS field {i+1}", "sub": "Nucleolar", "val": v} for i, v in enumerate(samplesets["wrn:coloc_sampleset"]["group_b"])],
                },
            ],
        },
        "ed10_mmr_rescue": {
            "kind": "grouped_strip",
            "title": "ED Fig. 10c · HCT116 Ch3+5 7-Day Viability MMR Restoration & MLH1-KO Reversal (Finding F3)",
            "subtitle": "Crossed two-way ANOVAs: Ch3+5 partial rescue (P = 5.74e-20) reversed by sgMLH1-1/2 (P <= 3.26e-12)",
            "y_label": "Normalized Relative Viability (shWRN1/2)",
            "sha256": "3fc08ebadbc282ac7bdb4f87d73e704e79e216b611e5357302d17e4e32cdb33c",
            "source_file": "data/slices/wrn_sourcedata_EDFig10_MOESM12.xlsx",
            "groups": [
                {
                    "label": "Ch2 Ctrl (*)",
                    "color": "observed",
                    "points": [{"name": f"Ch2 shWRN #{i+1}", "sub": "MMR-def.", "val": v} for i, v in enumerate(mmr_resc["group_a"])],
                },
                {
                    "label": "Ch3+5 (+MMR)",
                    "color": "verified",
                    "points": [{"name": f"Ch3+5 shWRN #{i+1}", "sub": "Partial rescue", "val": v} for i, v in enumerate(mmr_resc["group_b"])],
                },
                {
                    "label": "+sgMLH1-1",
                    "color": "derived",
                    "points": [{"name": f"sgMLH1-1 #{i+1}", "sub": "Re-sensitized", "val": v} for i, v in enumerate(mmr_r1["group_a"])],
                },
                {
                    "label": "+sgMLH1-2",
                    "color": "derived",
                    "points": [{"name": f"sgMLH1-2 #{i+1}", "sub": "Re-sensitized", "val": v} for i, v in enumerate(mmr_r2["group_a"])],
                },
            ],
        },
        "ed10f_clonogenic_rescue": {
            "kind": "grouped_strip",
            "title": "ED Fig. 10e-f · HCT116 Ch3+5 15-Day Clonogenic MMR Rescue & MLH1-KO Reversal",
            "subtitle": "Crossed two-way ANOVAs over shWRN1/2 replicates: Ch3+5 partial rescue (P = 3.59e-6) reversed by sgMLH1-1 (P = 8.47e-8) and sgMLH1-2 (P = 2.83e-8)",
            "y_label": "Relative Clonogenic Staining (shRFP = 1)",
            "sha256": "3fc08ebadbc282ac7bdb4f87d73e704e79e216b611e5357302d17e4e32cdb33c",
            "source_file": "data/slices/wrn_sourcedata_EDFig10_MOESM12.xlsx",
            "groups": [
                {
                    "label": "Ch2 Ctrl (*)",
                    "color": "observed",
                    "points": [{"name": f"Ch2 shWRN #{i+1}", "sub": "MMR-def.", "val": v} for i, v in enumerate(clono_resc["group_a"])],
                },
                {
                    "label": "Ch3+5 (+MMR)",
                    "color": "verified",
                    "points": [{"name": f"Ch3+5 shWRN #{i+1}", "sub": "Modest rescue (P=3.59e-6)", "val": v} for i, v in enumerate(clono_resc["group_b"])],
                },
                {
                    "label": "+sgMLH1-1",
                    "color": "derived",
                    "points": [{"name": f"sgMLH1-1 #{i+1}", "sub": "Re-sens. (P=8.47e-8)", "val": v} for i, v in enumerate(clono_r1["group_a"])],
                },
                {
                    "label": "+sgMLH1-2",
                    "color": "derived",
                    "points": [{"name": f"sgMLH1-2 #{i+1}", "sub": "Re-sens. (P=2.83e-8)", "val": v} for i, v in enumerate(clono_r2["group_a"])],
                },
            ],
        },
        "gsea_fig3a": {
            "kind": "grouped_strip",
            "title": "Fig. 3a · Hallmark mRNA-seq GSEA in WRN-Depleted MSI Cells (GEO GSE126464)",
            "subtitle": "limma-voom + fgsea over SW48 & OVK18 STAR counts (50 Hallmark sets): proliferation depleted (padj = 2.5e-49), apoptosis (padj = 6.0e-4) & p53 pathway (padj = 9.9e-21) enriched",
            "y_label": "Normalized Enrichment Score (NES)",
            "threshold": 0.0,
            "sha256": "e66c70f32079bc137b6e3849fc71d5cf0d3e42caed3e8b8e7be4a3bc4876daa5",
            "source_file": "data/slices/GSE126464_STAR_Gene_Counts.csv.gz",
            "groups": [
                {
                    "label": "Depleted (Prolif.)",
                    "color": "derived",
                    "points": [
                        {"name": "HALLMARK_G2M_CHECKPOINT", "sub": "padj = 2.50e-49 (198 genes)", "val": -3.5305},
                        {"name": "HALLMARK_E2F_TARGETS", "sub": "padj = 2.50e-49 (198 genes)", "val": -3.4447},
                        {"name": "HALLMARK_MYC_TARGETS_V1", "sub": "padj = 1.11e-10 (198 genes)", "val": -2.2382},
                        {"name": "HALLMARK_MITOTIC_SPINDLE", "sub": "padj = 8.17e-8 (198 genes)", "val": -2.0548},
                        {"name": "HALLMARK_MTORC1_SIGNALING", "sub": "padj = 1.41e-7 (196 genes)", "val": -2.0332},
                    ],
                },
                {
                    "label": "Enriched (p53 & Apop.)",
                    "color": "verified",
                    "points": [
                        {"name": "HALLMARK_P53_PATHWAY", "sub": "padj = 9.87e-21 (180 genes)", "val": 2.8911},
                        {"name": "HALLMARK_TNFA_SIGNALING_VIA_NFKB", "sub": "padj = 2.55e-12 (155 genes)", "val": 2.4871},
                        {"name": "HALLMARK_EMT", "sub": "padj = 6.44e-6 (136 genes)", "val": 1.9642},
                        {"name": "HALLMARK_COAGULATION", "sub": "padj = 3.28e-4 (69 genes)", "val": 1.9165},
                        {"name": "HALLMARK_APOPTOSIS", "sub": "padj = 6.00e-4 (126 genes)", "val": 1.7776},
                    ],
                },
            ],
        },
    }


def entity_external_links(ent: dict) -> tuple[str | None, str | None, str | None, str | None]:
    """Derive primary and secondary external URLs for an aligned wrn_ent:* entity."""
    desc = ent.get("description", "") or ""
    short = ent.get("short_name", "") or ""
    if ent.get("entrez"):
        u1 = f"https://www.ncbi.nlm.nih.gov/gene/{ent['entrez']}"
        l1 = "NCBI Gene"
        u2 = f"https://www.uniprot.org/uniprotkb/{ent['uniprot']}" if ent.get("uniprot") else None
        l2 = "UniProt" if u2 else None
        return u1, l1, u2, l2
    if ent.get("uniprot"):
        return f"https://www.uniprot.org/uniprotkb/{ent['uniprot']}", "UniProt", None, None
    if "Q14191" in desc or "Q14191" in short:
        return "https://www.uniprot.org/uniprotkb/Q14191", "UniProt", None, None
    if ent.get("cell_line_id"):
        u1 = f"https://depmap.org/portal/cell_line/{ent['cell_line_id']}"
        l1 = "DepMap"
        u2 = f"https://www.cellosaurus.org/{ent['cellosaurus']}" if ent.get("cellosaurus") else None
        l2 = "Cellosaurus" if u2 else None
        return u1, l1, u2, l2
    m_addgene = re.search(r"Addgene #(\d+)", desc)
    if m_addgene:
        return f"https://www.addgene.org/{m_addgene.group(1)}/", "Addgene", None, None
    if short.startswith("HALLMARK_"):
        return f"https://www.gsea-msigdb.org/gsea/msigdb/human/geneset/{short}.html", "MSigDB", None, None
    if ent.get("curie") == "wrn_ent:portal_depmap":
        return "https://depmap.org/portal/", "DepMap Portal", None, None
    return None, None, None, None


def lookup_umls_cuis(needed_cuis: set[str]) -> dict[str, dict]:
    """Binary-search sorted umls-chain shards for the exact needed UMLS CUIs."""
    if not needed_cuis or not UMLS_DIR.exists():
        return {}

    sty_names: dict[str, str] = {}
    base_esl = UMLS_DIR / "umls-000-base.esl"
    if base_esl.exists():
        for m in re.finditer(
            r'class\s+umlssty:(T\d+)\s*:[^{]*\{\s*description\s*=\s*"UMLS Semantic Type T\d+\s*—\s*([^."]+)',
            base_esl.read_text(),
        ):
            sty_names[m.group(1)] = m.group(2).strip()

    shards: list[tuple[int, int, Path, int]] = []
    cui_re = re.compile(r"umlscui:(C\d{7,8})\b")
    for p in sorted(UMLS_DIR.glob("umls-0[0-9][0-9].esl")):
        sz = p.stat().st_size
        with p.open("rb") as f:
            head = f.read(8192).decode("utf-8", "ignore")
            f.seek(max(0, sz - 16384))
            tail = f.read(16384).decode("utf-8", "ignore")
        c1 = cui_re.findall(head)
        c2 = cui_re.findall(tail)
        if c1 and c2:
            shards.append((int(c1[0][1:]), int(c2[-1][1:]), p, sz))

    out: dict[str, dict] = {}
    for cui in sorted(needed_cuis):
        target = int(cui[1:])
        shard_info = next(((lo_c, hi_c, p, sz) for lo_c, hi_c, p, sz in shards if lo_c <= target <= hi_c), None)
        if not shard_info:
            continue
        _, _, path, sz = shard_info
        with path.open("rb") as f:
            lo, hi = 0, sz
            while hi - lo > 49152:
                mid = (lo + hi) // 2
                f.seek(max(0, mid - 2048))
                chunk = f.read(12288).decode("utf-8", "ignore")
                found = cui_re.findall(chunk)
                if not found:
                    hi = mid
                    continue
                first_num = int(found[0][1:])
                if first_num < target:
                    lo = mid
                else:
                    hi = mid
            f.seek(max(0, lo - 24576))
            window = f.read(131072).decode("utf-8", "ignore")

        cls_m = re.search(
            rf'class\s+umlscui:{cui}\s*:\s*([^{{]+)\{{\s*description\s*=\s*"((?:[^"\\]|\\.)*)"\s*;\s*\}}',
            window,
        )
        form_m = re.search(
            rf'resource\s+umlscui:e_{cui}_0\s*:\s*lexicon:LexicalEntry\s*\{{[^}}]*?lexicon:form\s*=\s*"((?:[^"\\]|\\.)*)"',
            window,
        )
        raw_desc = cls_m.group(2).replace('\\"', '"').strip() if cls_m else ""
        stys = re.findall(r"umlssty:(T\d+)", cls_m.group(1)) if cls_m else []
        sty_label = " · ".join(sty_names.get(t, t) for t in stys[:2])
        clean_desc = re.sub(rf"\s*UMLS CUI {cui}\.?$", "", raw_desc).strip()
        label = form_m.group(1).replace('\\"', '"').strip() if form_m else ""
        if not label and clean_desc:
            label = re.split(r"\s+—\s+|\.\s+", clean_desc)[0].strip()

        out[cui] = {
            "kind": "umls",
            "source": "UMLS",
            "code": cui,
            "label": label or cui,
            "pos": sty_label or "UMLS Concept",
            "gloss": clean_desc or label or f"UMLS Metathesaurus concept {cui}.",
            "url": f"https://ncim.nci.nih.gov/ncimbrowser/ConceptReport.jsp?dictionary=NCI%20Metathesaurus&code={cui}",
            "url_label": "NCI Metathesaurus",
            "alt_url": f"https://uts.nlm.nih.gov/uts/umls/concept/{cui}",
            "alt_label": "NLM UTS",
        }
    return out


def lookup_wordnet_tokens(needed_wn: set[str]) -> dict[str, dict]:
    """Extract WordNet 3.0 lemmas, POS/frame tags, and glosses for referenced tokens."""
    if not needed_wn or not WORDNET_DIR.exists():
        return {}

    def base_synset(tok: str) -> str:
        t = tok[4:] if tok.startswith(("deg_", "std_")) else tok
        return t[:9]

    needed_bases = {base_synset(t) for t in needed_wn}
    gloss_by_id: dict[str, str] = {}

    base_path = WORDNET_DIR / "wordnet-000-base.esl"
    if base_path.exists():
        base_txt = base_path.read_text()
        for m in re.finditer(
            r'class\s+wn:([nvasr]\d{8})\s*:[^{]*\{\s*description\s*=\s*"((?:[^"\\]|\\.)*)"',
            base_txt,
        ):
            if m.group(1) in needed_bases or m.group(1) in needed_wn:
                gloss_by_id[m.group(1)] = m.group(2).replace('\\"', '"').strip()
        for m in re.finditer(
            r'axiom\s+wn:([A-Za-z0-9_]+)\s*:[^\n]*?\bdesc:\s*"((?:[^"\\]|\\.)*)"',
            base_txt,
        ):
            wid = m.group(1)
            b = base_synset(wid)
            if wid in needed_wn or b in needed_bases:
                gloss_by_id[wid] = m.group(2).replace('\\"', '"').strip()
                gloss_by_id.setdefault(b, gloss_by_id[wid])

    lemmas_by_base: dict[str, list[str]] = {b: [] for b in needed_bases}
    sense_re = re.compile(r'lexicon:sense\s*=\s*"wn:([^."]+)\.([nvasr])\.(\d{8})"')
    for shard in sorted(WORDNET_DIR.glob("wordnet-00[1-3].esl")):
        txt = shard.read_text()
        for m in sense_re.finditer(txt):
            b = m.group(2) + m.group(3)
            if b in lemmas_by_base:
                lem = m.group(1).replace("_", " ")
                if lem not in lemmas_by_base[b]:
                    lemmas_by_base[b].append(lem)

    pos_map = {"n": "noun", "v": "verb", "a": "adj", "s": "adj", "r": "adv"}
    out: dict[str, dict] = {}
    for tok in sorted(needed_wn):
        b = base_synset(tok)
        pos_ch = b[0]
        pos_str = pos_map.get(pos_ch, "synset")
        role_note = ""
        if tok.startswith("deg_"):
            role_note = " · degree measure"
        elif tok.startswith("std_"):
            role_note = " · comparison standard"
        elif "_t" in tok[9:]:
            role_note = " · transitive"
        elif "_i" in tok[9:]:
            role_note = " · intransitive"
        elif "_p_" in tok[9:]:
            prep = tok.split("_p_", 1)[1]
            role_note = f" · prep ({prep})"

        lems = lemmas_by_base.get(b, [])
        primary = lems[0] if lems else b
        label = ", ".join(lems[:3]) if lems else tok
        gloss = gloss_by_id.get(tok) or gloss_by_id.get(b) or f"WordNet 3.0 {pos_str} synset {b}."
        q_lem = urllib.parse.quote(primary)
        out[tok] = {
            "kind": "wn",
            "source": "WordNet 3.0",
            "code": f"wn:{tok}",
            "label": label,
            "pos": f"{pos_str}{role_note}",
            "gloss": gloss,
            "url": f"https://en-word.net/lemma/{q_lem}",
            "url_label": "Open English WordNet",
        }
    return out


def build_lexicon_catalog(compact_units: list[dict], gi: dict) -> dict[str, dict]:
    """Build metadata & external links for every lexicon token appearing in EigenTT `sem`."""
    needed: set[str] = set()
    doc_to_entity: dict[str, dict] = {}
    for u in compact_units:
        for c in u["claims"]:
            sem = c.get("sem")
            if sem:
                for m in LEXICON_TOKEN_RE.finditer(sem):
                    needed.add(m.group(0))
            for ent_ref in c.get("entities", []):
                dtok = (ent_ref.get("doc_token") or "").replace("doc:", "")
                ecurie = ent_ref.get("entity_curie")
                if dtok and ecurie and ecurie in gi["entities"]:
                    doc_to_entity[dtok] = gi["entities"][ecurie]

    umls_toks = {t for t in needed if t.startswith("C") and t[1:].isdigit()}
    hpo_toks = {t for t in needed if t.startswith("HP_")}
    panel_toks = {t for t in needed if t.startswith("panel_")}
    doc_toks = {t for t in needed if t.startswith(("ni_", "class_", "unk_"))}
    wn_toks = needed - umls_toks - hpo_toks - panel_toks - doc_toks

    catalog: dict[str, dict] = {}
    catalog.update(lookup_umls_cuis(umls_toks))
    catalog.update(lookup_wordnet_tokens(wn_toks))

    # Document figure / table panel designators (`wdoc:panel_*` in `wrn-doc-panels.esl`)
    if panel_toks and DOC_PANELS_ESL.exists():
        ptxt = DOC_PANELS_ESL.read_text()
        for blk in ptxt.split("\nresource wdoc:lex_"):
            if "lexicon:LexicalEntry" not in blk:
                continue
            sem_m = re.search(r"urn:eigenius:pub:wrn-doc:(panel_[A-Za-z0-9_]+)", blk)
            if not sem_m or sem_m.group(1) not in panel_toks:
                continue
            ptok = sem_m.group(1)
            form_m = re.search(r'lexicon:form\s*=\s*"((?:[^"\\]|\\.)*)"', blk)
            desc_m = re.search(r'core:description\s*=\s*"((?:[^"\\]|\\.)*)"', blk)
            form = form_m.group(1).replace('\\"', '"') if form_m else ptok
            desc = desc_m.group(1).replace('\\"', '"') if desc_m else f"{form} in Chan et al. (2019)."
            is_tbl = "table" in ptok
            catalog[ptok] = {
                "kind": "doc",
                "source": "Publication Table" if is_tbl else "Publication Figure",
                "code": f"wdoc:{ptok}",
                "label": form,
                "pos": "supplementary table" if is_tbl else "figure panel",
                "gloss": desc,
                "url": "https://pmc.ncbi.nlm.nih.gov/articles/PMC6580861/",
                "url_label": "PMC6580861",
            }

    # HPO lookup
    if hpo_toks and HPO_JSON.exists():
        hp_data = json.loads(HPO_JSON.read_text())
        for g in hp_data.get("graphs", []):
            for node in g.get("nodes", []):
                nid = (node.get("id") or "").rsplit("/", 1)[-1]
                if nid in hpo_toks:
                    hp_code = nid.replace("_", ":")
                    defn = ((node.get("meta") or {}).get("definition") or {}).get("val") or ""
                    catalog[nid] = {
                        "kind": "hpo",
                        "source": "HPO",
                        "code": hp_code,
                        "label": node.get("lbl") or hp_code,
                        "pos": "Human Phenotype",
                        "gloss": defn or f"Human Phenotype Ontology term {hp_code}.",
                        "url": f"https://hpo.jax.org/browse/term/{hp_code}",
                        "url_label": "HPO Browser",
                    }

    # Document-local (`doc:ni_*`, `doc:class_*`, `doc:unk_*`) + post-parse aligned domain entities
    doc_forms: dict[str, tuple[str, str]] = {}
    if PROSE_CLAIMS_ESL.exists():
        esl_txt = PROSE_CLAIMS_ESL.read_text()
        for blk in esl_txt.split("\nresource doc:"):
            if "lexicon:LexicalEntry" not in blk:
                continue
            sem_m = re.search(r'urn:eigenius:doc:([A-Za-z0-9_]+)', blk)
            if not sem_m:
                continue
            dtok = sem_m.group(1)
            if dtok not in doc_toks:
                continue
            form_m = re.search(r'lexicon:form\s*=\s*"((?:[^"\\]|\\.)*)"', blk)
            desc_m = re.search(r'core:description\s*=\s*"((?:[^"\\]|\\.)*)"', blk)
            form = form_m.group(1).replace('\\"', '"') if form_m else ""
            desc = desc_m.group(1).replace('\\"', '"') if desc_m else ""
            prev_f, prev_d = doc_forms.get(dtok, ("", ""))
            doc_forms[dtok] = (form or prev_f, desc or prev_d)

    for dtok in sorted(doc_toks):
        form, desc = doc_forms.get(dtok, ("", ""))
        ent = doc_to_entity.get(dtok)
        if ent:
            u1, l1, u2, l2 = entity_external_links(ent)
            cls_list = [c for c in ent.get("classes", []) if c != "lexicon:Entity"]
            cls_lbl = (cls_list[0].split(":")[-1] if cls_list else "Entity")
            entry: dict = {
                "kind": "doc",
                "source": "Domain Entity",
                "code": ent["curie"],
                "label": ent.get("short_name") or form or dtok,
                "pos": cls_lbl,
                "gloss": ent.get("description") or desc or f"Aligned domain entity {ent['curie']}.",
            }
            if u1 and l1:
                entry["url"] = u1
                entry["url_label"] = l1
            if u2 and l2:
                entry["alt_url"] = u2
                entry["alt_label"] = l2
            catalog[dtok] = entry
        else:
            fallback_lbl = form or re.sub(r"^(?:ni|class|unk)_", "", dtok).replace("_", " ")
            kind_tag = (
                "abbreviation"
                if dtok.startswith("class_")
                else "named individual"
                if dtok.startswith("ni_")
                else "scientific term"
            )
            catalog[dtok] = {
                "kind": "doc",
                "source": "Document Glossary",
                "code": f"doc:{dtok}",
                "label": fallback_lbl,
                "pos": kind_tag,
                "gloss": desc or f"Document-scoped {kind_tag} (“{fallback_lbl}”) in Chan et al. (2019).",
            }

    return catalog


STATUS_ORDER = ["declared", "derived", "verified", "observed"]


def main() -> None:
    gi = json.loads(GROUNDING_INDEX_JSON.read_text())
    supp_by_ccle, supp_rows = load_supp_table_1()
    volcano_ach, recq_summary = load_achilles_volcano_and_recq(supp_by_ccle)
    volcano_drv = load_drive_volcano(supp_by_ccle)
    samplesets = parse_samplesets(PLANS_ESL.read_text())
    xenograft_mice, km12_guides = parse_xenograft_and_km12_tables(PROG_INPUTS_ESL.read_text())

    if_ed5_summary = summarize_per_cell_csv("if_ed5_long.csv")
    gh2ax_int_summary = summarize_per_cell_csv("gh2ax_intensity_long.csv")
    foci_53bp1_summary = summarize_per_cell_csv("foci_53bp1_long.csv")
    patm_summary = summarize_per_cell_csv("patm_foci_long.csv")

    plots = build_plots(
        supp_rows,
        volcano_ach,
        volcano_drv,
        recq_summary,
        samplesets,
        xenograft_mice,
        km12_guides,
        if_ed5_summary,
        gh2ax_int_summary,
        foci_53bp1_summary,
        patm_summary,
    )

    # Map units to discrepancies
    disc_by_unit: dict[str, str] = {}
    for d in DISCREPANCIES:
        for uc in d["related_units"]:
            disc_by_unit.setdefault(uc, d["id"])

    # Collect grounded units per thread and enrich compact unit records
    units_by_thread: dict[str, list[dict]] = {tid: [] for tid in NODE_SPECS}
    compact_units: list[dict] = []

    for u in gi["units"]:
        uid = u["unit_curie"]
        tids: list[str] = []
        for c in u["claims"]:
            g = c.get("grounding")
            if g and g["thread_id"] not in tids:
                tids.append(g["thread_id"])

        primary_tid = tids[0] if tids else None
        # Ground kinds of the unit's sentences (build_claim_bridges.py, GROUND KINDS).
        #   chain     grounded on an evidence thread alone: the thread's status, and
        #             Unsupported if the reader switches a thread it depends on off.
        #   citation  grounded on a literature warrant: Declared, independent of every thread.
        #   authors   the authors' statement: Declared, independent of every thread.
        grounds = [c["grounding"] for c in u["claims"] if c.get("grounding")]
        depends = sorted({t for g in grounds for t in g["depends"]})
        # A unit with several chain sentences takes the weakest of their statuses. The order
        # counts what is declared: a bare declaration, then a declared external program or
        # mixed synthesis over data, then a kernel-recomputed plan over data, then data alone.
        # Each chain sentence carries the status read off its own grounds term.
        statuses = [g["status"] for g in grounds if g["ground_kind"] == "chain"]
        citations = sorted({g["reference_label"] for g in grounds if g["ground_kind"] == "citation"}, key=int)
        if u["certification_status"] == "exempt":
            wcat, basis = "exempt", None
        elif u["certification_status"] == "open_cut":
            wcat, basis = "cut", None
        elif statuses:
            wcat = min(statuses, key=STATUS_ORDER.index)
            basis = "Deduction" if wcat == "declared" else None
        elif citations:
            wcat, basis = "declared", "Citation " + ", ".join(f"[{c}]" for c in citations)
        else:
            wcat, basis = "declared", "Authors"

        for tid in tids:
            if tid in units_by_thread:
                units_by_thread[tid].append(
                    {
                        "unit_curie": uid,
                        "locator": u["locator"],
                        "prose": u["original_prose"][:140] + ("..." if len(u["original_prose"]) > 140 else ""),
                    }
                )

        compact_claims = []
        for c in u["claims"]:
            g = c.get("grounding")
            cc: dict = {
                "ord": c["cnl_ordinal"],
                "cnl": c["cnl_text"],
                "status": c["status"],
                "curie": c["claim_curie"],
                "sem": c.get("surface_sem"),
                "gloss": c.get("gloss"),
                "rank": c.get("rank_info"),
                "entities": c.get("resolved_entities", []),
            }
            if g:
                cc["thread"] = g["thread_id"]
                cc["ground"] = g["ground_kind"]
                for key, field in (("reading", "reading_curie"), ("readout", "readout_curie"), ("citing", "citing_curie"), ("ref", "reference_label")):
                    if g.get(field):
                        cc[key] = g[field]
                cc["concl"] = g["conclusion_curie"]
                cc["premise"] = g["premise"]
            if "compression" in c:
                cc["compression"] = c["compression"]
            if "compressed_into" in c:
                cc["compressed_into"] = c["compressed_into"]
            if "non_droppable_qualifier_for" in c:
                cc["qualifier_for"] = c["non_droppable_qualifier_for"]
            compact_claims.append(cc)

        cu: dict = {
            "id": uid,
            "para": u["para_curie"],
            "sec": u["section_curie"],
            "role": u["block_role"],
            "loc": u["locator"],
            "prose": u["original_prose"],
            "cert": u["certification_status"],
            "warrant": wcat,
            "threads": tids,
            "depends": depends,
            "basis": basis,
            "xrefs": u["xrefs"],
            "claims": compact_claims,
        }
        if uid in disc_by_unit:
            cu["disc"] = disc_by_unit[uid]
        if "exemption" in u:
            cu["exemption"] = u["exemption"]
        compact_units.append(cu)

    # Assemble 28 argument nodes & directed edges
    arg_nodes: list[dict] = []
    arg_edges: list[dict] = []
    all_warrants: dict[str, dict] = {}

    for tid, spec in NODE_SPECS.items():
        tmeta = gi["evidence_threads"][tid]
        for lane in spec["lanes"]:
            for w in lane["warrants"]:
                all_warrants[w["id"]] = {
                    "id": w["id"],
                    "label": w["label"],
                    "desc": w["desc"],
                    "node_id": tid,
                }
            for req in lane["requires"]:
                edge = {"source": req, "target": tid, "lane_id": lane["id"]}
                if edge not in arg_edges:
                    arg_edges.append(edge)

        plot_obj = plots.get(spec["plot_id"], {}) if spec.get("plot_id") else {}
        arg_nodes.append(
            {
                "id": tid,
                "code": spec["code"],
                "title": spec["title"],
                "stage": spec["stage"],
                # Read off the thread's grounds term by build_claim_bridges.thread_status.
                "warrant": tmeta["status"],
                "rejected": spec.get("is_rejected_hypothesis", False),
                "discrepancy_id": spec.get("discrepancy_id"),
                "label": tmeta["label"],
                "tier": tmeta["tier"],
                "chain_anchor": tmeta["chain_anchor"],
                "premise": tmeta["premise"],
                "leaves": tmeta["leaves"],
                "plot_id": spec["plot_id"],
                "sha256": plot_obj.get("sha256", ""),
                "metrics": spec["metrics"],
                "lanes": spec["lanes"],
                "unit_count": len(units_by_thread[tid]),
                "units": units_by_thread[tid],
            }
        )

    # Enrich cell-line profiles with Supp Table 1 MSI/MMR/TP53/MS-deletions
    enriched_cells: list[dict] = []
    for cl in gi["cell_lines"]:
        row = supp_by_ccle.get(cl.get("ccle_name", ""), {})
        ec = dict(cl)
        ec["msi_status"] = row.get("CCLE_MSI", "N/A")
        ec["gdsc_msi"] = row.get("GDSC_MSI", "N/A")
        ec["tp53_status"] = row.get("TP53_status", "N/A")
        ec["mmr_loss_gene"] = row.get("MMR_loss_gene", "none")
        ec["ms_deletions"] = safe_float(row.get("ms_deletions_normed"))
        enriched_cells.append(ec)

    lexicon_catalog = build_lexicon_catalog(compact_units, gi)

    bundle = {
        "schema_version": "1.1.0",
        "publication": gi["publication"],
        "metrics": gi["metrics"],
        "default_unit": "wdoc:u0019",  # Flagship two-screen WRN #1 discovery paragraph (#body.p2.s0)
        "stages": STAGE_DEFS,
        "argument_nodes": arg_nodes,
        "argument_edges": arg_edges,
        "warrants": all_warrants,
        "discrepancies": DISCREPANCIES,
        "sections": gi["sections"],
        "paragraphs": gi["paragraphs"],
        "units": compact_units,
        "plots": plots,
        "samplesets": samplesets,
        "cell_lines": enriched_cells,
        "entities": gi["entities"],
        "lexicon": lexicon_catalog,
        "bibliography": gi["bibliography"],
        "pinned_files": gi["pinned_files"],
    }

    OUT_WEBSITE_JSON.parent.mkdir(parents=True, exist_ok=True)
    OUT_WEBSITE_JSON.write_text(json.dumps(bundle, separators=(",", ":")) + "\n")
    size_mb = OUT_WEBSITE_JSON.stat().st_size / (1024 * 1024)
    print(f"Wrote {OUT_WEBSITE_JSON.relative_to(REPO_ROOT)} ({size_mb:.2f} MiB)")
    print(f"  Argument nodes : {len(arg_nodes)} across {len(STAGE_DEFS)} stages ({len(arg_edges)} edges, {len(all_warrants)} atomic warrants)")
    print(f"  Discrepancies  : {len(DISCREPANCIES)} ({', '.join(d['id'] for d in DISCREPANCIES)})")
    print(f"  Plots          : {len(plots)} real empirical datasets")
    print(f"  SampleSets     : {len(samplesets)} in-kernel SampleSetResources")
    print(f"  Lexicon entries: {len(lexicon_catalog)} resolved symbols (UMLS, WordNet 3.0, HPO, Document)")
    print(f"  Units          : {len(compact_units)} ({sum(len(u['claims']) for u in compact_units)} CNL claims)")


if __name__ == "__main__":
    main()
