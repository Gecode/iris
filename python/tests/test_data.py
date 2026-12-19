"""Data access: paths, projections, copies and retained values."""

from __future__ import annotations

import json
import pickle
import threading
from collections.abc import Callable
from typing import Any

import pytest

import gecode_iris as iris

JOBSHOP = """n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
"""
TWO_JOBS = b"2\n2 0 4 1 3\n0\n"
FIRST_STEPS = [{"machine": 0, "duration": 4}, {"machine": 1, "duration": 3}]
JOBS = [{"m": 2, "steps": FIRST_STEPS}, {"m": 0, "steps": []}]
TWO_JOBS_DICT = {"n": 2, "jobs": JOBS}


@pytest.fixture(scope="module")
def spec() -> iris.Spec:
    return iris.Spec.parse(JOBSHOP, origin="jobshop.iris")


@pytest.fixture(scope="module")
def data(spec: iris.Spec) -> iris.Data:
    return spec.read(TWO_JOBS)


def test_a_field_name_selects_a_field_of_the_record(data: iris.Data) -> None:
    assert data["n"] == 2
    assert data["jobs"] == JOBS


def test_a_path_selects_a_nested_value(data: iris.Data) -> None:
    assert data["jobs", 0, "steps", 1, "duration"] == 3
    assert data["jobs", 0, "steps", 1] == {"machine": 1, "duration": 3}
    assert data["jobs", 1, "steps"] == []
    assert data[("n",)] == 2
    assert data[()] == TWO_JOBS_DICT


def test_negative_indices_count_from_the_end(data: iris.Data) -> None:
    assert data["jobs", -1] == {"m": 0, "steps": []}
    assert data["jobs", -2, "steps", -1, "machine"] == 1


def test_projection_keeps_one_list_per_array_and_the_empty_job(data: iris.Data) -> None:
    assert data.project("jobs", "steps", "duration") == [[4, 3], []]
    assert data.project("jobs", "m") == [2, 0]
    assert data.project("jobs", "steps") == [FIRST_STEPS, []]
    assert data.project("jobs") == JOBS
    assert data.project("n") == 2
    assert data.project() == TWO_JOBS_DICT


def test_projection_checks_its_path_beneath_empty_arrays(spec: iris.Spec) -> None:
    empty = spec.read(b"1\n0\n")
    assert empty.project("jobs", "steps", "machine") == [[]]
    with pytest.raises(KeyError, match="machines"):
        empty.project("jobs", "steps", "machines")


def test_records_copy_into_dicts_in_field_order(data: iris.Data) -> None:
    copy = data.to_dict()
    assert copy == TWO_JOBS_DICT
    assert list(copy) == ["n", "jobs"]
    step = data["jobs", 0, "steps", 0]
    assert isinstance(step, dict)
    assert list(step) == ["machine", "duration"]


def test_scalars_copy_into_int_bool_and_str() -> None:
    data = iris.Spec.parse("x: int\npositive = x > 0\nname: word").read(b"-5 hello")
    assert data.to_dict() == {"x": -5, "positive": False, "name": "hello"}
    assert type(data["positive"]) is bool


def test_floats_copy_into_float_and_decimals_into_their_stored_units() -> None:
    data = iris.Spec.parse("x: float\ncost: matrix[1, 2] decimal places 1").read(b"-0.0\n36.6 2\n")
    assert data.to_dict() == {"x": 0.0, "cost": [[366, 20]]}
    assert str(data["x"]) == "-0.0"
    document = json.loads(data.to_json())
    assert str(document["data"]["x"]) == "-0.0"
    assert document["schema"]["record"][1] == [
        "cost",
        {"matrix": {"type": "int", "places": 1}},
    ]


def test_float_matrices_copy_into_rows_of_float() -> None:
    data = iris.Spec.parse("m: matrix[2, 2] float").read(b"1.5 -0.0\n2 3e1\n")
    assert data["m"] == [[1.5, 0.0], [2.0, 30.0]]
    assert str(data["m", 0, 1]) == "-0.0"
    assert data["m", -1] == [2.0, 30.0]
    assert type(data["m", 1, 0]) is float
    document = json.loads(data.to_json())
    assert document["schema"]["record"] == [["m", {"matrix": "float"}]]
    assert document["data"]["m"] == {"shape": [2, 2], "rows": [[1.5, -0.0], [2.0, 30.0]]}
    assert str(document["data"]["m"]["rows"][0][1]) == "-0.0"


def test_bigints_copy_into_exact_ints_of_any_size() -> None:
    digits = "9" * 5000
    data = iris.Spec.parse("x: bigint\ny: bigint\nm: matrix[1, 2] bigint").read(
        f"-0 -{digits}\n18446744073709551616 -3\n".encode()
    )
    assert data.to_dict() == {"x": 0, "y": 1 - 10**5000, "m": [[2**64, -3]]}
    assert data["m", 0] == [2**64, -3]
    assert data["m", 0, 0] == 2**64
    document = json.loads(data.to_json())
    assert document["schema"]["record"][0] == ["x", "bigint"]
    assert document["data"]["m"]["rows"] == [["18446744073709551616", "-3"]]


@pytest.mark.parametrize("length", [18, 19, 20, 36, 37, 38, 72, 73, 300])
def test_bigints_convert_exactly_at_chunk_boundaries(length: int) -> None:
    text = ("9876543210" * 30)[:length]
    data = iris.Spec.parse("x: bigint\ny: bigint").read(f"{text} -{text}".encode())
    assert data["x"] == int(text)
    assert data["y"] == -int(text)


def test_a_long_bigint_converts_exactly() -> None:
    # 200,000 digits, beyond Python's limit on int(str), with runs of zeros
    # at the start of the low halves.
    repeated = "1234567890" * 20_000
    sparse = "-1" + "0" * 199_998 + "7"
    data = iris.Spec.parse("x: bigint\ny: bigint").read(f"{repeated} {sparse}".encode())
    assert data["x"] == 1234567890 * (10**200_000 - 1) // (10**10 - 1)
    assert data["y"] == -(10**199_999 + 7)


COSTS = 'costs: [] choice {\n  "h" => hard {}\n  otherwise => soft { weight: int }\n}'


def test_a_variant_copies_into_its_arm_fields_after_the_tag() -> None:
    data = iris.Spec.parse(COSTS).read(b"4 h 5")
    assert data["costs"] == [
        {"$tag": "soft", "weight": 4},
        {"$tag": "hard"},
        {"$tag": "soft", "weight": 5},
    ]
    first = data["costs", 0]
    assert isinstance(first, dict)
    assert list(first) == ["$tag", "weight"]
    assert data["costs", 1, "$tag"] == "hard"
    assert data["costs", 2, "weight"] == 5
    with pytest.raises(KeyError, match="not selected"):
        data["costs", 1, "weight"]
    document = json.loads(data.to_json())
    assert document["data"]["costs"][1] == {"$tag": "hard"}


def test_a_projection_crosses_a_variant_only_when_it_has_one_arm() -> None:
    with pytest.raises(KeyError, match="cannot pass through a variant of several arms"):
        iris.Spec.parse(COSTS).read(b"4 5").project("costs", "weight")
    narrowed = iris.Spec.parse(f'{COSTS}\ncheck all(c in costs: c is soft) "hard"')
    assert narrowed.read(b"4 5").project("costs", "weight") == [4, 5]


def test_a_copy_is_independent_of_the_data(data: iris.Data) -> None:
    copy = data["jobs"]
    assert isinstance(copy, list)
    copy.clear()
    assert data.project("jobs", "m") == [2, 0]


def test_a_second_read_leaves_retained_values_intact(spec: iris.Spec) -> None:
    first = spec.read(TWO_JOBS)
    durations = first.project("jobs", "steps", "duration")
    step = first["jobs", 0, "steps", 1]
    second = spec.read(b"3\n1 0 7\n0\n1 0 9\n")
    assert second.project("jobs", "steps", "duration") == [[7], [], [9]]
    assert durations == [[4, 3], []]
    assert step == {"machine": 1, "duration": 3}
    assert first.to_dict() == TWO_JOBS_DICT
    assert first.project("jobs", "steps", "duration") == [[4, 3], []]


def test_contains_tests_field_names(data: iris.Data) -> None:
    assert "jobs" in data
    assert "steps" not in data
    assert 0 not in data


@pytest.mark.parametrize(
    ("key", "error", "message"),
    [
        pytest.param("machines", KeyError, "machines", id="unknown field"),
        pytest.param(("jobs", 0, "x"), KeyError, "x", id="unknown nested field"),
        pytest.param(("jobs", 2), IndexError, r"jobs\[2\]: path index out of bounds", id="index"),
        pytest.param(("jobs", -3), IndexError, r"jobs\[-3\]", id="negative index"),
        pytest.param(("n", 0), TypeError, r"n\[0\]: expected an array", id="index a scalar"),
        pytest.param(("jobs", "m"), TypeError, "jobs.m: expected a record", id="field of an array"),
        pytest.param(0, TypeError, "field names or tuples", id="bare index"),
        pytest.param(["jobs"], TypeError, "not list", id="list path"),
        pytest.param(("jobs", 0.5), TypeError, "float", id="float step"),
    ],
)
def test_access_errors_are_built_in_exceptions(
    data: iris.Data, key: Any, error: type[Exception], message: str
) -> None:
    with pytest.raises(error, match=message):
        data[key]


@pytest.mark.parametrize(
    "names",
    [
        pytest.param(("jobs", "durations"), id="unknown field"),
        pytest.param(("n", "m"), id="field of a scalar"),
    ],
)
def test_projection_raises_key_error_for_a_name_off_the_schema(
    data: iris.Data, names: tuple[str, ...]
) -> None:
    with pytest.raises(KeyError, match=names[-1]):
        data.project(*names)


GRIDS = """n: 1..
grids: [n] {
  cells: matrix[2, 3] int
}
"""


@pytest.fixture(scope="module")
def grids() -> iris.Data:
    return iris.Spec.parse(GRIDS).read(b"1\n1 2 3\n4 5 6\n")


def test_int_matrices_copy_into_lists_of_rows(grids: iris.Data) -> None:
    rows = [[1, 2, 3], [4, 5, 6]]
    assert grids["grids", 0, "cells"] == rows
    assert grids.to_dict() == {"n": 1, "grids": [{"cells": rows}]}
    assert grids.project("grids", "cells") == [rows]


def test_indices_select_rows_and_cells_of_a_matrix(grids: iris.Data) -> None:
    assert grids["grids", 0, "cells", 1] == [4, 5, 6]
    assert grids["grids", 0, "cells", -1, 0] == 4
    assert grids["grids", 0, "cells", 0, -1] == 3


@pytest.mark.parametrize(
    ("steps", "error", "message"),
    [
        pytest.param((2,), IndexError, r"cells\[2\]", id="row outside"),
        pytest.param((0, 3), IndexError, r"cells\[0\]\[3\]", id="cell outside"),
        pytest.param(("x",), TypeError, "cells.x: expected a record", id="field of a matrix"),
        pytest.param((0, "x"), TypeError, r"\[0\].x: expected a record", id="field of a row"),
        pytest.param((0, 0, 0), TypeError, r"\[0\]: expected an array", id="index a cell"),
    ],
)
def test_matrix_access_errors_are_built_in_exceptions(
    grids: iris.Data, steps: tuple[iris.PathStep, ...], error: type[Exception], message: str
) -> None:
    with pytest.raises(error, match=message):
        grids[("grids", 0, "cells", *steps)]


def test_projection_ends_at_a_matrix(grids: iris.Data) -> None:
    with pytest.raises(KeyError, match="x"):
        grids.project("grids", "cells", "x")


STATIONS = """stations: [3] {
  sections until "END" {
    optional elevation: "E" int
    optional samples: "S" { row: [] int }
  }
}
"""


@pytest.fixture(scope="module")
def stations() -> iris.Data:
    spec = iris.Spec.parse(STATIONS, origin="stations.iris")
    return spec.read(b"E 12\nS 1 2\nEND\nEND\nE 0\nS\nEND\n")


def test_optional_values_copy_into_values_or_none(stations: iris.Data) -> None:
    assert stations["stations", 0, "elevation"] == 12
    assert stations["stations", 0, "samples", "row"] == [1, 2]
    assert stations["stations", 1, "elevation"] is None
    assert stations["stations", 2, "samples"] == {"row": []}


def test_an_absent_field_has_no_key_in_its_dict(stations: iris.Data) -> None:
    assert stations["stations"] == [
        {"elevation": 12, "samples": {"row": [1, 2]}},
        {},
        {"elevation": 0, "samples": {"row": []}},
    ]


def test_a_path_through_an_absent_value_raises_key_error(stations: iris.Data) -> None:
    with pytest.raises(KeyError, match="absent"):
        stations["stations", 1, "samples", "row"]


# Copying this depth through native recursion crashes a thread with a 64 KiB
# stack, so the copies must keep their state off the native stack.
DEEP = 200
SMALL_STACK = 64 * 1024


@pytest.fixture(scope="module")
def deep_data() -> iris.Data:
    return iris.Spec.parse(f"x: {'[1] ' * DEEP}int").read(b"7")


def on_small_stack(convert: Callable[[], object]) -> object:
    """What `convert` returns, or the exception it raises, when it runs on a
    thread with a 64 KiB stack."""
    outcome: list[object] = []

    def run() -> None:
        try:
            outcome.append(convert())
        except Exception as error:  # noqa: BLE001 - the caller inspects any exception
            outcome.append(error)

    previous = threading.stack_size(SMALL_STACK)
    try:
        thread = threading.Thread(target=run)
        thread.start()
    finally:
        threading.stack_size(previous)
    thread.join()
    return outcome[0]


def innermost(value: object, depth: int) -> object:
    """The only leaf of `depth` nested one-element lists, found without
    recursion."""
    for _ in range(depth):
        assert isinstance(value, list)
        assert len(value) == 1
        value = value[0]
    return value


@pytest.mark.parametrize(
    "convert",
    [
        lambda data: data["x"],
        lambda data: data.to_dict()["x"],
        lambda data: data.project("x"),
    ],
    ids=["item", "to_dict", "project"],
)
def test_deep_arrays_convert_on_a_small_stack(
    deep_data: iris.Data, convert: Callable[[iris.Data], object]
) -> None:
    assert innermost(on_small_stack(lambda: convert(deep_data)), DEEP) == 7


def test_to_dzn_renders_the_record_translation(data: iris.Data) -> None:
    assert data.to_dzn() == (
        "n = 2;\njobs_m = [2, 0];\njobs_steps_offsets = [0, 2, 2];\n"
        "jobs_steps_machine = [0, 1];\njobs_steps_duration = [4, 3];\n"
    )


def test_to_dzn_raises_an_export_error_for_a_shape_without_dzn() -> None:
    nested = iris.Spec.parse('items: [0] choice { "a" => a { xs: [0] int } }').read(b"")
    with pytest.raises(iris.Error) as raised:
        nested.to_dzn()
    assert raised.value.code == "E-EXPORT-SCHEMA"


def test_repr_lists_field_names(data: iris.Data) -> None:
    assert repr(data) == "<gecode_iris.Data: n, jobs>"


def test_data_does_not_pickle(data: iris.Data) -> None:
    with pytest.raises(TypeError):
        pickle.dumps(data)
