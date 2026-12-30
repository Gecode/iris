#!/usr/bin/env python3
"""Test reader-benchmark.py on tiny workloads with built phase programs.

Give the phase programs of one reader of Iris 1.0: the one that measures time
and the one that counts allocations, which may be the same.
"""

from __future__ import annotations

import argparse
import json
import stat
import subprocess
import sys
import tempfile
from pathlib import Path

RUNNER = Path(__file__).resolve().with_name("reader-benchmark.py")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("timed", type=Path)
    parser.add_argument("counted", type=Path)
    args = parser.parse_args()
    timed, counted = str(args.timed.resolve()), str(args.counted.resolve())
    with tempfile.TemporaryDirectory(prefix="iris-reader-benchmark-") as name:
        scratch = Path(name)
        programs = scratch / "programs.json"
        write_programs(programs, [timed], [counted])
        test_resume(scratch, programs)
        test_refusals(scratch, programs)
        test_wrong_programs(scratch, timed, counted)
    print("reader-benchmark.py: resume, refusals, wrong programs and analysis pass")


def write_programs(path: Path, timed: list[str], counted: list[str]) -> None:
    program = {"time": timed, "count": counted, "tools": "test", "revision": "test"}
    program["files"] = [timed[-1], counted[-1]]
    path.write_text(json.dumps({"cpp-1.0": program}))


def run(scratch: Path, programs: Path, name: str, *options: str) -> subprocess.CompletedProcess:
    small = ["--sizes", "2", "--samples", "1", "--rounds", "1", *options]
    request = ["run", name, str(programs), "--results", str(scratch / "results"), *small]
    return runner(*request)


def runner(*args: str) -> subprocess.CompletedProcess:
    request = [sys.executable, "-I", str(RUNNER), *args]
    return subprocess.run(request, capture_output=True, text=True, check=False)


def expect(result: subprocess.CompletedProcess, text: str = "") -> None:
    """Require success, or a failure whose message has ``text``."""
    if (result.returncode == 0) == bool(text) or text not in result.stderr:
        wanted = f"a failure with {text!r}" if text else "success"
        raise SystemExit(f"wanted {wanted}, got {result.returncode}:\n{result.stderr}")


def test_resume(scratch: Path, programs: Path) -> None:
    expect(run(scratch, programs, "one"))
    cells = {path: path.stat().st_mtime_ns for path in scratch.glob("results/one/cells/*/*.json")}
    assert len(cells) > 20, cells
    lost = min(cells)
    lost.unlink()
    expect(runner("analyze", str(scratch / "results/one")), "finish the run first")
    expect(run(scratch, programs, "one"))
    changed = [path for path, time in cells.items() if path.stat().st_mtime_ns != time]
    assert changed == [lost], changed
    # The JSON file of a run gives the same tables as its directory.
    saved = scratch / "one.json"
    first = runner("analyze", str(scratch / "results/one"), "--json", str(saved))
    expect(first)
    second = runner("analyze", str(saved))
    assert first.stdout == second.stdout and "| dimacs | dimacs | read | 2 |" in first.stdout


def test_refusals(scratch: Path, programs: Path) -> None:
    expect(run(scratch, programs, "one", "--samples", "2"), "choose a new name")
    expect(run(scratch, programs, "two", "--sizes", "2", "3"), "sizes must double")
    expect(run(scratch, programs, "two", "--rounds", "0"), "must be positive")


def test_wrong_programs(scratch: Path, timed: str, counted: str) -> None:
    """A wrong sum and a failure each stop the run before any measurement."""
    for name, body, message in (
        ("sum", f'[ "$4" = column ] && echo 1 || exec "{timed}" "$@"', "instead of"),
        ("status", "echo broken >&2; exit 3", "broken"),
    ):
        script = scratch / f"{name}.sh"
        script.write_text(f"#!/bin/sh\n{body}\n")
        script.chmod(script.stat().st_mode | stat.S_IXUSR)
        programs = scratch / f"{name}.json"
        write_programs(programs, [str(script)], [counted])
        expect(run(scratch, programs, name), message)
        assert not (scratch / "results" / name / "cells").exists()


if __name__ == "__main__":
    main()
