"""Uses the documented API with precise types; pyright and mypy accept it.

The type checkers read this file and never run it.
"""

from __future__ import annotations

import threading
from pathlib import Path
from typing import Any

from typing_extensions import assert_type

import gecode_iris as iris


def load(spec_path: Path, input_path: Path) -> iris.Data:
    spec = iris.Spec.load(spec_path)
    return spec.read(input_path)


def parse_and_read() -> iris.Data:
    spec = iris.Spec.parse("n: int\nrow: [n] int\n", origin="row.iris")
    return spec.read(b"3 10 20 30", origin="row.txt")


def access(data: iris.Data) -> None:
    n = data["n"]
    assert_type(n, iris.Value)
    if isinstance(n, int):
        jobs: int = n + 1
        print(jobs)
    # Attribute access is dynamic.
    assert_type(data.jobs, Any)
    path: tuple[iris.PathStep, ...] = ("jobs", 0, "steps", -1, "duration")
    duration: iris.Value = data[path]
    step = data["jobs", 0, "steps", 1]
    if isinstance(step, iris.Record):
        machine: iris.Value = step["machine"]
        names: tuple[str, ...] = iris.fields(step)
        arm: str | None = iris.tag(step)
        copy: dict[str, iris.PlainValue] = iris.to_python(step)
        print(machine, names, arm, copy, len(step), list(step))
    jobs_value = data["jobs"]
    if isinstance(jobs_value, iris.Array):
        first = jobs_value[0]
        some: list[Any] = jobs_value[1:]
        listed: list[iris.PlainValue] = jobs_value.to_list()
        column: iris.Column = jobs_value.column("steps", "duration")
        print(first, some, listed, column, len(jobs_value))
    durations: iris.PlainValue = data.project("jobs", "steps", "duration")
    values: dict[str, iris.PlainValue] = data.to_dict()
    text: str = data.to_json() + data.to_dzn(max_work=1000, cancellation=iris.CancellationToken())
    present: bool = "jobs" in data
    schema: iris.Schema = data.schema
    print(duration, durations, values, text, present, schema.to_json())


def matrices(matrix: iris.Matrix[int]) -> None:
    shape: tuple[int, int] = matrix.shape
    strides: tuple[int, int] = matrix.strides
    row: list[int] = matrix[0]
    cell: int = matrix[0, 1]
    sliced: list[list[int]] = matrix[1:]
    rows: list[list[int]] = matrix.to_list()
    for each in matrix:
        assert_type(each, list[int])
    print(shape, strides, row, cell, sliced, rows)


def columns(data: iris.Data) -> None:
    column = data.column("jobs", "steps", "duration")
    kind: str = column.kind
    shape: tuple[int, ...] | None = column.shape
    offsets: tuple[list[int], ...] = column.offsets
    mask: list[bool] | None = column.mask
    leaves: list[int | float | bool | str | None] = column.values
    nested: list[iris.PlainValue] = column.to_list()
    print(kind, shape, offsets, mask, leaves, nested, column.rank, column.places, len(column))
    # Without numpy its array type is unknown, which strict pyright reports.
    print(column.to_numpy("int32"), column.to_numpy(fill=0))  # pyright: ignore[reportUnknownMemberType, reportUnknownArgumentType]
    narrow: int = iris.narrow(data, ("jobs", 0, "steps", 0, "duration"), "int16")
    try:
        iris.narrow(data, ("jobs", 0, "m"), "uint8")
    except iris.NarrowingError as error:
        where: tuple[str | int, ...] = error.path
        bounds: tuple[int, int] = (error.min, error.max)
        print(narrow, where, bounds, error.value, error.target)


def schemas(spec: iris.Spec) -> int:
    schema = spec.schema
    key: iris.Schema | None = spec.key_schema
    count = 0
    pending = [schema]
    while pending:
        node = pending.pop()
        count += 1
        if node.element is not None:
            pending.append(node.element)
        pending.extend(child for _, child in (*node.fields, *node.arms))
        places: int | None = node.places
        print(node.kind, places)
    print(key, iris.schema_of(spec.read(b"").jobs))
    return count


def libraries() -> iris.Spec:
    typed = iris.Library("Limits", {"total": iris.BigInt(2**64 - 1), "scale": 1.5, "on": True})
    pairs = iris.Library("Gecode", [("max_int", 2147483647)])
    portable = iris.Library.parse(b"library Shop\nlet max_jobs = 3\n", "shop.iris")
    constants: dict[str, bool | int | iris.BigInt | float | str] = typed.constants
    total = typed.constants["total"]
    if isinstance(total, iris.BigInt):
        exact: int = total.value
        print(exact)
    declaration: str = portable.declaration
    print(constants, declaration, pairs.namespace, pairs.origin, typed == pairs)
    spec = iris.Spec.parse("n: 0..Shop.max_jobs", libraries=[typed, pairs, portable])
    registered: tuple[iris.Library, ...] = spec.libraries
    print(registered)
    return spec


def limits(spec: iris.Spec) -> None:
    token = iris.CancellationToken()
    threading.Timer(1.0, token.cancel).start()
    try:
        spec.read(b"3", max_work=10_000, cancellation=token)
        spec.read_all(b"3", max_work=10_000, cancellation=token)
        spec.catalog(b"3", max_work=10_000, cancellation=token)
    except iris.ResourceStop as stop:
        reason: str = stop.reason
        print(reason, token.cancelled)


def instances(spec: iris.Spec) -> None:
    every = spec.read_all(b"1\n2\n")
    schema: iris.Schema = every.schema
    for instance in every:
        assert_type(instance, iris.Data)
    for entry in spec.catalog(b"1\n2\n"):
        key: int | str | None = entry.key
        rejection: iris.Error | None = entry.rejection
        print(entry.index, key, rejection)
    print(schema, spec.read(b"1\n2\n", index=1), spec.read(b"1\n2\n", key="a"))


def report(source: bytes) -> str | None:
    try:
        iris.Spec.parse("x: int").read(source)
    except iris.Error as error:
        code: str = error.code
        error_class: str = error.error_class
        line: int | None = error.line
        column: int | None = error.column
        path: tuple[str | int, ...] | None = error.path
        origin: str | None = error.origin
        print(code, error_class, line, column, path, origin, error.message)
        context: tuple[iris.Witness, ...] = error.context
        for witness in context:
            witness_path: tuple[str | int, ...] = witness.path
            witness_span: range | None = witness.input_span
            witness_location: iris.Location | None = witness.input_location
            print(witness_path, witness_span, witness_location)
        input_location: iris.Location | None = error.input_location
        spec_location: iris.Location | None = error.spec_location
        input_span: range | None = error.input_span
        spec_span: range | None = error.spec_span
        print(input_span, spec_span)
        for location in (input_location, spec_location):
            if location is not None:
                where: tuple[str | None, int | None, int | None] = (
                    location.origin,
                    location.line,
                    location.column,
                )
                print(where)
        return error.to_json()
    return None


def handles(data: iris.Data) -> None:
    n = iris.declared(("n",), iris.IntField[int])
    row = iris.declared(("row",), iris.IntField[list[int]])
    big = iris.declared(("top",), iris.BigIntField[int | None])
    maybe = iris.declared(("t", "v"), iris.FloatField[list[float | None] | None])
    flag = iris.declared(("flag",), iris.BoolField[bool])
    name = iris.declared(("name",), iris.StrField[str])
    jobs = iris.declared(("jobs",), iris.RecordField[list[iris.Record]])
    grid = iris.declared(("grid",), iris.MatrixField[iris.Matrix[int]])
    anything = iris.declared(("x",), iris.DynField)
    assert_type(n, iris.IntField[int])
    assert_type(data[n], int)
    assert_type(data[row], list[int])
    assert_type(data[big], int | None)
    assert_type(data[maybe], list[float | None] | None)
    assert_type(data[flag], bool)
    assert_type(data[name], str)
    assert_type(data[jobs], list[iris.Record])
    assert_type(data[grid], iris.Matrix[int])
    assert_type(data[anything], Any)
    path: tuple[str, ...] = n.path
    field: iris.Field[int] = n
    del path, field
