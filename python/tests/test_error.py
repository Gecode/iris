"""The attributes and behavior of ``iris.Error``."""

from __future__ import annotations

import json
import pickle
from pathlib import Path

import pytest

import gecode_iris as iris

CASES = Path(__file__).resolve().parents[2] / "conformance/cases/1.0"
JOBSHOP = (CASES / "spec-examples/README--opening-jobshop/spec.iris").read_text(encoding="utf-8")
DUPLICATE_MACHINE = b"1\n2 0 4 0 3\n"
MISSING_DURATION = b"2\n1 0\n0\n"


def parse_error() -> iris.Error:
    with pytest.raises(iris.Error) as raised:
        iris.Spec.parse("n: int\nx: integer\n", origin="types.iris")
    return raised.value


def read_error(source: bytes) -> iris.Error:
    spec = iris.Spec.parse(JOBSHOP, origin="jobshop.iris")
    with pytest.raises(iris.Error) as raised:
        spec.read(source, origin="jobs.txt")
    return raised.value


def test_parse_error_attributes() -> None:
    error = parse_error()
    assert error.code == "E-SOURCE-NAME"
    assert error.message == "unknown reader"
    assert (error.origin, error.line, error.column) == ("types.iris", 2, 4)
    assert error.spec_span == range(10, 17)
    assert (error.path, error.input_span) == (None, None)
    assert str(error).startswith("types.iris:2:4: unknown reader")


def test_a_failed_check_selects_the_second_machine_token() -> None:
    error = read_error(DUPLICATE_MACHINE)
    assert error.code == "E-CHECK-FAILED"
    assert error.message == "machine used twice"
    assert error.path == ("jobs", 0, "steps", 1, "machine")
    assert error.input_span == range(8, 9)
    assert error.input_location == iris.Location("jobs.txt", 2, 7)
    assert error.spec_location == iris.Location("jobshop.iris", 8, 3)
    assert error.spec_span == range(91, 96)
    assert (error.origin, error.line, error.column) == ("jobs.txt", 2, 7)
    assert str(error).startswith("jobs.txt:2:7: machine used twice\n")


def test_a_missing_duration_selects_the_end_of_its_line() -> None:
    error = read_error(MISSING_DURATION)
    assert error.code == "E-INPUT-MISSING"
    assert error.path == ("jobs", 0, "steps", 0, "duration")
    assert error.input_span == range(5, 5)
    assert error.input_location == iris.Location("jobs.txt", 2, 4)


def test_a_spec_error_has_only_a_spec_location() -> None:
    error = parse_error()
    assert error.input_location is None
    assert error.spec_location == iris.Location("types.iris", 2, 4)
    assert error.context == ()


BOUNDED = "n: 1..Gecode.max_int\nxs: [n] 0..Gecode.max_int\n"


def test_a_library_bound_without_its_library_names_the_namespace() -> None:
    with pytest.raises(iris.Error) as raised:
        iris.Spec.parse(BOUNDED, origin="bounded.iris")
    error = raised.value
    assert (error.code, error.error_class) == ("E-SOURCE-LIBRARY", "source")
    assert error.spec_span == range(6, 12)
    assert BOUNDED[6:12] == "Gecode"
    assert error.spec_location == iris.Location("bounded.iris", 1, 7)
    assert (error.input_span, error.path) == (None, None)


def test_a_library_bound_fails_an_input_with_its_path_and_span() -> None:
    library = iris.Library.parse("library Gecode\nlet max_int = 5\n", "gecode.iris-library")
    spec = iris.Spec.parse(BOUNDED, origin="bounded.iris", libraries=[library])
    assert spec.read(b"2 3 5").to_dict() == {"n": 2, "xs": [3, 5]}
    with pytest.raises(iris.Error) as raised:
        spec.read(b"2 3 9", origin="in.txt")
    error = raised.value
    assert (error.code, error.path) == ("E-INPUT-BOUNDS", ("xs", 1))
    assert error.input_span == range(4, 5)
    assert error.input_location == iris.Location("in.txt", 1, 5)
    span = error.spec_span
    assert span is not None
    assert BOUNDED[span.start : span.stop] == "0..Gecode.max_int"


def test_error_class_is_the_class_of_the_code() -> None:
    assert parse_error().error_class == "source"
    assert read_error(DUPLICATE_MACHINE).error_class == "check"
    assert read_error(MISSING_DURATION).error_class == "input"


def test_context_lists_the_values_around_a_failed_check() -> None:
    case = CASES / "spec-examples/cases--taillard-catalog-spans"
    catalog = iris.Spec.load(case / "spec.iris").catalog(
        (case / "input.bin").read_bytes(), origin="shops.txt"
    )
    rejections = [entry.rejection for entry in catalog]
    assert rejections[0] is None
    row = rejections[1]
    assert row is not None
    assert (row.path, row.input_span) == (("shop", "order", 0, 1), range(377, 378))
    assert row.context == (
        iris.Witness(("shop", "order", 0), range(374, 374), iris.Location("shops.txt", 15, 3)),
    )
    assert row.context[0].path == ("shop", "order", 0)
    bounds = rejections[2]
    assert bounds is not None
    assert (bounds.path, bounds.context) == (("shop", "lower"), ())


def test_locations_name_their_fields() -> None:
    location = read_error(DUPLICATE_MACHINE).spec_location
    assert location is not None
    assert (location.origin, location.line, location.column) == ("jobshop.iris", 8, 3)
    assert iris.Location.__module__ == "gecode_iris"


def test_to_json_is_the_canonical_error_document() -> None:
    document = json.loads(read_error(DUPLICATE_MACHINE).to_json())
    expected = json.loads(
        (CASES / "read/opening-jobshop-duplicate/error.json").read_text(encoding="utf-8")
    )
    # The runner does not compare origins, so the case leaves them null.
    expected["input_span"]["origin"] = "jobs.txt"
    expected["spec_span"]["origin"] = "jobshop.iris"
    assert document == expected | {"message": "machine used twice"}


def test_errors_survive_pickling() -> None:
    error = read_error(DUPLICATE_MACHINE)
    copy = pickle.loads(pickle.dumps(error))
    assert type(copy) is iris.Error
    assert str(copy) == str(error)
    fields = (
        "code",
        "message",
        "line",
        "column",
        "path",
        "origin",
        "input_location",
        "spec_location",
        "context",
        "input_span",
        "spec_span",
    )
    assert [getattr(copy, name) for name in fields] == [getattr(error, name) for name in fields]
    assert copy.to_json() == error.to_json()
    assert copy.error_class == error.error_class


def test_witnesses_survive_pickling() -> None:
    case = CASES / "spec-examples/cases--taillard-catalog-spans"
    rejection = iris.Spec.load(case / "spec.iris").catalog(case / "input.bin")[1].rejection
    assert rejection is not None
    copy = pickle.loads(pickle.dumps(rejection))
    assert copy.context == rejection.context
    assert type(copy.context[0]) is iris.Witness


def test_error_is_exported_from_the_package() -> None:
    assert iris.Error.__module__ == "gecode_iris"
    assert issubclass(iris.Error, Exception)


def test_resource_stops_and_narrowing_errors_survive_pickling() -> None:
    stop = pickle.loads(pickle.dumps(iris.ResourceStop("the work limit was reached", "work")))
    assert (type(stop), str(stop), stop.reason) == (
        iris.ResourceStop,
        "the work limit was reached",
        "work",
    )
    narrowing = iris.NarrowingError("n: 300 does not fit int8", ("n",), 300, "int8", -128, 127)
    copy = pickle.loads(pickle.dumps(narrowing))
    assert type(copy) is iris.NarrowingError
    assert (copy.path, copy.value, copy.target, copy.min, copy.max) == (
        ("n",),
        300,
        "int8",
        -128,
        127,
    )
    assert str(copy) == str(narrowing)
    assert issubclass(iris.NarrowingError, OverflowError)
    assert not issubclass(iris.ResourceStop, iris.Error)
