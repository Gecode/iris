"""The builder's own checks: one per ``BuildErrorKind``, each reported by
``build()`` with the call site that caused it."""

import math
import sys
from collections.abc import Callable
from typing import Any

import pytest

import gecode_iris as iris
import gecode_iris.build as ib


def here() -> int:
    """The line of the caller."""
    return sys._getframe(1).f_lineno


def build_error(b: ib.SpecBuilder) -> ib.BuildError:
    with pytest.raises(ib.BuildError) as info:
        b.build()
    return info.value


def kind(b: ib.SpecBuilder) -> ib.BuildErrorKind:
    return build_error(b).kind


def line_of(error: ib.BuildError) -> int:
    assert error.call_site is not None, "the failure has a call site"
    return error.call_site.line


def test_a_statement_on_an_outer_block_is_a_scope_error() -> None:
    b = ib.SpecBuilder()
    with b.field("r").block():
        b.field("x").read(ib.int_)
    assert kind(b) == "scope"


def test_a_reader_without_its_final_part_is_a_scope_error() -> None:
    b = ib.SpecBuilder()
    unfinished = b.field("x").each(1)
    del unfinished
    assert kind(b) == "scope"


def test_a_statement_inside_an_unfinished_reader_is_a_scope_error() -> None:
    b = ib.SpecBuilder()
    pending = b.field("x")
    b.field("y").read(ib.int_)
    pending.read(ib.int_)
    assert kind(b) == "scope"


def test_a_pattern_reader_without_its_pattern_is_a_scope_error() -> None:
    b = ib.SpecBuilder()
    with b.field("h").pattern():
        pass
    assert kind(b) == "scope"


def test_a_handle_of_another_builder_is_a_provenance_error() -> None:
    other = ib.SpecBuilder()
    x = other.field("x").read(ib.int_)
    b = ib.SpecBuilder()
    line = here() + 1
    b.compute("y", x + 1)
    error = build_error(b)
    assert error.kind == "provenance"
    assert line_of(error) == line


def test_a_declared_field_is_not_a_builder_handle() -> None:
    """A handle of the data API has no operators, and no builder takes it:
    Python finds the mistake at the call, where Rust's build() reports it."""
    b = ib.SpecBuilder()
    declared: Any = iris.declared(("x",), iris.IntField[int])
    b.field("x").read(ib.int_)
    with pytest.raises(TypeError):
        declared + 1
    with pytest.raises(TypeError, match="the declared handle of 'x' is not an Iris expression"):
        b.compute("y", declared)


@pytest.mark.parametrize("value", [1.5, 1.0, "1", True])
def test_a_reader_takes_only_integers_where_it_writes_a_number(value: Any) -> None:
    b = ib.SpecBuilder()
    writes: list[Callable[[], object]] = [
        lambda: ib.decimal(value),
        lambda: ib.one_of("a", "b").as_indices_from(value),
        lambda: ib.chars_of("ab").as_indices_from(value),
        lambda: b.field("x").until_number(value),
        lambda: b.field("x").keyed(1, "id", value),
    ]
    for write in writes:
        with pytest.raises(TypeError, match="is not an integer"):
            write()


def test_names_and_numbers_without_a_spelling_are_printable_errors() -> None:
    b = ib.SpecBuilder()
    b.field("not a name").read(ib.int_)
    assert kind(b) == "printable"
    b = ib.SpecBuilder()
    b.field("_").read(ib.int_)
    assert kind(b) == "printable"
    b = ib.SpecBuilder()
    b.compute("x", ib.lit(math.nan))
    assert kind(b) == "printable"
    b = ib.SpecBuilder()
    b.compute("x", ib.big("12a"))
    assert kind(b) == "printable"
    b = ib.SpecBuilder()
    b.field("x").until_bigint("0n] int\ny: [1").read(ib.bigint)
    assert kind(b) == "printable"
    b = ib.SpecBuilder()
    x = b.capture("x", ib.int_)
    y = b.capture("y", ib.int_)
    b.line((x, y))
    assert kind(b) == "printable"


def _use_name_in_name(b: ib.SpecBuilder, text: str) -> None:
    b.check(ib.lit(0).dynamic() >= ib.name(text), "x")


def _use_name_in_library_namespace(b: ib.SpecBuilder, text: str) -> None:
    b.check(ib.lit(0) <= ib.library(text, "max_int", ib.IntExpr), "x")


def _use_name_in_library_constant(b: ib.SpecBuilder, text: str) -> None:
    b.check(ib.lit(0) <= ib.library("Gecode", text, ib.IntExpr), "x")


def _use_name_in_binder(b: ib.SpecBuilder, text: str) -> None:
    xs = b.field("xs").each(2).read(ib.int_)
    b.check(ib.over(xs).named(text).all(lambda x: x > 0), "x")


def _use_name_in_tag(b: ib.SpecBuilder, text: str) -> None:
    with b.field("shape").choice() as shape, shape.token("circle") as s:
        s.pattern("circle")
    b.check(shape.record.is_(text), "x")


def _use_name_in_member(b: ib.SpecBuilder, text: str) -> None:
    with b.field("shape").block() as s:
        s.field("r").read(ib.int_)
    b.check(ib.name("shape").member(text) >= ib.lit(0).dynamic(), "x")


def _use_name_in_key(b: ib.SpecBuilder, text: str) -> None:
    with b.field("rows").keyed(2, text, 1) as row:
        row.field("id").read(ib.int_)


@pytest.mark.parametrize(
    "use",
    [
        _use_name_in_name,
        _use_name_in_library_namespace,
        _use_name_in_library_constant,
        _use_name_in_binder,
        _use_name_in_tag,
        _use_name_in_member,
        _use_name_in_key,
    ],
)
def test_every_name_a_method_takes_must_be_a_name(use: Any) -> None:
    # No text can add statements to the spec.
    for text in ['0 "m"\nextra: int\ncheck true', "_", "a b", ""]:
        b = ib.SpecBuilder()
        use(b, text)
        assert kind(b) == "printable", text
    b = ib.SpecBuilder()
    use(b, "id")
    try:
        b.build()
    except ib.BuildError as error:
        assert error.kind != "printable", error
    b = ib.SpecBuilder()
    with pytest.raises(TypeError, match="a name is a str, not int"):
        use(b, 5)


def test_a_shadowed_name_is_a_reference_error_naming_both_call_sites() -> None:
    b = ib.SpecBuilder()
    x = b.field("x").read(ib.int_)
    with b.field("r").block() as r:
        r.field("x").read(ib.float_)
        r.compute("y", x + 1)
    error = build_error(b)
    assert error.kind == "reference"
    assert error.other_call_site is not None
    assert "other call site" in str(error)


def test_a_field_out_of_reach_is_a_reference_error() -> None:
    b = ib.SpecBuilder()
    r, i = b.field("a").each(2).each_as(2)
    r.read(ib.int_)
    b.compute("y", i + 1)
    assert kind(b) == "reference"


def test_captures_must_be_bound_exactly_once() -> None:
    b = ib.SpecBuilder()
    b.capture("x", ib.int_)
    assert kind(b) == "reference"
    b = ib.SpecBuilder()
    x = b.capture("x", ib.int_)
    b.line(("a ", x))
    b.line(("b ", x))
    assert kind(b) == "reference"
    b = ib.SpecBuilder()
    field = b.field("x").read(ib.int_)
    b.line(("a ", field))
    assert kind(b) == "reference"


def test_a_required_field_the_schema_leaves_optional_is_a_presence_error() -> None:
    b = ib.SpecBuilder()
    with b.field("shape").choice() as c:
        with c.line("circle") as s:
            r = s.capture("r", ib.int_)
            s.pattern(("circle ", r))
        with c.otherwise("other") as s:
            s.field("text").line().read(ib.raw)
    line = here() + 1
    b.required(r)
    error = build_error(b)
    assert error.kind == "presence"
    assert line_of(error) == line


def test_a_computed_array_given_the_depth_of_its_block_is_a_handle_error() -> None:
    b = ib.SpecBuilder()
    with b.field("xs").each(2).block() as r:
        x = r.field("x").read(ib.int_)
    line = here() + 1
    b.compute("copy", x)
    error = build_error(b)
    assert error.kind == "handle"
    assert "'copy'" in str(error)
    assert line_of(error) == line


def test_an_optional_computed_field_given_a_required_handle_is_a_presence_error() -> None:
    b = ib.SpecBuilder()
    with b.sections(ib.eof()) as a:
        o = a.arm("o", "O").optional().read(ib.int_)
    line = here() + 1
    b.compute("later", o, as_=ib.IntField[int])
    error = build_error(b)
    assert error.kind == "presence"
    assert "'later'" in str(error)
    assert line_of(error) == line


def test_a_declared_handle_of_another_value_type_is_a_handle_error() -> None:
    """A builder takes no declared handle; a handle that the builder types
    with another value type than its field's is a handle error."""
    b = ib.SpecBuilder()
    n = b.field("n").read(ib.int_)
    declared: Any = iris.declared(("n",), iris.FloatField[float | None])
    with pytest.raises(TypeError, match="the declared handle of 'n'"):
        b.required(declared)
    line = here() + 1
    b.compute("m", n, as_=ib.FloatField[float | None])
    error = build_error(b)
    assert error.kind == "handle"
    assert line_of(error) == line


def test_a_required_field_the_checks_guarantee_is_accepted() -> None:
    b = ib.SpecBuilder()
    with b.field("shape").choice() as shape, shape.line("circle") as s:
        r = s.capture("r", ib.int_)
        s.pattern(("circle ", r))
    b.check(shape.record.is_("circle"), "a circle")
    radius = b.required(r)
    data = b.build().read(b"circle 2\n", origin="input.txt")
    assert data[radius] == 2


def test_text_the_language_rejects_is_a_language_error_with_its_line() -> None:
    b = ib.SpecBuilder()
    b.field("x").read(ib.int_)
    line = here() + 1
    b.field("x").read(ib.int_range(0))
    error = build_error(b)
    assert error.kind == "language"
    assert error.error is not None
    assert error.emitted_line == (2, "x: 0..")
    assert line_of(error) == line
    assert error.text == "x: int\nx: 0..\n"


def test_a_handle_that_does_not_fit_its_own_arm_is_a_handle_error() -> None:
    # The other arm has the depth that the handle claims.
    b = ib.SpecBuilder()
    with b.field("t").choice() as t:
        with t.token("a") as s:
            s.pattern("a")
            s.field("y").read(ib.int_)
        with t.token("b") as s:
            s.pattern("b")
            xs = s.field("xs").each(2).read(ib.int_)
            line = here() + 1
            s.compute("y", xs, as_=ib.IntField[int | None])
    error = build_error(b)
    assert error.kind == "handle"
    assert line_of(error) == line
