from __future__ import annotations

from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class Tsplib(NamedTuple):
    """A TSPLIB reader. A file gives either an explicit distance matrix, in
    one of nine packings, or node coordinates, from which the distances
    follow; the other is absent."""

    spec: iris.Spec
    name: ib.StrField[str | None]
    n: ib.IntField[int]
    metric: ib.StrField[str]
    weights: ib.MatrixField[iris.Matrix[int] | None]
    x: ib.FloatField[list[float | None] | None]
    y: ib.FloatField[list[float | None] | None]


PACKINGS = {
    "FULL_MATRIX": ib.Packing.FULL,
    "LOWER_ROW": ib.Packing.LOWER_BY_ROWS,
    "UPPER_ROW": ib.Packing.UPPER_BY_ROWS,
    "LOWER_COL": ib.Packing.LOWER_BY_COLUMNS,
    "UPPER_COL": ib.Packing.UPPER_BY_COLUMNS,
    "LOWER_DIAG_ROW": ib.Packing.LOWER_DIAGONAL_BY_ROWS,
    "UPPER_DIAG_ROW": ib.Packing.UPPER_DIAGONAL_BY_ROWS,
    "LOWER_DIAG_COL": ib.Packing.LOWER_DIAGONAL_BY_COLUMNS,
    "UPPER_DIAG_COL": ib.Packing.UPPER_DIAGONAL_BY_COLUMNS,
}


def read_metric(reader: ib.Read0[ib.Required]) -> ib.StrField[str]:
    return reader.read(ib.one_of("EXPLICIT", "EUC_2D", "CEIL_2D", "ATT", "GEO"))


def read_coord(reader: ib.Read0[ib.Required]) -> ib.FloatField[float]:
    return reader.read(ib.float_range(-1e9, 1e9))


def read_packing(reader: ib.Read0[ib.Required]) -> ib.StrField[str]:
    return reader.read(ib.layouts(PACKINGS))


def tsplib() -> Tsplib:
    b = ib.SpecBuilder("tsplib")
    metric_type = b.define_type("Metric", read_metric)
    coord = b.define_type("Coord", read_coord)
    packing_type = b.define_type("Packing", read_packing)
    with b.sections(ib.until("EOF")) as arms:
        name = arms.arm("name", "NAME :").optional().read(ib.rest)
        arms.arm("comments", "COMMENT :").many().read(ib.rest)
        arms.arm("kind", "TYPE :").optional().read(ib.word)
        n = arms.arm("n", "DIMENSION :").read(ib.int_range(2))
        metric = arms.arm("metric", "EDGE_WEIGHT_TYPE :").read_or(metric_type, "EXPLICIT")
        packing = arms.arm("packing", "EDGE_WEIGHT_FORMAT :").read_or(packing_type, "FULL_MATRIX")
        arms.arm("coord_type", "NODE_COORD_TYPE :").optional().read(ib.word)
        arms.arm("display_type", "DISPLAY_DATA_TYPE :").optional().read(ib.word)
        nodes = arms.arm("nodes", "NODE_COORD_SECTION").required_when(metric != "EXPLICIT")
        with nodes.after().keyed(n, "id", 1) as node:
            node.field("id").read(ib.int_)
            x = node.field("x").read(coord)
            y = node.field("y").read(coord)
        distances = ib.matrix(n, n, ib.int_range(0), layout=packing)
        weight_section = arms.arm("weights", "EDGE_WEIGHT_SECTION")
        weights = weight_section.required_when(metric == "EXPLICIT").after().read(distances)
        display = arms.arm("display", "DISPLAY_DATA_SECTION").optional()
        with display.after().keyed(n, "id", 1) as point:
            point.field("id").read(ib.int_)
            point.field("x").read(ib.float_)
            point.field("y").read(ib.float_)
    return Tsplib(b.build(), name, n, metric, weights, x, y)


def main() -> None:
    problem = tsplib()
    for case in ["explicit-five", "euc-2d-five"]:
        data = problem.spec.read(f"formats/tsplib/cases/{case}/input.txt")
        name = data[problem.name] or "unnamed"
        print(f"{name}: {data[problem.n]} cities, {data[problem.metric]}")
        weights, x, y = data[problem.weights], data[problem.x], data[problem.y]
        print(f"  weights {'absent' if weights is None else weights.to_list()}")
        print(
            f"  coordinates {'absent' if x is None or y is None else list(zip(x, y, strict=True))}"
        )


if __name__ == "__main__":
    main()
