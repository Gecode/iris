from __future__ import annotations

from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class DimacsCol(NamedTuple):
    """A DIMACS graph colouring reader: the problem line, then edge lines and
    node weight lines in any order. A node without a weight line weighs 1."""

    spec: iris.Spec
    nodes: ib.IntField[int]
    u: ib.IntField[list[int]]
    v: ib.IntField[list[int]]
    weights: ib.IntField[list[int]]


def read_kind(reader: ib.Read0[ib.Required]) -> ib.StrField[str]:
    return reader.read(ib.one_of("edge", "edges"))


def dimacs_col() -> DimacsCol:
    b = ib.SpecBuilder("dimacs-col")
    b.comment("c")
    b.ignore_blank_lines()
    kind = b.define_type("Kind", read_kind)
    nodes = b.capture("nodes", ib.int_range(0))
    n = b.capture("n", ib.int_range(0))
    b.line(("p ", ib.discard_capture(kind), " ", nodes, " ", n))

    def read_node(reader: ib.Read0[ib.Required]) -> ib.IntField[int]:
        return reader.read(ib.int_range(1, nodes))

    node = b.define_type("Node", read_node)
    with b.sections(ib.eof()) as arms:
        with arms.arm("edges", "e").many().block() as edge:
            u = edge.field("u").read(node)
            v = edge.field("v").read(node)
        weights = arms.arm("weights", "n").keyed(1, nodes).read_or(ib.int_range(1), 1)
    b.check(ib.size(edge.record) == n, "wrong number of edges")
    return DimacsCol(b.build(), nodes, u, v, weights)


def main() -> None:
    graph = dimacs_col()
    data = graph.spec.read("formats/dimacs-col/cases/both-directions-weights/input.txt")
    edges = list(zip(data[graph.u], data[graph.v], strict=True))
    print(f"{data[graph.nodes]} nodes, {len(edges)} edge lines")
    print(f"edges: {edges}")
    # Node 3 has no weight line, so it weighs the default 1.
    for node, weight in enumerate(data[graph.weights], start=1):
        print(f"node {node}: weight {weight}")


if __name__ == "__main__":
    main()
