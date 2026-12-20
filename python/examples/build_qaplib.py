from __future__ import annotations

from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class Qaplib(NamedTuple):
    """A QAPLIB reader: the size, then the flow and distance matrices, whose
    rows may wrap across lines."""

    spec: iris.Spec
    n: ib.IntField[int]
    a: ib.MatrixField[iris.Matrix[int]]
    b: ib.MatrixField[iris.Matrix[int]]


def qaplib() -> Qaplib:
    builder = ib.SpecBuilder("qaplib")
    n = builder.field("n").read(ib.int_range(1))
    a = builder.field("a").read(ib.matrix(n, n, ib.int_, wrapped=True))
    b = builder.field("b").read(ib.matrix(n, n, ib.int_, wrapped=True))
    return Qaplib(builder.build(), n, a, b)


def main() -> None:
    problem = qaplib()
    data = problem.spec.read("formats/qaplib/cases/wrapped-rows/input.txt")
    print(f"size {data[problem.n]}")
    for name, matrix in [("A", data[problem.a]), ("B", data[problem.b])]:
        print(f"{name}, shape {matrix.shape}:")
        for row in matrix:
            print(f"  {row}")


if __name__ == "__main__":
    main()
