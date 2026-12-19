#!/usr/bin/env python3
"""Assemble and lint the full WRN Controlled-English (CNL) corpus in argument order.

Reads `wrn-document-model.json` and joins:
  - `c01_abstract_and_body.py`        (102 units: Abstract + Letter Body p0..p15)
  - `c02_figure_legends.py`           (188 units: Figs. 1..4 + Extended Data Figs. 1..10)
  - `c03_methods_and_availability.py` (241 units: 25 Methods subsections + Availability + Supplements)

Enforces 100% coverage across all 531 JATS `enc:DiscourseUnit`s plus R1/R2/R3 lints, and writes:
  - `cnl-sentences.txt`  (1 CNL sentence per line, in argument order)
  - `doc-unit-map.tsv`   (`1..N <TAB> urn:eigenius:pub:wrn-doc:uNNNN` for `prose-to-esl --doc-unit-map`)
  - `cnl-alignment.json` (bidirectional prose <-> CNL <-> locator/offset/<xref> index for UI & Phase 2)
"""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Dict, List

from c01_abstract_and_body import ABSTRACT_AND_BODY_CNL
from c02_figure_legends import FIGURE_LEGENDS_CNL
from c03_methods_and_availability import METHODS_AND_AVAILABILITY_CNL

PROSE_DIR = Path(__file__).resolve().parent
DOC_JSON = PROSE_DIR / "wrn-document-model.json"
OUT_CNL = PROSE_DIR / "cnl-sentences.txt"
OUT_MAP = PROSE_DIR / "doc-unit-map.tsv"
OUT_ALIGN = PROSE_DIR / "cnl-alignment.json"

MAX_TOKENS = 30  # Strictly < 31 tokens per `docs/method/controlled-english-style-guide.md` R1.


def expand_curie(curie: str) -> str:
    if curie.startswith("wdoc:"):
        return "urn:eigenius:pub:wrn-doc:" + curie[len("wdoc:") :]
    return curie


def lint_sentence(locator: str, s: str) -> List[str]:
    errs: List[str] = []
    if s != s.strip() or "  " in s:
        errs.append(f"{locator}: leading/trailing/double whitespace in {s!r}")
    if not s.endswith("."):
        errs.append(f"{locator}: does not end with period: {s!r}")
    toks = s.split()
    if len(toks) > MAX_TOKENS:
        errs.append(f"{locator}: {len(toks)} tokens exceeds R1 budget ({MAX_TOKENS}): {s!r}")
    for bad in (":", ";", "(", ")", "[", "]", "—", "and/or"):
        if bad in s:
            errs.append(f"{locator}: contains banned token {bad!r}: {s!r}")
    if ", and " in s or ", or " in s:
        errs.append(f"{locator}: contains Oxford comma before conjunction: {s!r}")
    if re.search(r"\b(?:since|when|until)\b", s, re.I):
        errs.append(f"{locator}: contains unsupported temporal subordinator: {s!r}")
    if re.match(r"^If\b", s):
        errs.append(f"{locator}: fronted conditional `If ...` (put `if` clause second): {s!r}")
    if re.match(r"^So\b", s):
        errs.append(f"{locator}: sentence-initial `So` (use `Therefore,` or `Hence,`): {s!r}")
    if re.search(r"\b[Pp]anels? [a-h]\b", s):
        errs.append(
            f"{locator}: a panel letter names a panel only inside its own legend; "
            f"write the panel with its figure (`Figure 1b`): {s!r}"
        )
    return errs


def main() -> None:
    doc = json.loads(DOC_JSON.read_text())
    merged: Dict[str, List[str]] = {}
    for part_name, part in [
        ("c01_abstract_and_body", ABSTRACT_AND_BODY_CNL),
        ("c02_figure_legends", FIGURE_LEGENDS_CNL),
        ("c03_methods_and_availability", METHODS_AND_AVAILABILITY_CNL),
    ]:
        overlap = set(merged).intersection(part)
        if overlap:
            raise SystemExit(f"Duplicate locators in {part_name}: {sorted(overlap)}")
        merged.update(part)

    doc_locators = [u["locator"] for u in doc["units"]]
    missing = [loc for loc in doc_locators if loc not in merged]
    extra = sorted(set(merged) - set(doc_locators))
    if missing or extra:
        raise SystemExit(
            f"Locator mismatch! missing={len(missing)} ({missing[:10]}), extra={len(extra)} ({extra[:10]})"
        )

    lint_errors: List[str] = []
    cnl_lines: List[str] = []
    map_lines: List[str] = []
    align_units: List[dict] = []

    for u in doc["units"]:
        loc = u["locator"]
        sents = merged[loc]
        if not sents:
            lint_errors.append(f"{loc}: empty CNL list")
        full_unit_iri = expand_curie(u["unit_iri"])
        unit_cnl_records: List[dict] = []
        for s in sents:
            lint_errors.extend(lint_sentence(loc, s))
            ordinal = len(cnl_lines) + 1
            cnl_lines.append(s)
            map_lines.append(f"{ordinal}\t{full_unit_iri}")
            unit_cnl_records.append({
                "cnl_ordinal": ordinal,
                "cnl_text": s,
                "token_count": len(s.split()),
            })
        align_units.append({
            "unit_curie": u["unit_iri"],
            "unit_iri": full_unit_iri,
            "para_curie": u["para_iri"],
            "section_curie": u["section_iri"],
            "stage_id": u["stage_id"],
            "block_role": u["block_role"],
            "locator": loc,
            "span_start": u["span_start"],
            "span_end": u["span_end"],
            "original_prose": u["prose"],
            "xrefs": u["xrefs"],
            "cnl": unit_cnl_records,
        })

    if lint_errors:
        for e in lint_errors[:40]:
            print("LINT ERROR:", e)
        raise SystemExit(f"Aborted: {len(lint_errors)} CNL lint error(s).")

    OUT_CNL.write_text("\n".join(cnl_lines) + "\n")
    OUT_MAP.write_text("\n".join(map_lines) + "\n")
    OUT_ALIGN.write_text(
        json.dumps(
            {
                "document_iri": doc["document_iri"],
                "work_iri": doc["work_iri"],
                "source_unit_count": len(doc["units"]),
                "cnl_sentence_count": len(cnl_lines),
                "units": align_units,
            },
            indent=2,
        )
        + "\n"
    )

    lengths = sorted(len(s.split()) for s in cnl_lines)
    median_len = lengths[len(lengths) // 2]
    max_len = lengths[-1]
    print(
        f"OK: {len(doc['units'])}/531 discourse units -> {len(cnl_lines)} CNL sentences "
        f"(median {median_len} tokens, max {max_len} tokens, 0 lint errors)."
    )


if __name__ == "__main__":
    main()
