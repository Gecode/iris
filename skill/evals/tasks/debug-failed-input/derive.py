"""Derive the expected results of the debug-failed-input task without Iris.

Written from the job format that the task's prompt describes: `#` comment
lines anywhere, a line with the numbers of jobs N and machines M, then
exactly N lines, one per job, each holding one or more steps of a 0-based
machine number and a duration. Job lines differ in length, and no job uses a
machine twice. It reads no reader spec and runs no Iris tool.

Prints one JSON object that maps each expected file to its content.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Any

TASK = Path(__file__).resolve().parent

Token = tuple[str, int, int]


class Fault(Exception):
    def __init__(self, codes: list[str], token: Token, path: list[Any]) -> None:
        super().__init__(token[0])
        self.codes = codes
        self.line = token[1]
        self.column = token[2]
        self.path = path


def line_tokens(line: str, number: int) -> list[Token]:
    """The blank-separated tokens of one line with their 1-based byte columns."""
    result: list[Token] = []
    start: int | None = None
    for index, char in enumerate(line + " "):
        if char in " \t\r":
            if start is not None:
                result.append((line[start:index], number, len(line[:start].encode()) + 1))
                start = None
        elif start is None:
            start = index
    return result


def parse(text: str) -> dict[str, Any]:
    lines = text.split("\n")
    if lines[-1] == "":
        lines.pop()
    rows = [
        line_tokens(line, number)
        for number, line in enumerate(lines, start=1)
        if not line.lstrip().startswith("#")
    ]
    header = rows.pop(0)
    n_jobs, n_machines = (int(t[0]) for t in header)
    jobs = []
    for index in range(n_jobs):
        if index >= len(rows):
            # The next job line is missing: the end of the file.
            raise Fault(["E-INPUT-MISSING"], ("", len(lines) + 1, 1), ["jobs", index])
        row = rows[index]
        pairs = [(row[k], row[k + 1]) for k in range(0, len(row), 2)]
        for step, (machine_token, _) in enumerate(pairs):
            if not 0 <= int(machine_token[0]) < n_machines:
                raise Fault(
                    ["E-INPUT-BOUNDS", "E-CHECK-FAILED"],
                    machine_token,
                    ["jobs", index, "steps", step, "machine"],
                )
        steps = []
        seen: set[int] = set()
        for step, (machine_token, duration_token) in enumerate(pairs):
            machine = int(machine_token[0])
            if machine in seen:
                # The second occurrence of the machine.
                raise Fault(
                    ["E-CHECK-FAILED"],
                    machine_token,
                    ["jobs", index, "steps", step, "machine"],
                )
            seen.add(machine)
            steps.append({"machine": machine, "duration": int(duration_token[0])})
        jobs.append({"steps": steps})
    if len(rows) > n_jobs:
        raise Fault(["E-TRAILING-INPUT"], rows[n_jobs][0], [])
    return {"n_jobs": n_jobs, "n_machines": n_machines, "jobs": jobs}


def read(name: str) -> str:
    return (TASK / name).read_text(encoding="utf-8")


def fault(name: str) -> dict[str, Any]:
    try:
        parse(read(name))
    except Fault as error:
        return {
            "codes": error.codes,
            "line": error.line,
            "column": error.column,
            "path": error.path,
        }
    raise SystemExit(f"{name}: expected a fault")


def main() -> None:
    derived: dict[str, Any] = {
        "expected/good.json": parse(read("inputs/good.txt")),
        "expected/valid-varied.json": parse(read("hidden/valid-varied.txt")),
        "expected/valid-full.json": parse(read("hidden/valid-full.txt")),
        "expected/errors.json": {
            name: fault(name)
            for name in [
                "inputs/bad.txt",
                "hidden/invalid-repeat.txt",
                "hidden/invalid-machine.txt",
                "hidden/invalid-few-jobs.txt",
                "hidden/invalid-extra-job.txt",
            ]
        },
    }
    json.dump(derived, sys.stdout, indent=2, sort_keys=True)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
