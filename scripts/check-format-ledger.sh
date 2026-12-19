#!/usr/bin/env bash
# Checks that conformance/cases/1.0/from-0.1.toml accounts for every format
# case of the saved 0.1 revision, until task v1-057 accounts for the rest of
# the 0.1 corpus and the full check-ledger command replaces this one.
#
# Usage: scripts/check-format-ledger.sh [REVISION]
#
# REVISION defaults to the saved 0.1 revision. The 0.1 source is read from
# that commit with git archive, never from the live formats/ directory, which
# holds the 1.0 format library. Run from anywhere in the checkout; it needs
# the commit (in CI: git fetch --depth=1 origin REVISION) and cargo.
set -euo pipefail

revision=${1:-e32d9f308c9593116505843ef1f3cb432250cd56}
root=$(git rev-parse --show-toplevel)
work=$(mktemp -d "${TMPDIR:-/tmp}/iris-format-ledger.XXXXXX")
trap 'rm -rf "$work"' EXIT

# The source inventory is the saved 0.1 manifest with no core cases, and the
# saved format library as its separate format root.
mkdir -p "$work/source" "$work/archive"
git -C "$root" show "$revision:conformance/cases/0.1/suite.toml" >"$work/source/suite.toml"
git -C "$root" archive "$revision" formats | tar -x -C "$work/archive"

cd "$root/rust"
cargo run --quiet --locked -p gecode-iris-conformance -- check-ledger \
  "$work/source" ../conformance/cases/1.0 \
  --source-formats "$work/archive/formats" --target-formats ../formats
