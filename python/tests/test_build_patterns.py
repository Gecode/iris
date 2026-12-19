"""Line patterns as tuples of text and parts, on every Python version."""

from typing import Any, cast

import pytest

import gecode_iris.build as ib


def test_a_tuple_joins_text_and_parts() -> None:
    b = ib.SpecBuilder()
    x = b.capture("x", ib.int_)
    y = b.capture("y", ib.word)
    b.line(("x = ", x, ", ", "y = ", y, ""))
    assert b.source() == 'line "x = {x:int}, y = {y:word}"\n'
    data = b.build().read(b"x = 1, y = two\n")
    assert (data[x], data[y]) == (1, "two")

    empty = ib.SpecBuilder()
    empty.line(())
    assert empty.source() == 'line ""\n'


def test_a_string_is_a_pattern_of_text_alone() -> None:
    b = ib.SpecBuilder()
    b.line('a {b} "c"')
    assert b.source() == 'line "a {{b}} \\"c\\""\n'
    b.build().read(b'a {b} "c"\n')


def test_a_discarded_capture_checks_its_text_and_keeps_nothing() -> None:
    b = ib.SpecBuilder()
    n = b.capture("n", ib.int_)
    b.line(("seed ", ib.discard_capture(ib.int_range(0)), " n ", n))
    assert b.source() == 'line "seed {_:0..} n {n:int}"\n'
    assert b.build().read(b"seed 7 n 3\n")[n] == 3


def test_a_pattern_part_has_a_pattern_type() -> None:
    b = ib.SpecBuilder()
    with pytest.raises(TypeError, match="pattern part"):
        b.line(cast(Any, ("x", 1)))
    with pytest.raises(TypeError, match="a pattern is"):
        b.line(cast(Any, ["x"]))
    with pytest.raises(TypeError, match="discard_capture takes a reader"):
        ib.discard_capture(cast(Any, "x"))
