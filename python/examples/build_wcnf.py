from __future__ import annotations

from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class Wcnf(NamedTuple):
    """A weighted CNF reader for MaxSAT: one row of literals per clause, and
    whether each clause is hard. The parameter ``variant`` selects the file
    format of the MaxSAT Evaluations."""

    spec: iris.Spec
    clause: ib.IntField[list[list[int]] | None]
    hard: ib.IntField[list[int] | None]
    weight: ib.IntField[list[int] | None]


def wcnf() -> Wcnf:
    b = ib.SpecBuilder("wcnf")
    b.comment("c")
    # The MaxSAT Evaluations use two variants: since 2022 a hard clause starts
    # with "h" and there is no p line; until 2021 a "p wcnf" line gives top,
    # the weight of a hard clause.
    variant = b.param("variant", "2022")
    clause = b.forward("clause", ib.IntField[list[list[int]] | None])
    hard = b.forward("hard", ib.IntField[list[int] | None])
    with b.if_(variant == "2022") as t, t.repeat_until_eof() as c:
        # "h" or a soft clause's weight, which 0.1 cannot check
        weight_text = c.read("weight_text", ib.word)
        c.list(clause, ib.int_range(-ib.gecode.INT_MAX, ib.gecode.INT_MAX).until(0))
        c.let(hard, weight_text == "h")
    with b.else_() as e:
        e.check(variant == "2021", "variant must be 2022 or 2021")
        variables = e.capture("vars", ib.int_range(0, ib.gecode.INT_MAX))
        clauses = e.capture("clauses", ib.at_least(0))
        top = e.capture("top", ib.at_least(1))
        e.line(("p wcnf ", variables, " ", clauses, " ", top))
        with e.repeat(clauses) as c:
            weight = c.read("weight", ib.int_range(1, top))
            c.list(clause, ib.int_range(-variables, variables).until(0))
            c.let(hard, weight == top)
        e.check(
            ib.sum(weight, lambda w: (w < top) * w) < top,
            "top must exceed the sum of the soft weights",
        )
    return Wcnf(b.build(), clause, hard, weight)


def main() -> None:
    problem = wcnf()
    reads = [("hard-and-soft", "2022"), ("p-line-top", "2021")]
    for case, variant in reads:
        data = problem.spec.read(
            f"formats/wcnf/cases/{case}/input.txt", params={"variant": variant}
        )
        print(f"variant {variant}:")
        clauses, hard_flags = data[problem.clause], data[problem.hard]
        assert clauses is not None and hard_flags is not None  # both variants read them
        for clause, hard in zip(clauses, hard_flags, strict=True):
            print(f"  {'hard' if hard else 'soft'} {clause}")
        weight = data[problem.weight]
        if weight is not None:
            print(f"  weights {weight}")


if __name__ == "__main__":
    main()
