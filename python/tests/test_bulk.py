"""Bulk access: columns, numpy transfer and checked narrowing."""

from __future__ import annotations

import importlib.util
from pathlib import Path
from typing import Any

import pytest

import gecode_iris as iris

EXAMPLES = Path(__file__).resolve().parents[2] / "conformance/cases/1.0/spec-examples"
HAS_NUMPY = importlib.util.find_spec("numpy") is not None
needs_numpy = pytest.mark.skipif(not HAS_NUMPY, reason="numpy is not installed")

JOBSHOP = """n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
}
"""


@pytest.fixture(scope="module")
def ragged() -> iris.Data:
    """Three jobs, the second without steps."""
    return iris.Spec.parse(JOBSHOP).read(b"3\n2 0 4 1 300\n0\n1 0 70000\n")


@pytest.fixture(scope="module")
def square() -> iris.Data:
    return iris.Spec.parse(JOBSHOP).read(b"2\n2 0 4 1 3\n2 1 2 0 5\n")


@pytest.fixture
def np() -> Any:
    return pytest.importorskip("numpy")


def test_a_ragged_column_has_offsets_and_no_shape(ragged: iris.Data) -> None:
    column = ragged.column("jobs", "steps", "duration")
    assert column.names == ("jobs", "steps", "duration")
    assert (column.kind, column.places, column.rank, len(column)) == ("int", None, 2, 3)
    assert column.offsets == ([0, 2, 2, 3],)
    assert (column.shape, column.strides, column.mask) == (None, None, None)
    assert column.values == [4, 300, 70000]
    assert column.to_list() == ragged.project("jobs", "steps", "duration")
    assert repr(column) == "<gecode_iris.Column jobs.steps.duration: 3 int leaves>"


def test_a_rectangular_column_has_a_shape_and_strides(square: iris.Data) -> None:
    column = square.column("jobs", "steps", "machine")
    assert (column.shape, column.strides) == ((2, 2), (2, 1))
    assert column.offsets == ([0, 2, 4],)
    assert column.values == [0, 1, 1, 0]
    outer = square.column("jobs", "m")
    assert (outer.rank, outer.offsets, outer.shape, outer.strides) == (1, (), (2,), (1,))


def test_an_array_gathers_a_column_of_its_elements(ragged: iris.Data) -> None:
    assert ragged.jobs.column("m").values == [2, 0, 1]
    assert ragged.jobs[0].steps.column("duration").to_list() == [4, 300]
    plain = iris.Spec.parse("xs: [3] int").read(b"1 2 3")
    assert plain.xs.column().to_list() == [1, 2, 3]


@pytest.mark.parametrize(
    ("names", "error", "message"),
    [
        pytest.param(("jobs", "steps"), TypeError, "ends at a record", id="record"),
        pytest.param(("n",), TypeError, "passes no array", id="no array"),
        pytest.param(("jobs", "x"), KeyError, "x", id="unknown"),
    ],
)
def test_a_column_must_reach_scalars_beneath_an_array(
    ragged: iris.Data, names: tuple[str, ...], error: type[Exception], message: str
) -> None:
    with pytest.raises(error, match=message):
        ragged.column(*names)


def test_optional_or_matrix_layers_have_no_column() -> None:
    data = iris.Spec.parse("grids: [1] { cells: matrix[1, 2] int }").read(b"1 2")
    with pytest.raises(TypeError, match="project"):
        data.column("grids", "cells")


STATIONS = 'stations: [3] {\n  sections until "END" {\n    optional e: "E" int\n    optional f: "F" float\n  }\n}\n'


@pytest.fixture(scope="module")
def stations() -> iris.Data:
    return iris.Spec.parse(STATIONS).read(b"E 4\nF 1.5\nEND\nEND\nE 6\nEND\n")


def test_absent_leaves_are_masked(stations: iris.Data) -> None:
    column = stations.column("stations", "e")
    assert column.mask == [True, False, True]
    assert column.values == [4, None, 6]
    assert column.to_list() == [4, None, 6]


@needs_numpy
def test_absent_leaves_need_a_fill(stations: iris.Data, np: Any) -> None:
    column = stations.column("stations", "e")
    with pytest.raises(ValueError, match=r"stations\[1\].e: the value is absent"):
        column.to_numpy()
    assert column.to_numpy(fill=-1).tolist() == [4, -1, 6]
    floats = stations.column("stations", "f").to_numpy(fill=float("nan"))
    assert floats[0] == 1.5
    assert np.isnan(floats[1:]).all()


@needs_numpy
def test_columns_transfer_with_their_shape(square: iris.Data, ragged: iris.Data, np: Any) -> None:
    machines = square.column("jobs", "steps", "machine").to_numpy()
    assert machines.dtype == np.int64
    assert machines.tolist() == [[0, 1], [1, 0]]
    flat = ragged.column("jobs", "steps", "duration").to_numpy()
    assert flat.shape == (3,)
    assert flat.tolist() == [4, 300, 70000]
    assert square.jobs.column("m").to_numpy(np.int8).dtype == np.int8


@needs_numpy
def test_each_leaf_type_has_its_numpy_type(np: Any) -> None:
    spec = iris.Spec.parse(
        "items: [3] {\n  name: word\n  x: float\n  ok = x > 0.0\n  big: bigint\n}\n"
    )
    data = spec.read(b"a 1.5 5 bb -1 6 ccc 2 7")
    assert data.column("items", "name").to_numpy().tolist() == ["a", "bb", "ccc"]
    assert data.column("items", "name").to_numpy().dtype.kind == "U"
    assert data.column("items", "x").to_numpy().dtype == np.float64
    assert data.column("items", "ok").to_numpy().tolist() == [True, False, True]
    big = data.column("items", "big")
    assert big.to_numpy().dtype == object
    assert big.to_numpy("uint8").tolist() == [5, 6, 7]
    with pytest.raises(TypeError, match="ints only"):
        data.column("items", "x").to_numpy("int64")


@needs_numpy
@pytest.mark.parametrize(
    ("target", "path", "value"),
    [
        pytest.param("int8", ("jobs", 0, "steps", 1, "duration"), 300, id="int8"),
        pytest.param("int16", ("jobs", 2, "steps", 0, "duration"), 70000, id="int16"),
        pytest.param("uint8", ("jobs", 0, "steps", 1, "duration"), 300, id="uint8"),
    ],
)
def test_narrowing_stops_at_the_first_misfit(
    ragged: iris.Data, target: Any, path: tuple[str | int, ...], value: int, np: Any
) -> None:
    column = ragged.column("jobs", "steps", "duration")
    assert column.to_numpy("int32").dtype == np.int32
    with pytest.raises(iris.NarrowingError) as raised:
        column.to_numpy(target)
    error = raised.value
    assert (error.path, error.value, error.target) == (path, value, target)
    assert (error.min, error.max) == (np.iinfo(target).min, np.iinfo(target).max)
    with pytest.raises(iris.NarrowingError):
        column.to_numpy(np.dtype(target))


def test_narrow_checks_one_int(ragged: iris.Data) -> None:
    assert iris.narrow(ragged, ("jobs", 0, "steps", 1, "duration"), "int16") == 300
    assert iris.narrow(ragged.jobs[2], ("steps", 0, "duration"), "int32") == 70000
    with pytest.raises(iris.NarrowingError) as raised:
        iris.narrow(ragged.jobs[2].steps, (0, "duration"), "int16")
    assert raised.value.path == ("jobs", 2, "steps", 0, "duration")
    assert isinstance(raised.value, OverflowError)
    with pytest.raises(TypeError, match="ints only"):
        iris.narrow(ragged, "jobs", "int8")
    not_an_integer_type: Any = "float32"
    with pytest.raises(TypeError, match="float32"):
        iris.narrow(ragged, "n", not_an_integer_type)


def test_wcnf_weights_narrow_to_int64_but_top_does_not() -> None:
    case = EXAMPLES / "formats--format-wcnf"
    data = iris.Spec.load(case / "spec.iris").read(case / "input.bin")
    weights = data.formula.clauses.column("weight")
    assert weights.kind == "bigint"
    assert weights.values == [2**63 - 1] * 2
    assert iris.narrow(data, ("formula", "clauses", 0, "weight"), "int64") == 2**63 - 1
    with pytest.raises(iris.NarrowingError) as raised:
        iris.narrow(data, ("formula", "top"), "int64")
    assert (raised.value.path, raised.value.value) == (("formula", "top"), 2**64 - 1)
    assert iris.narrow(data.formula, "top", "uint64") == 2**64 - 1


@needs_numpy
def test_wcnf_weight_columns_narrow_to_int64(np: Any) -> None:
    case = EXAMPLES / "formats--format-wcnf"
    data = iris.Spec.load(case / "spec.iris").read(case / "input.bin")
    weights = data.formula.clauses.column("weight").to_numpy("int64")
    assert weights.dtype == np.int64
    assert weights.tolist() == [2**63 - 1] * 2


MATRICES = """m: matrix[2, 3] int
f: matrix[2, 2] float
rows: matrix[0, 3] int
columns: matrix[3, 0] float
b: matrix[1, 2] bigint
"""


@pytest.fixture(scope="module")
def matrices() -> iris.Data:
    return iris.Spec.parse(MATRICES).read(b"1 2 3\n4 5 6\n1.5 2 3 4\n5 18446744073709551615\n")


@needs_numpy
def test_matrices_transfer_with_their_shape(matrices: iris.Data, np: Any) -> None:
    ints = matrices.m.to_numpy()
    assert (ints.shape, ints.dtype, ints.tolist()) == ((2, 3), np.int64, matrices.m.to_list())
    assert matrices.f.to_numpy().tolist() == [[1.5, 2.0], [3.0, 4.0]]
    assert matrices.rows.to_numpy().shape == (0, 3)
    assert matrices.columns.to_numpy().shape == (3, 0)
    assert matrices.m.to_numpy("int8").dtype == np.int8
    assert matrices.b.to_numpy().tolist() == [[5, 2**64 - 1]]


@needs_numpy
def test_matrix_narrowing_names_the_cell(matrices: iris.Data, np: Any) -> None:
    with pytest.raises(iris.NarrowingError) as raised:
        matrices.b.to_numpy("int64")
    assert raised.value.path == ("b", 0, 1)
    assert matrices.b.to_numpy("uint64").dtype == np.uint64


LONG = "9" * 5000
LONG_VALUE = 10**5000 - 1
SHOWN = "99999999999999999999…99999999999999999999 (5000 digits)"


@pytest.fixture(scope="module")
def long_values() -> iris.Data:
    spec = "xs: [2] bigint\nm: matrix[1, 2] bigint\n"
    return iris.Spec.parse(spec).read(f"1 -{LONG}\n2 {LONG}\n".encode())


def narrowing_of(convert: Any) -> iris.NarrowingError:
    with pytest.raises(iris.NarrowingError) as raised:
        convert()
    return raised.value


# Formatting a long int with str would fail beyond Python's limit of 4,300
# digits and report the failure as an unraisable exception on stderr.
@pytest.mark.filterwarnings("error::pytest.PytestUnraisableExceptionWarning")
def test_narrowing_a_long_value_abbreviates_its_message(
    long_values: iris.Data, capfd: pytest.CaptureFixture[str]
) -> None:
    error = narrowing_of(lambda: iris.narrow(long_values, ("xs", 1), "int64"))
    assert (error.path, error.value) == (("xs", 1), -LONG_VALUE)
    assert str(error).startswith(f"xs[1]: -{SHOWN} does not fit int64 (")
    error = narrowing_of(lambda: iris.narrow(long_values, ("m", 0, 1), "uint8"))
    assert str(error) == f"m[0][1]: {SHOWN} does not fit uint8 (0 to 255)"
    assert capfd.readouterr().err == ""


@needs_numpy
@pytest.mark.filterwarnings("error::pytest.PytestUnraisableExceptionWarning")
def test_transferring_a_long_value_abbreviates_its_message(
    long_values: iris.Data, capfd: pytest.CaptureFixture[str], np: Any
) -> None:
    error = narrowing_of(lambda: long_values.xs.column().to_numpy("int64"))
    assert (error.path, error.value) == (("xs", 1), -LONG_VALUE)
    assert str(error).startswith(f"xs[1]: -{SHOWN} does not fit int64 (")
    error = narrowing_of(lambda: long_values.m.to_numpy(np.uint64))
    assert (error.path, error.value) == (("m", 0, 1), LONG_VALUE)
    assert str(error).startswith(f"m[0][1]: {SHOWN} does not fit uint64 (")
    assert capfd.readouterr().err == ""


def test_a_short_misfit_is_shown_in_full(ragged: iris.Data) -> None:
    error = narrowing_of(lambda: iris.narrow(ragged, ("jobs", 2, "steps", 0, "duration"), "int16"))
    assert str(error) == "jobs[2].steps[0].duration: 70000 does not fit int16 (-32768 to 32767)"


def test_the_qaplib_matrices_are_square() -> None:
    case = EXAMPLES / "formats--format-qaplib"
    data = iris.Spec.load(case / "spec.iris").read(case / "input.bin")
    size = data.n
    assert data.a.shape == data.b.shape == (size, size)


@pytest.mark.skipif(HAS_NUMPY, reason="numpy is installed")
def test_to_numpy_needs_numpy(matrices: iris.Data) -> None:
    with pytest.raises(ImportError):
        matrices.m.to_numpy()
    with pytest.raises(ImportError):
        iris.Spec.parse("xs: [2] int").read(b"1 2").xs.to_numpy()


def test_a_column_outlives_its_data() -> None:
    column = iris.Spec.parse("xs: [2] int").read(b"1 2").column("xs")
    assert column.values == [1, 2]
