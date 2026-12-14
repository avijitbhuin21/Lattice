#!/bin/sh
# Build the paper artifact archive from committed files only (git archive never includes .env
# or other untracked files). Output goes to the SSD scratch area, never the internal disk.
set -eu
SSD=/Volumes/AcasisSSDDrive
[ -d "$SSD/tools" ] || { echo "SSD not mounted; refusing to write elsewhere" >&2; exit 1; }
cd "$(git rev-parse --show-toplevel)"
if [ -n "$(git status --porcelain -- paper experiments phase0 crates ARTIFACT.md)" ]; then
  echo "uncommitted changes under artifact paths; commit first" >&2
  exit 1
fi
REV=$(git rev-parse --short HEAD)
OUT="$SSD/tools/tmp/lattice-paper-artifact-$REV.tar.gz"
mkdir -p "$SSD/tools/tmp"
git archive --format=tar.gz --prefix="lattice-paper-artifact-$REV/" -o "$OUT" HEAD -- \
  ARTIFACT.md README.md Cargo.toml Cargo.lock rust-toolchain.toml crates phase0 experiments paper \
  ':(exclude)experiments/rq2/results/excluded_nonglm'
if tar -tzf "$OUT" | grep -qE '(^|/)\.env($|\.)'; then
  echo "archive contains a .env file; aborting" >&2
  rm -f "$OUT"
  exit 1
fi
echo "$OUT ($(du -h "$OUT" | cut -f1))"
