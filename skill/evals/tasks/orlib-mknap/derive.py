"""Derive the expected results of the orlib-mknap task without Iris.

Written from the description of the multidimensional knapsack files of
J. E. Beasley's OR-Library (people.brunel.ac.uk/~mastjjb/jeb/orlib/mknapinfo.html,
file mknap1): the number of test problems K, then for each problem the number
of variables n, the number of constraints m, the optimal value (zero if
unavailable), the n profits, the m rows of n constraint coefficients and the
m right-hand sides. All values are whitespace-separated integers, so line
breaks carry no meaning. It reads no reader spec and runs no Iris tool.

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
    def __init__(self, codes: list[str], line: int, column: int, path: list[Any]) -> None:
        super().__init__(f"{line}:{column}")
        self.codes = codes
        self.line = line
        self.column = column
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


def end_of(text: str) -> tuple[int, int]:
    """The line and byte column just after the last byte of the text."""
    last = text.split("\n")[-1]
    return text.count("\n") + 1, len(last.encode()) + 1


def parse(text: str) -> list[dict[str, Any]]:
    """Every problem, each with the shared count of problems."""
    stream = iter(tokens(text))

    def token(instance: int, path: list[Any]) -> Token:
        try:
            return next(stream)
        except StopIteration:
            line, column = end_of(text)
            raise Fault(["E-INPUT-MISSING"], line, column, [instance, *path]) from None

    problems = int(token(0, ["problems"])[0])
    records = []
    for k in range(problems):

        def number(*path: Any, instance: int = k) -> int:
            return int(token(instance, list(path))[0])

        n = number("n")
        m = number("m")
        optimum_token = token(k, ["optimum"])
        optimum = int(optimum_token[0])
        profits = [number("profits", j) for j in range(n)]
        weights = [[number("weights", i, j) for j in range(n)] for i in range(m)]
        capacities = [number("capacities", i) for i in range(m)]
        if optimum > sum(profits):
            raise Fault(["E-CHECK-FAILED"], optimum_token[1], optimum_token[2], [k, "optimum"])
        records.append(
            {
                "problems": problems,
                "n": n,
                "m": m,
                "optimum": optimum,
                "profits": profits,
                "weights": weights,
                "capacities": capacities,
            }
        )
    return records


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
    sample = parse(read("inputs/mknap-hand.txt"))
    two = parse(read("hidden/valid-mknap-two.txt"))
    derived: dict[str, Any] = {
        "expected/mknap-hand-index-1.json": sample[1],
        "expected/mknap-hand-all.json": sample,
        "expected/valid-mknap-two-index-0.json": two[0],
        "expected/valid-mknap-two-all.json": two,
        "expected/errors.json": {
            name: fault(name)
            for name in [
                "hidden/invalid-truncated.txt",
                "hidden/invalid-optimum.txt",
                "hidden/invalid-missing-problem.txt",
            ]
        },
    }
    json.dump(derived, sys.stdout, indent=2, sort_keys=True)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
