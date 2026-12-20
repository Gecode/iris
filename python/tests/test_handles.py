"""Typed handles of the data API: ``gecode_iris.declared`` and the handle
classes, which views print and the builder's handles derive from."""

from __future__ import annotations

import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from typing import Any

import pytest

import gecode_iris as iris

SPEC = iris.Spec.parse(
    "n: int\n"
    "top: bigint\n"
    "f: float\n"
    "w: word\n"
    "k = n > 1\n"
    "jobs: [n] line { m: int\n steps: [m] { machine: int\n duration: int } }\n"
    "grid: matrix[2, 2] int\n"
    'v: choice { "h" => hard {}, otherwise => soft { o: int } }\n',
    origin="handles.iris",
)
INPUT = b"2 99999999999999999999 1.5 abc\n1 0 3\n0\n1 2 3 4\nh\n"


def data() -> iris.Data:
    return SPEC.read(INPUT, origin="handles.txt")


def test_each_handle_class_reads_its_value_type() -> None:
    read = data()
    assert read[iris.declared(("n",), iris.IntField[int])] == 2
    assert read[iris.declared(("top",), iris.BigIntField[int])] == 99999999999999999999
    assert read[iris.declared(("f",), iris.FloatField[float])] == 1.5
    assert read[iris.declared(("w",), iris.StrField[str])] == "abc"
    assert read[iris.declared(("k",), iris.BoolField[bool])] is True
    jobs = read[iris.declared(("jobs",), iris.RecordField[list[iris.Record]])]
    assert [job["m"] for job in jobs] == [1, 0]
    assert read[iris.declared(("jobs", "m"), iris.IntField[list[int]])] == [1, 0]
    machines = iris.declared(("jobs", "steps", "machine"), iris.IntField[list[list[int]]])
    assert read[machines] == [[0], []]
    grid = read[iris.declared(("grid",), iris.MatrixField[iris.Matrix[int]])]
    assert grid.shape == (2, 2)
    assert grid.to_list() == [[1, 2], [3, 4]]
    assert read[iris.declared(("v", "o"), iris.IntField[int | None])] is None
    steps = read[iris.declared(("jobs", "steps"), iris.RecordField[list[list[iris.Record]]])]
    dynamic = read[iris.declared(("jobs", "steps"), iris.DynField)]
    assert [[iris.to_python(step) for step in row] for row in steps] == [
        [{"machine": 0, "duration": 3}],
        [],
    ]
    assert [[iris.to_python(step) for step in row] for row in dynamic] == [
        [iris.to_python(step) for step in row] for row in steps
    ]


def test_handles_belong_to_the_data_api() -> None:
    handle = iris.declared(("jobs", "m"), iris.IntField[list[int]])
    assert type(handle) is iris.IntField
    assert isinstance(handle, iris.Field)
    assert handle.path == ("jobs", "m")
    assert repr(handle) == "<IntField jobs.m>"
    for cls in (iris.Field, iris.IntField, iris.MatrixField, iris.DynField):
        assert cls.__module__ == "gecode_iris"
    # A handle is a key and nothing more: no operators, identity equality.
    assert {handle: 1}[handle] == 1
    assert handle != iris.declared(("jobs", "m"), iris.IntField[list[int]])
    untyped: Any = handle
    with pytest.raises(TypeError):
        untyped + 1


def test_a_handle_is_checked_against_the_schema_before_any_data() -> None:
    read = data()
    with pytest.raises(KeyError, match="field 'x' is not in the data"):
        read[iris.declared(("x",), iris.IntField[int])]
    with pytest.raises(TypeError, match="field 'n' does not match its handle: .*value type"):
        read[iris.declared(("n",), iris.FloatField[float])]
    with pytest.raises(TypeError, match="depth"):
        read[iris.declared(("jobs", "m"), iris.IntField[int])]
    with pytest.raises(TypeError, match="value type"):
        read[iris.declared(("grid",), iris.MatrixField[iris.Matrix[float]])]
    with pytest.raises(KeyError, match="field 'v.o' is absent; its handle is not Maybe"):
        read[iris.declared(("v", "o"), iris.IntField[int])]


def test_declared_takes_a_path_and_a_handle_type_of_the_data_api() -> None:
    import gecode_iris.build as ib

    untyped: Any = iris.declared
    with pytest.raises(TypeError, match="non-empty tuple of field names"):
        untyped((), iris.IntField[int])
    with pytest.raises(TypeError, match="non-empty tuple of field names"):
        untyped(("a", 1), iris.IntField[int])
    for kind in (int, iris.IntField, iris.Field[int], ib.IntField[int], ib.DynField):
        with pytest.raises(TypeError, match=r"such as iris\.IntField\[list\[int\]\]"):
            untyped(("n",), kind)
    with pytest.raises(TypeError, match="does not read str"):
        untyped(("n",), iris.IntField[str])
    with pytest.raises(TypeError, match="does not read a Matrix"):
        untyped(("grid",), iris.MatrixField[list[int]])
    with pytest.raises(TypeError, match="neither int nor float"):
        untyped(("grid",), iris.MatrixField[iris.Matrix[str]])
    with pytest.raises(TypeError, match="not a value type"):
        untyped(("n",), iris.IntField[int | str])


def test_a_handle_below_more_than_eight_arrays_is_dynamic() -> None:
    nine: Any = int
    for _ in range(9):
        nine = list[nine]
    handle = iris.declared(("deep",), iris.IntField[nine])
    assert type(handle) is iris.DynField


def test_a_builder_handle_reads_as_the_declared_handle_of_its_field() -> None:
    import gecode_iris.build as ib

    b = ib.SpecBuilder()
    n = b.field("n").read(ib.int_)
    with b.field("xs").each(n).block() as x:
        v = x.field("v").read(ib.int_)
    read = b.build().read(b"2 5 6")
    assert isinstance(v, iris.IntField)
    assert isinstance(v, iris.Field)
    declared = iris.declared(("xs", "v"), iris.IntField[list[int]])
    assert read[v] == read[declared] == [5, 6]
    assert read[n] == read[iris.declared(("n",), iris.IntField[int])] == 2


def test_handles_and_data_are_shared_between_threads() -> None:
    read = data()
    machines = iris.declared(("jobs", "steps", "machine"), iris.IntField[list[list[int]]])
    with ThreadPoolExecutor(4) as pool:
        results = list(pool.map(lambda _: read[machines], range(16)))
    assert results == [[[0], []]] * 16


def test_reading_through_declared_handles_never_imports_the_builder() -> None:
    program = """
import sys
import gecode_iris as iris

spec = iris.Spec.parse("n: int\\nxs: [n] int\\n")
data = spec.read(b"2 3 4")
assert data[iris.declared(("xs",), iris.IntField[list[int]])] == [3, 4]
assert "gecode_iris.build" not in sys.modules, sorted(sys.modules)
"""
    result = subprocess.run(
        [sys.executable, "-I", "-c", program], check=False, capture_output=True, text=True
    )
    assert result.returncode == 0, result.stderr
