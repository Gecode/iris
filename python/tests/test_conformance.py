"""The Iris 1.0 suite and the format library through tests/conformance_driver.py
and the installed ``iris``.

The binding adds no reader behavior, so it fails exactly the cases that
conformance/gaps/rust.json leaves unfinished in the Rust reader, for the same
reasons. Every other case must pass. This development accounting is not a
conformance pass.
"""

from __future__ import annotations

import json
import re
import shlex
import shutil
import subprocess
import sys
import sysconfig
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DRIVER = Path(__file__).with_name("conformance_driver.py")
SUITE = ROOT / "conformance/cases/1.0"
FORMATS = ROOT / "formats"
OPENING = [
    "conformance/cases/1.0/spec-examples/README--opening-jobshop",
    "conformance/cases/1.0/read/opening-jobshop-duplicate",
    "conformance/cases/1.0/read/opening-jobshop-missing-duration",
]
# The runner's report line for a driver that refuses a request.
MISUSE = "driver misuse (exit 2)"


def run_suite() -> tuple[dict[str, str], dict[str, list[str]]]:
    """Run the suite; return each case's status and the details of each failure,
    keyed by its path from the repository root."""
    iris = shutil.which("iris", path=sysconfig.get_path("scripts"))
    assert iris is not None, "the iris console script is not installed"
    driver = shlex.join([sys.executable, "-I", str(DRIVER)])
    result = subprocess.run(
        [iris, "conformance", "--version", "1.0", driver, str(SUITE), str(FORMATS)],
        cwd=ROOT,
        capture_output=True,
        check=False,
        text=True,
        encoding="utf-8",
    )
    assert result.stderr == ""
    statuses: dict[str, str] = {}
    details: dict[str, list[str]] = {}
    case = ""
    for line in result.stdout.splitlines():
        if match := re.fullmatch(r"(PASS|FAIL|XFAIL|XPASS|UNREPRESENTABLE|SKIP) (.*)", line):
            case = (ROOT / match[2]).resolve().relative_to(ROOT).as_posix()
            statuses[case] = match[1]
            details[case] = []
        elif line.startswith("  "):
            details[case].append(line.strip())
    return statuses, details


def test_the_binding_fails_only_the_unfinished_rust_cases() -> None:
    gaps = json.loads((ROOT / "conformance/gaps/rust.json").read_text(encoding="utf-8"))
    assert (gaps["driver"], gaps["language"]) == ("rust", "1.0")
    statuses, details = run_suite()
    assert set(statuses.values()) <= {"PASS", "FAIL"}
    for case in OPENING:
        assert statuses[case] == "PASS", details[case]
    assert any(case.startswith("formats/") for case in statuses), "no format case ran"
    failed = {case for case, status in statuses.items() if status == "FAIL"}
    unlisted = {case: details[case] for case in failed - gaps["cases"].keys()}
    assert not unlisted, "unlisted failures"
    assert not gaps["cases"].keys() - failed, "stale gaps"
    # A refused request is always a transport gap. The converse does not hold:
    # the Rust driver refuses dzn before it parses the reader spec, while this
    # driver parses first and can report an unfinished language feature.
    for case in failed:
        if any(MISUSE in detail for detail in details[case]):
            assert gaps["cases"][case]["kind"] == "transport", (case, details[case])
