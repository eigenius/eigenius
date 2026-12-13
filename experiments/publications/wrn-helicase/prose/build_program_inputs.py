#!/usr/bin/env python3
"""Build `wrn-program-inputs.esl`: deterministic ESL companion for the WRN
wrapped-R program inputs (`programs/**/*-{files,input}.json`) and the pinned
source artifacts in `data/sources.tsv`.

Loading `wrn-program-inputs.esl` between `05-phase1-discovery.esl` and
`06-phase1-biological-sap.esl` allows the entire `00..09` WRN chain (including
`06`, `07`, `08a`, `08`, and `09-phase5-synthesis.esl`) to compile and pass
`Validator::validate()` offline via `validate-esl-chain`.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import tempfile
from pathlib import Path
from typing import Dict, List

PROSE_DIR = Path(__file__).resolve().parent
WRN_DIR = PROSE_DIR.parent
REPO_ROOT = PROSE_DIR.parents[3]
PROGRAMS_DIR = WRN_DIR / "programs"
CHAIN_DIR = WRN_DIR / "chain"
SOURCES_TSV = WRN_DIR / "data/sources.tsv"
OUT_ESL = PROSE_DIR / "wrn-program-inputs.esl"


def verify_08a_matches_programs(inputs_by_id: Dict[str, dict]) -> int:
    """Assert every `08a-program-provenance.esl` declaration is backed by a `*-program.json`
    in the same input directory that emits the exact `r_eigon_set_proposition` predicate +
    arguments, and every `r_eigon_set_f64` key is declared in `00-wrn-vocabulary.esl`."""
    vocab_text = (CHAIN_DIR / "00-wrn-vocabulary.esl").read_text(encoding="utf-8")
    declared_props = {
        f"urn:eigenius:pub:wrn:{m.group(1)}"
        for m in re.finditer(r"^property\s+wrn:([A-Za-z0-9_]+)\s*:\s*core:float\b", vocab_text, re.M)
    }

    input_dir_by_id: Dict[str, Path] = {}
    for p in sorted(PROGRAMS_DIR.rglob("*-input.json")):
        for obj in json.loads(p.read_text(encoding="utf-8")):
            input_dir_by_id[obj["@id"]] = p.parent

    programs = []
    prop_call_re = re.compile(
        r'\.Call\(\s*"r_eigon_set_proposition"\s*,\s*[A-Za-z0-9_.]+\s*,\s*"([^"]+)"\s*,\s*c\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*\)\s*\)'
    )
    f64_call_re = re.compile(
        r'\.Call\(\s*"r_eigon_set_f64"\s*,\s*[A-Za-z0-9_.]+\s*,\s*"([^"]+)"'
    )
    for p in sorted(PROGRAMS_DIR.rglob("*-program.json")):
        for obj in json.loads(p.read_text(encoding="utf-8")):
            comp = obj["urn:eigenius:program:body"]["urn:eigenius:program:component_argument"]
            r_src = comp["urn:eigenius:runtime:source"]
            for f64_iri in f64_call_re.findall(r_src):
                if f64_iri not in declared_props:
                    raise AssertionError(
                        f"{p.name}: undeclared r_eigon_set_f64 measurement key {f64_iri} (missing from 00-wrn-vocabulary.esl)"
                    )
            emitted = set(prop_call_re.findall(r_src))
            if not emitted:
                raise AssertionError(f"{p.name}: emits no r_eigon_set_proposition call")
            programs.append(
                {
                    "path": p,
                    "dir": p.parent,
                    "input_type": obj["urn:eigenius:program:input_type"],
                    "emitted": emitted,
                }
            )

    prov_text = (CHAIN_DIR / "08a-program-provenance.esl").read_text(encoding="utf-8")
    decl_re = re.compile(
        r"^resource\s+(wrn:[A-Za-z0-9_]+)\s*:\s*justification:Declaration\s*\{(.*?)\n\}",
        re.M | re.S,
    )
    prop_re = re.compile(
        r'core:Asserts\("([^"]+)"\)\s*->\s*onco:([A-Za-z0-9_]+)\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*\)'
    )
    checked = 0
    for m in decl_re.finditer(prov_text):
        curie, body = m.group(1), m.group(2)
        pm = prop_re.search(body)
        if not pm:
            raise AssertionError(f"08a declaration {curie} has unexpected proposition shape")
        in_iri, pred_short, arg1, arg2 = pm.groups()
        if in_iri not in inputs_by_id or in_iri not in input_dir_by_id:
            raise AssertionError(f"08a declaration {curie} cites unknown program input {in_iri}")
        in_classes = set(inputs_by_id[in_iri].get("urn:eigenius:core:is_a", []))
        in_dir = input_dir_by_id[in_iri]
        target = (f"urn:eigenius:benchmark:onco:{pred_short}", arg1, arg2)
        matches = [
            pr
            for pr in programs
            if pr["dir"] == in_dir
            and pr["input_type"] in in_classes
            and target in pr["emitted"]
        ]
        if not matches:
            raise AssertionError(
                f"08a declaration {curie} asserts {in_iri} -> onco:{pred_short}({arg1!r}, {arg2!r}), "
                f"but no *-program.json in {in_dir.name}/ emits that proposition via r_eigon_set_proposition!"
            )
        checked += 1
    return checked

# Map source_id in data/sources.tsv -> (media_type, encoding_opt, wrnact_curie, description)
SOURCE_FILE_META: Dict[str, tuple[str, str | None, str, str]] = {
    "gse126464_cuff": (
        "text/csv",
        "gzip",
        "urn:eigenius:pub:wrn:activity:geo_gse126464",
        "GEO GSE126464 WRN-KO RNA-seq Cufflinks gene counts (supplementary)",
    ),
    "sourcedata_fig2": (
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        None,
        "urn:eigenius:pub:wrn:activity:fig_2d_xenograft",
        "Nature Source Data Fig. 2 (MOESM3): sgWRN viability, KM12 cDNA rescue, xenograft, organoid",
    ),
    "sourcedata_fig3": (
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        None,
        "urn:eigenius:pub:wrn:activity:ed_fig_5",
        "Nature Source Data Fig. 3 (MOESM4): KM12/SW48/SW620 nuclear phospho-p53 immunofluorescence",
    ),
    "sourcedata_fig4": (
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        None,
        "urn:eigenius:pub:wrn:activity:dsb_marker_if",
        "Nature Source Data Fig. 4 (MOESM5): gamma-H2AX IF, telomere PNA-FISH metaphases, HCT116 Ch3+5",
    ),
    "sourcedata_edfig3": (
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        None,
        "urn:eigenius:pub:wrn:activity:ed_fig_3b",
        "Nature Source Data Extended Data Fig. 3 (MOESM6): competitive growth & clonogenic validation",
    ),
    "sourcedata_edfig4": (
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        None,
        "urn:eigenius:pub:wrn:activity:ed_fig_4b",
        "Nature Source Data Extended Data Fig. 4 (MOESM7): EdU cell-cycle & Annexin V / PI apoptosis",
    ),
    "sourcedata_edfig5": (
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        None,
        "urn:eigenius:pub:wrn:activity:ed_fig_5",
        "Nature Source Data Extended Data Fig. 5 (MOESM8): phospho-p53 & p21 per-cell IF + p53-stratified dep",
    ),
    "sourcedata_edfig6": (
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        None,
        "urn:eigenius:pub:wrn:activity:ed_fig_6c",
        "Nature Source Data Extended Data Fig. 6 (MOESM9): gamma-H2AX & Apple-53BP1 foci and intensity",
    ),
    "sourcedata_edfig7": (
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        None,
        "urn:eigenius:pub:wrn:activity:ed_fig_7b_7d",
        "Nature Source Data Extended Data Fig. 7 (MOESM10): phospho-ATM (S1981) nuclear foci",
    ),
    "sourcedata_edfig8": (
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        None,
        "urn:eigenius:pub:wrn:activity:ed_fig_8d",
        "Nature Source Data Extended Data Fig. 8 (MOESM11): WRN-fibrillarin Pearson colocalization",
    ),
    "sourcedata_edfig10": (
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        None,
        "urn:eigenius:pub:wrn:activity:ed_fig_10c",
        "Nature Source Data Extended Data Fig. 10 (MOESM12): HCR MMR assay, HCT116 Ch3+5 + MLH1 KO",
    ),
    "ccle_phase2_msi": (
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        None,
        "urn:eigenius:pub:wrn:activity:depmap_18q4",
        "CCLE Phase II Supplementary Table 7: NGS & PCR microsatellite instability calls",
    ),
    "supp_table_1_xlsx": (
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        None,
        "urn:eigenius:pub:wrn:activity:nihms_supp_table1",
        "NIHMS1522798 Supplementary Table 1 workbook: per-cell-line MSI/MMR/TP53 & WRN dependency",
    ),
    "pmc_jats": (
        "application/xml",
        None,
        "urn:eigenius:pub:wrn:activity:phase1_encoding",
        "PubMed Central JATS XML author manuscript PMC6580861 (NIHMS1522798)",
    ),
}


def main() -> int:
    by_id: Dict[str, dict] = {}
    schemas: List[dict] = []
    other_resources: List[dict] = []

    json_paths = sorted(
        p for p in PROGRAMS_DIR.rglob("*.json") if not p.name.endswith("-program.json")
    )
    for path in json_paths:
        items = json.loads(path.read_text(encoding="utf-8"))
        for obj in items:
            rid = obj["@id"]
            if rid in by_id:
                continue
            by_id[rid] = obj
            is_a = obj.get("urn:eigenius:core:is_a", [])
            if "urn:eigenius:ingest:DatasetSchema" in is_a:
                schemas.append(obj)
            else:
                other_resources.append(obj)

    # Also add PinnedExternalFile + ObservationTrace records from data/sources.tsv
    # for all remaining raw source spreadsheets & JATS XML not yet in programs/ JSONs,
    # plus ObservationTraces for program PinnedExternalFiles not already traced in 08a.
    already_traced_in_08a = {
        "urn:eigenius:pub:wrn:vivo_xenograft_table",
        "urn:eigenius:pub:wrn:viab_KM12_competition_table",
        "urn:eigenius:ingest:file:8d26fbb8aafb610a4952c6281b4088b41bb1ffc6d3318b16c7f7ca164c86c519",
        "urn:eigenius:ingest:file:14e82c398188b9f61ad2255301726551884354e90d1fd4ea612bfe6c709c85ed",
        "urn:eigenius:ingest:file:1ba6dc6f78b10cee9ebc25287cc35170fffc11c357e6f371469395bfc14e9b83",
        "urn:eigenius:ingest:file:d8da9e9535f0f863e8ca541c63982804fa1e0fb9e9a9d3d721650c08ef625f95",
        "urn:eigenius:ingest:file:70abbad2f5319ae18ed840cd36bb3b75805ecd5c75f2adf940858e719e4b198c",
        "urn:eigenius:ingest:file:9a718df80087dece5ca9c36af2cb647f06913e1a4a54b7dd038a60ba2cc325de",
        "urn:eigenius:ingest:file:2186669de8ade17bfbf7f2bc3e67e8af59d644800bf793ef103c67a4692eb68b",
        "urn:eigenius:ingest:file:3f863c296188be1aa8a491ef5489b135a9bfd65266f05d0690225d20fc38254b",
        "urn:eigenius:ingest:file:e66c70f32079bc137b6e3849fc71d5cf0d3e42caed3e8b8e7be4a3bc4876daa5",
    }

    traces: List[dict] = []
    for obj in list(other_resources):
        rid = obj["@id"]
        if rid in already_traced_in_08a:
            continue
        is_a = obj.get("urn:eigenius:core:is_a", [])
        if "urn:eigenius:ingest:PinnedExternalFile" in is_a:
            short_hex = rid.rsplit(":", 1)[-1][:16]
            act = obj.get(
                "urn:eigenius:prov:was_generated_by",
                "urn:eigenius:pub:wrn:activity:program_input_extraction",
            )
            trace_obj = {
                "@id": f"urn:eigenius:pub:wrn:file_{short_hex}_obs",
                "urn:eigenius:core:is_a": ["urn:eigenius:prov:ObservationTrace"],
                "urn:eigenius:prov:resource": rid,
                "urn:eigenius:prov:was_generated_by": act,
                "urn:eigenius:prov:timestamp": "2019-04-10T00:00:00Z",
            }
            traces.append(trace_obj)

    for line in SOURCES_TSV.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        sid, kind, src, md5, sha256, dest = line.split("\t")
        if sid not in SOURCE_FILE_META:
            continue
        rid = f"urn:eigenius:ingest:file:{sha256}"
        if rid in by_id:
            continue
        media_type, encoding, act, desc = SOURCE_FILE_META[sid]
        file_obj: dict = {
            "@id": rid,
            "urn:eigenius:core:is_a": ["urn:eigenius:ingest:PinnedExternalFile"],
            "urn:eigenius:core:short_name": f"file_{sid}",
            "urn:eigenius:core:description": desc,
            "urn:eigenius:prov:was_generated_by": act,
            "urn:eigenius:ingest:reference": f"file://wrn-{dest}",
            "urn:eigenius:ingest:content_hash": f"sha256:{sha256}",
            "urn:eigenius:ingest:media_type": media_type,
        }
        if encoding is not None:
            file_obj["urn:eigenius:ingest:content_encoding"] = encoding
        by_id[rid] = file_obj
        other_resources.append(file_obj)
        traces.append(
            {
                "@id": f"urn:eigenius:pub:wrn:file_{sid}_obs",
                "urn:eigenius:core:is_a": ["urn:eigenius:prov:ObservationTrace"],
                "urn:eigenius:prov:resource": rid,
                "urn:eigenius:prov:was_generated_by": act,
                "urn:eigenius:prov:timestamp": "2019-04-10T00:00:00Z",
            }
        )

    # Also emit ObservationTraces for the 3 bench:Dataset resources in 05-phase1-discovery.esl
    for ds_short, act in [
        ("ds_achilles", "urn:eigenius:pub:wrn:activity:figshare_achilles"),
        ("ds_drive", "urn:eigenius:pub:wrn:activity:figshare_drive"),
        ("ds_supp1", "urn:eigenius:pub:wrn:activity:nihms_supp_table1"),
    ]:
        traces.append(
            {
                "@id": f"urn:eigenius:pub:wrn:{ds_short}_obs",
                "urn:eigenius:core:is_a": ["urn:eigenius:prov:ObservationTrace"],
                "urn:eigenius:prov:resource": f"urn:eigenius:pub:wrn:{ds_short}",
                "urn:eigenius:prov:was_generated_by": act,
                "urn:eigenius:prov:timestamp": "2019-04-10T00:00:00Z",
            }
        )

    checked_08a = verify_08a_matches_programs(by_id)
    merged = schemas + other_resources + traces

    with tempfile.NamedTemporaryFile(
        mode="w", suffix=".json", encoding="utf-8", delete=False
    ) as tmp:
        json.dump(merged, tmp, indent=2)
        tmp_path = Path(tmp.name)

    try:
        env = os.environ.copy()
        env["RUST_LOG"] = "error"
        res = subprocess.run(
            [str(REPO_ROOT / "target/release/eigenius"), "decompile", str(tmp_path)],
            cwd=str(REPO_ROOT),
            env=env,
            check=True,
            capture_output=True,
            text=True,
        )
    finally:
        tmp_path.unlink(missing_ok=True)

    header = (
        "// Deterministic ESL companion for WRN wrapped-R program inputs (`programs/**/*-{files,input}.json`)\n"
        "// and pinned source files (`data/sources.tsv`), generated by `build_program_inputs.py`.\n\n"
    )
    esl_body = "\n".join(
        line
        for line in res.stdout.splitlines()
        if not line.startswith("// Decompiled from Eigon-JSON")
    ).lstrip("\n")
    OUT_ESL.write_text(header + esl_body + "\n", encoding="utf-8")
    print(
        f"OK: wrote {OUT_ESL.relative_to(REPO_ROOT)} ({len(merged)} resources: "
        f"{len(schemas)} schemas, {len(other_resources)} inputs/files, {len(traces)} observation traces; "
        f"verified {checked_08a} 08a declarations against R programs)."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
