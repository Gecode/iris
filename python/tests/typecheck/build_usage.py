"""Builds reader specs with precise handle types; pyright and mypy accept it.

The type checkers read this file and never run it. Each ``assert_type`` pins
the type that ``data[handle]`` gives for a value type, a depth or a presence.
"""

from __future__ import annotations

from typing import Any

from typing_extensions import assert_type

import gecode_iris as iris
import gecode_iris.build as ib


def value_types(data: iris.Data) -> None:
    b = ib.SpecBuilder("values")
    n = b.field("n").read(ib.int_range(1))
    big = b.field("big").read(ib.bigint)
    real = b.field("real").read(ib.float_)
    cents = b.field("cents").read(ib.decimal(2).within(0, 10))
    label = b.field("label").read(ib.one_of("a", "b"))
    index = b.field("index").read(ib.one_of("a", "b").as_indices_from(1))
    word = b.field("word").read(ib.word)
    assert_type(n, ib.IntField[int])
    assert_type(data[n], int)
    assert_type(data[big], int)
    assert_type(big, ib.BigIntField[int])
    assert_type(data[real], float)
    assert_type(cents, ib.IntField[int])
    assert_type(label, ib.StrField[str])
    assert_type(index, ib.IntField[int])
    assert_type(data[word], str)
    shifted = b.field("shifted").read(ib.int_.subtract(1))
    assert_type(data[shifted], int)
    flag = b.compute("flag", n > 1)
    assert_type(data[flag], bool)


def arrays_and_matrices(data: iris.Data) -> None:
    b = ib.SpecBuilder()
    n = b.field("n").read(ib.int_)
    row = b.field("row").each(n).read(ib.int_)
    grid = b.field("grid").each(n).each(n).read(ib.word)
    letters = b.field("letters").read(ib.chars)
    codes = b.field("codes").line().read(ib.chars_of("ab").as_indices_from(0))
    costs = b.field("costs").read(ib.matrix(n, n, ib.int_))
    weights = b.field("weights").read(ib.matrix(n, n, ib.float_, wrapped=True))
    assert_type(data[row], list[int])
    assert_type(data[grid], list[list[str]])
    assert_type(data[letters], list[str])
    assert_type(data[codes], list[int])
    assert_type(data[costs], iris.Matrix[int])
    assert_type(data[weights], iris.Matrix[float])
    rows = b.field("rows").each(n).read(ib.matrix(n, n, ib.int_))
    assert_type(data[rows], list[iris.Matrix[int]])
    deep = b.field("deep").each(1).each(1).each(1).each(1).each(1).each(1).each(1).each(1)
    assert_type(deep, ib.Read8[ib.Required])
    deepest = deep.each(1).read(ib.int_)
    assert_type(deepest, ib.DynField)
    assert_type(data[deepest], Any)


def blocks(data: iris.Data) -> None:
    b = ib.SpecBuilder()
    n = b.field("n").read(ib.int_)
    with b.field("jobs").each(n).line().block() as job:
        assert_type(job, ib.Scope1[ib.Required])
        m = job.field("m").read(ib.int_)
        assert_type(data[m], list[int])
        with job.field("steps").each(m).block() as step:
            assert_type(step, ib.Scope2[ib.Required])
            machine = step.field("machine").read(ib.int_range(0, below=m))
            assert_type(data[machine], list[list[int]])
        total = job.compute("total", ib.sum(machine))
        assert_type(data[total], list[int])
        copy = job.compute("copy", machine, as_=ib.IntField[list[list[int]]])
        assert_type(copy, ib.IntField[list[list[int]]])
        last = job.let("last", m - 1)
        assert_type(last, ib.IntExpr)
    assert_type(job.record, ib.RecordField[list[iris.Record]])
    assert_type(step.record, ib.RecordField[list[list[iris.Record]]])
    with b.field("cells").keyed(n, "at", 1) as cell:
        assert_type(cell, ib.Scope1[ib.Required])
    with b.field("pair").pattern() as pair:
        left = pair.capture("left", ib.int_)
        right = pair.capture("right", ib.word)
        pair.pattern(("(", left, ", ", right, ")"))
    assert_type(data[left], int)
    assert_type(data[right], str)
    with b.line_block() as line:
        first = line.field("first").read(ib.int_)
    assert_type(data[first], int)


def presence(data: iris.Data) -> None:
    b = ib.SpecBuilder()
    n = b.field("n").read(ib.int_)
    with b.field("shape").choice() as shape:
        assert_type(shape.record, ib.RecordField[iris.Record])
        with shape.token("circle") as circle:
            assert_type(circle, ib.Scope0[ib.Maybe])
            radius = circle.capture("radius", ib.float_)
            circle.pattern(("circle ", radius))
        with shape.otherwise("points") as points:
            xs = points.field("xs").each(n).read(ib.int_)
    assert_type(data[radius], float | None)
    assert_type(data[xs], list[int | None] | None)
    # A default makes a section arm as present as the block of the sections.
    with (
        b.field("block").choice() as block,
        block.line("full") as full,
        full.sections(ib.eof()) as arms,
    ):
        cap = arms.arm("cap", "CAP").read_or(ib.int_, 4)
        weights = arms.arm("weights", "W").keyed(1, 2).read_or(ib.int_, 1)
    assert_type(data[cap], int | None)
    assert_type(data[weights], list[int | None] | None)
    sure = b.required(xs)
    assert_type(data[sure], list[int])
    unsure = ib.maybe(n)
    assert_type(data[unsure], int | None)
    first, second = b.field("either").if_(
        n > 0, lambda r: r.read(ib.int_), lambda r: r.read(ib.int_)
    )
    assert_type(first, ib.IntField[int])
    del second


def sections(data: iris.Data) -> None:
    b = ib.SpecBuilder()
    n = b.field("n").read(ib.int_)
    with b.sections(ib.eof(), skip_other=True) as arms:
        size = arms.arm("size", "SIZE").read(ib.int_)
        note = arms.arm("note", "NOTE").optional().read(ib.rest)
        tags = arms.arm("tags", "TAG").many().read(ib.word)
        limit = arms.arm("limit", "LIMIT").optional().read_or(ib.int_, 0)
        demand = arms.arm("demand", "DEMAND").keyed(1, n).read(ib.int_)
        with arms.arm("depot", "DEPOT").block() as depot:
            node = depot.field("node").read(ib.int_)
        after = arms.arm("edges", "EDGES").after().each(n).read(ib.int_)
        arms.discard("EOF").read(ib.rest)
        row = arms.arm("row", "ROW").inline().each(n).read(ib.int_)
        rows = arms.arm("rows", "ROWS").keyed(1, n).inline().each(n).read(ib.int_)
        grid = arms.arm("grid", "GRID").keyed(1, n).read(ib.chars)
        arms.discard("SKIP").keyed(1, n).inline().each(n).read(ib.int_)
        arms.discard("REST").after().line().read(ib.rest)
    assert_type(data[size], int)
    assert_type(data[note], str | None)
    assert_type(data[tags], list[str])
    assert_type(data[limit], int)
    assert_type(data[demand], list[int | None] | None)
    assert_type(data[node], int)
    assert_type(data[after], list[int])
    assert_type(data[row], list[int])
    assert_type(data[rows], list[list[int | None] | None] | None)
    assert_type(data[grid], list[list[str | None] | None] | None)
    with (
        b.sections(ib.until(("END",))) as optional,
        optional.arm("extra", "EXTRA").optional().block() as extra,
    ):
        value = extra.field("value").read(ib.int_)
    assert_type(data[value], int | None)


def types_and_discards(data: iris.Data) -> None:
    b = ib.SpecBuilder()
    n = b.field("n").read(ib.int_)

    def pair(reader: ib.Read0[ib.Required]) -> ib.IntField[list[int]]:
        return reader.each(2).read(ib.int_)

    pairs_of = b.define_type("Pair", pair)
    assert_type(pairs_of, ib.Array1[ib.IntReader])
    pairs = b.field("pairs").each(n).read(pairs_of)
    assert_type(data[pairs], list[list[int]])
    b.discard().each(n).read(ib.int_)
    with b.discard().block() as skipped:
        assert_type(skipped, ib.ScopeN[None])
    b.skip_blank_lines()
    b.expect("END")


def settings_and_expressions(data: iris.Data) -> iris.Spec:
    b = ib.SpecBuilder("settings.iris")
    b.format("example").comment("#", "%").separators(",").ignore_blank_lines()
    limit = b.param_or("limit", ib.int_, 10)
    assert_type(limit, ib.IntExpr)
    most = ib.library("Gecode", "max_int", ib.IntExpr)
    n = b.field("n").read(ib.int_range(0, limit))
    row = b.field("row").each(n).read(ib.int_)
    b.check(ib.over(row).all(lambda x: x <= most), "too large")
    b.check(ib.div(n, 2) + ib.rem(n, 2) >= 0, "never")
    b.check_at(ib.distinct(row), row, "repeated")

    def double(x: ib.IntExpr) -> ib.IntExpr:
        return x * 2

    # ty 0.0.96 leaves the result of an overload chosen by a lambda's
    # return type unknown, so this sum takes a function.
    weight = b.compute("weight", ib.over(row).filter(lambda x: x > 0).sum(double))
    assert_type(data[weight], int)
    with b.instances() as instance:
        instance.count(2)
        size = instance.field("size").read(ib.int_)
    assert_type(data[size], int)
    text: str = b.source()
    del text
    return b.build(libraries=[iris.Library("Gecode", {"max_int": 2147483647})])


def builder_handles_are_data_handles(data: iris.Data) -> None:
    b = ib.SpecBuilder()
    n = b.field("n").read(ib.int_)
    as_data: iris.IntField[int] = n
    keyed: iris.Field[int] = n
    assert_type(data[as_data], int)
    assert_type(data[keyed], int)


def arms_that_disagree(data: iris.Data) -> None:
    b = ib.SpecBuilder()
    with b.field("t").choice() as c:
        with c.token("a") as s:
            of_a = s.field("y").read(ib.int_)
        with c.token("b") as s:
            of_b = s.field("y").read(ib.float_)
    assert_type(of_a, ib.IntField[int | None])
    assert_type(of_b, ib.FloatField[float | None])
    assert_type(of_a.dynamic(), ib.DynField)
    either: Any = data[of_b.dynamic()]
    del either
