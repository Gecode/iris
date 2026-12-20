#!/usr/bin/env bash
# Checks the ledger conformance/cases/1.0/from-0.1.toml in both directions:
# every 0.1 source case has one disposition, and every carried 1.0 case
# names one converted or rewritten source.
#
# Usage: scripts/check-ledger.sh [REVISION]
#
# The sources are the frozen conformance/cases/0.1 and the 0.1 format
# library of REVISION, which defaults to the saved 0.1 revision; the live
# formats/ holds the 1.0 library. The 0.1 formats are read from that commit
# with git archive. Run from anywhere in the checkout; it needs the commit
# (in CI: git fetch --depth=1 origin REVISION) and cargo.
set -euo pipefail

revision=${1:-e32d9f308c9593116505843ef1f3cb432250cd56}
root=$(git rev-parse --show-toplevel)
work=$(mktemp -d "${TMPDIR:-/tmp}/iris-ledger.XXXXXX")
trap 'rm -rf "$work"' EXIT

# The frozen 0.1 suite and Specification never change, in the working tree
# either: no edited, deleted or added file.
frozen=(conformance/cases/0.1 spec/0.1)
if ! git -C "$root" diff --quiet "$revision" -- "${frozen[@]}"; then
  echo "conformance/cases/0.1 or spec/0.1 differs from $revision:" >&2
  git -C "$root" diff --stat "$revision" -- "${frozen[@]}" >&2
  exit 2
fi
untracked=$(git -C "$root" ls-files --others --exclude-standard -- "${frozen[@]}")
if [ -n "$untracked" ]; then
  echo "conformance/cases/0.1 or spec/0.1 has files that $revision lacks:" >&2
  echo "$untracked" >&2
  exit 2
fi

mkdir -p "$work/archive"
git -C "$root" archive "$revision" formats | tar -x -C "$work/archive"

cd "$root/rust"
cargo run --quiet --locked -p gecode-iris-conformance -- check-ledger \
  ../conformance/cases/0.1 ../conformance/cases/1.0 \
  --source-formats "$work/archive/formats" --target-formats ../formats
