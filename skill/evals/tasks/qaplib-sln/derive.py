"""Derive the expected results of the qaplib-sln task without Iris.

Written from the description of QAPLIB solution files (R. E. Burkard,
S. E. Karisch and F. Rendl, "QAPLIB - A quadratic assignment problem
library", Journal of Global Optimization 10 (1997) 391-403, and
coral.ise.lehigh.edu/data-sets/qaplib/): the size n, the objective value,
then the permutation p(1), ..., p(n) of locations 1 through n. Some files
separate the permutation with commas. It reads no reader spec and runs no
Iris tool.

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


def tokens(text: str) -> list[Token]:
    """Every token between blanks and commas with its 1-based line and byte column."""
    result: list[Token] = []
    for number, line in enumerate(text.split("\n"), start=1):
        start: int | None = None
        for index, char in enumerate(line + " "):
            if char in " \t\r,":
                if start is not None:
                    result.append((line[start:index], number, len(line[:start].encode()) + 1))
                    start = None
            elif start is None:
                start = index
    return result


def parse(text: str) -> dict[str, Any]:
    stream = iter(tokens(text))
    n = int(next(stream)[0])
    cost = int(next(stream)[0])
    assignment: list[int] = []
    for facility in range(n):
        token = next(stream)
        location = int(token[0])
        if not 1 <= location <= n:
            raise Fault(["E-INPUT-BOUNDS", "E-CHECK-FAILED"], token, ["assignment", facility])
        if location - 1 in assignment:
            raise Fault(["E-CHECK-FAILED"], token, ["assignment", facility])
        assignment.append(location - 1)
    return {"n": n, "cost": cost, "assignment": assignment}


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
        "expected/hand12.json": parse(read("inputs/hand12.sln")),
        "expected/hand15.json": parse(read("inputs/hand15.sln")),
        "expected/valid-hand20.json": parse(read("hidden/valid-hand20.sln")),
        "expected/valid-hand5.json": parse(read("hidden/valid-hand5.sln")),
        "expected/errors.json": {
            name: fault(name)
            for name in [
                "hidden/invalid-repeated-facility.sln",
                "hidden/invalid-facility-range.sln",
            ]
        },
    }
    json.dump(derived, sys.stdout, indent=2, sort_keys=True)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
