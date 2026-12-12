#!/usr/bin/env python3
"""Prepare inputs for recompute.R and print the ED Fig. 6a/6d pan-nuclear table.

Reads the pinned Source Data workbooks in ../data/slices with a standard-library
xlsx reader (no type coercion, so values such as 9.19E-2 keep their exponent) and
writes tidy CSVs to the output directory:

  ed3b_day10.csv  ED Fig. 3b day-10 relative viability, all four cell lines
                  ("ED Fig 3b" relative-ratio rows): cell_line, guide, rep, value
  ed10_long.csv   ED Fig. 10 viability ("ED Fig 10c") and clonogenic staining
                  ("ED Fig 10f") blocks: sheet, block, title, guide, rep, raw, norm

Usage: python3 -I prepare.py <out_dir>
"""

from __future__ import annotations

import csv
import re
import sys
import xml.etree.ElementTree as ET
import zipfile
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
SLICES = HERE.parent / "data" / "slices"
NS = {
    "m": "http://schemas.openxmlformats.org/spreadsheetml/2006/main",
    "r": "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
}


def read_xlsx(path: Path) -> dict[str, dict[tuple[int, int], str]]:
    """Return {sheet name: {(row, col): cell text}}; rows and columns count from 1."""
    z = zipfile.ZipFile(path)
    shared: list[str] = []
    if "xl/sharedStrings.xml" in z.namelist():
        for si in ET.fromstring(z.read("xl/sharedStrings.xml")).findall("m:si", NS):
            shared.append("".join(t.text or "" for t in si.iter(f"{{{NS['m']}}}t")))
    wb = ET.fromstring(z.read("xl/workbook.xml"))
    rels = ET.fromstring(z.read("xl/_rels/workbook.xml.rels"))
    target = {r.get("Id"): r.get("Target") for r in rels}
    out: dict[str, dict[tuple[int, int], str]] = {}
    for s in wb.find("m:sheets", NS):
        t = target[s.get(f"{{{NS['r']}}}id")].lstrip("/")
        t = t if t.startswith("xl/") else "xl/" + t
        cells: dict[tuple[int, int], str] = {}
        for c in ET.fromstring(z.read(t)).iter(f"{{{NS['m']}}}c"):
            v, inline = c.find("m:v", NS), c.find("m:is", NS)
            if v is None and inline is None:
                continue
            if c.get("t") == "s":
                val = shared[int(v.text)]
            elif c.get("t") == "inlineStr":
                val = "".join(x.text or "" for x in inline.iter(f"{{{NS['m']}}}t"))
            else:
                val = v.text
            letters = re.match(r"[A-Z]+", c.get("r")).group(0)
            col = 0
            for ch in letters:
                col = col * 26 + ord(ch) - 64
            cells[(int(c.get("r")[len(letters):]), col)] = val
        out[s.get("name")] = cells
    return out


def write_ed3b(out: Path) -> None:
    """Day-10 relative-ratio rows of each cell-line block, located by their own labels."""
    sh = read_xlsx(SLICES / "wrn_sourcedata_EDFig3_MOESM6.xlsx")["ED Fig 3b"]
    starts = [c for (r, c), v in sorted(sh.items()) if r == 1 and v]
    day10 = next(r for (r, c), v in sh.items() if c == starts[0] and v == "Day 10")
    with (out / "ed3b_day10.csv").open("w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["cell_line", "guide", "rep", "value"])
        for c0 in starts:
            assert sh[(day10, c0)] == "Day 10", (c0, sh.get((day10, c0)))
            guides = {c: sh[(day10 + 1, c)] for c in range(c0 + 1, c0 + 8)}
            first = next(r for r in range(day10 + 2, day10 + 40)
                         if sh.get((r, 1), "").startswith("Relative ratio"))
            for k in range(6):
                assert sh[(first + k, c0)] == f"Value  {k + 1}", sh.get((first + k, c0))
                for c, g in guides.items():
                    w.writerow([sh[(1, c0)], g, k + 1, sh[(first + k, c)]])
            assert sh[(first + 6, c0)] == "mean day 10"


def write_ed10(out: Path) -> None:
    wb = read_xlsx(SLICES / "wrn_sourcedata_EDFig10_MOESM12.xlsx")
    with (out / "ed10_long.csv").open("w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["sheet", "block", "title", "guide", "rep", "raw", "norm"])
        for sheet, nrep in (("ED Fig 10c", 6), ("ED Fig 10f", 3)):
            c = wb[sheet]
            maxr = max(r for r, _ in c)
            maxc = max(cc for _, cc in c)
            titles = [r for r in range(1, maxr + 1) if (c.get((r, 3)) or "").startswith("HCT116")]
            for bi, tr in enumerate(titles):
                guides = {cc: c[(tr + 1, cc)] for cc in range(3, maxc + 1) if c.get((tr + 1, cc))}
                end = titles[bi + 1] if bi + 1 < len(titles) else maxr + 1
                rows = [r for r in range(tr + 2, end) if c.get((r, 3))]
                # Data rows by position, not by the column-B labels (which are offset
                # by two rows in the third viability block): nrep raw rows, mean,
                # mean normalized to shRFP, then nrep normalized rows.
                raw, norm = rows[:nrep], rows[nrep + 2 : nrep + 2 + nrep]
                for cc, g in guides.items():
                    for k in range(nrep):
                        w.writerow([sheet, bi + 1, c[(tr, 3)], g, k + 1, c[(raw[k], cc)], c[(norm[k], cc)]])


def print_ed6_pannuclear() -> None:
    wb = read_xlsx(SLICES / "wrn_sourcedata_EDFig6_MOESM9.xlsx")
    acc: dict[tuple[str, str], dict] = defaultdict(lambda: {"n": 0, "pan": 0, "foci": [], "pan_int": [], "other_int": [], "pan_with_foci": 0})
    for sheet in ("ED Fig 6a", "ED Fig 6d"):
        c = wb[sheet]
        maxr = max(r for r, _ in c)
        maxc = max(cc for _, cc in c)
        stop = min([cc for (_, cc), v in c.items() if v and "number of cells" in v.lower()] or [maxc + 1])
        line = None
        for cc in range(1, stop):
            if c.get((2, cc)):
                line = c[(2, cc)]
            guide = c.get((3, cc))
            if guide not in ("sgCh2-2", "sgWRN2", "sgWRN3"):
                continue
            for r in range(5, maxr + 1):
                pan = (c.get((r, cc + 1)) or "").strip().upper()
                if pan not in ("YES", "NO"):
                    continue
                e = acc[(line, guide)]
                e["n"] += 1
                intensity = float(c[(r, cc)])
                if pan == "YES":
                    e["pan"] += 1
                    e["pan_int"].append(intensity)
                    e["pan_with_foci"] += c.get((r, cc + 2)) not in (None, "")
                else:
                    e["other_int"].append(intensity)
                    e["foci"].append(float(c[(r, cc + 2)]))
    print("== Observation 4: ED Fig. 6a/6d pan-nuclear gH2AX (MOESM9)")
    print(f"{'line':6} {'guide':8} {'cells':>6} {'pan-nuclear':>11} {'mean foci (non-pan)':>20} {'pan rows with foci':>19}")
    for (line, guide), e in sorted(acc.items()):
        print(f"{line:6} {guide:8} {e['n']:6d} {100 * e['pan'] / e['n']:10.1f}% {sum(e['foci']) / len(e['foci']):20.2f} {e['pan_with_foci']:19d}")
    pan_min = min(x for e in acc.values() for x in e["pan_int"])
    other_max = max(x for e in acc.values() for x in e["other_int"])
    print(f"min intensity of pan-nuclear cells: {pan_min:g}; max intensity of other cells: {other_max:g}")


def main() -> int:
    if len(sys.argv) != 2:
        sys.stderr.write(__doc__)
        return 2
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    write_ed3b(out)
    write_ed10(out)
    print_ed6_pannuclear()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
