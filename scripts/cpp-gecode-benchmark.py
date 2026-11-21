#!/usr/bin/env python3
"""Time reading with the C++ library against Gecode 6.5.0's gecode-instance.

Both programs load a reader spec once, then read each input file, print its
summary and destroy its data: cpp/bench/iris-summary on the C++ side and
gecode-instance -summary on Gecode's. The inputs are those of the Rust
benchmark (rust/README.md#performance): the fixed-seed 100 MB DIMACS file, and
every accepted case of the format library, each named REPEAT times on one
command line so that reading, and not process startup, dominates.

Before timing, the C++ conformance driver and the pinned Gecode adapter must
write the same canonical JSON for every input, and the two timed commands the
same summary. Hyperfine runs each pair with no shell (-N) and records the
wall-clock time and the peak resident set size of every run; the table gives
the medians of all samples. Each round runs Hyperfine once per input, and odd
rounds put Gecode first.

Run it as `python3 -I scripts/cpp-gecode-benchmark.py OUTDIR`. It needs cmake
3.28+ (IRIS_CMAKE names another), Ninja, a C++23 compiler, git and
Hyperfine 2 on PATH. It builds cpp/build/bench and the Gecode reference, and
writes the generated input, the Hyperfine exports and results.json to OUTDIR.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import shlex
import statistics
import subprocess
import sys
import time
from dataclasses import dataclass, field
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
CPP = REPO / "cpp"
BENCH_BUILD = CPP / "build" / "bench"
REFERENCE = REPO / "scripts" / "gecode-reference.sh"
ADAPTER_BUILD = REPO / "conformance" / "adapters" / "gecode" / "build.sh"

# The generated input of the Rust benchmark (rust/README.md#performance)
DIMACS_BYTES = 100_000_000
DIMACS_VARIABLES = 100_000
DIMACS_SEED = 73013

SIDES = ("cpp", "gecode")


@dataclass
class Input:
    """A benchmark input: a spec, an input file, its parameters, and how many
    times one run reads it"""

    name: str
    spec: Path
    file: Path
    params: dict[str, str] = field(default_factory=dict)
    repeat: int = 1


@dataclass
class Programs:
    summary: Path
    driver: Path
    gecode_tool: Path
    adapter: Path


def run(command: list[str], **kwargs) -> subprocess.CompletedProcess:
    return subprocess.run(command, check=True, **kwargs)


def output(command: list[str]) -> str:
    return run(command, capture_output=True, text=True).stdout.strip()


def reference_env() -> dict[str, str]:
    """The variables that gecode-reference.sh --print-env exports"""
    env = {}
    for line in output([str(REFERENCE), "--print-env"]).splitlines():
        name, _, value = line.removeprefix("export ").partition("=")
        env[name] = shlex.split(value)[0]
    return env


def build(cmake: str) -> Programs:
    """Build both sides in release mode and return the programs"""
    run([cmake, "--preset", "bench"], cwd=CPP, stdout=subprocess.DEVNULL)
    run([cmake, "--build", "--preset", "bench"], cwd=CPP, stdout=subprocess.DEVNULL)
    run([str(REFERENCE)], stdout=subprocess.DEVNULL)
    return Programs(
        summary=BENCH_BUILD / "iris-summary",
        driver=BENCH_BUILD / "iris-driver",
        gecode_tool=Path(reference_env()["GECODE_REFERENCE_INSTANCE_TOOL"]),
        adapter=Path(output([str(ADAPTER_BUILD)])),
    )


def dimacs_input(out_dir: Path) -> Input:
    """The Rust benchmark's generated DIMACS file, generated once per OUTDIR"""
    path = out_dir / "dimacs-100mb.cnf"
    if not path.exists():
        partial = path.with_suffix(".partial")
        generator = REPO / "rust" / "benches" / "generate-dimacs.py"
        run(
            [sys.executable, "-I", str(generator), str(partial)]
            + ["--bytes", str(DIMACS_BYTES), "--variables", str(DIMACS_VARIABLES)]
            + ["--seed", str(DIMACS_SEED)],
            stdout=sys.stderr,
        )
        partial.rename(path)
    return Input(
        name="dimacs-100mb",
        spec=REPO / "formats" / "dimacs-cnf" / "dimacs-cnf.iris",
        file=path,
    )


def format_inputs(repeat: int) -> list[Input]:
    """Every accepted case of the format library"""
    inputs = []
    for expected in sorted((REPO / "formats").glob("*/cases/*/expected.json")):
        case = expected.parent
        params_file = case / "params.json"
        params = json.loads(params_file.read_text()) if params_file.exists() else {}
        inputs.append(
            Input(
                name=f"{case.parent.parent.name}/{case.name}",
                spec=case / "spec.iris",
                file=case / "input.txt",
                params={name: str(value) for name, value in params.items()},
                repeat=repeat,
            )
        )
    return inputs


def timed_command(programs: Programs, item: Input, side: str) -> list[str]:
    """The command of `side` that reads `item` and prints its summary"""
    files = [str(item.file)] * item.repeat
    pairs = [f"{name}={value}" for name, value in item.params.items()]
    if side == "cpp":
        params = [arg for pair in pairs for arg in ("--param", pair)]
        return [str(programs.summary), *params, str(item.spec), *files]
    params = [arg for pair in pairs for arg in ("-param", pair)]
    tool = str(programs.gecode_tool)
    return [tool, "-spec", str(item.spec), *params, "-summary", *files]


def digest_of(command: list[str]) -> str:
    """Run `command` and return the SHA-256 of what it writes"""
    process = run(command, capture_output=True)
    return hashlib.sha256(process.stdout).hexdigest()


def validate(programs: Programs, item: Input) -> None:
    """Exit unless both sides read the same data and print the same summary"""
    params = ["--params", json.dumps(item.params)] if item.params else []
    request = ["read", str(item.spec), str(item.file), *params]
    if digest_of([str(programs.driver), *request]) != digest_of(
        [str(programs.adapter), *request]
    ):
        sys.exit(f"{item.name}: the canonical JSON of C++ and Gecode differ")
    summaries = {digest_of(timed_command(programs, item, side)) for side in SIDES}
    if len(summaries) != 1:
        sys.exit(f"{item.name}: the summaries of C++ and Gecode differ")


def wait_for_load(max_load: float, max_wait: float) -> None:
    """Wait at most `max_wait` seconds for a 1-minute load of `max_load`"""
    deadline = time.monotonic() + max_wait
    while (load := os.getloadavg()[0]) > max_load and time.monotonic() < deadline:
        print(f"load {load:.2f} > {max_load:.2f}; waiting", file=sys.stderr)
        time.sleep(30)
    if load > max_load:
        print(f"timing at load {load:.2f} after waiting", file=sys.stderr)


def hyperfine(commands: list[list[str]], export: Path, args) -> list[dict]:
    """Time `commands` and return Hyperfine's result for each"""
    run(
        ["hyperfine", "-N", "--warmup", str(args.warmup), "--runs", str(args.runs)]
        + ["--output", "null", "--style", "basic", "--metrics", "default"]
        + ["--export-json", str(export)]
        + [shlex.join(command) for command in commands],
        stdout=subprocess.DEVNULL,
    )
    return json.loads(export.read_text())["results"]


def samples(result: dict, metric: str) -> list[float]:
    measurements = result["measurements"]
    if any(m["exit_code"] != 0 for m in measurements):
        sys.exit(f"a run failed: {result['command'][:200]}")
    return [m[metric]["value"] for m in measurements]


def measure(programs: Programs, item: Input, out_dir: Path, args) -> dict:
    """Time `item` on both sides and return the medians and samples"""
    times: dict[str, list[float]] = {side: [] for side in SIDES}
    memory: dict[str, list[float]] = {side: [] for side in SIDES}
    loads = []
    for index in range(args.rounds):
        if args.max_load is not None:
            wait_for_load(args.max_load, args.max_wait)
        loads.append(os.getloadavg()[0])
        sides = SIDES if index % 2 == 0 else SIDES[::-1]
        commands = [timed_command(programs, item, side) for side in sides]
        export = out_dir / f"hyperfine-{item.name.replace('/', '-')}-{index}.json"
        for side, result in zip(sides, hyperfine(commands, export, args), strict=True):
            times[side] += samples(result, "time_wall_clock")
            memory[side] += samples(result, "memory_peak_resident")
    row: dict = {"input": item.name, "reads": item.repeat, "load": loads}
    for side in SIDES:
        row[f"{side}_time"] = statistics.median(times[side])
        row[f"{side}_memory"] = statistics.median(memory[side])
    row["samples"] = {"time": times, "memory": memory}
    return row


def environment() -> dict[str, str]:
    """The conditions to record beside the result"""
    cache = (BENCH_BUILD / "CMakeCache.txt").read_text().splitlines()
    compiler = next(line for line in cache if line.startswith("CMAKE_CXX_COMPILER:"))
    machine = platform.machine()
    if sys.platform == "darwin":
        machine = output(["sysctl", "-n", "hw.model", "machdep.cpu.brand_string"])
    git = ["git", "-C", str(REPO)]
    return {
        "commit": output([*git, "rev-parse", "HEAD"]),
        "local_changes": str(bool(output([*git, "status", "--porcelain"]))),
        "gecode": reference_env()["GECODE_REFERENCE_SHA"],
        "machine": " ".join(machine.splitlines()),
        "system": platform.platform(),
        "compiler": output([compiler.partition("=")[2], "--version"]).splitlines()[0],
        "hyperfine": output(["hyperfine", "--version"]),
        "python": platform.python_version(),
    }


def mib(value: float) -> str:
    return f"{value / 2**20:.1f} MiB"


def seconds(value: float) -> str:
    return f"{value * 1000:.1f} ms" if value < 1 else f"{value:.3f} s"


def print_table(rows: list[dict]) -> None:
    print(
        "| Input | Reads | C++ median | Gecode median | C++/Gecode "
        "| C++ peak RSS | Gecode peak RSS | C++/Gecode |"
    )
    print("|---|---:|---:|---:|---:|---:|---:|---:|")
    for row in rows:
        cells = [
            row["input"],
            str(row["reads"]),
            seconds(row["cpp_time"]),
            seconds(row["gecode_time"]),
            f"{row['cpp_time'] / row['gecode_time']:.3f}",
            mib(row["cpp_memory"]),
            mib(row["gecode_memory"]),
            f"{row['cpp_memory'] / row['gecode_memory']:.3f}",
        ]
        print("| " + " | ".join(cells) + " |")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out_dir", type=Path, help="directory for inputs and results")
    parser.add_argument(
        "--rounds", type=int, default=2, help="Hyperfine calls per input"
    )
    parser.add_argument("--runs", type=int, default=10, help="measured runs per round")
    parser.add_argument("--warmup", type=int, default=2, help="warm-ups per round")
    parser.add_argument(
        "--repeat", type=int, default=1000, help="reads of a format case per run"
    )
    parser.add_argument(
        "--only", choices=["dimacs", "formats"], help="time only these inputs"
    )
    parser.add_argument(
        "--max-load", type=float, help="wait before each round for this 1-minute load"
    )
    parser.add_argument(
        "--max-wait", type=float, default=1800, help="seconds to wait at most"
    )
    args = parser.parse_args()
    out_dir = args.out_dir.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)

    programs = build(os.environ.get("IRIS_CMAKE", "cmake"))
    inputs = []
    if args.only != "formats":
        inputs.append(dimacs_input(out_dir))
        digest = hashlib.sha256(inputs[0].file.read_bytes()).hexdigest()
        print(f"dimacs-100mb sha256 {digest}", file=sys.stderr)
    if args.only != "dimacs":
        inputs += format_inputs(args.repeat)
    for item in inputs:
        validate(programs, item)
    print(f"validated {len(inputs)} inputs", file=sys.stderr)

    rows = []
    for item in inputs:
        rows.append(measure(programs, item, out_dir, args))
        print(f"timed {item.name}", file=sys.stderr)
    result = {"environment": environment(), "results": rows}
    (out_dir / "results.json").write_text(json.dumps(result, indent=2) + "\n")
    print_table(rows)


if __name__ == "__main__":
    main()
