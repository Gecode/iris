"""Uses the documented API with precise types; pyright and mypy accept it.

The type checkers read this file and never run it.
"""

from __future__ import annotations

from pathlib import Path

import gecode_iris as iris


def load(spec_path: Path, input_path: Path) -> iris.Data:
    spec = iris.Spec.load(spec_path)
    return spec.read(input_path)


def parse_and_read() -> iris.Data:
    spec = iris.Spec.parse("n: int\nrow: [n] int\n", origin="row.iris")
    return spec.read(b"3 10 20 30", origin="row.txt")


def access(data: iris.Data) -> None:
    n = data["n"]
    if isinstance(n, int):
        jobs: int = n + 1
        print(jobs)
    path: tuple[iris.PathStep, ...] = ("jobs", 0, "steps", -1, "duration")
    duration: iris.Value = data[path]
    step = data["jobs", 0, "steps", 1]
    if isinstance(step, dict):
        machine: iris.Value = step["machine"]
        print(machine)
    durations: iris.Value = data.project("jobs", "steps", "duration")
    values: dict[str, iris.Value] = data.to_dict()
    text: str = data.to_json() + data.to_dzn()
    present: bool = "jobs" in data
    print(duration, durations, values, text, present)


def walk(value: iris.Value) -> int:
    if isinstance(value, list):
        return sum(walk(item) for item in value)
    if isinstance(value, dict):
        return sum(walk(item) for item in value.values())
    return 1


def report(source: bytes) -> str | None:
    try:
        iris.Spec.parse("x: int").read(source)
    except iris.Error as error:
        code: str = error.code
        line: int | None = error.line
        column: int | None = error.column
        path: tuple[str | int, ...] | None = error.path
        origin: str | None = error.origin
        print(code, line, column, path, origin, error.message)
        context: str | None = error.context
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
                print(where, context)
        return error.to_json()
    return None
