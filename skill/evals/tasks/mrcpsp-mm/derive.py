"""Derive the expected results of the mrcpsp-mm task without Iris.

Written from the description of the PSPLIB multi-mode project files (.mm) in
R. Kolisch and A. Sprecher, "PSPLIB - A project scheduling problem library",
European Journal of Operational Research 96 (1996) 205-216, and the file
layout shown on https://www.om-db.wi.tum.de/psplib/: banner lines of
asterisks, "key : value" header lines, a precedence table with one line per
job (job number, number of modes, number of successors, successors), a
request table in which a job's first mode line starts with the job number and
its other mode lines start with the mode number, and the resource
availabilities. It reads no reader spec and runs no Iris tool.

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
    """An invalid token: the accepted codes, its position and its path."""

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
        if char in " \t":
            if start is not None:
                column = len(line[:start].encode()) + 1
                result.append((line[start:index], number, column))
                start = None
        elif start is None:
            start = index
    return result


def header_value(line: str) -> str:
    """The text after the first colon of a header line."""
    return line.split(":", 1)[1].strip()


def parse(text: str) -> dict[str, Any]:
    lines = text.split("\n")
    numbered = list(enumerate(lines, start=1))
    position = 0

    def next_line() -> tuple[int, str]:
        nonlocal position
        number, line = numbered[position]
        position += 1
        return number, line

    def skip_to(prefix: str) -> None:
        while not next_line()[1].strip().startswith(prefix):
            pass

    result: dict[str, Any] = {}
    skip_to("****")
    result["basedata"] = header_value(next_line()[1])
    result["seed"] = int(header_value(next_line()[1]))
    skip_to("****")
    next_line()  # projects
    jobs = int(header_value(next_line()[1]))
    result["jobs"] = jobs
    result["horizon"] = int(header_value(next_line()[1]))
    skip_to("RESOURCES")
    counts = []
    for _ in range(3):
        counts.append(int(header_value(next_line()[1]).split()[0]))
    result["renewable"], result["nonrenewable"], result["doubly"] = counts
    resources = sum(counts)
    skip_to("PRECEDENCE RELATIONS:")
    next_line()  # column labels
    precedence: list[dict[str, Any]] = []
    mode_counts: list[int] = []
    for job in range(jobs):
        number, line = next_line()
        fields = line_tokens(line, number)
        if int(fields[0][0]) != job + 1:
            raise Fault(["E-INPUT-BOUNDS", "E-CHECK-FAILED"], fields[0], ["precedence", job])
        mode_count = int(fields[1][0])
        successors = []
        for k, token in enumerate(fields[3 : 3 + int(fields[2][0])]):
            value = int(token[0])
            if not 2 <= value <= jobs:
                raise Fault(
                    ["E-INPUT-BOUNDS", "E-CHECK-FAILED"],
                    token,
                    ["precedence", job, "successors", k],
                )
            successors.append(value - 1)
        mode_counts.append(mode_count)
        precedence.append({"mode_count": mode_count, "successors": successors})
    result["precedence"] = precedence
    skip_to("REQUESTS/DURATIONS:")
    next_line()  # column labels
    skip_to("----")
    requests = []
    for job in range(jobs):
        modes = []
        for k in range(mode_counts[job]):
            number, line = next_line()
            fields = line_tokens(line, number)
            if k == 0:
                fields = fields[1:]  # the job number
            if int(fields[0][0]) != k + 1:
                raise Fault(
                    ["E-INPUT-BOUNDS", "E-CHECK-FAILED"],
                    fields[0],
                    ["requests", job, "modes", k],
                )
            values = [int(token[0]) for token in fields[1:]]
            modes.append({"duration": values[0], "demand": values[1 : 1 + resources]})
        requests.append({"modes": modes})
    result["requests"] = requests
    skip_to("RESOURCEAVAILABILITIES:")
    next_line()  # labels
    number, line = next_line()
    result["capacity"] = [int(token[0]) for token in line_tokens(line, number)]
    return result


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
        "expected/mm8.json": parse(read("inputs/mm8.mm")),
        "expected/valid-mm6.json": parse(read("hidden/valid-mm6.mm")),
        "expected/errors.json": {
            name: fault(name)
            for name in [
                "hidden/invalid-mode-number.mm",
                "hidden/invalid-successor.mm",
                "hidden/invalid-job-number.mm",
            ]
        },
    }
    json.dump(derived, sys.stdout, indent=2, sort_keys=True)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
