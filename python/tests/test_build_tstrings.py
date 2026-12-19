"""Line patterns as t-strings, on Python 3.14 and later. ``conftest.py``
skips this file on older versions, which cannot parse it."""

import pytest

import gecode_iris.build as ib


def test_a_t_string_interpolates_captures_and_discarded_captures() -> None:
    b = ib.SpecBuilder()
    x = b.capture("x", ib.int_)
    w = b.capture("w", ib.word)
    b.line(t"x = {x}, {ib.discard_capture(ib.word)} w = {w}")
    assert b.source() == 'line "x = {x:int}, {_:word} w = {w:word}"\n'
    data = b.build().read(b"x = 1, a w = hi\n")
    assert (data[x], data[w]) == (1, "hi")


def test_a_t_string_prints_as_its_tuple_does() -> None:
    b = ib.SpecBuilder()
    x = b.capture("x", ib.int_)
    b.line(t"a {x} b")
    tuple_builder = ib.SpecBuilder()
    y = tuple_builder.capture("x", ib.int_)
    tuple_builder.line(("a ", y, " b"))
    assert b.source() == tuple_builder.source()


def test_a_t_string_rejects_conversions_and_format_specs() -> None:
    b = ib.SpecBuilder()
    x = b.capture("x", ib.int_)
    with pytest.raises(TypeError, match="conversion or format spec"):
        b.line(t"{x!r}")
    with pytest.raises(TypeError, match="conversion or format spec"):
        b.line(t"{x:>4}")
