#!/usr/bin/env python3
"""Generate `wrn-doc-panels.esl`: document-local figure, panel, and table designators
for Chan et al., Nature 2019 (PMC6580861).

Types each figure/panel designator (`Figure 3a`, `Extended Data Figure 1a`, `panel g`)
as an instance of WordNet `wn:n06999647` ("a diagram or picture illustrating textual
material") and each table designator (`Supplementary Table 1`) as `wn:n08266235`
("a set of data arranged in rows and columns"), with multiword `cat_np(..., lexicon:sg)`
lexical entries so panel labels (`1a`, `3a`, `2c`, `g`) never decompose into unrelated
UMLS/WordNet single-token homographs.
"""

from __future__ import annotations

import re
from pathlib import Path

PROSE_DIR = Path(__file__).resolve().parent
CNL_PATH = PROSE_DIR / "cnl-sentences.txt"
OUT_ESL = PROSE_DIR / "wrn-doc-panels.esl"

WN_FIGURE_CLASS = "wn:n06999647"
WN_TABLE_CLASS = "wn:n08266235"


def slugify(surface: str) -> str:
    s = surface.lower()
    s = s.replace("extended data figure", "ed_fig")
    s = s.replace("supplementary table", "supp_table")
    s = s.replace("figure", "fig")
    s = re.sub(r"[^a-z0-9]+", "_", s).strip("_")
    return s


def main() -> None:
    cnl = CNL_PATH.read_text()
    raw_figs = set(re.findall(r"(?:Extended Data )?Figure \d+[a-z]?", cnl))
    raw_tables = set(re.findall(r"Supplementary Table \d+", cnl))
    raw_panels = {f"panel {m.group(1).lower()}" for m in re.finditer(r"\bpanel\s+([a-z])\b", cnl, re.I)}

    entries: list[tuple[str, str, str]] = []
    for surf in sorted(raw_figs):
        entries.append((surf, WN_FIGURE_CLASS, f"{surf} of Chan et al., Nature 2019 (PMC6580861)."))
    for surf in sorted(raw_tables):
        entries.append((surf, WN_TABLE_CLASS, f"{surf} of Chan et al., Nature 2019 (PMC6580861)."))
    for surf in sorted(raw_panels):
        label = surf[0].upper() + surf[1:]
        entries.append((surf, WN_FIGURE_CLASS, f"{label} within a figure legend of Chan et al., Nature 2019 (PMC6580861)."))

    lines = [
        "// Document-local figure, panel, and supplementary-table lexical entries for",
        "// Chan et al., Nature 2019 (PMC6580861). Generated deterministically by build_doc_panels.py.",
        "",
        'namespace core    = "urn:eigenius:core";',
        'namespace lexicon = "urn:eigenius:lexicon";',
        'namespace wn      = "urn:eigenius:wn";',
        'namespace wdoc    = "urn:eigenius:pub:wrn-doc";',
        "",
    ]

    for surf, wn_cls, desc in entries:
        slug = slugify(surf)
        ent_curie = f"wdoc:panel_{slug}"
        ent_iri = f"urn:eigenius:pub:wrn-doc:panel_{slug}"
        lex_curie = f"wdoc:lex_panel_{slug}"
        lines.extend([
            f"resource {ent_curie} : {wn_cls} {{",
            f'    core:short_name  = "panel_{slug}";',
            f'    core:description = "{desc}";',
            "}",
            "",
            f"resource {lex_curie} : lexicon:LexicalEntry {{",
            f'    core:description = "{desc}";',
            "    lexicon:cat = type_expr(",
            f"        lexicon:cat_np({wn_cls}, lexicon:sg)",
            "    );",
            f'    lexicon:form = "{surf}";',
            f'    lexicon:sem = "{ent_iri}";',
            "    lexicon:sem_type = type_expr(",
            f"        {wn_cls}",
            "    );",
            f'    lexicon:sense = "{ent_curie}";',
            "}",
            "",
        ])

    OUT_ESL.write_text("\n".join(lines))
    print(f"Wrote {OUT_ESL.name}: {len(entries)} panel/table designators ({len(entries) * 2} resources).")


if __name__ == "__main__":
    main()
