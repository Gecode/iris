#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Generate and validate doubling 0.1 workloads, then measure reader phases."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import re
import statistics
import subprocess
import sys
from datetime import UTC, datetime
from itertools import pairwise
from pathlib import Path
from typing import NotRequired, TypedDict

REPO = Path(__file__).resolve().parents[2]
READER_REVISION = "422002f2d155b6e836a9396e9243ff75a084a1b4"
JOBS = """n:0..
repeat n as jobs {
  each job
  count:0..
  repeat count as steps { machine:0..<16 duration:0.. }
}
check distinct(job.machine) "machine used twice"
"""
CATALOG = """instances {
  line "instance {name:word}"
  values[16]:0..
  check sum(values)>0 "empty total"
}
"""


class Measurement(TypedDict):
    phase: str
    samples_ns: list[int]
    median_ns: float
    peak_rss_bytes: int
    bytes_per_second: NotRequired[float]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out_dir", type=Path)
    parser.add_argument("--sizes", nargs="+", type=int, default=[1024, 2048, 4096, 8192])
    parser.add_argument("--samples", type=int, default=5)
    parser.add_argument("--binary", type=Path, help="reuse an already built baseline benchmark")
    parser.add_argument("--cpp-driver", type=Path, help="optional independent 0.1 data check")
    args = parser.parse_args()
    if args.samples < 1 or any(size < 2 for size in args.sizes):
        parser.error("samples must be positive and sizes must be at least two")
    if any(b != 2 * a for a, b in pairwise(args.sizes)):
        parser.error("successive sizes must double")
    out = args.out_dir.resolve()
    out.mkdir(parents=True, exist_ok=True)
    binary = args.binary.resolve() if args.binary else build()
    conditions = environment(binary, args.cpp_driver)
    rows = []
    for size in args.sizes:
        for workload in ("dimacs", "jobs", "catalog"):
            directory = out / f"{workload}-{size}"
            rows.append(benchmark(directory, workload, size, binary, args.samples, args.cpp_driver))
            print(f"validated and measured {workload}-{size}", file=sys.stderr)
    result = {
        "environment": conditions,
        "options": {"sizes": args.sizes, "samples": args.samples, "warmups": 1},
        "results": rows,
    }
    (out / "results.json").write_text(json.dumps(result, indent=2) + "\n")


def benchmark(
    directory: Path,
    workload: str,
    size: int,
    binary: Path,
    samples: int,
    cpp_driver: Path | None,
) -> dict[str, object]:
    """Check the known result before measuring each phase in its own process."""
    directory.mkdir(exist_ok=True)
    counts = generate(directory, workload, size)
    operation = "catalog" if workload == "catalog" else "read"
    base = [str(binary), str(directory / "spec.iris")]
    input_path = directory / "input.txt"
    validate = [*base, str(input_path), operation, "validate"]
    validation = json.loads(command([*validate, str(directory / "expected.json")]))
    expected = json.loads((directory / "expected.json").read_bytes())
    assert validation["checksum"] == sum(leaf_sum(e["value"]) for e in expected["entries"])
    if cpp_driver:
        actual = json.loads(
            command(
                [
                    str(cpp_driver.resolve()),
                    operation,
                    str(directory / "spec.iris"),
                    str(input_path),
                ]
            )
        )
        assert actual == expected
    phases = ["prepare", "cold", "read", "traverse", "render"]
    if workload == "jobs":
        phases.append("duration")
    measurements: dict[str, Measurement] = {}
    for phase in phases:
        request = [*base, str(input_path), operation, phase, str(samples)]
        measurements[phase] = measure(request, directory / f"{phase}.time")
    for position in ("early", "late"):
        bad_input = directory / f"{position}.txt"
        request = [*base, str(bad_input), operation]
        command([*request, "validate", str(directory / f"{position}.json")])
        measurements[f"failure_{position}"] = measure(
            [*request, "failure", str(samples)],
            directory / f"{position}.time",
        )
    byte_count = input_path.stat().st_size
    measurements["read"]["bytes_per_second"] = byte_count * 1e9 / measurements["read"]["median_ns"]
    return {
        "workload": workload,
        "size": size,
        "input_bytes": byte_count,
        "counts": counts,
        "validation": validation,
        "files": {
            p.name: digest(p)
            for p in sorted(directory.iterdir())
            if p.suffix in (".iris", ".txt", ".json")
        },
        "measurements": measurements,
    }


def command(args: list[str]) -> str:
    return subprocess.check_output(args, cwd=REPO, text=True).strip()


def build() -> Path:
    artifacts = command(
        [
            "cargo",
            "bench",
            "--manifest-path",
            "rust/Cargo.toml",
            "--locked",
            "-p",
            "gecode-iris-core",
            "--bench",
            "baseline",
            "--no-run",
            "--message-format=json",
        ]
    )
    executables = [
        item["executable"]
        for line in artifacts.splitlines()
        if (item := json.loads(line)).get("executable")
    ]
    assert len(executables) == 1, executables
    return Path(executables[0])


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def entry(name: str, depth: int, value: object, kind: str = "int") -> dict[str, object]:
    return {"name": name, "type": kind, "depth": depth, "value": value}


def leaf_sum(value: int | str | list) -> int:
    if isinstance(value, int):
        return value
    if isinstance(value, str):
        return sum(value.encode("utf-8"))
    return sum(leaf_sum(child) for child in value)


def generate(directory: Path, workload: str, size: int) -> dict[str, int]:
    """Write inputs and independently constructed expected data, outside timing."""
    path = directory / "input.txt"
    if workload == "dimacs":
        command(
            [
                sys.executable,
                "-I",
                str(REPO / "rust/benches/generate-dimacs.py"),
                str(path),
                "--bytes",
                str(size * 1024),
                "--variables",
                "100000",
                "--seed",
                "73013",
            ]
        )
        lines = path.read_text().splitlines()
        _, _, variables, clauses = lines[1].split()
        rows = [list(map(int, line.split())) for line in lines[2:]]
        assert len(rows) == int(clauses) and all(len(row) == 4 and row[-1] == 0 for row in rows)
        expected = [
            entry("vars", 0, int(variables)),
            entry("clauses", 0, int(clauses)),
            entry("clause", 2, [row[:-1] for row in rows]),
        ]
        source = (REPO / "formats/dimacs-cnf/dimacs-cnf.iris").read_text()
        early_offset = sum(len(line) + 1 for line in lines[:2])
        units = {"clauses": int(clauses), "literals": 3 * int(clauses), "variables": int(variables)}
    elif workload == "jobs":
        counts = [i % 16 for i in range(size)]
        machines = [list(range(count)) for count in counts]
        durations = [
            [(i * 17 + j * 7) % 100 + 1 for j in range(count)] for i, count in enumerate(counts)
        ]
        lines = [str(size)] + [
            " ".join(
                [
                    str(count),
                    *[str(v) for pair in zip(machine_row, duration_row, strict=True) for v in pair],
                ]
            )
            for count, machine_row, duration_row in zip(counts, machines, durations, strict=True)
        ]
        path.write_text("\n".join(lines) + "\n")
        expected = [
            entry("n", 0, size),
            entry("count", 1, counts),
            entry("machine", 2, machines),
            entry("duration", 2, durations),
        ]
        source = JOBS
        early_offset = len(lines[0]) + len(lines[1]) + 4
        units = {"jobs": size, "steps": sum(counts)}
    else:
        lines = []
        names = [f"n{i:08d}" for i in range(size)]
        for i, name in enumerate(names):
            lines += [
                f"instance {name}",
                " ".join(str((i + j) % 100 + 1) for j in range(16)),
            ]
        path.write_text("\n".join(lines) + "\n")
        expected = [entry("instances", 0, size), entry("name", 1, names, "string")]
        source = CATALOG
        early_offset = len(lines[0]) + 1
        units = {"instances": size, "payload_integers": 16 * size}
    (directory / "spec.iris").write_text(source)
    (directory / "expected.json").write_text(json.dumps({"iris": "0.1", "entries": expected}))
    raw = path.read_bytes()
    # Replace one byte of an integer token; preserve file length and UTF-8 work.
    # The final token is a sentinel in DIMACS, a duration in jobs, a value in catalogs.
    late_offset = raw.rfind(b" ") + 1
    for position, offset in (("early", early_offset), ("late", late_offset)):
        assert raw[offset : offset + 1].isdigit() or raw[offset : offset + 1] == b"-"
        (directory / f"{position}.txt").write_bytes(raw[:offset] + b"X" + raw[offset + 1 :])
        prefix = raw[:offset]
        failure = {
            "code": "E-EXPECTED-VALUE",
            "input_location": {
                "origin": "input",
                "line": prefix.count(b"\n") + 1,
                "column": offset - prefix.rfind(b"\n"),
            },
        }
        (directory / f"{position}.json").write_text(json.dumps(failure))
    return units


def measure(request: list[str], report: Path) -> Measurement:
    """RSS is the whole child process high-water mark, not a phase allocation count."""
    if sys.platform == "darwin":
        timed = ["/usr/bin/time", "-l", "-o", str(report), *request]
    elif sys.platform.startswith("linux"):
        timed = ["/usr/bin/time", "-v", "-o", str(report), *request]
    else:
        raise SystemExit("RSS measurement supports macOS and GNU time on Linux")
    result: Measurement = json.loads(command(timed))
    if sys.platform == "darwin":
        match = re.search(r"(\d+)\s+maximum resident set size", report.read_text())
        multiplier = 1
    else:
        match = re.search(r"Maximum resident set size \(kbytes\): (\d+)", report.read_text())
        multiplier = 1024
    assert match, f"missing RSS in {report}"
    result["peak_rss_bytes"] = int(match[1]) * multiplier
    result["median_ns"] = statistics.median(result["samples_ns"])
    return result


def environment(binary: Path, cpp_driver: Path | None) -> dict[str, object]:
    reader_diff = command(
        [
            "git",
            "diff",
            "HEAD",
            "--",
            "rust/iris-core/src",
            "rust/iris-syntax/src",
            "rust/iris-sema/src",
        ]
    )
    assert not reader_diff, "the baseline requires an unmodified reader"
    revision = command(["git", "rev-parse", "HEAD"])
    assert revision == READER_REVISION, "use the documented 0.1 source revision"
    machine = platform.machine()
    if sys.platform == "darwin":
        machine += " " + command(
            [
                "sysctl",
                "-n",
                "hw.model",
                "machdep.cpu.brand_string",
                "hw.memsize",
                "hw.ncpu",
            ]
        )
    return {
        "started_utc": datetime.now(UTC).isoformat(),
        "reader_revision": revision,
        "machine": machine,
        "system": platform.platform(),
        "rustc": command(["rustc", "-Vv"]),
        "cargo": command(["cargo", "-V"]),
        "python": platform.python_version(),
        "profile": "bench (release defaults)",
        "rustflags": os.environ.get("RUSTFLAGS", ""),
        "encoded_rustflags": os.environ.get("CARGO_ENCODED_RUSTFLAGS", ""),
        "cargo_lock_sha256": digest(REPO / "rust/Cargo.lock"),
        "binary_sha256": digest(binary),
        "harness_sha256": digest(Path(__file__).with_suffix(".rs")),
        "runner_sha256": digest(Path(__file__)),
        "generator_sha256": digest(REPO / "rust/benches/generate-dimacs.py"),
        "cpp_driver_sha256": digest(cpp_driver) if cpp_driver else None,
        "allocations": None,
        "allocation_limitation": "No allocator hook; RSS is not allocated or live heap bytes.",
        "load_average_at_start": os.getloadavg(),
    }


if __name__ == "__main__":
    main()
