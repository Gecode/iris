from __future__ import annotations

from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class DimacsCnf(NamedTuple):
    """A DIMACS CNF reader: the problem line, then the clauses as literals
    ended by 0, which may run across lines."""

    spec: iris.Spec
    vars: ib.IntField[int]
    clauses: ib.IntField[list[list[int]]]


def dimacs_cnf() -> DimacsCnf:
    b = ib.SpecBuilder("dimacs-cnf")
    b.comment("c")
    b.stop("%")
    variables = b.capture("vars", ib.int_range(0))
    n = b.capture("n", ib.int_range(0))
    b.line(("p cnf ", variables, " ", n))
    literal = ib.int_range(-variables, variables)
    clauses = b.field("clauses").each(n).until_number(0).read(literal)
    return DimacsCnf(b.build(), variables, clauses)


def main() -> None:
    cnf = dimacs_cnf()
    for case in ["three-variables", "clause-across-lines"]:
        data = cnf.spec.read(f"formats/dimacs-cnf/cases/{case}/input.txt")
        print(f"{case}: {data[cnf.vars]} variables")
        for clause in data[cnf.clauses]:
            print(f"  {clause}")


if __name__ == "__main__":
    main()
