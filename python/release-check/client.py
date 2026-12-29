"""An independent client of the Python data API and of generated views.

``check.py`` writes the views of the reader specs in ``specs/`` with the
installed ``iris gen --lang python`` beside this file, type-checks both in
strict mode and runs this file with the directory of ``specs/`` as its
argument. Everything a caller relies on is spelled out here, by hand: the
name of every handle, its handle type, what ``data[handle]`` gives, and the
values of fixed inputs read through typed and dynamic access alike.

A change that breaks this file breaks callers. Update it only with an
intentional change of the API or of the generated interfaces, until
publication.
"""

from __future__ import annotations

import sys
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import numpy as np
import view_jobshop as jobshop
import view_qaplib as qaplib
import view_wcnf as wcnf
from typing_extensions import assert_type

import gecode_iris as iris

# The opening job shop of the Specification: a job of two steps and a job of
# none.
OPENING = b"2\n2 0 4 1 3\n0\n"
GECODE_MAX_INT = 2147483646


def expect(condition: bool, what: str) -> None:
    if not condition:
        raise AssertionError(f"unexpected {what}")


def raises_error(code: str, call: Callable[[], object]) -> iris.Error:
    """The language error that ``call()`` raises, which must have ``code``."""
    try:
        call()
    except iris.Error as error:
        expect(error.code == code, f"code {error.code}, not {code}: {error}")
        return error
    raise AssertionError(f"no {code}")


def handle_names(view: ModuleType) -> set[str]:
    return {name for name, value in vars(view).items() if isinstance(value, iris.Field)}


def check_view_names() -> None:
    """Each view has a handle for each field of a successful read, named by
    its path, and nothing else of the handle classes."""
    expect(
        handle_names(jobshop)
        == {"n", "jobs", "jobs_m", "jobs_steps", "jobs_steps_machine", "jobs_steps_duration"},
        f"job shop handles {sorted(handle_names(jobshop))}",
    )
    expect(handle_names(qaplib) == {"n", "a", "b"}, f"QAPLIB {sorted(handle_names(qaplib))}")
    expect(
        handle_names(wcnf)
        == {
            "formula",
            "formula_vars",
            "formula_n",
            "formula_top",
            "formula_clauses",
            "formula_clauses_weight",
            "formula_clauses_literals",
            "formula_clauses_hard",
            "formula_clauses_cost",
            "formula_clauses_cost_weight",
        },
        f"WCNF handles {sorted(handle_names(wcnf))}",
    )
    paths = {
        jobshop.n: ("n",),
        jobshop.jobs: ("jobs",),
        jobshop.jobs_m: ("jobs", "m"),
        jobshop.jobs_steps: ("jobs", "steps"),
        jobshop.jobs_steps_machine: ("jobs", "steps", "machine"),
        jobshop.jobs_steps_duration: ("jobs", "steps", "duration"),
        qaplib.a: ("a",),
        wcnf.formula_top: ("formula", "top"),
        wcnf.formula_clauses: ("formula", "clauses"),
        wcnf.formula_clauses_cost_weight: ("formula", "clauses", "cost", "weight"),
    }
    for handle, path in paths.items():
        expect(handle.path == path, f"path {handle.path} of {handle!r}")


def check_handle_types() -> None:
    """The handle types of the views. The type checkers check these lines;
    at run time each handle's class must be the data API's."""
    assert_type(jobshop.n, iris.IntField[int])
    assert_type(jobshop.jobs, iris.RecordField[list[iris.Record]])
    assert_type(jobshop.jobs_m, iris.IntField[list[int]])
    assert_type(jobshop.jobs_steps, iris.RecordField[list[list[iris.Record]]])
    assert_type(jobshop.jobs_steps_machine, iris.IntField[list[list[int]]])
    assert_type(jobshop.jobs_steps_duration, iris.IntField[list[list[int]]])
    assert_type(qaplib.n, iris.IntField[int])
    assert_type(qaplib.a, iris.MatrixField[iris.Matrix[int]])
    assert_type(qaplib.b, iris.MatrixField[iris.Matrix[int]])
    assert_type(wcnf.formula, iris.RecordField[iris.Record])
    assert_type(wcnf.formula_vars, iris.IntField[int | None])
    assert_type(wcnf.formula_n, iris.IntField[int | None])
    assert_type(wcnf.formula_top, iris.BigIntField[int | None])
    assert_type(wcnf.formula_clauses, iris.RecordField[list[iris.Record]])
    assert_type(wcnf.formula_clauses_weight, iris.BigIntField[list[int | None] | None])
    assert_type(wcnf.formula_clauses_literals, iris.IntField[list[list[int]]])
    assert_type(wcnf.formula_clauses_hard, iris.BoolField[list[bool | None] | None])
    assert_type(wcnf.formula_clauses_cost, iris.RecordField[list[iris.Record | None] | None])
    assert_type(wcnf.formula_clauses_cost_weight, iris.BigIntField[list[int | None] | None])
    classes = {
        jobshop.n: iris.IntField,
        jobshop.jobs: iris.RecordField,
        jobshop.jobs_steps_machine: iris.IntField,
        qaplib.a: iris.MatrixField,
        wcnf.formula_top: iris.BigIntField,
        wcnf.formula_clauses: iris.RecordField,
        wcnf.formula_clauses_hard: iris.BoolField,
    }
    for handle, cls in classes.items():
        expect(type(handle) is cls, f"class {type(handle).__name__} of {handle!r}")


def prepare_jobshop(specs: Path, library: iris.Library) -> iris.Spec:
    return iris.Spec.load(specs / "jobshop.iris", libraries=[library])


def check_jobshop(specs: Path) -> None:
    portable = iris.Library.parse(
        (specs / "gecode.iris-library").read_bytes(), "gecode.iris-library"
    )
    typed = iris.Library("Gecode", {"max_int": GECODE_MAX_INT, "min_int": -GECODE_MAX_INT})
    expect(portable.constants == typed.constants, f"constants {portable.constants}")
    spec = prepare_jobshop(specs, portable)
    data = spec.read(OPENING, origin="jobs.txt")

    n = data[jobshop.n]
    assert_type(n, int)
    steps = data[jobshop.jobs_m]
    assert_type(steps, list[int])
    machines = data[jobshop.jobs_steps_machine]
    assert_type(machines, list[list[int]])
    durations = data[jobshop.jobs_steps_duration]
    assert_type(durations, list[list[int]])
    jobs = data[jobshop.jobs]
    assert_type(jobs, list[iris.Record])
    rows = data[jobshop.jobs_steps]
    assert_type(rows, list[list[iris.Record]])
    expect(n == 2 and steps == [2, 0], f"jobs {n} with steps {steps}")
    expect(machines == [[0, 1], []], f"machines {machines}")
    expect(durations == [[4, 3], []], f"durations {durations}")

    # The same input through dynamic access: attributes, mapping access,
    # paths, projections and columns.
    expect(data.n == n and data["n"] == n, "n through attributes and mapping")
    expect(data.jobs[0].steps[1].duration == 3, "attribute access")
    expect(data["jobs", 0, "steps", 1, "duration"] == 3, "path access")
    expect(data["jobs", 1, "steps"] is not None, "the empty job's steps")
    expect(len(data.jobs[1].steps) == 0, "the empty job")
    expect(data.project("jobs", "steps", "duration") == durations, "projection")
    expect(data.project("jobs", "m") == steps, "projection of m")
    column = data.column("jobs", "steps", "machine")
    expect(column.to_list() == machines, f"column {column.to_list()}")
    expect(column.values == [0, 1] and column.offsets == ([0, 2, 2],), "column leaves")
    expect(column.shape is None, "the ragged column's shape")
    expect(
        [iris.to_python(job) for job in jobs] == data.project("jobs"),
        "records through the handle",
    )
    expect(
        [[iris.to_python(step) for step in row] for row in rows]
        == [[{"machine": 0, "duration": 4}, {"machine": 1, "duration": 3}], []],
        "step records through the handle",
    )
    expect(iris.fields(jobs[0]) == ("m", "steps"), f"fields {iris.fields(jobs[0])}")
    expect("steps" in jobs[0] and "nothing" not in jobs[0], "field membership")

    # A typed library reads as the portable declaration does.
    again = prepare_jobshop(specs, typed).read(OPENING)
    expect(again.to_json() == data.to_json(), "reads with the typed library")


def keep(specs: Path) -> tuple[iris.Data, iris.Record, list[list[int]]]:
    """A read, a view into it and a copy, after their spec is gone."""
    library = iris.Library("Gecode", {"max_int": GECODE_MAX_INT})
    spec = prepare_jobshop(specs, library)
    data = spec.read(OPENING)
    step = data.jobs[0].steps[1]
    durations = data[jobshop.jobs_steps_duration]
    later = spec.read(b"1\n1 0 9\n")
    expect(later[jobshop.jobs_steps_duration] == [[9]], "a later read")
    del spec, later
    return data, step, durations


def check_retained_results(specs: Path) -> None:
    data, step, durations = keep(specs)
    expect(step.duration == 3 and step.machine == 1, "a view after its spec")
    expect(data[jobshop.jobs_steps_duration] == durations == [[4, 3], []], "retained data")
    del data
    expect(step["duration"] == 3, "a view after its Data")


def check_jobshop_errors(specs: Path) -> None:
    source = (specs / "jobshop.iris").read_text(encoding="utf-8")
    unbound = raises_error("E-SOURCE-LIBRARY", lambda: iris.Spec.parse(source, "jobshop.iris"))
    expect(unbound.input_span is None and unbound.spec_span is not None, "unbound spans")
    namespace = unbound.spec_span
    assert namespace is not None
    expect(source[namespace.start : namespace.stop] == "Gecode", "the unbound namespace")

    small = prepare_jobshop(specs, iris.Library("Gecode", {"max_int": 1}))
    bounds = raises_error("E-INPUT-BOUNDS", lambda: small.read(OPENING, origin="jobs.txt"))
    span = bounds.input_span
    assert span is not None
    expect(bounds.path == ("n",) and OPENING[span.start : span.stop] == b"2", "the bound's span")
    expect(bounds.input_location == iris.Location("jobs.txt", 1, 1), "the bound's input")
    beyond = prepare_jobshop(specs, iris.Library("Gecode", {"max_int": GECODE_MAX_INT}))
    raises_error("E-INPUT-BOUNDS", lambda: beyond.read(b"2147483647\n"))

    reused = raises_error("E-CHECK-FAILED", lambda: beyond.read(b"1\n2 0 4 0 3\n", origin="r"))
    expect(reused.message == "machine used twice", f"message {reused.message}")
    expect(reused.path == ("jobs", 0, "steps", 1, "machine"), f"path {reused.path}")
    expect(reused.input_span == range(8, 9), f"span {reused.input_span}")
    expect(reused.input_location == iris.Location("r", 2, 7), "the check's input")
    missing = raises_error("E-INPUT-MISSING", lambda: beyond.read(b"2\n1 0\n0\n"))
    expect(missing.path == ("jobs", 0, "steps", 0, "duration"), f"path {missing.path}")
    expect(missing.input_span == range(5, 5), f"span {missing.input_span}")


def check_narrowing(specs: Path) -> None:
    spec = prepare_jobshop(specs, iris.Library("Gecode", {"max_int": GECODE_MAX_INT}))
    data = spec.read(b"2\n1 0 4\n2 0 2147483648 1 3\n")
    durations = data.column("jobs", "steps", "duration")
    try:
        durations.to_numpy(dtype="int32")
    except iris.NarrowingError as error:
        expect(error.path == ("jobs", 1, "steps", 0, "duration"), f"path {error.path}")
        expect((error.value, error.target) == (2147483648, "int32"), "the misfit")
        expect((error.min, error.max) == (-(2**31), 2**31 - 1), "the target range")
    else:
        raise AssertionError("no NarrowingError")
    expect(durations.to_numpy(dtype="int64").tolist() == [4, 2147483648, 3], "int64 leaves")
    path = ("jobs", 1, "steps", 0, "duration")
    try:
        iris.narrow(data, path, "int32")
    except iris.NarrowingError as error:
        expect(error.path == path, f"path {error.path}")
    else:
        raise AssertionError("no NarrowingError")
    expect(iris.narrow(data, ("jobs", 1, "steps", 1, "duration"), "int32") == 3, "a fit")
    expect(data[jobshop.jobs_steps_duration] == [[4], [2147483648, 3]], "the read stays")


def check_qaplib(specs: Path) -> None:
    spec = iris.Spec.load(specs / "qaplib.iris")
    rows = "".join(" ".join(str(abs(i - j)) for j in range(3)) + "\n" for i in range(3))
    data = spec.read(f"3\n{rows}\n{rows}".encode())
    flow = data[qaplib.a]
    assert_type(flow, iris.Matrix[int])
    expect(flow.shape == (3, 3) and flow.strides == (3, 1), f"shape {flow.shape}")
    expect(flow[0, 2] == 2 and flow[2] == [2, 1, 0], "cells and rows")
    expect(flow.to_list() == data.project("a"), "the matrix and its projection")
    array = flow.to_numpy(dtype="int8")
    expect(array.shape == (3, 3) and array.dtype == np.int8, "the numpy matrix")
    expect(data[qaplib.n] == 3 and data["b"] is not None, "QAPLIB size")


def check_wcnf(specs: Path) -> None:
    spec = iris.Spec.load(specs / "wcnf.iris")
    heavy = 2**63 - 1
    legacy = spec.read(f"p wcnf 2 2 {2**64 - 1}\n{heavy} -1 0\n{heavy} -2 0\n".encode())
    top = legacy[wcnf.formula_top]
    assert_type(top, int | None)
    expect(top == 2**64 - 1, f"top {top}")
    expect(legacy[wcnf.formula_vars] == 2 and legacy[wcnf.formula_n] == 2, "the p line")
    expect(iris.tag(legacy[wcnf.formula]) == "legacy", "the legacy arm")
    clauses = legacy[wcnf.formula_clauses]
    assert_type(clauses, list[iris.Record])
    expect(clauses[1]["weight"] == heavy, "a legacy clause")
    # Handles read through both arms, and a field that only the other arm
    # has is absent.
    exact = legacy[wcnf.formula_clauses_weight]
    assert_type(exact, list[int | None] | None)
    expect(exact == [heavy, heavy], f"weights {exact}")
    expect(legacy[wcnf.formula_clauses_literals] == [[-1], [-2]], "the legacy literals")
    expect(legacy[wcnf.formula_clauses_hard] == [False, False], "the soft clauses")
    expect(legacy[wcnf.formula_clauses_cost_weight] == [None, None], "the other arm's weights")
    current = spec.read(b"h 1 2 -3 0\n5 -1 0\n")
    expect(current[wcnf.formula_clauses_literals] == [[1, 2, -3], [-1]], "the current literals")
    expect(current[wcnf.formula_clauses_cost_weight] == [None, 5], "the current weights")
    expect(current[wcnf.formula_clauses_weight] == [None, None], "the legacy arm's weights")
    # Projections and columns of paths stop at a variant of several arms; a
    # column of the selected arm's array reads the weights as one buffer.
    selected = legacy["formula", "clauses"]
    assert isinstance(selected, iris.Array)
    weights = selected.column("weight")
    expect(weights.kind == "bigint" and weights.values == [heavy, heavy], "bigint weights")
    expect(legacy["formula", "clauses", 1, "weight"] == heavy, "a weight by its path")
    expect(selected.column("hard").values == [False, False], "computed fields")
    expect(
        [iris.to_python(clause) for clause in clauses]
        == [
            {"weight": heavy, "literals": [-1], "hard": False},
            {"weight": heavy, "literals": [-2], "hard": False},
        ],
        "clauses through the dynamic handle",
    )

    current = spec.read(f"h 1 -2 0\n{heavy} 2 0\n".encode())
    expect(current[wcnf.formula_top] is None, "no top in the current form")
    expect(current[wcnf.formula_vars] is None, "no vars in the current form")
    expect(iris.tag(current[wcnf.formula]) == "current", "the current arm")
    cost = current["formula", "clauses", 1, "cost"]
    assert isinstance(cost, iris.Record)
    expect(iris.tag(cost) == "soft" and cost.weight == heavy, "an exact bigint weight")
    hard = current["formula", "clauses", 0, "cost"]
    assert isinstance(hard, iris.Record)
    expect(iris.to_python(hard) == {"$tag": "hard"}, "a hard clause")


def check_selection() -> None:
    spec = iris.Spec.parse("instances key id {\n  id: int\n  n: int\n}\n")
    source = b"7 70\n0 0\n1 10\n"
    expect(spec.read(source, key=1).to_dict() == {"id": 1, "n": 10}, "a key")
    expect(spec.read(source, index=1).to_dict() == {"id": 0, "n": 0}, "an index")
    raises_error("E-CALL-SELECTOR", lambda: spec.read(source, key="1"))
    raises_error("E-CALL-SELECTION", lambda: spec.read(source))
    expect([item["id"] for item in spec.read_all(source)] == [7, 0, 1], "read_all")
    expect([entry.key for entry in spec.catalog(source)] == [7, 0, 1], "the catalog")


def main() -> None:
    specs = Path(sys.argv[1])
    check_view_names()
    check_handle_types()
    check_jobshop(specs)
    check_retained_results(specs)
    check_jobshop_errors(specs)
    check_narrowing(specs)
    check_qaplib(specs)
    check_wcnf(specs)
    check_selection()
    expect("gecode_iris.build" not in sys.modules, "an import of gecode_iris.build")
    print("client: every check passed")


if __name__ == "__main__":
    main()
