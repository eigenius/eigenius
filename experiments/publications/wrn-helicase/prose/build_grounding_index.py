#!/usr/bin/env python3
"""Build `grounding-index.json` joining the WRN prose encoding with the recomputation chain.

Combines:
1. `wrn-document-model.json`: 50 sections, 81 paragraphs, 531 discourse units, 230 xrefs, 49 refs.
2. `cnl-alignment.json` & `reading-adjudications.tsv`: 740 CNL sentences, surface notation, glosses.
3. `wrn-domain-entities.esl` & `wrn-entity-alignment.esl`: 90 post-parse entity alignments,
   12 cell-line DepMap/MSI/MMR/TP53 profiles, WRN protein domains/alleles, 49 CiTO citations.
4. `claim-bridge-summary.json` & `wrn-program-inputs.esl`: 712 warranted `Grounds(P)` claims,
   24 D103 `CompressionRecord`s, 22 `ExemptionRecord`s, 28 chain evidence threads, and
   SHA-256-pinned data files.

Produces `grounding-index.json` as the single self-contained data index for Phase 3
(interactive verified publication explorer).
"""

from __future__ import annotations

import csv
import json
import re
import xml.etree.ElementTree as ET
from pathlib import Path

import grounds_support

PROSE_DIR = Path(__file__).resolve().parent
PUB_DIR = PROSE_DIR.parent
CHAIN_DIR = PUB_DIR / "chain"
SLICES_DIR = PUB_DIR / "data" / "slices"

DOC_MODEL_JSON = PROSE_DIR / "wrn-document-model.json"
CNL_ALIGN_JSON = PROSE_DIR / "cnl-alignment.json"
ADJUDICATIONS_TSV = PROSE_DIR / "reading-adjudications.tsv"
PROSE_CLAIMS_ESL = PROSE_DIR / "wrn-prose-claims.esl"
DOMAIN_ENTITIES_ESL = PROSE_DIR / "wrn-domain-entities.esl"
ENTITY_ALIGN_ESL = PROSE_DIR / "wrn-entity-alignment.esl"
PROGRAM_INPUTS_ESL = PROSE_DIR / "wrn-program-inputs.esl"
BRIDGE_SUMMARY_JSON = PROSE_DIR / "claim-bridge-summary.json"
SOURCES_TSV = PUB_DIR / "data" / "sources.tsv"
LIT_ESL = CHAIN_DIR / "02-literature.esl"

OUT_JSON = PROSE_DIR / "grounding-index.json"


def parse_adjudications(path: Path) -> dict[str, dict]:
    """Map exact CNL sentence text -> {surface_sem, verdict, rank_info, gloss}."""
    by_sent: dict[str, dict] = {}
    for line in path.read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) < 4:
            continue
        sent, sem, verdict, ev = parts[0], parts[1], parts[2], parts[3]
        gloss = ""
        rank_info = ev
        if " | gloss: " in ev:
            rank_info, gloss = ev.split(" | gloss: ", 1)
        by_sent[sent] = {
            "surface_sem": sem,
            "verdict": verdict,
            "rank_info": rank_info.strip(),
            "gloss": gloss.strip(),
        }
    return by_sent


def parse_domain_entities(esl_text: str) -> tuple[dict[str, dict], list[dict]]:
    """Parse `wrn_ent:*` entity metadata and per-cell-line dependency profiles."""
    entities: dict[str, dict] = {}
    dep_scores: list[dict] = []

    block_re = re.compile(
        r"^resource\s+(wrn_ent:[A-Za-z0-9_-]+)\s*:\s*([^\{]+)\{(.*?)\n\}",
        re.M | re.S,
    )
    for m in block_re.finditer(esl_text):
        curie = m.group(1)
        classes = [c.strip() for c in m.group(2).split(",")]
        body = m.group(3)

        def get_str(prop: str) -> str | None:
            pm = re.search(rf"{re.escape(prop)}\s*=\s*\"((?:\\.|[^\"])*)\"\s*;", body)
            return pm.group(1).replace('\\"', '"') if pm else None

        def get_num(prop: str) -> float | int | None:
            pm = re.search(rf"{re.escape(prop)}\s*=\s*(-?[0-9]+(?:\.[0-9]+)?)\s*;", body)
            if not pm:
                return None
            val = pm.group(1)
            return float(val) if "." in val else int(val)

        if "onco:DependencyScore" in classes:
            dep_scores.append(
                {
                    "curie": curie,
                    "short_name": get_str("core:short_name"),
                    "gene": get_str("onco:of_gene"),
                    "cell_line": get_str("onco:in_cell_line"),
                    "screen": get_str("onco:screen"),
                    "value": get_num("bench:value"),
                    "unit": get_str("bench:unit"),
                }
            )
            continue

        if any(
            c in classes
            for c in ("prov:ObservationTrace", "prov:DeclarationTrace", "justification:Declaration", "prov:Source")
        ):
            continue

        entry: dict = {
            "curie": curie,
            "iri": f"urn:eigenius:pub:wrn-ent:{curie.split(':', 1)[1]}",
            "classes": classes,
            "short_name": get_str("core:short_name") or curie.split(":", 1)[1],
            "description": get_str("core:description") or "",
        }
        for k, prop in [
            ("symbol", "onco:symbol"),
            ("entrez", "onco:entrez"),
            ("uniprot", "onco:uniprot"),
            ("accession", "structure:accession"),
            ("hgvs_p", "variant:hgvs_p"),
            ("cell_line_id", "onco:cell_line_id"),
            ("ccle_name", "onco:ccle_name"),
            ("lineage", "onco:lineage"),
            ("cellosaurus", "onco:cellosaurus"),
        ]:
            v = get_str(prop)
            if v is not None:
                entry[k] = v
        for k, prop in [
            ("sequence_length", "structure:sequence_length"),
            ("start_pos", "structure:start_pos"),
            ("end_pos", "structure:end_pos"),
            ("position", "variant:position"),
        ]:
            v = get_num(prop)
            if v is not None:
                entry[k] = v
        entities[curie] = entry

    return entities, dep_scores


def parse_entity_alignments(esl_text: str) -> tuple[dict[str, dict], dict[str, dict]]:
    """Parse `doc:* -> wrn_ent:*` alignments and `wrn_align:cite_R*` CiTO citations."""
    doc_to_ent: dict[str, dict] = {}
    decl_re = re.compile(
        r"^resource\s+(wrn_align:denotes_[A-Za-z0-9_-]+)\s*:\s*justification:Declaration\s*\{(.*?)\n\}",
        re.M | re.S,
    )
    for m in decl_re.finditer(esl_text):
        decl_curie = m.group(1)
        body = m.group(2)
        pm = re.search(r"align:DenotesEntity\(\s*(doc:[A-Za-z0-9_-]+)\s*,\s*(wrn_ent:[A-Za-z0-9_-]+)\s*\)", body)
        rm = re.search(r'prov:rationale\s*=\s*"((?:\\.|[^"])*)"\s*;', body)
        if pm:
            doc_tok = pm.group(1)
            ent_curie = pm.group(2)
            doc_to_ent[doc_tok] = {
                "doc_curie": doc_tok,
                "entity_curie": ent_curie,
                "declaration_curie": decl_curie,
                "conclusion_curie": f"{decl_curie}_concl",
                "rationale": rm.group(1).replace('\\"', '"') if rm else "",
            }

    extra_cites: dict[str, dict] = {}
    cite_re = re.compile(
        r"^resource\s+(wrn_align:cite_R\d+)\s*:\s*reference:Citation\s*\{(.*?)\n\}",
        re.M | re.S,
    )
    for m in cite_re.finditer(esl_text):
        curie = m.group(1)
        body = m.group(2)
        lbl = re.search(r'reference:reference_label\s*=\s*"(\d+)"\s*;', body)
        ctype = re.search(r"reference:citation_type\s*=\s*([A-Za-z0-9:_-]+)\s*;", body)
        rat = re.search(r'prov:rationale\s*=\s*"((?:\\.|[^"])*)"\s*;', body)
        if lbl:
            rid = f"R{lbl.group(1)}"
            extra_cites[rid] = {
                "citation_curie": curie,
                "citation_type": ctype.group(1) if ctype else "",
                "rationale": rat.group(1).replace('\\"', '"') if rat else "",
            }
    return doc_to_ent, extra_cites


def parse_chain_literature(esl_text: str) -> dict[str, dict]:
    """Parse the 18 curated `02-literature.esl` CiTO citations keyed by `R{label}`."""
    by_rid: dict[str, dict] = {}
    cite_re = re.compile(
        r"^resource\s+(wrnlit:[A-Za-z0-9_-]+)\s*:\s*reference:Citation\s*\{(.*?)\n\}",
        re.M | re.S,
    )
    for m in cite_re.finditer(esl_text):
        curie = m.group(1)
        body = m.group(2)
        lbl = re.search(r'reference:reference_label\s*=\s*"(\d+)"\s*;', body)
        ctype = re.search(r"reference:citation_type\s*=\s*([A-Za-z0-9:_-]+)\s*;", body)
        cites = re.search(r"reference:cites\s*=\s*([A-Za-z0-9:_-]+)\s*;", body)
        rat = re.search(r'prov:rationale\s*=\s*"((?:\\.|[^"])*)"\s*;', body)
        prop = re.search(r"eigentt:proposition\s*=\s*type_expr\(\s*([^\)]+\))\s*\)\s*;", body)
        if lbl:
            rid = f"R{lbl.group(1)}"
            by_rid[rid] = {
                "citation_curie": curie,
                "chain_work_curie": cites.group(1) if cites else "",
                "same_work_conclusion": f"wrn_align:same_work_{rid}_concl",
                "citation_type": ctype.group(1) if ctype else "",
                "rationale": rat.group(1).replace('\\"', '"') if rat else "",
                "imported_proposition": prop.group(1).strip() if prop else None,
            }
    return by_rid


def parse_sources_tsv(path: Path) -> list[dict]:
    sources: list[dict] = []
    for raw in path.read_text().splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) < 6:
            continue
        art_id, kind, source, _md5, sha256, dest = parts[:6]
        sources.append(
            {
                "id": art_id,
                "kind": kind,
                "local_path": dest,
                "sha256": sha256,
                "file_iri": f"urn:eigenius:ingest:file:{sha256}",
                "origin_url": source if source.startswith("http") else "",
                "role": f"{art_id} ({kind}) — {source}",
            }
        )
    return sources


def extract_claim_doc_tokens(esl_text: str) -> dict[int, list[str]]:
    """Map `{ordinal: ['doc:ni_...', ...]}` appearing in `wrn_prose:claim_{ordinal}`."""
    from build_claim_bridges import extract_claim_propositions

    props = extract_claim_propositions(esl_text)
    out: dict[int, list[str]] = {}
    for k, term in props.items():
        toks = sorted(set(re.findall(r"\bdoc:[A-Za-z0-9_-]+\b", term)))
        out[k] = toks
    return out


def main() -> None:
    doc_model = json.loads(DOC_MODEL_JSON.read_text())
    cnl_align = json.loads(CNL_ALIGN_JSON.read_text())
    bridge_sum = json.loads(BRIDGE_SUMMARY_JSON.read_text())
    adjudications = parse_adjudications(ADJUDICATIONS_TSV)
    entities, dep_scores = parse_domain_entities(DOMAIN_ENTITIES_ESL.read_text())
    doc_to_ent, extra_cites = parse_entity_alignments(ENTITY_ALIGN_ESL.read_text())
    chain_lit = parse_chain_literature(LIT_ESL.read_text())
    pinned_sources = parse_sources_tsv(SOURCES_TSV)
    claim_doc_tokens = extract_claim_doc_tokens(PROSE_CLAIMS_ESL.read_text())

    # Join bibliography (49 works)
    bibliography: list[dict] = []
    bib_by_rid: dict[str, dict] = {}
    for b in doc_model["bibliography"]:
        rid = b["rid"]
        entry = {
            "rid": rid,
            "label": int(b["label"]),
            "doc_work_curie": f"wdoc:work_{rid}",
            "creator": b.get("creator", ""),
            "title": b.get("title", ""),
            "container_title": b.get("container_title", ""),
            "issued_year": b.get("issued_year"),
            "pmid": b.get("pmid"),
            "doi": b.get("doi"),
        }
        if rid in chain_lit:
            entry.update(chain_lit[rid])
            entry["in_core_chain"] = True
        elif rid in extra_cites:
            entry.update(extra_cites[rid])
            entry["in_core_chain"] = False
        bibliography.append(entry)
        bib_by_rid[rid] = entry

    # Attach dependency scores onto cell lines
    deps_by_cell: dict[str, list[dict]] = {}
    for d in dep_scores:
        cell_iri = d["cell_line"] or ""
        if cell_iri.startswith("urn:eigenius:pub:wrn-ent:"):
            c_curie = "wrn_ent:" + cell_iri.split(":")[-1]
            deps_by_cell.setdefault(c_curie, []).append(
                {
                    "curie": d["curie"],
                    "screen": d["screen"],
                    "value": d["value"],
                    "unit": d["unit"],
                }
            )
    cell_lines: list[dict] = []
    for curie, ent in sorted(entities.items()):
        if "onco:CellLine" in ent["classes"]:
            c_entry = dict(ent)
            c_entry["wrn_dependencies"] = deps_by_cell.get(curie, [])
            cell_lines.append(c_entry)

    # Index bridges, compressions, exemptions
    warranted_by_ord = {w["cnl_ordinal"]: w for w in bridge_sum["warranted"]}
    comp_by_summary_ord = {c["summary_ordinal"]: c for c in bridge_sum["compressions"]}
    exempt_by_unit = {e["unit_curie"]: e for e in bridge_sum["exemptions"]}
    cut_ordinals = {c["cnl_ordinal"] for c in bridge_sum["cuts"]}

    # Track reverse links: which summaries compress or qualify a given body claim
    compressed_by_map: dict[int, list[str]] = {}
    qualifier_for_map: dict[int, list[str]] = {}
    for c in bridge_sum["compressions"]:
        rc = c["record_curie"]
        for ref in c["compresses"]:
            q = int(ref.split("_")[-1])
            compressed_by_map.setdefault(q, []).append(rc)
        for ref in c["required_qualifiers"]:
            q = int(ref.split("_")[-1])
            qualifier_for_map.setdefault(q, []).append(rc)

    # Build enriched 531 discourse units
    enriched_units: list[dict] = []
    for u in cnl_align["units"]:
        uid = u["unit_curie"]
        ex = exempt_by_unit.get(uid)
        unit_claims: list[dict] = []
        has_compression = False
        landed_in_unit = 0
        cuts_in_unit = 0

        for c in u["cnl"]:
            k = c["cnl_ordinal"]
            txt = c["cnl_text"]
            adj = adjudications.get(txt, {})
            w = warranted_by_ord.get(k)
            comp = comp_by_summary_ord.get(k)
            if comp is not None:
                has_compression = True

            # Resolve post-parse domain entities referenced in this claim
            resolved_ents: list[dict] = []
            seen_ents: set[str] = set()
            for dtok in claim_doc_tokens.get(k, []):
                al = doc_to_ent.get(dtok)
                if al:
                    ec = al["entity_curie"]
                    if ec not in seen_ents and ec in entities:
                        seen_ents.add(ec)
                        ent_obj = entities[ec]
                        resolved_ents.append(
                            {
                                "doc_token": dtok,
                                "entity_curie": ec,
                                "short_name": ent_obj["short_name"],
                                "primary_class": ent_obj["classes"][0],
                                "alignment_conclusion": al["conclusion_curie"],
                            }
                        )

            if k in cut_ordinals:
                status = "cut"
                cuts_in_unit += 1
            elif ex is not None:
                status = "exempt"
                landed_in_unit += 1
            elif comp is not None:
                status = "compressed_and_warranted"
                landed_in_unit += 1
            else:
                status = "warranted"
                landed_in_unit += 1

            claim_entry: dict = {
                "cnl_ordinal": k,
                "cnl_text": txt,
                "token_count": c["token_count"],
                "status": status,
                "claim_curie": f"wrn_prose:claim_{k}" if k not in cut_ordinals else None,
                "surface_sem": adj.get("surface_sem"),
                "gloss": adj.get("gloss"),
                "rank_info": adj.get("rank_info"),
                "resolved_entities": resolved_ents,
            }
            if w is not None:
                claim_entry["grounding"] = {
                    "ground_kind": w["ground_kind"],
                    "reading_curie": w.get("reading_curie"),
                    "readouts": w.get("readouts"),
                    "citing_curie": w.get("citing_curie"),
                    "reference_label": w.get("reference_label"),
                    "chain_anchor": w.get("chain_anchor"),
                    "conclusion_curie": w["conclusion_curie"],
                    "thread_id": w["thread_id"],
                    "premise": w["premise"],
                }
            if comp is not None:
                claim_entry["compression"] = comp
            if k in compressed_by_map:
                claim_entry["compressed_into"] = compressed_by_map[k]
            if k in qualifier_for_map:
                claim_entry["non_droppable_qualifier_for"] = qualifier_for_map[k]
            unit_claims.append(claim_entry)

        # Resolve xrefs
        resolved_xrefs: list[dict] = []
        for x in u.get("xrefs", []):
            xr = dict(x)
            if x["ref_type"] == "bibr" and x["rid"] in bib_by_rid:
                b = bib_by_rid[x["rid"]]
                xr["citation_curie"] = b.get("citation_curie")
                xr["citation_type"] = b.get("citation_type")
                xr["title"] = b.get("title")
                xr["pmid"] = b.get("pmid")
                xr["doi"] = b.get("doi")
            elif x["ref_type"] == "fig":
                xr["section_curie"] = f"wdoc:fig_{x['rid']}"
            resolved_xrefs.append(xr)

        if ex is not None:
            unit_status = "exempt"
        elif landed_in_unit == 0:
            unit_status = "open_cut"
        elif cuts_in_unit > 0:
            unit_status = "partial_cut_warranted"
        elif has_compression:
            unit_status = "compressed_and_warranted"
        else:
            unit_status = "warranted"

        unit_record: dict = {
            "unit_curie": uid,
            "unit_iri": u["unit_iri"],
            "para_curie": u["para_curie"],
            "section_curie": u["section_curie"],
            "stage_id": u["stage_id"],
            "block_role": u["block_role"],
            "locator": u["locator"],
            "span_start": u["span_start"],
            "span_end": u["span_end"],
            "original_prose": u["original_prose"],
            "certification_status": unit_status,
            "xrefs": resolved_xrefs,
            "claims": unit_claims,
        }
        if ex is not None:
            unit_record["exemption"] = {
                "exemption_curie": ex["exemption_curie"],
                "reason": ex["reason"],
            }
        enriched_units.append(unit_record)

    xml_root = ET.parse(SLICES_DIR / "PMC6580861.xml").getroot()
    jats_authors = [
        f"{c.findtext('name/surname', '')} {c.findtext('name/given-names', '')}".strip()
        for c in xml_root.findall('.//contrib[@contrib-type="author"]')
        if c.findtext("name/surname")
    ]

    index_payload = {
        "schema_version": "1.0.0",
        "publication": {
            "document_iri": doc_model["document_iri"],
            "work_iri": doc_model["work_iri"],
            "title": doc_model["title"],
            "authors": jats_authors,
            "journal": "Nature",
            "volume": "568",
            "pages": "551-556",
            "year": 2019,
            "doi": "10.1038/s41586-019-1102-x",
            "pmid": "30971823",
            "pmcid": "PMC6580861",
            "source_xml_sha256": doc_model["source_sha256"],
        },
        "metrics": {
            "validation_layers": grounds_support.stack()["layers"],
            "total_chain_and_prose_resources": grounds_support.stack()["resources"],
            "sections": len(doc_model["sections"]),
            "paragraphs": len(doc_model["paragraphs"]),
            "discourse_units": len(enriched_units),
            "warranted_units": sum(
                1
                for u in enriched_units
                if u["certification_status"] in {"warranted", "compressed_and_warranted", "partial_cut_warranted"}
            ),
            "exempt_units": sum(1 for u in enriched_units if u["certification_status"] == "exempt"),
            "open_cut_units": sum(1 for u in enriched_units if u["certification_status"] == "open_cut"),
            "cnl_sentences": bridge_sum["total_cnl_sentences"],
            "landed_claims": bridge_sum["landed_claims"],
            "warranted_claims": bridge_sum["warranted_claims"],
            "exempt_claims": bridge_sum["exempt_claims"],
            "cut_sentences": bridge_sum["cut_sentences"],
            "compression_records": bridge_sum["compression_records"],
            "domain_entities": len(entities),
            "cell_line_profiles": len(cell_lines),
            "wrn_dependency_observations": len(dep_scores),
            "stage_a_entity_alignments": len(doc_to_ent),
            "bibliography_references": len(bibliography),
            "evidence_threads": len(bridge_sum["threads"]),
            "pinned_source_files": len(pinned_sources),
        },
        "sections": doc_model["sections"],
        "paragraphs": doc_model["paragraphs"],
        "evidence_threads": bridge_sum["threads"],
        "compression_records": bridge_sum["compressions"],
        "exemption_records": bridge_sum["exemptions"],
        "pinned_files": pinned_sources,
        "cell_lines": cell_lines,
        "entities": entities,
        "entity_alignments": doc_to_ent,
        "bibliography": bibliography,
        "units": enriched_units,
    }

    OUT_JSON.write_text(json.dumps(index_payload, indent=2) + "\n")
    size_mb = OUT_JSON.stat().st_size / (1024 * 1024)
    print(f"Wrote {OUT_JSON.name} ({size_mb:.2f} MiB)")
    for k, v in index_payload["metrics"].items():
        print(f"  {k:34s}: {v}")


if __name__ == "__main__":
    main()
