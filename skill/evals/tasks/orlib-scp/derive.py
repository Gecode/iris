"""Derive the expected results of the orlib-scp task without Iris.

Written from the description of the set covering files of J. E. Beasley's
OR-Library (people.brunel.ac.uk/~mastjjb/jeb/orlib/scpinfo.html): the number
of rows m and columns n, the cost of each column, then for each row the
number of columns that cover it followed by those columns, numbered from 1.
All values are whitespace-separated integers, so line breaks carry no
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

    def number() -> int:
        return int(next(stream)[0])

    def at_least_one(path: list[Any]) -> int:
        """A cost or a row's count, which must be positive."""
        token = next(stream)
        if int(token[0]) < 1:
            raise Fault(["E-INPUT-BOUNDS", "E-CHECK-FAILED"], token, path)
        return int(token[0])

    rows = number()
    columns = number()
    costs = [at_least_one(["costs", j]) for j in range(columns)]
    cover = []
    for row in range(rows):
        listed: list[int] = []
        for k in range(at_least_one(["cover", row])):
            token = next(stream)
            column = int(token[0])
            if not 1 <= column <= columns:
                raise Fault(["E-INPUT-BOUNDS", "E-CHECK-FAILED"], token, ["cover", row, k])
            if column - 1 in listed:
                raise Fault(["E-CHECK-FAILED"], token, ["cover", row, k])
            listed.append(column - 1)
        cover.append(listed)
    return {
        "rows": rows,
        "columns": columns,
        "costs": costs,
        "cover": cover,
        "total_cost": sum(costs),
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
        "expected/scp-hand1.json": parse(read("inputs/scp-hand1.txt")),
        "expected/valid-scp-hand2.json": parse(read("hidden/valid-scp-hand2.txt")),
        "expected/valid-scp-hand3.json": parse(read("hidden/valid-scp-hand3.txt")),
        "expected/errors.json": {
            name: fault(name)
            for name in [
                "hidden/invalid-column-range.txt",
                "hidden/invalid-repeated-column.txt",
                "hidden/invalid-zero-cost.txt",
                "hidden/invalid-empty-row.txt",
            ]
        },
    }
    json.dump(derived, sys.stdout, indent=2, sort_keys=True)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
