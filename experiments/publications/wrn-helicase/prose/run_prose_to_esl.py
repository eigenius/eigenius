#!/usr/bin/env python3
"""Deterministic driver for parsing Chan et al. (2019) CNL (`cnl-sentences.txt`)
into kernel-validated EigenTT claims (`wrn-prose-claims.esl`).

Places `EIGENIUS_DB_WORKDIR` on disk rather than RAM-backed `/tmp` (`tmpfs`) so copying
the multi-GB RocksDB lexicon snapshot does not contend with process heap memory.
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

PROSE_DIR = Path(__file__).resolve().parent
REPO_ROOT = PROSE_DIR.parents[3]
DEFAULT_SNAPSHOT = REPO_ROOT.parent / "db-snapshot/wordnet-umls-hpo-aligned-2026-11-07-systematic"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument(
        "--snapshot",
        type=Path,
        default=DEFAULT_SNAPSHOT,
        help="Path to aligned RocksDB lexicon snapshot",
    )
    ap.add_argument(
        "--workdir",
        type=Path,
        default=REPO_ROOT / "target/.db-work",
        help="Disk-backed scratch directory for disposable RocksDB working copy",
    )
    ap.add_argument(
        "--source",
        type=Path,
        default=PROSE_DIR / "cnl-sentences.txt",
        help="CNL input file (1 sentence per line)",
    )
    ap.add_argument(
        "--doc-unit-map",
        type=Path,
        default=PROSE_DIR / "doc-unit-map.tsv",
        help="D102 ordinal -> enc:DiscourseUnit TSV map",
    )
    ap.add_argument(
        "--out",
        type=Path,
        default=PROSE_DIR / "wrn-prose-claims.esl",
        help="Output ESL claims layer",
    )
    ap.add_argument(
        "--adjudications-out",
        type=Path,
        default=PROSE_DIR / "reading-adjudications.tsv",
        help="Output D63 reading-adjudications TSV ledger",
    )
    args = ap.parse_args()

    binary = REPO_ROOT / "target/release/prose-to-esl"
    if not binary.exists():
        sys.stderr.write(f"Missing binary: {binary}\n")
        return 1

    args.workdir.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    env["EIGENIUS_DB_WORKDIR"] = str(args.workdir)
    env.setdefault("MALLOC_ARENA_MAX", "2")

    cmd = [
        str(binary),
        "--snapshot",
        str(args.snapshot),
        "--source",
        str(args.source),
        "--full-glossary",
        "--glossary-source",
        str(PROSE_DIR / "wrn-glossary.txt"),
        "--glossary-corpus",
        str(PROSE_DIR / "cnl-sentences.txt"),
        "--units-per-line",
        "--chain-load",
        str(REPO_ROOT / "ontologies/encoding/encoding.esl"),
        "--chain-load",
        str(REPO_ROOT / "ontologies/encoding/claim-kind-alignment.esl"),
        "--chain-load",
        str(PROSE_DIR / "wrn-document-model.esl"),
        "--chain-load",
        str(PROSE_DIR / "wrn-agent.esl"),
        "--document-iri",
        "urn:eigenius:pub:wrn-doc:article",
        "--doc-unit-map",
        str(args.doc_unit_map),
        "--declared-by",
        "urn:eigenius:pub:wrn-doc:encoding_agent",
        "--ns",
        "urn:eigenius:pub:wrn-prose",
        "--cost-first",
        "--recency",
        "--land-in-loop",
        "--partial",
        "--verify-load",
        "--adjudications-out",
        str(args.adjudications_out),
        "--out",
        str(args.out),
    ]

    try:
        proc = subprocess.run(cmd, cwd=str(REPO_ROOT), env=env)
        return proc.returncode
    finally:
        # Clean up any leftover working directories if interrupted
        for child in args.workdir.glob("eigenius-encoding-work-*"):
            shutil.rmtree(child, ignore_errors=True)


if __name__ == "__main__":
    raise SystemExit(main())
