"""Derive the expected results of the dimacs-col-zero-based task without Iris.

Written from the DIMACS graph format of the second DIMACS implementation
challenge ("Clique and Coloring Problems Graph Format", DIMACS, 1993): `c`
lines are comments, the problem line `p edge NODES EDGES` gives the numbers
of nodes and edges, and each edge is a line `e U V` with nodes numbered from
1. The task's files have no other kinds of lines. It reads no reader spec and
runs no Iris tool.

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
        if not line.startswith("c")
    ]
    problem = rows[0]
    if [t[0] for t in problem[:2]] != ["p", "edge"]:
        raise ValueError("no problem line")
    nodes = int(problem[2][0])
    edge_count = int(problem[3][0])
    edges = []
    for index in range(edge_count):
        if 1 + index >= len(rows):
            raise Fault(["E-INPUT-MISSING"], len(lines) + 1, 1, ["edges", index])
        row = rows[1 + index]
        if row[0][0] != "e":
            raise ValueError("not an edge line")
        u_token, v_token = row[1], row[2]
        for name, token in (("u", u_token), ("v", v_token)):
            if not 1 <= int(token[0]) <= nodes:
                raise Fault(
                    ["E-INPUT-BOUNDS", "E-CHECK-FAILED"],
                    token[1],
                    token[2],
                    ["edges", index, name],
                )
        edges.append({"u": int(u_token[0]) - 1, "v": int(v_token[0]) - 1})
    if len(rows) > 1 + edge_count:
        extra = rows[1 + edge_count][0]
        raise Fault(["E-TRAILING-INPUT"], extra[1], extra[2], [])
    for index, edge in enumerate(edges):
        if edge["u"] == edge["v"]:
            u_token = rows[1 + index][1]
            raise Fault(["E-CHECK-FAILED"], u_token[1], u_token[2], ["edges", index, "u"])
    return {"nodes": nodes, "edge_count": edge_count, "edges": edges}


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
        "expected/wheel5.json": parse(read("inputs/wheel5.col")),
        "expected/valid-path.json": parse(read("hidden/valid-path.col")),
        "expected/valid-isolated.json": parse(read("hidden/valid-isolated.col")),
        "expected/errors.json": {
            name: fault(name)
            for name in [
                "hidden/invalid-self-loop.col",
                "hidden/invalid-extra-edge.col",
                "hidden/invalid-node.col",
                "hidden/invalid-few-edges.col",
            ]
        },
    }
    json.dump(derived, sys.stdout, indent=2, sort_keys=True)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
