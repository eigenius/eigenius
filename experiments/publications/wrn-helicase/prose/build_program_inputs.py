#!/usr/bin/env python3
"""Build `wrn-program-inputs.esl`: deterministic ESL companion for the WRN
wrapped-R program inputs (`programs/**/*-{files,input}.json`) and the pinned
source artifacts in `data/sources.tsv`.

The layer loads after `02-literature.esl` and before `08a-program-provenance.esl`
and `03-phase1-recompute-plans.esl`, whose declarations, traces and extraction
activities name its files. With it the `00..09` WRN chain compiles and passes
`Validator::validate()` offline via `validate-esl-chain`.

Three kinds of resource are written:

* the program inputs and the pinned files, each with the assay or release its
  values come from in `prov:was_generated_by`;
* one `prov:Activity` per `derived` row of `data/sources.tsv` whose output is on
  chain: the run of the row's script, with the row's input file in `prov:used`;
* an `prov:ObservationTrace` for every file `08a-program-provenance.esl` does not
  trace. A derived file's trace names its derivation run, here and in 08a, so the
  lineage export reaches the workbook a tidy slice was reshaped from.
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

FILE_NS = "urn:eigenius:ingest:file"
ACTIVITY_NS = "urn:eigenius:pub:wrn:activity"


def verify_08a_matches_programs(inputs_by_id: Dict[str, dict]) -> int:
    """Assert every `08a-program-provenance.esl` declaration is backed by a `*-program.json`
    in the same input directory that emits the exact `r_eigon_set_proposition` predicate +
    arguments, that the declaration's antecedents are exactly the program's primary input
    followed by its `runtime:additional_inputs` (a program that reads two files is typed as
    reading two), and every `r_eigon_set_f64` key is declared in `00-wrn-vocabulary.esl`."""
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
                    "additional": list(comp.get("urn:eigenius:runtime:additional_inputs", [])),
                }
            )

    prov_text = (CHAIN_DIR / "08a-program-provenance.esl").read_text(encoding="utf-8")
    decl_re = re.compile(
        r"^resource\s+(wrn:[A-Za-z0-9_]+)\s*:\s*justification:Declaration\s*\{(.*?)\n\}",
        re.M | re.S,
    )
    prop_re = re.compile(
        r'((?:core:Asserts\("[^"]+"\)\s*->\s*)+)onco:([A-Za-z0-9_]+)\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*\)'
    )
    checked = 0
    for m in decl_re.finditer(prov_text):
        curie, body = m.group(1), m.group(2)
        pm = prop_re.search(body)
        if not pm:
            raise AssertionError(f"08a declaration {curie} has unexpected proposition shape")
        antecedents_src, pred_short, arg1, arg2 = pm.groups()
        antecedents = re.findall(r'core:Asserts\("([^"]+)"\)', antecedents_src)
        in_iri = antecedents[0]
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
        expected = {tuple([in_iri] + pr["additional"]) for pr in matches}
        if expected != {tuple(antecedents)}:
            raise AssertionError(
                f"08a declaration {curie} takes inputs {antecedents}, but its program reads "
                f"{sorted(expected)} (primary input, then runtime:additional_inputs)"
            )
        checked += 1
    return checked

def manifest_rows() -> List[dict]:
    """The rows of `data/sources.tsv`."""
    rows = []
    for line in SOURCES_TSV.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        sid, kind, source, _md5, sha256, dest = line.split("\t")
        rows.append({"id": sid, "kind": kind, "source": source, "sha256": sha256, "dest": dest})
    return rows


def derivation_activities(rows: List[dict], by_id: Dict[str, dict]) -> tuple[List[dict], Dict[str, str]]:
    """One `prov:Activity` per `derived` manifest row whose output is on chain.

    The manifest states each derivation as `<interp>|<script>|<input-basename>`; the activity
    is that run, with the input file in `prov:used`. Returns the activities and a map from
    output file IRI to activity IRI."""
    by_basename = {Path(r["dest"]).name: r for r in rows}
    activities: List[dict] = []
    of_output: Dict[str, str] = {}
    for row in rows:
        if row["kind"] != "derived":
            continue
        out_iri = f"{FILE_NS}:{row['sha256']}"
        if out_iri not in by_id:
            continue
        interp, script, input_name = row["source"].split("|")
        source_row = by_basename.get(input_name)
        if source_row is None:
            raise AssertionError(f"sources.tsv row {row['id']}: input {input_name} has no row of its own")
        in_iri = f"{FILE_NS}:{source_row['sha256']}"
        if in_iri not in by_id:
            raise AssertionError(f"sources.tsv row {row['id']}: input {input_name} has no file node")
        act_iri = f"{ACTIVITY_NS}:{row['id']}_derivation"
        activities.append(
            {
                "@id": act_iri,
                "urn:eigenius:core:is_a": ["urn:eigenius:prov:Activity"],
                "urn:eigenius:core:short_name": f"{row['id']}_derivation",
                "urn:eigenius:core:description": (
                    f"Derivation of {Path(row['dest']).name} from {input_name} by {script} ({interp}); "
                    "data/fetch.sh runs it and checks the output's sha256 against data/sources.tsv."
                ),
                "urn:eigenius:prov:used": [in_iri],
            }
        )
        of_output[out_iri] = act_iri
    return activities, of_output


def traced_in_08a() -> Dict[str, str]:
    """Input IRI -> the activity its `08a-program-provenance.esl` ObservationTrace names."""
    text = (CHAIN_DIR / "08a-program-provenance.esl").read_text(encoding="utf-8")
    out: Dict[str, str] = {}
    for m in re.finditer(r"^resource\s+(\S+)\s*:\s*prov:ObservationTrace\s*\{(.*?)\n\}", text, re.M | re.S):
        target = re.search(r'prov:resource\s*=\s*(?:"([^"]+)"|wrn:([A-Za-z0-9_]+))\s*;', m.group(2))
        activity = re.search(r"prov:was_generated_by\s*=\s*wrnact:([A-Za-z0-9_]+)\s*;", m.group(2))
        if not target or not activity:
            raise AssertionError(f"08a observation trace {m.group(1)} has an unexpected shape")
        iri = target.group(1) or f"urn:eigenius:pub:wrn:{target.group(2)}"
        out[iri] = f"{ACTIVITY_NS}:{activity.group(1)}"
    if not out:
        raise AssertionError("08a-program-provenance.esl holds no observation trace")
    return out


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

    # Pinned source files from data/sources.tsv that no program JSON already carries.
    rows = manifest_rows()
    manifest_traces: List[dict] = []
    for row in rows:
        sid, sha256, dest = row["id"], row["sha256"], row["dest"]
        if sid not in SOURCE_FILE_META:
            continue
        rid = f"{FILE_NS}:{sha256}"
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
        manifest_traces.append(
            {
                "@id": f"urn:eigenius:pub:wrn:file_{sid}_obs",
                "urn:eigenius:core:is_a": ["urn:eigenius:prov:ObservationTrace"],
                "urn:eigenius:prov:resource": rid,
                "urn:eigenius:prov:was_generated_by": act,
                "urn:eigenius:prov:timestamp": "2019-04-10T00:00:00Z",
            }
        )

    activities, derivation_of = derivation_activities(rows, by_id)

    # 08a traces the inputs its declarations take. A derived file traced there must name the
    # derivation run, or its lineage stops at the tidy slice.
    traced = traced_in_08a()
    for rid, act in traced.items():
        want = derivation_of.get(rid)
        if want is not None and act != want:
            raise AssertionError(
                f"08a traces {rid} to {act}, but data/sources.tsv derives it: the trace must name {want}"
            )

    # Every other program file is traced here: a derived one to its derivation run, the rest
    # to the release the file node names.
    manifest_traced = {tr["urn:eigenius:prov:resource"] for tr in manifest_traces}
    traces: List[dict] = []
    for obj in other_resources:
        rid = obj["@id"]
        if "urn:eigenius:ingest:PinnedExternalFile" not in obj.get("urn:eigenius:core:is_a", []):
            continue
        if rid in traced or rid in manifest_traced:
            continue
        short_hex = rid.rsplit(":", 1)[-1][:16]
        traces.append(
            {
                "@id": f"urn:eigenius:pub:wrn:file_{short_hex}_obs",
                "urn:eigenius:core:is_a": ["urn:eigenius:prov:ObservationTrace"],
                "urn:eigenius:prov:resource": rid,
                "urn:eigenius:prov:was_generated_by": derivation_of.get(
                    rid, obj["urn:eigenius:prov:was_generated_by"]
                ),
                "urn:eigenius:prov:timestamp": "2019-04-10T00:00:00Z",
            }
        )
    traces += manifest_traces

    checked_08a = verify_08a_matches_programs(by_id)
    merged = schemas + other_resources + activities + traces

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
        f"{len(schemas)} schemas, {len(other_resources)} inputs/files, {len(activities)} derivation runs, "
        f"{len(traces)} observation traces; "
        f"verified {checked_08a} 08a declarations against R programs)."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
