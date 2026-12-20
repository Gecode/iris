from __future__ import annotations

import json
from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib

# Weights and their sums are exact bigints: a weight stays below 2^63, and
# their sum below 2^64 - 1.
WEIGHT_BOUND = ib.big(2**63)
TOTAL_BOUND = ib.big(2**64 - 1)


class Wcnf(NamedTuple):
    """A weighted CNF reader for MaxSAT, in both forms of the MaxSAT
    Evaluations: the legacy form, with a ``p wcnf`` line whose top weight
    marks the hard clauses, and the current form, which marks a hard clause
    with ``h``. The arm of ``formula`` names the form."""

    spec: iris.Spec
    formula: ib.RecordField[iris.Record]
    literals: ib.IntField[list[list[int]]]
    top: ib.BigIntField[int | None]
    weight: ib.BigIntField[list[int | None] | None]
    hard: ib.BoolField[list[bool | None] | None]
    cost: ib.RecordField[list[iris.Record | None] | None]
    soft_weight: ib.BigIntField[list[int | None] | None]


def read_weight(reader: ib.Read0[ib.Required]) -> ib.BigIntField[int]:
    return reader.read(ib.bigint_range(1, below=WEIGHT_BOUND))


def wcnf() -> Wcnf:
    b = ib.SpecBuilder("wcnf")
    b.comment("c")
    weight_type = b.define_type("Weight", read_weight)
    with b.field("formula").choice() as formula:
        with formula.token("legacy") as legacy:
            legacy.pattern("p")
            legacy.expect("wcnf")
            variables = legacy.field("vars").read(ib.int_range(0))
            n = legacy.field("n").read(ib.int_range(0))
            top = legacy.field("top").read(ib.bigint_range(1))
            with legacy.field("clauses").each(n).block() as clauses:
                weight = clauses.field("weight").read(weight_type)
                literal = ib.int_range(-variables, variables)
                literals = clauses.field("literals").until_number(0).read(literal)
                hard = clauses.compute("hard", weight == top)
                clauses.check(weight <= top, "weight above top")

            def is_soft(clause: ib.RecordExpr) -> ib.BoolExpr:
                return ~clause.get(hard)

            def weight_of(clause: ib.RecordExpr) -> ib.BigIntExpr:
                return clause.get(weight)

            soft_total = ib.over(clauses.record).filter(is_soft).sum(weight_of)
            legacy.check(soft_total < top, "soft weights reach top")
            legacy.check(ib.sum(weight) < TOTAL_BOUND, "total weight too large")
        with formula.otherwise("current") as current:
            with current.field("clauses").open().block() as clauses:
                with clauses.field("cost").choice() as cost:
                    with cost.token("hard") as hard_cost:
                        hard_cost.pattern("h")
                    with cost.otherwise("soft") as soft_cost:
                        soft_weight = soft_cost.field("weight").read(weight_type)
                clauses.field("literals").until_number(0).read(ib.int_)

            def is_soft_cost(clause: ib.RecordExpr) -> ib.BoolExpr:
                return clause.get(cost.record).is_("soft")

            def soft_weight_of(clause: ib.RecordExpr) -> ib.BigIntExpr:
                return clause.get(cost.record).get(soft_weight)

            soft_total = ib.over(clauses.record).filter(is_soft_cost).sum(soft_weight_of)
            current.check(soft_total < TOTAL_BOUND, "total weight too large")
    return Wcnf(
        b.build(),
        formula.record,
        # Both forms read literals, so this legacy handle reads either.
        b.required(literals),
        top,
        weight,
        hard,
        cost.record,
        soft_weight,
    )


def main() -> None:
    problem = wcnf()
    data = problem.spec.read("formats/wcnf/cases/top-beyond-64-bits/input.txt")
    print(f"{iris.tag(data[problem.formula])} form, top {data[problem.top]}")
    weights, hard = data[problem.weight], data[problem.hard]
    assert weights is not None and hard is not None  # the legacy form reads them
    for literals, weight, is_hard in zip(data[problem.literals], weights, hard, strict=True):
        print(f"  {'hard' if is_hard else 'soft'} {weight} {literals}")
    # JSON carries bigints as decimal strings, so no reader of it rounds them.
    formula = json.loads(data.to_json())["data"]["formula"]
    print(f"  JSON top {formula['top']!r}, weights {[c['weight'] for c in formula['clauses']]}")

    data = problem.spec.read("formats/wcnf/cases/hard-and-soft/input.txt")
    print(f"\n{iris.tag(data[problem.formula])} form")
    costs, soft_weights = data[problem.cost], data[problem.soft_weight]
    assert costs is not None and soft_weights is not None  # the current form reads them
    clauses = zip(data[problem.literals], costs, soft_weights, strict=True)
    for literals, cost, soft_weight in clauses:
        assert cost is not None  # every clause has a cost
        print(f"  {iris.tag(cost)} {'-' if soft_weight is None else soft_weight} {literals}")


if __name__ == "__main__":
    main()
