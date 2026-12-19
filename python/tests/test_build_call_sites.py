"""Failures name the host statement that caused them, through nested blocks
and ``track_caller`` helpers, at build and at read time."""

import sys

import pytest

import gecode_iris.build as ib
from gecode_iris import CallSite, Error, Spec

FILE = __file__


def here() -> int:
    """The line of the caller."""
    return sys._getframe(1).f_lineno


def assert_line(site: CallSite | None, line: int) -> None:
    assert site is not None, "the failure has a call site"
    assert (site.filename, site.line) == (FILE, line)


def read_error(spec: Spec, text: str) -> Error:
    with pytest.raises(Error) as info:
        spec.read(text.encode(), origin="input.txt")
    return info.value


def test_a_failed_check_names_the_check_in_its_nested_block() -> None:
    b = ib.SpecBuilder()
    n = b.field("n").read(ib.int_range(1))
    with b.field("jobs").each(n).line().block() as job:
        m = job.field("m").read(ib.int_range(0))
        with job.field("steps").each(m).block() as step:
            machine = step.field("machine").read(ib.int_range(0, below=m))
            step.field("duration").read(ib.int_range(0))
        line = here() + 1
        job.check(ib.distinct(machine), "machine used twice")
    error = read_error(b.build(), "1\n2 0 4 0 3\n")
    assert error.code == "E-CHECK-FAILED"
    assert_line(error.call_site, line)


def test_a_missing_input_names_the_field_that_read() -> None:
    b = ib.SpecBuilder()
    n = b.field("n").read(ib.int_)
    line = here() + 1
    b.field("xs").each(n).read(ib.int_)
    error = read_error(b.build(), "3 1 2")
    assert error.code == "E-INPUT-MISSING"
    assert_line(error.call_site, line)


@ib.track_caller
def positive(scope: ib.SpecBuilder, name: str) -> ib.IntField[int]:
    return scope.field(name).read(ib.int_range(1))


def test_a_track_caller_helper_passes_on_its_caller() -> None:
    b = ib.SpecBuilder()
    line = here() + 1
    positive(b, "x")
    error = read_error(b.build(), "0")
    assert_line(error.call_site, line)


def test_a_language_error_names_the_statement_that_used_the_name() -> None:
    b = ib.SpecBuilder()
    x = b.field("x").read(ib.int_)
    line = here() + 1
    b.compute("y", x.dynamic() > ib.lit("a").dynamic())
    with pytest.raises(ib.BuildError) as info:
        b.build()
    assert info.value.kind == "language"
    assert_line(info.value.call_site, line)


def test_a_spec_parsed_from_text_has_no_call_sites() -> None:
    error = read_error(Spec.parse(b"x: 1..", "spec.iris"), "0")
    assert error.call_site is None
