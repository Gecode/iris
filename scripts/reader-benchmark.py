#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Measure the phases of the Iris readers on equal, doubling workloads.

`build` compiles a phase program for each reader, `run` checks that they all
give the expected results and then measures them, and `analyze` prints tables
of the saved measurements. A run has a name: the same command goes on where
it stopped, and a changed configuration needs a new name.
"""

from __future__ import annotations

import argparse
import functools
import hashlib
import io
import json
import os
import platform
import random
import shlex
import shutil
import statistics
import subprocess
import sys
import tarfile
import time
from collections.abc import Iterator, Mapping
from datetime import UTC, datetime
from itertools import pairwise
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
SAVED = "e32d9f308c9593116505843ef1f3cb432250cd56"
PROGRAMS = ("rust-1.0", "rust-0.1", "cpp-1.0", "cpp-0.1", "java-1.0", "python-1.0", "ts-1.0")

SPECS = {
    "jobs-1.0": """n: 0..
jobs: [n] line {
  count: 0..
  steps: [count] { machine: 0..<16, duration: 0.. }
  check distinct(steps.machine) "machine used twice"
}
""",
    "jobs-0.1": """n:0..
repeat n as jobs {
  each job
  count:0..
  repeat count as steps { machine:0..<16 duration:0.. }
}
check distinct(job.machine) "machine used twice"
""",
    "catalog-1.0": """instances key name {
  line "instance {name:word}"
  values: [16] 0..
  check sum(values) > 0 "empty total"
}
""",
    "catalog-0.1": """instances {
  line "instance {name:word}"
  values[16]:0..
  check sum(values)>0 "empty total"
}
""",
}

# The operations of each workload with the phases that each has. A phase
# `early` or `late` is the latency of the error at that place of the input.
OPERATIONS = {
    "dimacs": {"dimacs": ("prepare", "read", "column", "handles", "json", "dzn", "early", "late")},
    "jobs": {"jobs": ("prepare", "read", "column", "handles", "json", "dzn", "early", "late")},
    "catalog": {
        "catalog": ("prepare", "read", "column", "json", "early", "late"),
        "select": ("read",),
        "read_all": ("read", "column", "json"),
    },
    # Every instance fails its check, so the catalog holds a rejection of each.
    "rejected": {"catalog": ("read", "json")},
    # An input that claims many values and ends: the same at every size.
    "claimed": {"dimacs": ("late",), "jobs": ("late",)},
}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    build = commands.add_parser("build", help="compile the phase programs")
    build.add_argument("directory", type=Path, help="where builds and programs.json go")
    build.add_argument("--programs", nargs="+", choices=PROGRAMS, default=list(PROGRAMS))
    build.add_argument("--jobs", type=int, default=3, help="parallel compilations")
    build.add_argument("--cmake", default="cmake", help="the CMake command, 3.28 or later")
    run = commands.add_parser("run", help="check and measure the programs")
    run.add_argument("name", help="the run, a directory under --results")
    run.add_argument("programs_file", type=Path, help="programs.json of a build")
    run.add_argument("--results", type=Path, default=Path("target/reader-benchmark"))
    run.add_argument("--programs", nargs="+", help="only these programs")
    run.add_argument("--sizes", nargs="+", type=int, default=[1024, 2048, 4096, 8192])
    run.add_argument("--samples", type=int, default=5, help="samples of each round")
    run.add_argument("--rounds", type=int, default=3)
    analyze = commands.add_parser("analyze", help="print tables of a finished run")
    analyze.add_argument("directory", type=Path, help="a run, or the JSON file of one")
    analyze.add_argument("--json", type=Path, help="also write the run as one JSON file")
    args = parser.parse_args()
    if args.command == "build":
        build_programs(args)
    elif args.command == "run":
        if args.samples < 1 or args.rounds < 1 or any(size < 2 for size in args.sizes):
            parser.error("samples and rounds must be positive and sizes at least two")
        if any(b != 2 * a for a, b in pairwise(args.sizes)):
            parser.error("successive sizes must double")
        run_programs(args)
    else:
        analyze_run(args.directory, args.json)


# Builds.


def command(args: list[str], cwd: Path = REPO, env: dict[str, str] | None = None) -> str:
    environment = {**os.environ, **env} if env else None
    return subprocess.check_output(args, cwd=cwd, env=environment, text=True).strip()


def build_programs(args: argparse.Namespace) -> None:
    out = args.directory.resolve()
    out.mkdir(parents=True, exist_ok=True)
    path = out / "programs.json"
    saved = export_saved(out) if any(name.endswith("-0.1") for name in args.programs) else None
    for name in args.programs:
        print(f"building {name}", file=sys.stderr)
        tree = saved if saved and name.endswith("-0.1") else REPO
        language = name.rpartition("-")[0]
        program = {
            "rust": build_rust,
            "cpp": build_cpp,
            "java": build_java,
            "python": build_python,
            "ts": build_typescript,
        }[language](tree, out, args)
        program["revision"] = SAVED if tree is saved else revision()
        # Read now, as another build of the directory may have added a program.
        programs = json.loads(path.read_text()) if path.exists() else {}
        path.write_text(json.dumps({**programs, name: program}, indent=2) + "\n")
    print(path)


def revision() -> str:
    dirty = command(["git", "status", "--porcelain", "--untracked-files=no"])
    return command(["git", "rev-parse", "HEAD"]) + ("+changes" if dirty else "")


def export_saved(out: Path) -> Path:
    """Export the libraries of the saved revision with this harness beside them."""
    tree = out / "saved-0.1"
    if not tree.exists():
        archive = subprocess.check_output(
            ["git", "archive", SAVED, "rust", "cpp", "formats", "spec", "conformance", "LICENSE"],
            cwd=REPO,
        )
        with tarfile.open(fileobj=io.BytesIO(archive)) as files:
            files.extractall(tree, filter="data")
        manifest = tree / "rust/gecode-iris/Cargo.toml"
        benches = (REPO / "rust/gecode-iris/Cargo.toml").read_text().partition("[target.'cfg(unix)")
        text = manifest.read_text().replace(
            "[dev-dependencies]\n", '[dev-dependencies]\nallocation-counter = "0.8"\n', 1
        )
        manifest.write_text(text + "\n" + benches[1] + benches[2].partition("\n[[test]]")[0])
    harness = tree / "rust/benches/reader"
    shutil.copytree(REPO / "rust/benches/reader", harness, dirs_exist_ok=True)
    shutil.copyfile(harness / "api-0.1.rs", harness / "api.rs")
    return tree


def build_rust(tree: Path, out: Path, args: argparse.Namespace) -> dict[str, object]:
    # The export has no lock entry for the counting allocator, so it cannot be locked.
    locked = ["--locked"] if tree == REPO else []
    benches = ["--bench", "reader", "--bench", "reader-allocations"]
    request = ["cargo", "bench", *locked, "-j", str(args.jobs), "-p", "gecode-iris", *benches]
    # One compiler for both versions, whatever toolchain the saved tree names.
    toolchain = command(["rustup", "show", "active-toolchain"]).split()[0]
    environment = {"RUSTUP_TOOLCHAIN": toolchain}
    request += ["--no-run", "--message-format=json"]
    output = command(request, cwd=tree / "rust", env=environment)
    # Copies, as a later build of the workspace replaces the executables.
    directory = out / ("rust-1.0" if tree == REPO else "rust-0.1")
    directory.mkdir(exist_ok=True)
    for line in output.splitlines():
        item = json.loads(line)
        if item.get("executable") and item["target"]["name"].startswith("reader"):
            shutil.copy2(item["executable"], directory / item["target"]["name"])
    timed, counted = str(directory / "reader"), str(directory / "reader-allocations")
    return {
        "time": [timed],
        "count": [counted],
        "tools": command(["rustc", "-V"], env=environment),
        "files": [timed, counted],
    }


def build_cpp(tree: Path, out: Path, args: argparse.Namespace) -> dict[str, object]:
    version = "1.0" if tree == REPO else "0.1"
    build = out / f"cpp-{version}"
    cmake = shlex.split(args.cmake)
    command(
        [*cmake, "-S", str(REPO / "cpp/bench"), "-B", str(build), "-DCMAKE_BUILD_TYPE=Release"]
        + [f"-DIRIS_SOURCE_DIR={tree / 'cpp'}", f"-DIRIS_BENCH_LANGUAGE={version}"]
    )
    command([*cmake, "--build", str(build), "-j", str(args.jobs), "--config", "Release"])
    timed, counted = str(build / "iris-bench-reader"), str(build / "iris-bench-allocations")
    compiler = next(
        line.partition("=")[2]
        for line in (build / "CMakeCache.txt").read_text().splitlines()
        if line.startswith("CMAKE_CXX_COMPILER:")
    )
    return {
        "time": [timed],
        "count": [counted],
        "tools": command([compiler, "--version"]).splitlines()[0],
        "files": [timed, counted],
    }


def build_java(tree: Path, out: Path, args: argparse.Namespace) -> dict[str, object]:
    command(["./gradlew", "--quiet", ":iris-bench:installDist"], cwd=tree / "java")
    lib = tree / "java/iris-bench/build/install/iris-bench/lib"
    java = str(Path(os.environ["JAVA_HOME"]) / "bin/java") if "JAVA_HOME" in os.environ else "java"
    # A fixed heap and one collector thread make memory and CPU time repeatable.
    options = ["-Xms1g", "-Xmx1g", "-XX:+UseSerialGC"]
    program = [java, *options, "-cp", f"{lib}/*", "dev.gecode.iris.bench.ReaderPhases"]
    version = subprocess.run([java, "-version"], capture_output=True, text=True, check=True)
    return {
        "time": program,
        "count": program,
        "tools": version.stderr.splitlines()[0],
        "files": sorted(str(path) for path in lib.glob("*.jar")),
    }


def build_python(tree: Path, out: Path, args: argparse.Namespace) -> dict[str, object]:
    environment = out / "python"
    python = str(environment / "bin/python")
    wheels = out / "wheels"
    shutil.rmtree(wheels, ignore_errors=True)
    if not environment.exists():
        command(["uv", "venv", "--quiet", "--python", "3.15", str(environment)])
    command(
        ["uvx", "maturin@1.16.0", "build", "--release", "--interpreter", python]
        + ["--out", str(wheels)],
        cwd=tree / "python",
        env={"CARGO_BUILD_JOBS": str(args.jobs)},
    )
    wheel = next(wheels.glob("*.whl"))
    command(
        ["uv", "pip", "install", "--quiet", "--reinstall", "--python", python]
        + [str(wheel), "numpy==2.6.0"]
    )
    program = [python, "-I", str(tree / "python/bench/reader.py")]
    return {
        "time": program,
        "count": program,
        "tools": command([python, "-VV"]),
        "files": [str(wheel), program[-1]],
    }


def build_typescript(tree: Path, out: Path, args: argparse.Namespace) -> dict[str, object]:
    directory = tree / "typescript"
    if not (directory / "node_modules").exists():
        command(["npm", "ci", "--no-audit", "--no-fund"], cwd=directory)
    command(["npm", "run", "build"], cwd=directory, env={"CARGO_BUILD_JOBS": str(args.jobs)})
    script = str(directory / "bench/reader.ts")
    program = [shutil.which("node") or "node", "--expose-gc", script]
    return {
        "time": program,
        "count": program,
        "tools": command(["node", "--version"]),
        "files": [script, *sorted(str(path) for path in (directory / "dist").rglob("*.wasm"))],
    }


# Workloads. Every expected result is made from the numbers, not by a reader.


def integers(count: int, seed: int) -> list[list[int]]:
    """Clauses of fixed-seed random 3-SAT over 100000 variables."""
    rng = random.Random(seed)
    return [
        [v if rng.getrandbits(1) else -v for v in rng.sample(range(1, 100_001), 3)]
        for _ in range(count)
    ]


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def total(value: object) -> int:
    """The checksum of a result: the sum of its integers and of its bytes of text."""
    if isinstance(value, int):
        return value
    if isinstance(value, str):
        return sum(value.encode())
    if isinstance(value, dict):
        return sum(map(total, value.values()))
    assert isinstance(value, list)
    return sum(map(total, value))


def generate(directory: Path, workload: str, size: int, versions: set[str]) -> dict[str, object]:
    """Write the inputs of a workload and return what the readers must find."""
    directory.mkdir(parents=True, exist_ok=True)
    specs = {version: directory / f"spec-{version}.iris" for version in versions}
    kind = "catalog" if workload == "rejected" else workload
    if workload == "claimed":
        return generate_claimed(directory, versions)
    for version, path in specs.items():
        if workload == "dimacs":
            path.write_bytes(dimacs_spec(version))
        else:
            path.write_text(SPECS[f"{kind}-{version}"])
    expected: dict[str, dict[str, object]] = {}
    if workload == "dimacs":
        # About 1 KiB of clauses for each unit of size, so 8 MiB at 8192.
        clauses = integers(size * 48, 73013)
        lines = ["c Iris benchmark", f"p cnf 100000 {len(clauses)}"]
        lines += [" ".join(map(str, clause)) + " 0" for clause in clauses]
        early = sum(len(line) + 1 for line in lines[:2])
        values = {"vars": 100_000, "n": len(clauses), "clauses": clauses}
        array = {"array": {"array": "int"}}
        expected["dimacs"] = {
            "1.0": document([["vars", "int"], ["n", "int"], ["clauses", array]], values),
            "0.1": entries(("vars", 0, 100_000), ("clauses", 0, size * 48), ("clause", 2, clauses)),
            "sum": 100_000 + total(clauses),
        }
    elif workload == "jobs":
        # Four times as many jobs as the size, of 0 to 15 steps each.
        count = size * 4
        steps = [
            [{"machine": j, "duration": (i * 17 + j * 7) % 100 + 1} for j in range(i % 16)]
            for i in range(count)
        ]
        lines = [str(count)]
        for row in steps:
            pairs = (f" {step['machine']} {step['duration']}" for step in row)
            lines.append(str(len(row)) + "".join(pairs))
        early = len(lines[0]) + len(lines[1]) + 4
        jobs = [{"count": len(row), "steps": row} for row in steps]
        step = {"record": [["machine", "int"], ["duration", "int"]]}
        job = {"record": [["count", "int"], ["steps", {"array": step}]]}
        machines = [[step["machine"] for step in row] for row in steps]
        durations = [[step["duration"] for step in row] for row in steps]
        counts = [len(row) for row in steps]
        expected["jobs"] = {
            "1.0": document([["n", "int"], ["jobs", {"array": job}]], {"n": count, "jobs": jobs}),
            "0.1": entries(
                ("n", 0, count),
                ("count", 1, counts),
                ("machine", 2, machines),
                ("duration", 2, durations),
            ),
            "sum": total(jobs),
        }
    else:
        names = [f"n{i:08d}" for i in range(size)]
        rejected = workload == "rejected"
        rows = [[0 if rejected else (i + j) % 100 + 1 for j in range(16)] for i in range(size)]
        lines = []
        for name, row in zip(names, rows, strict=True):
            lines += [f"instance {name}", " ".join(map(str, row))]
        early = len(lines[0]) + 1
        records = [{"name": n, "values": v} for n, v in zip(names, rows, strict=True)]
        schema = {"record": [["name", "string"], ["values", {"array": "int"}]]}
        expected["catalog"] = {
            "0.1": entries(("instances", 0, size), ("name", 1, names, "string")),
            "sum": total(names),
        }
        if not rejected:
            listed = [
                {"index": i, "key": {"type": "string", "value": name}, "rejection": None}
                for i, name in enumerate(names)
            ]
            expected["catalog"]["1.0"] = {"iris": "1.0", "catalog": listed}
            expected["select"] = {"sum": total(records[-1])}
            expected["read_all"] = {
                "1.0": {"iris": "1.0", "schema": {"array": schema}, "data": records},
                "sum": total(records),
            }
    raw = ("\n".join(lines) + "\n").encode()
    (directory / "input.txt").write_bytes(raw)
    late = raw.rfind(b" ") + 1
    errors = {}
    for position, offset in (("early", early), ("late", late)):
        # Spoil one integer token without changing the length of the input.
        assert raw[offset : offset + 1].isdigit() or raw[offset : offset + 1] == b"-"
        (directory / f"{position}.txt").write_bytes(raw[:offset] + b"X" + raw[offset + 1 :])
        errors[position] = {
            "line": raw.count(b"\n", 0, offset) + 1,
            "column": offset - raw.rfind(b"\n", 0, offset),
        }
    return {"bytes": len(raw), "expected": expected, "errors": errors}


def generate_claimed(directory: Path, versions: set[str]) -> dict[str, object]:
    """Inputs that claim ten billion values of each kind, and end at once."""
    for version in versions:
        (directory / f"dimacs-{version}.iris").write_bytes(dimacs_spec(version))
        (directory / f"jobs-{version}.iris").write_text(SPECS[f"jobs-{version}"])
    (directory / "dimacs.txt").write_text("p cnf 3 10000000000\n1 2 0\n")
    (directory / "jobs.txt").write_text("10000000000\n1 0 5\n")
    return {"bytes": 0, "expected": {}, "errors": {}}


@functools.cache
def dimacs_spec(version: str) -> bytes:
    """The DIMACS CNF reader spec of the format library, live or saved."""
    path = "formats/dimacs-cnf/dimacs-cnf.iris"
    if version == "1.0":
        return (REPO / path).read_bytes()
    return subprocess.check_output(["git", "show", f"{SAVED}:{path}"], cwd=REPO)


def document(fields: list[list[object]], data: Mapping[str, object]) -> dict[str, object]:
    return {"iris": "1.0", "schema": {"record": fields}, "data": data}


def entries(*values: tuple) -> dict[str, object]:
    kinds = ("name", "depth", "value", "type")
    rows = [dict(zip(kinds, (*value, "int")[:4], strict=True)) for value in values]
    return {"iris": "0.1", "entries": rows}


# Measurements.


class Cell:
    """One phase of one operation on one input, for one program."""

    def __init__(self, program: str, workload: str, size: int, operation: str, phase: str) -> None:
        self.program = program
        self.workload = workload
        self.size = size
        self.operation = operation
        self.phase = phase

    def path(self) -> str:
        return f"{self.program}/{self.workload}-{self.size}-{self.operation}-{self.phase}"

    def measured(self) -> bool:
        """The JSON of the saved C++ library comes from its test driver."""
        return not (self.program == "cpp-0.1" and self.phase == "json")

    def arguments(self, inputs: Path, mode: str) -> list[str]:
        directory = inputs / f"{self.workload}-{self.size}"
        version = self.program.rpartition("-")[2]
        if self.workload == "claimed":
            files = [f"{self.operation}-{version}.iris", f"{self.operation}.txt"]
        else:
            name = self.phase if self.phase in ("early", "late") else "input"
            files = [f"spec-{version}.iris", f"{name}.txt"]
        phase = "error" if self.phase in ("early", "late") else self.phase
        last = f"select:{self.size - 1}"
        operation = last if self.operation == "select" else self.operation
        return [*(str(directory / name) for name in files), operation, phase, mode]


def cells(programs: list[str], sizes: list[int]) -> Iterator[Cell]:
    """Every cell, with the programs of one phase next to each other."""
    for workload, operations in OPERATIONS.items():
        for size in sizes if workload != "claimed" else sizes[:1]:
            for operation, phases in operations.items():
                for phase in phases:
                    for program in programs:
                        # Iris 0.1 has no read_all, its catalog drops rejections, and
                        # its handles lead to the spans that `column` reads.
                        if program.endswith("-0.1") and (
                            operation == "read_all" or workload == "rejected" or phase == "handles"
                        ):
                            continue
                        yield Cell(program, workload, size, operation, phase)


def run_programs(args: argparse.Namespace) -> None:
    programs = json.loads(args.programs_file.read_text())
    names = args.programs or [name for name in PROGRAMS if name in programs]
    out = (args.results / args.name).resolve()
    out.mkdir(parents=True, exist_ok=True)
    hashes = {
        name: {Path(path).name: digest(Path(path).read_bytes()) for path in programs[name]["files"]}
        for name in names
    }
    configuration = {
        "sizes": args.sizes,
        "samples": args.samples,
        "rounds": args.rounds,
        "script": digest(Path(__file__).read_bytes()),
        "programs": {
            name: {key: programs[name][key] for key in ("revision", "tools")}
            | {"files": hashes[name]}
            for name in names
        },
    }
    path = out / "configuration.json"
    if path.exists():
        saved = json.loads(path.read_text())
        if {key: saved[key] for key in configuration} != configuration:
            raise SystemExit(f"{out} was made with another configuration; choose a new name")
    else:
        path.write_text(json.dumps({**configuration, "machine": machine()}, indent=2) + "\n")
    inputs = out / "inputs"
    versions = {name.rpartition("-")[2] for name in names}
    work = {}
    for workload in OPERATIONS:
        for size in args.sizes if workload != "claimed" else args.sizes[:1]:
            work[workload, size] = generate(inputs / f"{workload}-{size}", workload, size, versions)
    (out / "inputs.json").write_text(json.dumps(describe_inputs(inputs, work), indent=2) + "\n")
    check(programs, names, args, inputs, work, out)
    todo = [cell for cell in cells(names, args.sizes) if cell.measured()]
    for number in range(args.rounds):
        # Alternate the direction, so that no program always runs first.
        for cell in todo if number % 2 == 0 else reversed(todo):
            target = out / "cells" / f"{cell.path()}-{number}.json"
            if target.exists():
                continue
            result = measure(programs[cell.program], cell, inputs, args.samples, number)
            target.parent.mkdir(parents=True, exist_ok=True)
            # A name appears only when its measurement is complete.
            partial = target.with_suffix(".partial")
            partial.write_text(json.dumps(result) + "\n")
            partial.rename(target)
        print(f"round {number + 1} of {args.rounds} is complete", file=sys.stderr)
    print(out)


def describe_inputs(inputs: Path, work: dict) -> dict[str, object]:
    return {
        f"{workload}-{size}": {
            "bytes": made["bytes"],
            "files": {
                path.name: digest(path.read_bytes())
                for path in sorted((inputs / f"{workload}-{size}").iterdir())
            },
        }
        for (workload, size), made in work.items()
    }


def machine() -> dict[str, object]:
    if sys.platform == "darwin":
        names = ["hw.model", "machdep.cpu.brand_string", "hw.memsize", "hw.ncpu"]
        hardware = " ".join(command(["sysctl", "-n", *names]).splitlines())
    else:
        cpu = [
            line.partition(":")[2].strip()
            for line in Path("/proc/cpuinfo").read_text().splitlines()
            if line.startswith("model name")
        ]
        hardware = f"{len(cpu)} x {cpu[0]}" if cpu else platform.machine()
    return {
        "started": datetime.now(UTC).isoformat(timespec="seconds"),
        "hardware": hardware,
        "system": platform.platform(),
        "load_average": os.getloadavg(),
    }


def check(
    programs: dict, names: list[str], args: argparse.Namespace, inputs: Path, work: dict, out: Path
) -> None:
    """Require the expected result of every program before any measurement."""
    marker = out / "checked.json"
    if marker.exists():
        return
    # Documents on which all programs of one language version must agree: dzn
    # byte for byte, and JSON as a value.
    documents: dict[tuple, dict[str, str]] = {}
    for cell in cells(names, args.sizes):
        if cell.phase in ("prepare", "read"):
            continue
        made = work[cell.workload, cell.size]
        request = [*programs[cell.program]["time"], *cell.arguments(inputs, "print")]
        printed = subprocess.run(request, capture_output=True, check=False)
        if printed.returncode:
            raise SystemExit(f"{shlex.join(request)} failed:\n{printed.stderr.decode()}")
        text = printed.stdout
        version = cell.program.rpartition("-")[2]
        expected = made["expected"].get(cell.operation, {})
        if cell.phase in ("column", "handles"):
            agree(cell, int(text), expected["sum"])
        elif cell.phase == "json" and version in expected:
            agree(cell, json.loads(text), expected[version])
        elif cell.phase in ("early", "late") and cell.workload != "claimed":
            found = json.loads(text)
            place = found["input_span" if version == "1.0" else "input_location"]
            agree(cell, {k: place[k] for k in ("line", "column")}, made["errors"][cell.phase])
            code = "E-INPUT-TOKEN" if version == "1.0" else "E-EXPECTED-VALUE"
            agree(cell, found["code"], code)
        elif cell.phase == "json":
            found = json.loads(text)
            rejections = [row["rejection"] for row in found["catalog"]]
            lines = [error["input_span"]["line"] for error in rejections]
            agree(cell, lines, list(range(1, 2 * cell.size, 2)))
            agree(cell, {error["code"] for error in rejections}, {"E-CHECK-FAILED"})
        if cell.phase in ("json", "dzn"):
            if cell.phase == "json":
                text = json.dumps(json.loads(text), sort_keys=True).encode()
            key = (cell.workload, cell.size, cell.operation, cell.phase, version)
            documents.setdefault(key, {})[cell.program] = digest(text)
    for key, texts in documents.items():
        if len(set(texts.values())) != 1:
            raise SystemExit(f"the programs disagree on {key}: {texts}")
    marker.write_text(json.dumps({"documents": len(documents)}) + "\n")
    print(f"checked {len(documents)} documents and the column sums", file=sys.stderr)


def agree(cell: Cell, found: object, expected: object) -> None:
    if found != expected:
        shown = f"{str(found)[:300]}\ninstead of\n{str(expected)[:300]}"
        raise SystemExit(f"{cell.path()} gave\n{shown}")


def measure(
    program: dict, cell: Cell, inputs: Path, samples: int, number: int
) -> dict[str, object]:
    """Measure a cell in processes of its own: its time, memory and allocations."""
    result: dict[str, object] = {}
    # Allocations repeat exactly, so one round counts them.
    if number == 0:
        counted = child([*program["count"], *cell.arguments(inputs, "count")])[0]
        result["allocations"] = counted["allocations"]
    if cell.workload != "claimed":
        timed = child([*program["time"], *cell.arguments(inputs, str(samples))])[0]
        result |= {key: timed[key] for key in ("iterations", "wall_ns", "cpu_ns")}
        once, usage = child([*program["time"], *cell.arguments(inputs, "once")])
        idle = Cell(cell.program, cell.workload, cell.size, cell.operation, "idle")
        result["peak_rss_bytes"] = usage
        result["idle_rss_bytes"] = child([*program["time"], *idle.arguments(inputs, "once")])[1]
    result["load_average"] = os.getloadavg()[0]
    result["finished"] = round(time.time())
    return result


def child(request: list[str]) -> tuple[dict, int]:
    """Run a program and return its line of JSON and its peak resident memory."""
    process = subprocess.Popen(request, stdout=subprocess.PIPE)
    assert process.stdout
    text = process.stdout.read()
    _, status, usage = os.wait4(process.pid, 0)
    process.returncode = os.waitstatus_to_exitcode(status)
    if process.returncode:
        raise SystemExit(f"{shlex.join(request)} failed with status {process.returncode}")
    return json.loads(text), usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024)


# Analysis.


def load_run(path: Path) -> dict:
    if path.is_file():
        return json.loads(path.read_text())
    configuration = json.loads((path / "configuration.json").read_text())
    inputs = json.loads((path / "inputs.json").read_text())
    results = []
    for cell in cells(list(configuration["programs"]), configuration["sizes"]):
        if not cell.measured():
            continue
        rounds = [
            json.loads(file.read_text())
            for number in range(configuration["rounds"])
            if (file := path / "cells" / f"{cell.path()}-{number}.json").exists()
        ]
        if len(rounds) != configuration["rounds"]:
            raise SystemExit(f"{cell.path()} has {len(rounds)} rounds; finish the run first")
        row: dict[str, object] = dict(vars(cell)) | {"allocations": rounds[0]["allocations"]}
        if cell.workload != "claimed":
            row["iterations"] = [r["iterations"] for r in rounds]
            for key in ("wall_ns", "cpu_ns"):
                row[key] = [[round(sample) for sample in r[key]] for r in rounds]
            for key in ("peak_rss_bytes", "idle_rss_bytes"):
                row[key] = [r[key] for r in rounds]
        results.append(row)
    return {"configuration": configuration, "inputs": inputs, "results": results}


def samples(row: dict, key: str) -> list[float]:
    return [sample for group in row[key] for sample in group]


def analyze_run(path: Path, target: Path | None) -> None:
    run = load_run(path)
    if target:
        rows = ",\n".join("  " + json.dumps(row) for row in run["results"])
        head = json.dumps({k: run[k] for k in ("configuration", "inputs")}, indent=1)
        target.write_text(f'{head[:-2]},\n "results": [\n{rows}\n ]\n}}\n')
    where = run["configuration"]["machine"]
    print(f"{where['hardware']}, {where['system']}, {where['started']}\n")
    print("Time is the least of all samples, with the median in parentheses.\n")
    header = ["workload", "operation", "phase", "size", "program", "CPU ms", "wall ms", "MB/s"]
    header += ["allocations", "allocated", "peak heap", "kept heap", "RSS over idle"]
    print("| " + " | ".join(header) + " |")
    print("|---|---|---|" + "---:|---|" + "---:|" * (len(header) - 5))
    for row in run["results"]:
        columns = [row["workload"], row["operation"], row["phase"], str(row["size"])]
        columns.append(row["program"])
        size = run["inputs"][f"{row['workload']}-{row['size']}"]["bytes"]
        if row["workload"] == "claimed":
            columns += ["", "", ""]
        else:
            for key in ("cpu_ns", "wall_ns"):
                values = samples(row, key)
                shown = [f"{value / 1e6:.4g}" for value in (min(values), statistics.median(values))]
                columns.append(f"{shown[0]} ({shown[1]})")
            speed = size * 1e3 / min(samples(row, "wall_ns"))
            columns.append(f"{speed:.3g}" if row["phase"] in ("read", "late", "json") else "")
        counts = row["allocations"]
        columns.append(shown_count(counts.get("count")))
        columns += [shown_bytes(counts.get(f"{k}bytes")) for k in ("", "peak_", "retained_")]
        if row["workload"] == "claimed":
            columns.append("")
        else:
            columns.append(shown_bytes(min(row["peak_rss_bytes"]) - min(row["idle_rss_bytes"])))
        print("| " + " | ".join(columns) + " |")


def shown_count(count: int | None) -> str:
    return "" if count is None else f"{count:,}"


def shown_bytes(count: int | None) -> str:
    if count is None:
        return ""
    if abs(count) < 10_000:
        return f"{count} B"
    return f"{count / 1e3:.4g} kB" if abs(count) < 10_000_000 else f"{count / 1e6:.4g} MB"


if __name__ == "__main__":
    main()
