#!/usr/bin/env bash
# Recompute every number in the author note on the five ED-figure observations.
# Needs the pinned slices in ../data/slices (bash ../data/fetch.sh) and an R image
# with lme4 (default: the eigenius-r image used by the wrapped-R programs).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
slices="$(cd "$here/../data/slices" && pwd)"
image="${EIGENIUS_R_IMAGE:-eigenius-r:d945510d4d958360}"
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT

python3 -I "$here/prepare.py" "$out"
echo
docker run --rm \
  -v "$slices:/slices:ro" -v "$out:/prep:ro" -v "$here:/recompute:ro" \
  "$image" Rscript /recompute/recompute.R /slices /prep
