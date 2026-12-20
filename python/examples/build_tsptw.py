from __future__ import annotations

from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class Tsptw(NamedTuple):
    """A reader for the TSP with time windows: the number of nodes, the
    distance matrix, then one line per node with its window."""

    spec: iris.Spec
    n: ib.IntField[int]
    dist: ib.MatrixField[iris.Matrix[int]]
    ready: ib.IntField[list[int]]
    due: ib.IntField[list[int]]


def read_time(reader: ib.Read0[ib.Required]) -> ib.IntField[int]:
    return reader.read(ib.int_range(0))


def tsptw() -> Tsptw:
    b = ib.SpecBuilder("tsptw")
    b.comment("#")
    n = b.field("n").read(ib.int_range(2, 1000))
    dist = b.field("dist").read(ib.matrix(n, n, ib.int_range(0)))
    time = b.define_type("Time", read_time)
    with b.field("nodes").each(n).line().block() as node:
        ready = node.field("ready").read(time)
        due = node.field("due").read(time)
        node.check_at(ready <= due, due, "window closes before it opens")
    depot = node.record.at(0)
    b.check(depot.get(ready) == 0, "depot must open at zero")
    return Tsptw(b.build(), n, dist, ready, due)


def main() -> None:
    problem = tsptw()
    data = problem.spec.read("formats/tsptw/cases/three-nodes/input.txt")
    print(f"{data[problem.n]} nodes")
    windows = zip(data[problem.ready], data[problem.due], strict=True)
    for node, (distances, (ready, due)) in enumerate(zip(data[problem.dist], windows, strict=True)):
        print(f"node {node}: open {ready}..{due}, distances {distances}")

    try:
        problem.spec.read("formats/tsptw/cases/reversed-window/input.txt")
    except iris.Error as error:
        print(f"\n{error.code} at line {error.line}, path {error.path}: {error.message}")


if __name__ == "__main__":
    main()
