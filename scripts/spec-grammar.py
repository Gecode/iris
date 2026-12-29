"""Check the repository's Iris 1.0 files against the Specification's grammar.

Parses every tracked .iris file outside the roots below with
spec/1.0/grammar.lark, as a reader spec or as a library declaration, through
the recognizer of `iris-conformance check-grammar`. The conformance cases are
left to that command, since some of them are syntax errors on purpose. Prints
one line per rejected file and exits 1 if there is one.

Usage: uv run --with lark==1.3.1 python -I scripts/spec-grammar.py
"""

from __future__ import annotations

import runpy
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GRAMMAR = ROOT / "spec" / "1.0" / "grammar.lark"
CHECKER = ROOT / "rust" / "iris-conformance" / "src" / "grammar" / "lark_check.py"
# The conformance cases, and the files that still hold Iris 0.1: Git pathspecs.
SKIPPED = (
    "conformance/cases",
    "editors/textmate/tests/assertions/scopes.iris",
    "editors/textmate/tests/corpus/*.iris",
    "java/iris-views",
    "java/release-check",
    "rust/iris-syntax/tests/fixtures/gecode",
    "site/examples",
)
# Iris 1.0 files below a skipped pathspec.
KEPT = ("editors/textmate/tests/corpus/1.0",)


def tracked(*pathspecs: str) -> set[str]:
    command = ["git", "ls-files", "-z", "--", *pathspecs]
    output = subprocess.run(command, cwd=ROOT, check=True, capture_output=True).stdout
    return {path for path in output.decode().split("\0") if path.endswith(".iris")}


def main() -> int:
    failures = []
    skipped: set[str] = set()
    for pathspec in SKIPPED:
        matched = tracked(pathspec)
        if not matched:
            failures.append(
                f"{pathspec}: matches no .iris file; remove it from scripts/spec-grammar.py"
            )
        skipped |= matched
    paths = sorted(tracked("*.iris") - skipped | tracked(*KEPT))
    checker = runpy.run_path(str(CHECKER))
    reader = checker["open_grammar"](str(GRAMMAR))
    library = checker["open_grammar"](str(GRAMMAR), start="library_file")
    for path in paths:
        rejection = checker["recognize"](reader, str(ROOT / path))
        if rejection is None or checker["recognize"](library, str(ROOT / path)) is None:
            continue
        failures.append(f"{path}: {rejection.splitlines()[0]}")
    for failure in failures:
        print(failure)
    print(f"{len(paths)} Iris 1.0 files checked, {len(failures)} failures")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
