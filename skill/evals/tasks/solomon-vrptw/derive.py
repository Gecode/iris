"""Derive the expected results of the solomon-vrptw task without Iris.

Written from the instance format of M. M. Solomon, "Algorithms for the
vehicle routing and scheduling problems with time window constraints",
Operations Research 35 (1987) 254-265, as laid out in the Solomon and
Gehring-Homberger benchmark files: the instance name, a VEHICLE block with
the number of vehicles and their capacity, and a CUSTOMER block with one line
per customer (number, coordinates, demand, ready time, due date, service
time), customer 0 being the depot. Blank lines carry no meaning. It reads no
reader spec and runs no Iris tool.

Prints one JSON object that maps each expected file to its content.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Any

TASK = Path(__file__).resolve().parent

Token = tuple[str, int, int]
FIELDS = ("id", "x", "y", "demand", "ready", "due", "service")


class Fault(Exception):
    def __init__(self, codes: list[str], token: Token, path: list[Any]) -> None:
        super().__init__(token[0])
        self.codes = codes
        self.line = token[1]
        self.column = token[2]
        self.path = path


def line_tokens(line: str, number: int) -> list[Token]:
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
    rows = [
        line_tokens(line, number)
        for number, line in enumerate(text.split("\n"), start=1)
        if line.strip()
    ]
    name = rows[0][0][0]
    if [t[0] for t in rows[1]] != ["VEHICLE"] or [t[0] for t in rows[4]] != ["CUSTOMER"]:
        raise ValueError("not a Solomon file")
    vehicles, capacity = (int(t[0]) for t in rows[3])
    customers = []
    for index, row in enumerate(rows[6:]):
        values = dict(zip(FIELDS, (int(t[0]) for t in row), strict=True))
        tokens = dict(zip(FIELDS, row, strict=True))
        if values["demand"] > capacity:
            raise Fault(
                ["E-INPUT-BOUNDS", "E-CHECK-FAILED"],
                tokens["demand"],
                ["customers", index, "demand"],
            )
        if values["ready"] > values["due"]:
            raise Fault(
                ["E-CHECK-FAILED", "E-INPUT-BOUNDS"],
                tokens["due"],
                ["customers", index, "due"],
            )
        customers.append(values)
    if customers[0]["demand"] != 0:
        raise Fault(
            ["E-CHECK-FAILED", "E-INPUT-BOUNDS"],
            dict(zip(FIELDS, rows[6], strict=True))["demand"],
            ["customers", 0, "demand"],
        )
    return {"name": name, "vehicles": vehicles, "capacity": capacity, "customers": customers}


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
        "expected/h105.json": parse(read("inputs/h105.txt")),
        "expected/valid-h107.json": parse(read("hidden/valid-h107.txt")),
        "expected/errors.json": {
            name: fault(name)
            for name in [
                "hidden/invalid-window.txt",
                "hidden/invalid-demand.txt",
                "hidden/invalid-depot-demand.txt",
            ]
        },
    }
    json.dump(derived, sys.stdout, indent=2, sort_keys=True)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
