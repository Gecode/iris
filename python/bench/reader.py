"""The phases that ``scripts/reader-benchmark.py`` measures, one per process.

``SPEC INPUT OPERATION PHASE MODE``, where MODE is ``print``, ``once``,
``count`` or the number of samples, writes the document of the phase or one
line of JSON. The programs of the other languages take the same arguments.
"""

from __future__ import annotations

import gc
import json
import math
import sys
import time
import tracemalloc
from collections.abc import Callable
from pathlib import Path

import gecode_iris as iris

SAMPLE_NS = 20_000_000
"""The least time of one sample, which repeats a short operation."""

VARS = iris.declared(("vars",), iris.IntField[int])
NAME = iris.declared(("name",), iris.StrField[str])
VALUES = iris.declared(("values",), iris.IntField[list[int]])


def main(args: list[str]) -> None:
    if len(args) != 5:
        raise SystemExit("usage: SPEC INPUT OPERATION PHASE print|once|count|SAMPLES")
    spec, data, operation, phase, mode = args
    source, given = Path(spec).read_text(encoding="utf-8"), Path(data).read_bytes()
    if phase == "idle":
        print(json.dumps({"phase": phase}))
        return
    work = work_of(source, given, operation, phase)
    if mode == "print":
        result = work()
        text = result if isinstance(result, (int, str)) else columns(result, phase)
        sys.stdout.write(f"{text}")
    elif mode == "once":
        work()
        print(json.dumps({"phase": phase}))
    elif mode == "count":
        print(json.dumps({"phase": phase, "allocations": count(work)}))
    else:
        print(json.dumps({"phase": phase} | measure(int(mode), work)))


def work_of(source: str, given: bytes, operation: str, phase: str) -> Callable[[], object]:
    """The operation of ``phase``, with all that it needs made before."""
    if phase == "prepare":
        return lambda: iris.Spec.parse(source, "spec")
    spec = iris.Spec.parse(source, "spec")
    if phase == "read":
        return lambda: read(spec, given, operation)
    if phase == "error":

        def fail() -> str:
            try:
                read(spec, given, operation)
            except iris.Error as error:
                return error.to_json()
            raise AssertionError("the input has no error")

        return fail
    output = read(spec, given, operation)
    if phase == "json":
        return output.to_json
    if phase == "dzn":
        assert isinstance(output, iris.Data)
        return output.to_dzn
    if phase not in ("column", "handles"):
        raise SystemExit(f"unknown phase {phase}")
    return lambda: columns(output, phase)


def read(
    spec: iris.Spec, given: bytes, operation: str
) -> iris.Data | iris.Instances | iris.Catalog:
    name, _, index = operation.partition(":")
    if name == "select":
        return spec.read(given, origin="input", index=int(index))
    if name == "catalog":
        return spec.catalog(given, origin="input")
    if name == "read_all":
        return spec.read_all(given, origin="input")
    return spec.read(given, origin="input")


def columns(output: object, phase: str) -> int:
    """The sum of every integer and byte of the result: ``column`` takes a
    numpy array of each column, and ``handles`` a list of each row."""
    if isinstance(output, iris.Catalog):
        return sum(sum(str(entry.key).encode()) for entry in output)
    if isinstance(output, iris.Instances):
        return sum(columns(data, phase) for data in output)
    assert isinstance(output, iris.Data)
    if "clauses" in output:
        return output[VARS] + leaves(output, phase, "clauses")
    if "jobs" in output:
        count = int(output.column("jobs", "count").to_numpy().sum())
        machine = leaves(output, phase, "jobs", "steps", "machine")
        return count + machine + leaves(output, phase, "jobs", "steps", "duration")
    return sum(output[NAME].encode()) + sum(output[VALUES])


def leaves(data: iris.Data, phase: str, *names: str) -> int:
    if phase == "handles":
        rows = data[iris.declared(names, iris.IntField[list[list[int]]])]
        return sum(map(sum, rows))
    return int(data.column(*names).to_numpy().sum())


def count(work: Callable[[], object]) -> dict[str, int]:
    """The bytes that Python's allocators hand out for one operation. The
    memory of the Rust reader and of numpy arrays is not among them."""
    # Once before, so that memory kept for the process is not counted.
    work()
    gc.collect()
    tracemalloc.start()
    kept = work()
    retained, peak = tracemalloc.get_traced_memory()
    tracemalloc.stop()
    del kept
    return {"peak_bytes": peak, "retained_bytes": retained}


def measure(samples: int, work: Callable[[], object]) -> dict[str, object]:
    """Time ``samples`` samples of one or more operations each."""
    start = time.perf_counter_ns()
    work()
    once = max(1, time.perf_counter_ns() - start)
    iterations = min(1000, math.ceil(SAMPLE_NS / once))
    wall, cpu = [], []
    for _ in range(samples):
        kept = []
        cpu_start, start = time.process_time_ns(), time.perf_counter_ns()
        for _ in range(iterations):
            kept.append(work())
        end, cpu_end = time.perf_counter_ns(), time.process_time_ns()
        wall.append((end - start) / iterations)
        cpu.append((cpu_end - cpu_start) / iterations)
        del kept
    return {"iterations": iterations, "wall_ns": wall, "cpu_ns": cpu}


if __name__ == "__main__":
    main(sys.argv[1:])
