#!/usr/bin/env bash
#
# Copyright 2026 The Eigenius Authors
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.

# Build a snapshot with the verbs WordNet lacks (`transfect`, `lyse`, `counterstain`; D97 slice 5)
# from an aligned snapshot, in ONE step:
#
#   SPECIALIST LEXICON + curated-verbs.json ──emit(reads the base chain)──▶ verb-senses.esl ──load──▶ snapshot
#
# The base must carry the alignment layers (scripts/build-alignment-snapshot.sh, then
# scripts/build-hpo-alignment-snapshot.sh): a verb denotes the class its noun denotes AFTER the
# merges, so it is read from the committed chain and not from MRCONSO.
#
# The ESL is a build artefact of this run and is never a hand-carried input — for the reason
# scripts/build-alignment-snapshot.sh gives (a stale layer loads cleanly and nothing fails).
#
# Usage:
#   scripts/build-verb-sense-snapshot.sh --base <snapshot-dir> --out <new-snapshot-dir> \
#       [--specialist references/specialist/LEXICON] \
#       [--curated experiments/lexicon-specialist/curated-verbs.json]
#
# The docker side runs through scripts/add-layer-to-snapshot.sh; set COMPOSE_PROJECT_NAME and
# EIGENIUS_KERNEL_TAG to build in isolation from other checkouts.

set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

BASE=""
OUT=""
SPECIALIST="references/specialist/LEXICON"
CURATED="experiments/lexicon-specialist/curated-verbs.json"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --base)       BASE="$2";       shift 2 ;;
    --out)        OUT="$2";        shift 2 ;;
    --specialist) SPECIALIST="$2"; shift 2 ;;
    --curated)    CURATED="$2";    shift 2 ;;
    *) echo "error: unknown argument: $1" >&2; exit 2 ;;
  esac
done
[[ -n "$BASE" && -d "$BASE" && -f "$BASE/CURRENT" ]] || {
  echo "error: --base must be a RocksDB snapshot dir (got: '$BASE')" >&2; exit 2; }
[[ -n "$OUT" ]] || { echo "error: --out is required" >&2; exit 2; }
[[ -f "$SPECIALIST" ]] || {
  echo "error: no SPECIALIST lexicon at $SPECIALIST (scripts/provision-specialist.sh)" >&2; exit 2; }
[[ -f "$CURATED" ]] || { echo "error: no such file: $CURATED" >&2; exit 2; }

say() { echo; echo "=== $* ==="; }

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
ESL="$WORK/verb-senses.esl"

# The emitter opens RocksDB read-write, so it reads a COPY; the base is never opened in place.
say "copying the base chain for the emitter to read ($(du -sh "$BASE" | cut -f1))"
cp -a "$BASE" "$WORK/chain"

say "emitting the verb senses from $(basename "$SPECIALIST") and $(basename "$CURATED")"
cargo run --release -p eigenius-lexicon-align --features chain --bin lexicon-align-verb-emit -- \
  --snapshot "$WORK/chain" --specialist "$SPECIALIST" --curated "$CURATED" --out "$ESL"
rm -rf "$WORK/chain"

say "loading the layer onto a fresh copy of the base → $OUT"
scripts/add-layer-to-snapshot.sh --base "$BASE" --out "$OUT" "$ESL"

if [[ -f "$OUT/PROVENANCE" ]]; then
    {
        echo "verb_senses        : $(basename "$SPECIALIST") (sha256 $(sha256sum "$SPECIALIST" | cut -c1-16)), $(basename "$CURATED") (sha256 $(sha256sum "$CURATED" | cut -c1-16)) (layered by scripts/build-verb-sense-snapshot.sh)"
        echo "verb_senses_from   : $(basename "$BASE")"
        echo "verb_senses_at     : $(date -u +%Y-%m-%dT%H:%M:%SZ)"
    } >> "$OUT/PROVENANCE"
fi

# Next to the merge set for inspection; gitignored (it quotes UMLS glosses), regenerated on every run.
cp "$ESL" experiments/lexicon-align/verb-senses.esl
echo "(a copy of the emitted layer is at experiments/lexicon-align/verb-senses.esl — inspection only)"
