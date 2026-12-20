"""Derive the expected results of the local-export task without Iris.

Written from the machine assignment format that the task's prompt describes:
a line `machines M`, a line `capacity` with the M capacities, a line
`jobs N`, then one line per job with its number (1 through N, in order), its
duration, the number of machines it may run on and those 1-based machines.
It reads no reader spec and runs no Iris tool.

A check on computed values names no input position of its own; Iris reports
it at the start of the record that defines the values, here the file's first
field, the M of the machines line.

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
    rows = [line_tokens(line, number) for number, line in enumerate(text.split("\n"), start=1)]
    machines_token = rows[0][1]
    machines = int(machines_token[0])
    capacity = [int(t[0]) for t in rows[1][1:]]
    n = int(rows[2][1][0])
    jobs: list[dict[str, Any]] = []
    durations: list[int] = []
    for index in range(n):
        row = rows[3 + index]
        if int(row[0][0]) != index + 1:
            raise Fault(["E-INPUT-BOUNDS", "E-CHECK-FAILED"], row[0], ["jobs", index])
        allowed = []
        for k, token in enumerate(row[3:]):
            if not 1 <= int(token[0]) <= machines:
                raise Fault(
                    ["E-INPUT-BOUNDS", "E-CHECK-FAILED"], token, ["jobs", index, "allowed", k]
                )
            allowed.append(int(token[0]) - 1)
        if len(allowed) != int(row[2][0]):
            raise ValueError("machine count does not match")
        durations.append(int(row[1][0]))
        jobs.append({"duration": durations[-1], "allowed": allowed})
    total_duration = sum(durations)
    if total_duration > sum(capacity):
        raise Fault(["E-CHECK-FAILED"], machines_token, [])
    return {
        "machines": machines,
        "capacity": capacity,
        "n": n,
        "jobs": jobs,
        "total_duration": total_duration,
    }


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
        "expected/plant.json": parse(read("inputs/plant.txt")),
        "expected/valid-small.json": parse(read("hidden/valid-small.txt")),
        "expected/valid-wide.json": parse(read("hidden/valid-wide.txt")),
        "expected/errors.json": {
            name: fault(name)
            for name in [
                "hidden/invalid-job-order.txt",
                "hidden/invalid-overload.txt",
                "hidden/invalid-machine.txt",
            ]
        },
    }
    json.dump(derived, sys.stdout, indent=2, sort_keys=True)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
