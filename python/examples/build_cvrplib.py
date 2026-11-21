from __future__ import annotations

from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class Cvrplib(NamedTuple):
    """A CVRPLIB reader for the capacitated vehicle routing problem: the vehicle
    capacity, the demand of each node, the depots, and either an explicit
    distance matrix or node coordinates."""

    spec: iris.Spec
    name: ib.StrField[str | None]
    n: ib.IntField[int]
    capacity: ib.IntField[int]
    edge_weight_type: ib.StrField[str]
    weight: ib.IntField[list[list[int]] | None]
    x: ib.FloatField[list[float] | None]
    y: ib.FloatField[list[float] | None]
    demand: ib.IntField[list[int]]
    depot: ib.IntField[list[int]]


def cvrplib() -> Cvrplib:
    b = ib.SpecBuilder("cvrplib")
    name = b.optional_capture("name", ib.rest)
    comment = b.optional_capture("comment", ib.rest)
    n = b.capture("n", ib.int_range(2, 46340))
    capacity = b.capture("capacity", ib.at_least(1))
    edge_weight_type = b.capture("edge_weight_type", ib.word)
    edge_weight_format = b.optional_capture("edge_weight_format", ib.word)
    display_data_type = b.optional_capture("display_data_type", ib.word)
    with b.sections(until="EOF") as s:
        s.arm(("NAME : ", name), optional=True)
        s.arm(("COMMENT : ", comment), optional=True)
        s.arm("TYPE : CVRP")
        s.arm(("DIMENSION : ", n))
        s.arm(("CAPACITY : ", capacity))
        s.arm(("EDGE_WEIGHT_TYPE : ", edge_weight_type))
        s.arm(("EDGE_WEIGHT_FORMAT : ", edge_weight_format), optional=True)
        s.arm(("DISPLAY_DATA_TYPE : ", display_data_type), optional=True)
        with s.arm("NODE_COORD_SECTION", optional=True) as a, a.repeat(n) as node:
            node.as_name("nodes")
            node.index(1)
            x = node.read("x", ib.float_)
            y = node.read("y", ib.float_)
        with s.arm("EDGE_WEIGHT_SECTION", optional=True) as a:
            with a.if_(~ib.defined(edge_weight_format)) as t:
                t.set(edge_weight_format, "FULL_MATRIX")
            bound = ib.div(ib.gecode.INT_MAX, n)
            weights = ib.int_range(0, bound).dims(n, n).layout(edge_weight_format)
            weight = a.read("weight", weights)
        with s.arm("DEMAND_SECTION") as a, a.repeat(n) as node:
            node.as_name("demands")
            node.index(1)
            demand = node.read("demand", ib.at_least(0))
        demands = node.record
        with s.arm("DEPOT_SECTION") as a:
            depot = a.list("depot", ib.int_range(1, n).until(-1))

    with b.if_(edge_weight_type == "EXPLICIT") as t:
        t.check(ib.defined(weight), "EXPLICIT needs an EDGE_WEIGHT_SECTION")
    with b.else_() as e:
        e.check(edge_weight_type == "EUC_2D", "EDGE_WEIGHT_TYPE must be EXPLICIT or EUC_2D")
        e.check(ib.defined(x), "EUC_2D needs a NODE_COORD_SECTION")
        e.check(
            (x >= -1e9) & (x <= 1e9) & (y >= -1e9) & (y <= 1e9),
            "coordinates must be between -1e9 and 1e9",
        )
    b.check(demand <= capacity, "a demand exceeds CAPACITY")
    b.check(ib.size(depot) >= 1, "DEPOT_SECTION lists no depot")
    b.check(ib.distinct(depot), "DEPOT_SECTION lists a depot twice")
    b.check(
        ib.all(depot, lambda d: demands.list[d - 1][demand] == 0),
        "a depot must have demand 0",
    )
    return Cvrplib(b.build(), name, n, capacity, edge_weight_type, weight, x, y, demand, depot)


def main() -> None:
    problem = cvrplib()
    for case in ["explicit-four", "six-nodes"]:
        data = problem.spec.read(f"formats/cvrplib/cases/{case}/input.txt")
        name = data[problem.name] or "unnamed"
        print(f"{name}: {data[problem.n]} nodes, capacity {data[problem.capacity]}")
        print(f"  {data[problem.edge_weight_type]}, depots {data[problem.depot]}")
        print(f"  demands {data[problem.demand]}")
        weight = data[problem.weight]
        if weight is not None:
            for row in weight:
                print(f"  {row}")
        x, y = data[problem.x], data[problem.y]
        if x is not None and y is not None:
            print(f"  x {x}\n  y {y}")


if __name__ == "__main__":
    main()
