from __future__ import annotations

from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class Qaplib(NamedTuple):
    """A QAPLIB reader: the size n, then the n x n matrices A and B. QAPLIB says
    only that one is the flow matrix and the other the distance matrix."""

    spec: iris.Spec
    n: ib.IntField[int]
    a: ib.IntField[list[list[int]]]
    b: ib.IntField[list[list[int]]]


def qaplib() -> Qaplib:
    b = ib.SpecBuilder("qaplib")
    # Numbers are separated by any white space, so a matrix row may span lines.
    n = b.read("n", ib.at_least(1))
    matrix_a = b.read("a", ib.int_.dims(n, n))
    matrix_b = b.read("b", ib.int_.dims(n, n))
    return Qaplib(b.build(), n, matrix_a, matrix_b)


def main() -> None:
    problem = qaplib()
    data = problem.spec.read("formats/qaplib/cases/wrapped-rows/input.txt")
    print(f"size {data[problem.n]}")
    for name, matrix in [("A", data[problem.a]), ("B", data[problem.b])]:
        print(f"{name}:")
        for row in matrix:
            print(f"  {row}")


if __name__ == "__main__":
    main()
