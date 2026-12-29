"""Data access: views, paths, copies, projections and retained values."""

from __future__ import annotations

import gc
import json
import pickle
import re
import threading
from collections.abc import Callable
from pathlib import Path
from typing import Any

import pytest

import gecode_iris as iris

EXAMPLES = Path(__file__).resolve().parents[2] / "conformance/cases/1.0/spec-examples"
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


def test_attributes_and_keys_select_fields(data: iris.Data) -> None:
    assert data.n == 2
    assert data["n"] == 2
    jobs = data.jobs
    assert isinstance(jobs, iris.Array)
    assert isinstance(data["jobs"], iris.Array)
    assert jobs[0].steps[1].duration == 3
    assert data["jobs"][0]["steps"][1]["duration"] == 3
    assert isinstance(jobs[0], iris.Record)
    assert isinstance(data, iris.Record)


def test_a_path_selects_a_nested_value_relative_to_its_view(data: iris.Data) -> None:
    assert data["jobs", 0, "steps", 1, "duration"] == 3
    assert data.jobs[0, "steps", 1, "machine"] == 1
    assert data.jobs[0]["steps", -1, "duration"] == 3
    assert data[("n",)] == 2
    assert iris.to_python(data["jobs", 0, "steps", 1]) == {"machine": 1, "duration": 3}
    assert iris.to_python(data["jobs", 1, "steps"]) == []
    assert iris.to_python(data[()]) == TWO_JOBS_DICT


def test_negative_indices_count_from_the_end(data: iris.Data) -> None:
    assert iris.to_python(data["jobs", -1]) == {"m": 0, "steps": []}
    assert data["jobs", -2, "steps", -1, "machine"] == 1
    assert data.jobs[-1].m == 0


def test_an_array_is_a_sequence_of_its_elements(data: iris.Data) -> None:
    steps = data.jobs[0].steps
    assert len(steps) == 2
    assert [step.duration for step in steps] == [4, 3]
    assert [iris.to_python(step) for step in steps[::-1]] == FIRST_STEPS[::-1]
    assert steps[5:] == []
    assert steps.to_list() == FIRST_STEPS
    assert repr(steps) == "<gecode_iris.Array: 2 items>"
    with pytest.raises(IndexError):
        steps[2]
    with pytest.raises(IndexError, match="out of range"):
        steps[2**70]


def test_a_record_maps_its_present_fields(data: iris.Data) -> None:
    job = data.jobs[0]
    assert list(job) == ["m", "steps"]
    assert len(job) == 2
    assert "steps" in job
    assert "machine" not in job
    assert 0 not in job
    assert iris.fields(job) == ("m", "steps")
    assert iris.tag(job) is None
    assert repr(job) == "<gecode_iris.Record: m, steps>"
    assert repr(data) == "<gecode_iris.Data: n, jobs>"


def test_attribute_access_reaches_fields_named_like_methods() -> None:
    names = ["items", "values", "rows", "count", "name", "keys", "schema", "project"]
    text = "".join(f"{name}: int\n" for name in names)
    data = iris.Spec.parse(text).read(" ".join(str(at) for at in range(len(names))).encode())
    assert [data.items, data.values, data.rows, data.count, data.name, data.keys] == list(range(6))
    # Data's own members shadow fields of the same name; mapping access reaches them.
    assert (data["schema"], data["project"]) == (6, 7)
    assert isinstance(data.schema, iris.Schema)


def test_unknown_attributes_and_special_names_raise_attribute_error(data: iris.Data) -> None:
    with pytest.raises(AttributeError, match="no field 'machines'"):
        data.machines  # noqa: B018 - the access is the test
    with pytest.raises(AttributeError):
        data.__array_interface__  # noqa: B018 - the access is the test
    assert not hasattr(data.jobs[0], "__array__")
    assert getattr(data, "missing", None) is None


def test_projection_copies_one_list_per_array_and_the_empty_job(data: iris.Data) -> None:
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
    step = iris.to_python(data.jobs[0].steps[0])
    assert list(step) == ["machine", "duration"]
    assert iris.to_python(3) == 3


def test_scalars_are_int_bool_and_str() -> None:
    data = iris.Spec.parse("x: int\npositive = x > 0\nname: word").read(b"-5 hello")
    assert data.to_dict() == {"x": -5, "positive": False, "name": "hello"}
    assert type(data.positive) is bool
    assert type(data["x"]) is int


def test_ints_reach_the_64_bit_bounds() -> None:
    case = EXAMPLES / "cases--minimum-literal"
    assert iris.Spec.load(case / "spec.iris").read(b"").x == -(2**63)
    data = iris.Spec.parse("x: int\ny: int").read(b"9223372036854775807 -9223372036854775808")
    assert (data.x, data.y) == (2**63 - 1, -(2**63))


def test_floats_are_float_and_decimals_their_stored_units() -> None:
    data = iris.Spec.parse("x: float\ncost: matrix[1, 2] decimal places 1").read(b"-0.0\n36.6 2\n")
    assert data.to_dict() == {"x": 0.0, "cost": [[366, 20]]}
    assert str(data.x) == "-0.0"
    assert iris.schema_of(data.cost) == iris.Schema("matrix", element=iris.Schema("int", places=1))
    document = json.loads(data.to_json())
    assert str(document["data"]["x"]) == "-0.0"
    assert document["schema"]["record"][1] == ["cost", {"matrix": {"type": "int", "places": 1}}]


def test_decimal_places_come_with_the_schema() -> None:
    case = EXAMPLES / "cases--decimal-rounding"
    data = iris.Spec.load(case / "spec.iris").read(case / "input.bin")
    assert data.xs.to_list() == [366, 366, 360]
    tenths = iris.schema_of(data.xs).element
    assert tenths == iris.Schema("int", places=1)
    binpack = EXAMPLES / "formats--format-binpack"
    instance = iris.Spec.load(binpack / "spec.iris").read(binpack / "input.bin")
    assert (instance.capacity, instance.sizes[0]) == (1000, 366)
    assert dict(instance.schema.fields)["capacity"].places == 1


def test_float_matrices_are_matrices_of_float() -> None:
    data = iris.Spec.parse("m: matrix[2, 2] float").read(b"1.5 -0.0\n2 3e1\n")
    matrix = data.m
    assert isinstance(matrix, iris.Matrix)
    assert matrix.to_list() == [[1.5, 0.0], [2.0, 30.0]]
    assert str(data["m", 0, 1]) == "-0.0"
    assert matrix[-1] == [2.0, 30.0]
    assert type(matrix[1, 0]) is float
    document = json.loads(data.to_json())
    assert document["schema"]["record"] == [["m", {"matrix": "float"}]]
    assert document["data"]["m"] == {"shape": [2, 2], "rows": [[1.5, -0.0], [2.0, 30.0]]}


def test_bigints_are_exact_ints_of_any_size() -> None:
    digits = "9" * 5000
    data = iris.Spec.parse("x: bigint\ny: bigint\nm: matrix[1, 2] bigint").read(
        f"-0 -{digits}\n18446744073709551616 -3\n".encode()
    )
    assert data.to_dict() == {"x": 0, "y": 1 - 10**5000, "m": [[2**64, -3]]}
    assert data["m", 0] == [2**64, -3]
    assert data.m[0, 0] == 2**64
    document = json.loads(data.to_json())
    assert document["schema"]["record"][0] == ["x", "bigint"]
    assert document["data"]["m"]["rows"] == [["18446744073709551616", "-3"]]


@pytest.mark.parametrize("length", [18, 19, 20, 36, 37, 38, 72, 73, 300])
def test_bigints_convert_exactly_at_chunk_boundaries(length: int) -> None:
    text = ("9876543210" * 30)[:length]
    data = iris.Spec.parse("x: bigint\ny: bigint").read(f"{text} -{text}".encode())
    assert data.x == int(text)
    assert data.y == -int(text)


def test_a_long_bigint_converts_exactly() -> None:
    # 200,000 digits, beyond Python's limit on int(str), with runs of zeros
    # at the start of the low halves.
    repeated = "1234567890" * 20_000
    sparse = "-1" + "0" * 199_998 + "7"
    data = iris.Spec.parse("x: bigint\ny: bigint").read(f"{repeated} {sparse}".encode())
    assert data.x == 1234567890 * (10**200_000 - 1) // (10**10 - 1)
    assert data.y == -(10**199_999 + 7)


def test_wcnf_weights_are_exact_ints_beneath_a_variant() -> None:
    case = EXAMPLES / "formats--format-wcnf"
    data = iris.Spec.load(case / "spec.iris").read(case / "input.bin")
    formula = data.formula
    assert iris.tag(formula) == "legacy"
    assert formula["$tag"] == "legacy"
    assert iris.fields(formula) == ("vars", "n", "top", "clauses")
    assert formula.top == 2**64 - 1
    assert [clause.weight for clause in formula.clauses] == [2**63 - 1] * 2
    assert repr(formula) == "<gecode_iris.Record legacy: vars, n, top, clauses>"


COSTS = 'costs: [] choice {\n  "h" => hard {}\n  otherwise => soft { weight: int }\n}'


def test_a_variant_is_a_record_of_its_selected_arm() -> None:
    data = iris.Spec.parse(COSTS).read(b"4 h 5")
    assert iris.to_python(data.costs) == [
        {"$tag": "soft", "weight": 4},
        {"$tag": "hard"},
        {"$tag": "soft", "weight": 5},
    ]
    first = data.costs[0]
    assert list(iris.to_python(first)) == ["$tag", "weight"]
    assert (iris.tag(first), first.weight, list(first)) == ("soft", 4, ["weight"])
    assert data["costs", 1, "$tag"] == "hard"
    assert iris.fields(data.costs[1]) == ()
    assert data["costs", 2, "weight"] == 5
    with pytest.raises(KeyError, match="not selected"):
        data["costs", 1, "weight"]
    with pytest.raises(AttributeError, match="not selected"):
        data.costs[1].weight  # noqa: B018 - the access is the test
    document = json.loads(data.to_json())
    assert document["data"]["costs"][1] == {"$tag": "hard"}


def test_a_projection_crosses_a_variant_only_when_it_has_one_arm() -> None:
    with pytest.raises(KeyError, match="cannot pass through a variant of several arms"):
        iris.Spec.parse(COSTS).read(b"4 5").project("costs", "weight")
    narrowed = iris.Spec.parse(f'{COSTS}\ncheck all(c in costs: c is soft) "hard"')
    assert narrowed.read(b"4 5").project("costs", "weight") == [4, 5]


def test_a_copy_is_independent_of_the_data(data: iris.Data) -> None:
    copy = data.project("jobs")
    assert isinstance(copy, list)
    copy.clear()
    assert data.project("jobs", "m") == [2, 0]


def test_views_and_columns_outlive_their_spec_and_later_reads() -> None:
    spec = iris.Spec.parse(JOBSHOP)
    first = spec.read(TWO_JOBS)
    step = first.jobs[0].steps[1]
    durations = first.column("jobs", "steps", "duration")
    second = spec.read(b"3\n1 0 7\n0\n1 0 9\n")
    del spec, first
    gc.collect()
    assert second.project("jobs", "steps", "duration") == [[7], [], [9]]
    assert iris.to_python(step) == {"machine": 1, "duration": 3}
    assert durations.to_list() == [[4, 3], []]


def test_instances_outlive_their_sequence() -> None:
    spec = iris.Spec.parse("instances 2 { n: line int }")
    instances = spec.read_all(b"1\n2\n")
    last = instances[-1]
    del instances, spec
    gc.collect()
    assert last.n == 2


def test_threads_share_one_data(data: iris.Data) -> None:
    results: list[list[int]] = []

    def walk() -> None:
        for _ in range(200):
            results.append([step.duration for job in data.jobs for step in job.steps])

    threads = [threading.Thread(target=walk) for _ in range(4)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert results == [[4, 3]] * 800


@pytest.mark.parametrize(
    ("key", "error", "message"),
    [
        pytest.param("machines", KeyError, "machines", id="unknown field"),
        pytest.param(("jobs", 0, "x"), KeyError, "x", id="unknown nested field"),
        pytest.param(("jobs", 2), IndexError, r"jobs\[2\]: path index out of bounds", id="index"),
        pytest.param(("jobs", -3), IndexError, r"jobs\[-3\]", id="negative index"),
        pytest.param(("n", 0), TypeError, r"n\[0\]: expected an array", id="index a scalar"),
        pytest.param(("jobs", "m"), TypeError, "jobs.m: expected a record", id="field of an array"),
        pytest.param(0, TypeError, "expected an array", id="index a record"),
        pytest.param(["jobs"], TypeError, "not list", id="list path"),
        pytest.param(("jobs", 0.5), TypeError, "not float", id="float step"),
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


def test_a_matrix_is_a_sequence_of_rows(grids: iris.Data) -> None:
    rows = [[1, 2, 3], [4, 5, 6]]
    cells = grids.grids[0].cells
    assert (cells.shape, cells.strides, len(cells)) == ((2, 3), (3, 1), 2)
    assert list(cells) == rows
    assert cells.to_list() == rows
    assert repr(cells) == "<gecode_iris.Matrix: 2x3>"
    assert grids.to_dict() == {"n": 1, "grids": [{"cells": rows}]}
    assert grids.project("grids", "cells") == [rows]


def test_indices_select_rows_and_cells_of_a_matrix(grids: iris.Data) -> None:
    assert grids["grids", 0, "cells", 1] == [4, 5, 6]
    assert grids["grids", 0, "cells", -1, 0] == 4
    assert grids.grids[0].cells[0, -1] == 3


def test_slices_of_a_matrix_are_lists_of_rows(grids: iris.Data) -> None:
    cells = grids.grids[0].cells
    assert cells[0:1] == [[1, 2, 3]]
    assert cells[::-1] == [[4, 5, 6], [1, 2, 3]]
    assert cells[5:] == []
    assert cells[-1:] == [[4, 5, 6]]
    with pytest.raises(ValueError, match="slice step cannot be zero"):
        cells[::0]


@pytest.mark.parametrize(
    ("text", "shape"),
    [
        pytest.param("matrix[0, 3] int", (0, 3), id="0x3"),
        pytest.param("matrix[3, 0] int", (3, 0), id="3x0"),
        pytest.param("matrix[0, 2147483648] float", (0, 2147483648), id="0x2147483648"),
    ],
)
def test_an_empty_matrix_keeps_its_shape(text: str, shape: tuple[int, int]) -> None:
    matrix = iris.Spec.parse(f"m: {text}").read(b"").m
    assert matrix.shape == shape
    assert len(matrix) == shape[0]
    assert matrix.to_list() == [[] for _ in range(shape[0])]


def test_the_zero_row_case_keeps_its_columns() -> None:
    case = EXAMPLES / "cases--matrix-zero-rows"
    assert iris.Spec.load(case / "spec.iris").read(b"").x.shape == (0, 3)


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


def test_an_absent_field_is_none_as_an_attribute_and_absent_as_a_key(
    stations: iris.Data,
) -> None:
    present, absent = stations.stations[0], stations.stations[1]
    assert present.elevation == 12
    assert present.samples.row.to_list() == [1, 2]
    assert absent.elevation is None
    with pytest.raises(KeyError, match=r"stations\[1\].elevation: the field is absent"):
        stations["stations", 1, "elevation"]
    assert (list(absent), len(absent), "elevation" in absent) == ([], 0, False)
    assert iris.fields(absent) == ("elevation", "samples")


def test_an_absent_field_has_no_key_in_its_dict(stations: iris.Data) -> None:
    assert iris.to_python(stations.stations) == [
        {"elevation": 12, "samples": {"row": [1, 2]}},
        {},
        {"elevation": 0, "samples": {"row": []}},
    ]


def test_a_path_through_an_absent_value_raises_key_error(stations: iris.Data) -> None:
    with pytest.raises(KeyError, match="absent"):
        stations["stations", 1, "samples", "row"]


def test_an_absent_array_element_is_none() -> None:
    spec = iris.Spec.parse(
        'stations: [2] {\n  sections until "END" { optional e: "E" int }\n}\nes = stations.e\n'
    )
    data = spec.read(b"E 4\nEND\nEND\n")
    assert data.es[0] == 4
    assert data.es[1] is None
    assert list(data.es) == [4, None]
    assert iris.to_python(data.es) == [4, None]


# Copying this depth through native recursion crashes a thread with a 64 KiB
# stack, so the copies must keep their state off the native stack.
DEEP = 200
SMALL_STACK = 64 * 1024
# The smallest stack that Linux accepts on AArch64
SMALL_STACK_AARCH64 = 128 * 1024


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

    try:
        previous = threading.stack_size(SMALL_STACK)
    except ValueError:
        previous = threading.stack_size(SMALL_STACK_AARCH64)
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
        lambda data: iris.to_python(data.x),
        lambda data: data.to_dict()["x"],
        lambda data: data.project("x"),
        lambda data: data.x.to_list(),
    ],
    ids=["to_python", "to_dict", "project", "to_list"],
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


def test_data_does_not_pickle(data: iris.Data) -> None:
    with pytest.raises(TypeError):
        pickle.dumps(data)


def test_every_read_case_copies_into_its_json_data() -> None:
    """``to_python`` of each read case without a selector or library is its
    expected JSON data, with bigints as exact ints, and the schema is its
    expected schema."""
    compared = 0
    for case in sorted(EXAMPLES.iterdir()):
        manifest = (case / "case.toml").read_text(encoding="utf-8")
        expected_path = case / "expected.json"
        if (
            re.search(r'^operation = "read"$', manifest, re.MULTILINE) is None
            or re.search(r"^(selector|libraries) =", manifest, re.MULTILINE)
            or not expected_path.exists()
        ):
            continue
        expected = json.loads(expected_path.read_text(encoding="utf-8"))
        if "data" not in expected:
            continue
        params_path = case / "params.json"
        params = json.loads(params_path.read_bytes()) if params_path.exists() else None
        data = iris.Spec.load(case / "spec.iris").read(case / "input.bin", params)
        assert json.loads(data.schema.to_json()) == expected["schema"], case.name
        assert data.to_dict() == exact(expected["schema"], expected["data"]), case.name
        compared += 1
    assert compared > 100


def exact(schema: Any, value: Any) -> Any:
    """The JSON ``value`` of ``schema`` as ``to_python`` gives it: bigints
    as ints and matrices as lists of rows."""
    if value is None:
        return None
    if schema == "bigint":
        return int(value)
    if not isinstance(schema, dict):
        return value
    if "optional" in schema:
        return exact(schema["optional"], value)
    if "array" in schema:
        return [exact(schema["array"], element) for element in value]
    if "matrix" in schema:
        return [[exact(schema["matrix"], cell) for cell in row] for row in value["rows"]]
    if "record" in schema:
        fields = dict(schema["record"])
        return {name: exact(fields[name], child) for name, child in value.items()}
    if "variant" in schema:
        fields = dict(dict(schema["variant"])[value["$tag"]]["record"])
        return {
            name: child if name == "$tag" else exact(fields[name], child)
            for name, child in value.items()
        }
    return value
