"""Derive the expected results of the patterson-rcp task without Iris.

Written from the Patterson format for resource-constrained project scheduling
(J. H. Patterson, "A comparison of exact approaches for solving the multiple
constrained resource, project scheduling problem", Management Science 30
(1984) 854-867), as used by the RCP files distributed with PSPLIB: the number
of activities and of resources, the resource capacities, then per activity
its duration, its resource demands, its number of successors and their
numbers. All values are whitespace-separated integers, so line breaks carry no
meaning. It reads no reader spec and runs no Iris tool.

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
    """Every blank-separated token with its 1-based line and byte column."""
    result: list[Token] = []
    for number, line in enumerate(text.split("\n"), start=1):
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
    stream = iter(tokens(text))

    def token() -> Token:
        return next(stream)

    def number() -> int:
        return int(token()[0])

    n = number()
    resources = number()
    capacity = [number() for _ in range(resources)]
    activities = []
    for index in range(n):
        duration = number()
        demand = [number() for _ in range(resources)]
        successors = []
        for k in range(number()):
            successor = token()
            value = int(successor[0])
            if not index + 1 < value <= n:
                raise Fault(
                    ["E-INPUT-BOUNDS", "E-CHECK-FAILED"],
                    successor,
                    ["activities", index, "successors", k],
                )
            successors.append(value)
        activities.append({"duration": duration, "demand": demand, "successors": successors})
    return {"n": n, "resources": resources, "capacity": capacity, "activities": activities}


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
        "expected/pat10.json": parse(read("inputs/pat10.rcp")),
        "expected/valid-pat8.json": parse(read("hidden/valid-pat8.rcp")),
        "expected/valid-pat4.json": parse(read("hidden/valid-pat4.rcp")),
        "expected/errors.json": {
            "hidden/invalid-successor-order.rcp": fault("hidden/invalid-successor-order.rcp"),
            "hidden/invalid-last-successor.rcp": fault("hidden/invalid-last-successor.rcp"),
        },
    }
    json.dump(derived, sys.stdout, indent=2, sort_keys=True)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
