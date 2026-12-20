"""Derive the expected results of the wcnf-maxsat task without Iris.

Written from the input format rules of the MaxSAT Evaluations
(maxsat-evaluations.github.io): the current layout, used from 2022, has no
`p` line, starts a hard clause with `h` and a soft clause with its weight;
the legacy layout, used until 2021, starts with `p wcnf VARS CLAUSES TOP`,
starts every clause with its weight and makes a clause hard when its weight
is TOP. Lines starting with `c` are comments, and a clause is a list of
nonzero literals ended by 0 that may cross lines. It reads no reader spec
and runs no Iris tool.

Plain JSON writes big integers as strings of decimal digits.

Prints one JSON object that maps each expected file to its content.
"""

from __future__ import annotations

import json
import sys
from collections.abc import Iterator
from pathlib import Path
from typing import Any

TASK = Path(__file__).resolve().parent

Token = tuple[str, int, int]
WEIGHT_LIMIT = 2**63
TOTAL_LIMIT = 2**64 - 1


class Fault(Exception):
    def __init__(self, codes: list[str], token: Token, path: list[Any]) -> None:
        super().__init__(token[0])
        self.codes = codes
        self.line = token[1]
        self.column = token[2]
        self.path = path


def tokens(text: str) -> list[Token]:
    """Every blank-separated token outside comment lines, with its position."""
    result: list[Token] = []
    for number, line in enumerate(text.split("\n"), start=1):
        if line.lstrip().startswith("c"):
            continue
        start: int | None = None
        for index, char in enumerate(line + " "):
            if char in " \t\r":
                if start is not None:
                    result.append((line[start:index], number, len(line[:start].encode()) + 1))
                    start = None
            elif start is None:
                start = index
    return result


def weight(token: Token, path: list[Any]) -> int:
    value = int(token[0])
    if not 1 <= value < WEIGHT_LIMIT:
        raise Fault(["E-INPUT-BOUNDS", "E-CHECK-FAILED"], token, path)
    return value


def literals(stream: Iterator[Token], bound: int | None, path: list[Any]) -> list[int]:
    result: list[int] = []
    for token in stream:
        value = int(token[0])
        if value == 0:
            return result
        if bound is not None and not -bound <= value <= bound:
            raise Fault(["E-INPUT-BOUNDS", "E-CHECK-FAILED"], token, [*path, len(result)])
        result.append(value)
    raise ValueError("a clause without its terminating 0")


def legacy(stream: Iterator[Token]) -> dict[str, Any]:
    if next(stream)[0] != "wcnf":
        raise ValueError("not a WCNF problem line")
    variables_token = next(stream)
    variables = int(variables_token[0])
    n = int(next(stream)[0])
    top_token = next(stream)
    top = int(top_token[0])
    clauses: list[dict[str, Any]] = []
    weights: list[int] = []
    for index in range(n):
        path = ["formula", "clauses", index]
        weight_token = next(stream)
        value = weight(weight_token, [*path, "weight"])
        listed = literals(stream, variables, [*path, "literals"])
        if value > top:
            raise Fault(["E-CHECK-FAILED", "E-INPUT-BOUNDS"], weight_token, [*path, "weight"])
        weights.append(value)
        clauses.append({"weight": str(value), "literals": listed, "hard": value == top})
    if sum(w for w in weights if w != top) >= top:
        raise Fault(["E-CHECK-FAILED"], top_token, ["formula", "top"])
    if sum(weights) >= TOTAL_LIMIT:
        # A check on a computed value names no position of its own; Iris
        # reports it at the start of its record, the first field, VARS.
        raise Fault(["E-CHECK-FAILED"], variables_token, ["formula"])
    return {"$tag": "legacy", "vars": variables, "n": n, "top": str(top), "clauses": clauses}


def current(stream: Iterator[Token]) -> dict[str, Any]:
    clauses = []
    total = 0
    first: Token | None = None
    for token in stream:
        first = first or token
        path = ["formula", "clauses", len(clauses)]
        if token[0] == "h":
            cost: dict[str, Any] = {"$tag": "hard"}
        else:
            value = weight(token, [*path, "cost", "weight"])
            total += value
            cost = {"$tag": "soft", "weight": str(value)}
        clauses.append({"cost": cost, "literals": literals(stream, None, [*path, "literals"])})
    if total >= TOTAL_LIMIT and first is not None:
        # Reported at the start of the record, the first clause's first token.
        raise Fault(["E-CHECK-FAILED"], first, ["formula"])
    return {"$tag": "current", "clauses": clauses}


def parse(text: str) -> dict[str, Any]:
    stream = iter(tokens(text))
    first = next(stream)
    if first[0] == "p":
        return {"formula": legacy(stream)}
    return {"formula": current(iter([first, *stream]))}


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
        "expected/current.json": parse(read("inputs/current.wcnf")),
        "expected/valid-legacy.json": parse(read("hidden/valid-legacy.wcnf")),
        "expected/valid-current-only-soft.json": parse(read("hidden/valid-current-only-soft.wcnf")),
        "expected/errors.json": {
            name: fault(name)
            for name in [
                "hidden/invalid-soft-reach-top.wcnf",
                "hidden/invalid-literal.wcnf",
                "hidden/invalid-weight-above-top.wcnf",
                "hidden/invalid-weight-range.wcnf",
                "hidden/invalid-total-current.wcnf",
                "hidden/invalid-total-legacy.wcnf",
            ]
        },
    }
    json.dump(derived, sys.stdout, indent=2, sort_keys=True)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
