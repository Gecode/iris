from __future__ import annotations

from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class DimacsCol(NamedTuple):
    """A DIMACS graph coloring reader: the numbers of nodes and edges, the edges,
    and the weights of the multicoloring node lines."""

    spec: iris.Spec
    nodes: ib.IntField[int]
    u: ib.IntField[list[int]]
    v: ib.IntField[list[int]]
    node: ib.IntField[list[int]]
    weight: ib.IntField[list[int]]


def dimacs_col() -> DimacsCol:
    b = ib.SpecBuilder("dimacs-col")
    b.comment("c")  # comment lines may come anywhere, also among the edges
    problem_format = b.capture("format")
    nodes = b.capture("nodes", ib.at_least(0))
    edges = b.capture("edges", ib.at_least(0))
    b.line(("p ", problem_format, " ", nodes, " ", edges))
    b.check(
        (problem_format == "edge") | (problem_format == "edges"),
        "the problem line must be p edge or p edges",
    )
    # One line per edge; files that list each edge in both directions count
    # both lines, and self-loops and repeated edges are kept as read.
    with b.repeat(edges) as edge:
        u = edge.capture("u", ib.int_range(1, nodes))
        v = edge.capture("v", ib.int_range(1, nodes))
        edge.line(("e ", u, " ", v))
    # Multicoloring files end with node lines: node needs weight colors, and a
    # node without a line needs one.
    with b.repeat_until_eof() as line:
        node = line.capture("node", ib.int_range(1, nodes))
        weight = line.capture("weight", ib.at_least(1))
        line.line(("n ", node, " ", weight))
    # A check would lift node to one record, where distinct always holds, so
    # the whole column is tested outside the check.
    with b.if_(~ib.distinct(node)) as t:
        t.check(0, "a node has two n lines")
    return DimacsCol(b.build(), nodes, u, v, node, weight)


def main() -> None:
    graph = dimacs_col()
    data = graph.spec.read("formats/dimacs-col/cases/both-directions-weights/input.txt")
    edges = list(zip(data[graph.u], data[graph.v], strict=True))
    print(f"{data[graph.nodes]} nodes, {len(edges)} edge lines")
    print(f"edges: {edges}")
    weights = dict(zip(data[graph.node], data[graph.weight], strict=True))
    for node in range(1, data[graph.nodes] + 1):
        print(f"node {node}: weight {weights.get(node, 1)}")


if __name__ == "__main__":
    main()
