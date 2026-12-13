#!/usr/bin/env python3
"""Build the D101 JATS document model (`wrn-document-model.esl` + `wrn-document-model.json`)
for Chan et al., Nature 2019 (PMC6580861) in argument-following order.

Reads `../data/slices/PMC6580861.xml` directly (native JATS XML):
  - Organizes `enc:body` into the paper's 6 argument stages (Abstract, Stage 1 Discovery,
    Stage 2 Validation & In Vivo, Stage 3 Mechanism, Stage 4 Paralog & MMR Dissection,
    Stage 5 Synthesis) with each Figure / Extended Data Figure caption placed immediately
    alongside the body paragraphs that invoke it, followed by Methods (25 subsections) and
    Data/Code Availability.
  - Emits `enc:Back` (`wdoc:reflist`) with all 49 JATS `<ref>` bibliography works (`wdoc:work_R1`..`R49`).
  - Splits paragraphs into clean sentence-level `enc:DiscourseUnit`s (`wdoc:u0000`..`wdoc:uNNNN`)
    with exact character offsets (`enc:span_start`, `enc:span_end`) into the normalized document text
    and XPointer/JATS locators (`enc:locator`).
  - Extracts all native JATS `<xref>` elements (`bibr`, `fig`, `supplementary-material`) as
    `enc:ReferenceSpan` resources linking each `wdoc:uNNNN` to its cited figure, supplement, or work.
  - Also writes `wrn-document-model.json` for downstream CNL generation and the interactive UI.
"""

from __future__ import annotations

import hashlib
import json
import re
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Dict, List, Optional, Tuple

PROSE_DIR = Path(__file__).resolve().parent
WRN_DIR = PROSE_DIR.parent
XML_PATH = WRN_DIR / "data/slices/PMC6580861.xml"
# Nature published the article online on this date.
PUBLISHED = "2019-04-10T00:00:00Z"
OUT_ESL = PROSE_DIR / "wrn-document-model.esl"
OUT_JSON = PROSE_DIR / "wrn-document-model.json"

# Abbreviations that end with a period but do NOT end a sentence when followed by a word/number.
ABBREV_RE = re.compile(
    r"\b(?:Fig|Figs|Extended Data Fig|Extended Data Figs|Suppl|Ref|Refs|al|vs|etc|e\.g|i\.e|"
    r"ca|approx|Dr|Prof|Inc|Corp|Ltd|Co|St|Mt|No|Vol|pp|ed|eds)\.$",
    re.I,
)


def esc(s: str) -> str:
    return s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", " ").replace("\r", " ")


def slug(s: str) -> str:
    return re.sub(r"[^a-z0-9]+", "_", s.lower()).strip("_")[:48] or "untitled"


def sha256_file(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def extract_para_text_and_xrefs(el: ET.Element) -> Tuple[str, List[dict]]:
    """Extract normalized plain text of a JATS `<p>` or `<title>`, recording exact character
    intervals `(start, end)` of every `<xref>` inside the returned normalized text."""
    # Emit sentinel markers around <xref> so whitespace normalization preserves exact offsets.
    xref_meta: List[dict] = []
    chunks: List[str] = []

    def walk(e: ET.Element) -> None:
        if e.tag == "xref":
            idx = len(xref_meta)
            rt = e.get("ref-type", "")
            rid = e.get("rid", "")
            inner = "".join(e.itertext()).strip()
            disp = f"[{inner}]" if rt == "bibr" else inner
            xref_meta.append({"ref_type": rt, "rid": rid, "surface": disp})
            chunks.append(f"\x00XSTART_{idx}\x00{disp}\x00XEND_{idx}\x00")
            return
        if e.tag in ("fig", "table-wrap", "supplementary-material"):
            return
        if e.text:
            chunks.append(e.text)
        for c in e:
            walk(c)
            if c.tail:
                chunks.append(c.tail)

    walk(el)
    raw = "".join(chunks)
    # Collapse whitespace outside sentinels
    norm_chars: List[str] = []
    pos = 0
    token_re = re.compile(r"\x00X(START|END)_(\d+)\x00")
    spans: Dict[int, List[int]] = {}
    last = 0
    for m in token_re.finditer(raw):
        seg = raw[last : m.start()]
        for ch in seg:
            if ch.isspace():
                if norm_chars and norm_chars[-1] != " ":
                    norm_chars.append(" ")
            else:
                norm_chars.append(ch)
        kind, idx_s = m.group(1), int(m.group(2))
        cur_off = len("".join(norm_chars))
        spans.setdefault(idx_s, [cur_off, cur_off])[0 if kind == "START" else 1] = cur_off
        last = m.end()
    tail_seg = raw[last:]
    for ch in tail_seg:
        if ch.isspace():
            if norm_chars and norm_chars[-1] != " ":
                norm_chars.append(" ")
        else:
            norm_chars.append(ch)

    full = "".join(norm_chars)
    lead_trim = len(full) - len(full.lstrip(" "))
    full = full.strip(" ")
    out_xrefs: List[dict] = []
    for idx, meta in enumerate(xref_meta):
        if idx in spans and meta["rid"]:
            s0 = max(0, spans[idx][0] - lead_trim)
            s1 = max(s0, min(len(full), spans[idx][1] - lead_trim))
            # Handle multi-rid attributes if present (e.g. rid="R1 R2")
            for single_rid in meta["rid"].split():
                out_xrefs.append({
                    "ref_type": meta["ref_type"],
                    "rid": single_rid,
                    "surface": meta["surface"],
                    "start": s0,
                    "end": s1,
                })
    return full, out_xrefs


def split_sentences_with_offsets(text: str) -> List[Tuple[str, int, int]]:
    """Split a paragraph's normalized text into `(sentence, start, end)` tuples, preserving
    abbreviations (`Fig.`, `et al.`, `e.g.`, `vs.`, single-letter initials) and parentheticals."""
    if not text:
        return []
    n = len(text)
    bounds: List[int] = [0]
    depth_paren = 0
    depth_brack = 0
    i = 0
    while i < n:
        ch = text[i]
        if ch == "(":
            depth_paren += 1
        elif ch == ")" and depth_paren > 0:
            depth_paren -= 1
        elif ch == "[":
            depth_brack += 1
        elif ch == "]" and depth_brack > 0:
            depth_brack -= 1
        elif ch in ".!?" and depth_paren == 0 and depth_brack == 0:
            # Look past closing quotes / citation brackets like `.[14]` or `.”`
            j = i + 1
            while j < n and (
                text[j] in '"\')”’'
                or (text[j] == "[" and "]" in text[j : j + 12])
            ):
                if text[j] == "[":
                    close_b = text.find("]", j)
                    if close_b != -1 and re.match(r"^\[[\d,\s–-]+\]$", text[j : close_b + 1]):
                        j = close_b + 1
                        continue
                    break
                j += 1
            # Must be followed by whitespace + uppercase/digit/Greek/quote
            if j < n and text[j] == " ":
                k = j + 1
                while k < n and text[k] == " ":
                    k += 1
                prefix = text[bounds[-1] : i + 1]
                # Skip abbreviations & single-letter initials (`E. M.`, `A.J.B.`)
                is_abbrev = bool(ABBREV_RE.search(prefix)) or bool(
                    re.search(r"(?:^|\s)[A-Z]\.$", prefix)
                )
                if not is_abbrev and k < n and (
                    text[k].isupper()
                    or text[k].isdigit()
                    or text[k] in "“\"'(γβα"
                    or bool(re.match(r"^[a-z](?:[–-][a-z])?,\s", text[k:]))
                    or bool(re.match(r"^[a-z]{1,4}[A-Z0-9_]", text[k:]))
                ):
                    bounds.append(k)
                    i = k
                    continue
        i += 1

    out: List[Tuple[str, int, int]] = []
    for idx, s0 in enumerate(bounds):
        s1 = bounds[idx + 1] if idx + 1 < len(bounds) else n
        sub = text[s0:s1].strip()
        if sub:
            real_s0 = text.find(sub, s0, s1 + 1)
            real_s1 = real_s0 + len(sub)
            out.append((sub, real_s0, real_s1))
    return out


def parse_bibliography(art: ET.Element) -> List[dict]:
    refs_out: List[dict] = []
    for ref in art.findall(".//ref-list/ref"):
        rid = ref.get("id", "")
        label = (ref.findtext("label") or "").strip().rstrip(".")
        authors = []
        for nm in ref.findall(".//name"):
            sur = (nm.findtext("surname") or "").strip()
            giv = (nm.findtext("given-names") or "").strip()
            if sur:
                authors.append(f"{sur} {giv}".strip())
        has_etal = ref.find(".//etal") is not None
        if len(authors) > 3:
            creator = f"{authors[0]}, et al."
        elif authors:
            creator = ", ".join(authors) + (", et al." if has_etal else "")
        else:
            creator = (ref.findtext(".//collab") or "Unknown").strip()
        title = re.sub(r"\s+", " ", "".join(ref.find(".//article-title").itertext()).strip()).rstrip(".") if ref.find(".//article-title") is not None else ""
        source = (ref.findtext(".//source") or "").strip()
        yr_txt = (ref.findtext(".//year") or "").strip()
        yr_m = re.search(r"\d{4}", yr_txt)
        year = int(yr_m.group(0)) if yr_m else None
        pmid = ""
        doi = ""
        for pid in ref.findall(".//pub-id"):
            ptype = pid.get("pub-id-type", "")
            val = (pid.text or "").strip()
            if ptype == "pmid":
                pmid = val
            elif ptype == "doi":
                doi = val
        refs_out.append({
            "rid": rid,
            "label": label,
            "creator": creator,
            "title": title or f"Reference {label or rid}",
            "container_title": source,
            "issued_year": year,
            "pmid": pmid,
            "doi": doi,
        })
    return refs_out


def main() -> None:
    if not XML_PATH.exists():
        raise SystemExit(f"Missing {XML_PATH}; run `bash data/fetch.sh` first.")

    xml_sha = sha256_file(XML_PATH)
    root = ET.parse(XML_PATH).getroot()
    art = root.find(".//article")
    assert art is not None

    doc_title = re.sub(
        r"\s+",
        " ",
        "".join(art.find("./front/article-meta/title-group/article-title").itertext()),
    ).strip()

    # Collect raw JATS blocks
    abs_ps = list(art.findall("./front/article-meta/abstract//p"))
    body = art.find("./body")
    assert body is not None
    body_ps = list(body.findall("./p"))

    methods_sec = None
    data_avail_sec = None
    for sec in body.findall("./sec"):
        st = "".join(sec.find("title").itertext()).strip() if sec.find("title") is not None else ""
        if "method" in st.lower():
            methods_sec = sec
        elif "availability" in st.lower() or "code" in st.lower():
            data_avail_sec = sec

    figs_by_id: Dict[str, ET.Element] = {f.get("id", ""): f for f in art.iter("fig") if f.get("id")}
    supps_by_id: Dict[str, ET.Element] = {
        s.get("id", ""): s for s in art.iter("supplementary-material") if s.get("id")
    }
    bib_refs = parse_bibliography(art)

    # Track global normalized document text & offsets
    doc_text_parts: List[str] = []
    cur_doc_offset = 0
    paragraphs_meta: List[dict] = []
    units_meta: List[dict] = []
    xrefs_meta: List[dict] = []

    p_counter = 0
    u_counter = 0

    def register_paragraph(
        el: ET.Element,
        jats_locator: str,
        stage_id: str,
        section_iri: str,
        block_role: str = "prose",
    ) -> str:
        nonlocal p_counter, u_counter, cur_doc_offset
        pid = f"wdoc:p{p_counter:04d}"
        p_counter += 1
        ptext, pxrefs = extract_para_text_and_xrefs(el)
        p_doc_start = cur_doc_offset
        doc_text_parts.append(ptext)
        cur_doc_offset += len(ptext) + 2  # "\n\n" separator in normalized document text

        sents = split_sentences_with_offsets(ptext)
        u_iris: List[str] = []
        for s_idx, (stext, s0, s1) in enumerate(sents):
            uid = f"wdoc:u{u_counter:04d}"
            u_counter += 1
            u_doc_start = p_doc_start + s0
            u_doc_end = p_doc_start + s1
            u_loc = f"#{jats_locator}.s{s_idx}"
            u_iris.append(uid)

            # Attach xrefs falling within [s0, s1]
            u_xrefs = []
            for xr in pxrefs:
                if xr["start"] >= s0 and xr["start"] < s1:
                    u_xrefs.append(xr)
                    xrefs_meta.append({
                        "unit_iri": uid,
                        "ref_type": xr["ref_type"],
                        "rid": xr["rid"],
                        "surface": xr["surface"],
                        "locator": f"{u_loc}@char={xr['start'] - s0},{xr['end'] - s0}",
                    })

            units_meta.append({
                "unit_iri": uid,
                "unit_index": u_counter - 1,
                "para_iri": pid,
                "section_iri": section_iri,
                "stage_id": stage_id,
                "jats_locator": jats_locator,
                "sentence_index_in_para": s_idx,
                "locator": u_loc,
                "span_start": u_doc_start,
                "span_end": u_doc_end,
                "prose": stext,
                "block_role": block_role,
                "xrefs": u_xrefs,
            })

        paragraphs_meta.append({
            "para_iri": pid,
            "section_iri": section_iri,
            "stage_id": stage_id,
            "jats_locator": jats_locator,
            "text": ptext,
            "units": u_iris,
        })
        return pid

    def build_figure_section(fig_id: str, stage_id: str) -> Tuple[str, dict]:
        fig = figs_by_id[fig_id]
        label = (fig.findtext("label") or fig_id).strip().rstrip(".")
        m = re.match(r"(Extended Data )?Fig(?:ure)?\.?\s*(\d+)", label, re.I)
        short_loc = (("ed-fig" if m.group(1) else "fig") + m.group(2)) if m else slug(label)
        sec_iri = f"wdoc:fig_{fig_id}"
        cap = fig.find("caption")
        children: List[str] = []
        cap_title = ""
        if cap is not None:
            t_el = cap.find("title")
            if t_el is not None:
                cap_title, _ = extract_para_text_and_xrefs(t_el)
                children.append(
                    register_paragraph(t_el, f"{short_loc}.p0", stage_id, sec_iri, block_role="figure_title")
                )
            for idx, cp in enumerate(cap.findall("p"), start=1):
                children.append(
                    register_paragraph(cp, f"{short_loc}.p{idx}", stage_id, sec_iri, block_role="figure_legend")
                )
        full_title = f"{label}: {cap_title}" if cap_title else label
        return sec_iri, {
            "section_iri": sec_iri,
            "title": full_title,
            "section_kind": "enc:sec_results",
            "children": children,
            "jats_id": fig_id,
            "short_loc": short_loc,
        }

    # ── Construct argument-ordered sections ──────────────────────────────────────────────────────
    sections_list: List[dict] = []
    top_body_iris: List[str] = []

    # 0. Abstract
    abs_children = [
        register_paragraph(p, f"abstract.p{i}", "stage0_abstract", "wdoc:sec_abstract", "abstract")
        for i, p in enumerate(abs_ps)
    ]
    sections_list.append({
        "section_iri": "wdoc:sec_abstract",
        "title": "Abstract",
        "section_kind": "enc:sec_intro",
        "children": abs_children,
    })
    top_body_iris.append("wdoc:sec_abstract")

    # Stages 1–5: Main Letter Body interleaved with Figure & Extended Data Figure subsections
    stage_specs = [
        (
            "wdoc:sec_stage1_discovery",
            "stage1_discovery",
            "Stage 1 — Computational Discovery: Preferential WRN Dependency and Mutator Load",
            "enc:sec_results",
            [("body", 0), ("body", 1), ("body", 2), ("fig", "F1"), ("fig", "F5"), ("body", 3), ("fig", "F6")],
        ),
        (
            "wdoc:sec_stage2_validation_invivo",
            "stage2_validation_invivo",
            "Stage 2 — Wet-Lab Validation, Helicase Structure-Function, and In Vivo Efficacy",
            "enc:sec_results",
            [("body", 4), ("fig", "F7"), ("body", 5), ("body", 6), ("fig", "F2")],
        ),
        (
            "wdoc:sec_stage3_mechanism",
            "stage3_mechanism",
            "Stage 3 — Cellular and Molecular Mechanism: Cell Cycle, Apoptosis, p53, and Diffuse DSBs",
            "enc:sec_results",
            [
                ("body", 7),
                ("fig", "F8"),
                ("body", 8),
                ("fig", "F3"),
                ("fig", "F9"),
                ("body", 9),
                ("fig", "F4"),
                ("fig", "F10"),
                ("fig", "F11"),
                ("body", 10),
                ("body", 11),
                ("fig", "F12"),
            ],
        ),
        (
            "wdoc:sec_stage4_mmr_dissection",
            "stage4_mmr_dissection",
            "Stage 4 — Paralog Exclusion and MMR Causal Dissection",
            "enc:sec_results",
            [("body", 12), ("fig", "F13"), ("body", 13), ("body", 14), ("fig", "F14")],
        ),
        (
            "wdoc:sec_stage5_synthesis",
            "stage5_synthesis",
            "Stage 5 — Mechanistic Synthesis and Therapeutic Conclusion",
            "enc:sec_conclusions",
            [("body", 15)],
        ),
    ]

    for sec_iri, stage_id, stitle, skind, items in stage_specs:
        children: List[str] = []
        for itype, ival in items:
            if itype == "body":
                b_idx = int(ival)
                children.append(
                    register_paragraph(body_ps[b_idx], f"body.p{b_idx}", stage_id, sec_iri, "body")
                )
            elif itype == "fig":
                f_iri, f_sec = build_figure_section(str(ival), stage_id)
                sections_list.append(f_sec)
                children.append(f_iri)
        sections_list.append({
            "section_iri": sec_iri,
            "title": stitle,
            "section_kind": skind,
            "children": children,
        })
        top_body_iris.append(sec_iri)

    # Stage 6: Methods (25 subsections)
    if methods_sec is not None:
        m_children: List[str] = []
        for sub in methods_sec.findall("./sec"):
            sub_title = (
                re.sub(r"\s+", " ", "".join(sub.find("title").itertext()).strip())
                if sub.find("title") is not None
                else "Methods Subsection"
            )
            sub_slug = slug(sub_title)
            sub_iri = f"wdoc:sec_methods_{sub_slug}"
            sub_ps = [
                register_paragraph(
                    mp,
                    f"methods/{sub_slug.replace('_', '-')}.p{idx}",
                    "stage6_methods",
                    sub_iri,
                    "methods",
                )
                for idx, mp in enumerate(sub.findall("./p"))
            ]
            if sub_ps:
                sections_list.append({
                    "section_iri": sub_iri,
                    "title": sub_title,
                    "section_kind": "enc:sec_methods",
                    "children": sub_ps,
                })
                m_children.append(sub_iri)
        sections_list.append({
            "section_iri": "wdoc:sec_methods",
            "title": "Methods",
            "section_kind": "enc:sec_methods",
            "children": m_children,
        })
        top_body_iris.append("wdoc:sec_methods")

    # Data & Code Availability + Supplementary Material targets
    da_children: List[str] = []
    if data_avail_sec is not None:
        for idx, dp in enumerate(data_avail_sec.findall("./p")):
            da_children.append(
                register_paragraph(
                    dp,
                    f"body/code-data-availability.p{idx}",
                    "stage6_availability",
                    "wdoc:sec_data_availability",
                    "availability",
                )
            )
    for sid, sel in sorted(supps_by_id.items()):
        s_label = (sel.findtext("label") or sid).strip()
        s_iri = f"wdoc:supp_{sid}"
        # Create a 1-unit structural descriptor paragraph so `wdoc:supp_SD*` is a valid `enc:Section` block
        dummy_p = ET.Element("p")
        dummy_p.text = f"Supplementary material {s_label}."
        sp_iri = register_paragraph(
            dummy_p, f"supp/{sid.lower()}.p0", "stage6_availability", s_iri, "supplement_label"
        )
        sections_list.append({
            "section_iri": s_iri,
            "title": s_label,
            "section_kind": "enc:sec_supplementary_material",
            "children": [sp_iri],
        })
        da_children.append(s_iri)

    if da_children:
        sections_list.append({
            "section_iri": "wdoc:sec_data_availability",
            "title": "Code and Data Availability",
            "section_kind": "enc:sec_supplementary_material",
            "children": da_children,
        })
        top_body_iris.append("wdoc:sec_data_availability")

    # ── Emit ESL ─────────────────────────────────────────────────────────────────────────────────
    rid_to_target: Dict[str, Tuple[str, str]] = {}
    for fid in figs_by_id:
        rid_to_target[fid] = (f"wdoc:fig_{fid}", "enc:ref_fig")
    for sid in supps_by_id:
        rid_to_target[sid] = (f"wdoc:supp_{sid}", "enc:ref_supplementary_material")
    for b in bib_refs:
        if b["rid"]:
            rid_to_target[b["rid"]] = (f"wdoc:work_{b['rid']}", "enc:ref_bibr")

    esl: List[str] = [
        "// D101 JATS Document Model for Chan et al., Nature 2019 (PMC6580861).",
        "// GENERATED deterministically by experiments/publications/wrn-helicase/prose/build_document_model.py.",
        "// Organized in the paper's 6-stage scientific argument order with native JATS <xref>",
        "// ReferenceSpans and full 49-entry bibliography.",
        "",
        'namespace core      = "urn:eigenius:core";',
        'namespace reference = "urn:eigenius:reference";',
        'namespace enc       = "urn:eigenius:encoding";',
        'namespace prov      = "urn:eigenius:prov";',
        'namespace wdoc      = "urn:eigenius:pub:wrn-doc";',
        "",
        "resource wdoc:work : reference:Reference {",
        '    reference:creator         = "Chan EM, Shibue T, McFarland JM, et al.";',
        f'    reference:title           = "{esc(doc_title)}";',
        '    reference:container_title = "Nature";',
        "    reference:issued_year     = 2019;",
        '    reference:doi             = "10.1038/s41586-019-1102-x";',
        '    reference:pmid            = "30971823";',
        '    reference:url             = "https://doi.org/10.1038/s41586-019-1102-x";',
        "}",
        "",
        "resource wdoc:article : enc:Document {",
        "    enc:work           = wdoc:work;",
        f'    enc:document_title = "{esc(doc_title)}";',
        '    enc:media_type     = "application/xml";',
        '    enc:source_path    = "experiments/publications/wrn-helicase/data/slices/PMC6580861.xml";',
        f'    enc:source_sha256  = "{xml_sha}";',
        f"    enc:body           = [{', '.join(top_body_iris)}];",
        "    enc:back           = [wdoc:reflist];",
        f'    core:description   = "Chan et al. Nature 2019 (PMC6580861): {len(sections_list)} sections, {len(paragraphs_meta)} paragraphs, {len(units_meta)} discourse units, {len(bib_refs)} references.";',
        "}",
        "",
    ]

    # Emit Sections
    for sec in sections_list:
        esl.extend([
            f"resource {sec['section_iri']} : enc:Section {{",
            f'    enc:title        = "{esc(sec["title"])}";',
            f"    enc:section_kind = {sec['section_kind']};",
            f"    enc:children     = [{', '.join(sec['children'])}];",
            "}",
        ])
    esl.append("")

    # Emit Paragraphs
    for pm in paragraphs_meta:
        esl.extend([
            f"resource {pm['para_iri']} : enc:Paragraph {{",
            f"    enc:units        = [{', '.join(pm['units'])}];",
            f'    core:description = "[{esc(pm["jats_locator"])}]";',
            "}",
        ])
    esl.append("")

    # Emit DiscourseUnits
    for um in units_meta:
        esl.extend([
            f"resource {um['unit_iri']} : enc:DiscourseUnit {{",
            f'    enc:prose      = "{esc(um["prose"])}";',
            "    enc:unit_kind  = enc:kind_prose;",
            f'    enc:locator    = "{esc(um["locator"])}";',
            f"    enc:span_start = {um['span_start']};",
            f"    enc:span_end   = {um['span_end']};",
            "}",
            # The authors wrote this sentence. The trace mints
            # IsDeclaredAs(unit, core:Asserts(unit)), the leaf every prose ground in
            # wrn-claim-bridges.esl cites for "the authors state this".
            f"resource {um['unit_iri']}_trace : prov:DeclarationTrace {{",
            f"    prov:resource          = {um['unit_iri']};",
            "    prov:was_attributed_to = wdoc:authors;",
            f'    prov:timestamp         = "{PUBLISHED}";',
            "}",
        ])
    esl.append("")

    # Emit Bibliography Works + RefList
    ref_entry_iris: List[str] = []
    for b in bib_refs:
        rid = b["rid"]
        work_iri = f"wdoc:work_{rid}"
        ref_iri = f"wdoc:ref_{rid}"
        ref_entry_iris.append(ref_iri)
        esl.append(f"resource {work_iri} : reference:Reference {{")
        esl.append(f'    reference:creator = "{esc(b["creator"])}";')
        esl.append(f'    reference:title   = "{esc(b["title"])}";')
        if b["container_title"]:
            esl.append(f'    reference:container_title = "{esc(b["container_title"])}";')
        if b["issued_year"] is not None:
            esl.append(f"    reference:issued_year = {b['issued_year']};")
        if b["doi"]:
            esl.append(f'    reference:doi = "{esc(b["doi"])}";')
            esl.append(f'    reference:url = "https://doi.org/{esc(b["doi"])}";')
        elif b["pmid"]:
            esl.append(f'    reference:url = "https://pubmed.ncbi.nlm.nih.gov/{esc(b["pmid"])}/";')
        if b["pmid"]:
            esl.append(f'    reference:pmid = "{esc(b["pmid"])}";')
        esl.append("}")
        esl.extend([
            f"resource {ref_iri} : enc:Ref {{",
            f"    enc:work         = {work_iri};",
            f'    core:short_name  = "ref_{rid}";',
            f'    core:description = "[{esc(b["label"])}] {esc(b["creator"])} ({b["issued_year"] or ""})";',
            "}",
        ])
    esl.extend([
        "",
        "resource wdoc:reflist : enc:RefList {",
        '    enc:title = "References";',
        f"    enc:refs  = [{', '.join(ref_entry_iris)}];",
        "}",
        "",
    ])

    # Emit ReferenceSpans (<xref>)
    emitted_xrefs = 0
    for idx, xr in enumerate(xrefs_meta):
        tgt = rid_to_target.get(xr["rid"])
        if not tgt:
            continue
        target_iri, rtype_iri = tgt
        esl.extend([
            f"resource wdoc:xref_{idx:04d} : enc:ReferenceSpan {{",
            f"    enc:span_unit   = {xr['unit_iri']};",
            f"    enc:ref_target  = {target_iri};",
            f"    enc:ref_type    = {rtype_iri};",
            f'    enc:ref_surface = "{esc(xr["surface"])}";',
            f'    enc:locator     = "{esc(xr["locator"])}";',
            "}",
        ])
        emitted_xrefs += 1

    OUT_ESL.write_text("\n".join(esl) + "\n")
    OUT_JSON.write_text(
        json.dumps(
            {
                "document_iri": "urn:eigenius:pub:wrn-doc:article",
                "work_iri": "urn:eigenius:pub:wrn-doc:work",
                "title": doc_title,
                "source_sha256": xml_sha,
                "sections": sections_list,
                "paragraphs": paragraphs_meta,
                "units": units_meta,
                "bibliography": bib_refs,
            },
            indent=2,
        )
        + "\n"
    )
    print(
        f"Wrote {OUT_ESL.relative_to(WRN_DIR.parents[2])}: "
        f"{len(sections_list)} sections, {len(paragraphs_meta)} paragraphs, "
        f"{len(units_meta)} discourse units, {len(bib_refs)} bibliography entries, "
        f"{emitted_xrefs} ReferenceSpans."
    )


if __name__ == "__main__":
    main()
