from __future__ import annotations

from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class Cvrplib(NamedTuple):
    """A CVRPLIB reader for capacitated vehicle routing: the TSPLIB sections
    of a graph, given by distances or by coordinates, with a demand per node
    and the depots."""

    spec: iris.Spec
    name: ib.StrField[str | None]
    n: ib.IntField[int]
    capacity: ib.IntField[int]
    metric: ib.StrField[str]
    weights: ib.MatrixField[iris.Matrix[int] | None]
    x: ib.FloatField[list[float | None] | None]
    y: ib.FloatField[list[float | None] | None]
    demands: ib.IntField[list[int]]
    depots: ib.IntField[list[int]]


def read_metric(reader: ib.Read0[ib.Required]) -> ib.StrField[str]:
    return reader.read(ib.one_of("EXPLICIT", "EUC_2D"))


def read_coord(reader: ib.Read0[ib.Required]) -> ib.FloatField[float]:
    return reader.read(ib.float_range(-1e9, 1e9))


def read_packing(reader: ib.Read0[ib.Required]) -> ib.StrField[str]:
    return reader.read(
        ib.layouts({"FULL_MATRIX": ib.Packing.FULL, "LOWER_ROW": ib.Packing.LOWER_BY_ROWS})
    )


def cvrplib() -> Cvrplib:
    b = ib.SpecBuilder("cvrplib")
    metric_type = b.define_type("Metric", read_metric)
    coord = b.define_type("Coord", read_coord)
    packing_type = b.define_type("Packing", read_packing)
    with b.sections(ib.until("EOF")) as arms:
        name = arms.arm("name", "NAME :").optional().read(ib.rest)
        arms.arm("comments", "COMMENT :").many().read(ib.rest)
        arms.discard("TYPE :").read(ib.one_of("CVRP"))
        n = arms.arm("n", "DIMENSION :").read(ib.int_range(2))
        capacity = arms.arm("capacity", "CAPACITY :").read(ib.int_range(1))
        metric = arms.arm("metric", "EDGE_WEIGHT_TYPE :").read(metric_type)
        packing = arms.arm("packing", "EDGE_WEIGHT_FORMAT :").read_or(packing_type, "FULL_MATRIX")
        arms.arm("display_type", "DISPLAY_DATA_TYPE :").optional().read(ib.word)
        nodes = arms.arm("nodes", "NODE_COORD_SECTION").required_when(metric == "EUC_2D")
        with nodes.after().keyed(n, "id", 1) as node:
            node.field("id").read(ib.int_)
            x = node.field("x").read(coord)
            y = node.field("y").read(coord)
        distances = ib.matrix(n, n, ib.int_range(0), layout=packing)
        weight_section = arms.arm("weights", "EDGE_WEIGHT_SECTION")
        weights = weight_section.required_when(metric == "EXPLICIT").after().read(distances)
        with arms.arm("demands", "DEMAND_SECTION").after().keyed(n, "id", 1) as demand:
            demand.field("id").read(ib.int_)
            amount = demand.field("amount").read(ib.int_range(0))
        depot_section = arms.arm("depots", "DEPOT_SECTION").after().until_number(-1)
        depots = depot_section.read(ib.int_range(1, n))
    demands = demand.record
    b.check(ib.over(demands).all(lambda d: d.get(amount) <= capacity), "demand over capacity")
    b.check((ib.size(depots) > 0) & ib.distinct(depots), "need distinct depots")
    b.check(
        ib.over(depots).all(lambda d: demands.at(d - 1).get(amount) == 0),
        "depot has demand",
    )
    return Cvrplib(b.build(), name, n, capacity, metric, weights, x, y, amount, depots)


def main() -> None:
    problem = cvrplib()
    for case in ["explicit-four", "six-nodes"]:
        data = problem.spec.read(f"formats/cvrplib/cases/{case}/input.txt")
        name = data[problem.name] or "unnamed"
        print(f"{name}: {data[problem.n]} nodes, capacity {data[problem.capacity]}")
        print(f"  {data[problem.metric]}, depots {data[problem.depots]}")
        print(f"  demands {data[problem.demands]}")
        weights, x, y = data[problem.weights], data[problem.x], data[problem.y]
        print(f"  weights {'absent' if weights is None else weights.to_list()}")
        print(
            f"  coordinates {'absent' if x is None or y is None else list(zip(x, y, strict=True))}"
        )


if __name__ == "__main__":
    main()
