#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Verify a suite archive and compare every case with its original Git roots."""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import re
import shlex
import subprocess
import sys
import tarfile
import tempfile
import tomllib
from collections import Counter
from pathlib import Path, PurePosixPath

ROOT = Path(__file__).resolve().parent.parent
CORE = "conformance/cases/0.1"
STATUSES = ("PASS", "XFAIL", "UNREPRESENTABLE", "FAIL", "XPASS", "SKIP")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("driver", help="absolute driver command, with shell quoting")
    parser.add_argument("--runner", type=Path, default=ROOT / "rust/target/debug/iris-conformance")
    parser.add_argument("--driver-id")
    parser.add_argument("--skip", action="append", default=[])
    args = parser.parse_args()
    try:
        check(args.archive.resolve(), args.driver, args.runner.resolve(), args.driver_id, args.skip)
    except (ValueError, OSError, subprocess.CalledProcessError, tarfile.TarError) as error:
        print(f"check-conformance-dist: {error}", file=sys.stderr)
        return 1
    return 0


def check(archive: Path, driver: str, runner: Path, driver_id: str | None, skip: list[str]) -> None:
    checksum = Path(f"{archive}.sha256").read_text("ascii")
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    if checksum != f"{digest}  {archive.name}\n":
        raise ValueError("checksum mismatch (or wrong archive filename)")
    command = shlex.split(driver)
    if not command or not Path(command[0]).is_absolute():
        raise ValueError("DRIVER must start with an absolute executable path")
    with tempfile.TemporaryDirectory(prefix="iris-conformance-check-") as temporary:
        work = Path(temporary).resolve()
        if work.is_relative_to(ROOT):
            raise ValueError("archive must be extracted outside the checkout; set TMPDIR")
        suite = extract_archive(archive, work)
        manifest = tomllib.loads((suite / "suite.toml").read_text("utf-8"))
        commit = manifest.get("source_commit", "")
        version = manifest.get("version", "")
        if not isinstance(commit, str) or not re.fullmatch(r"[0-9a-f]{40}", commit):
            raise ValueError("manifest requires a full source commit")
        if (
            manifest.get("language") != "0.1"
            or not isinstance(version, str)
            or not re.fullmatch(r"0\.1\.(0|[1-9][0-9]*)", version)
        ):
            raise ValueError("manifest must name a frozen 0.1 suite")
        if suite.name != f"iris-conformance-{version}" or archive.name != f"{suite.name}.tar.gz":
            raise ValueError("archive name disagrees with suite version")
        source = work / "source"
        source.mkdir()
        git_archive = subprocess.run(
            ["git", "-C", str(ROOT), "archive", commit, CORE, "formats", "spec/schema", "LICENSE"],
            check=True,
            capture_output=True,
        ).stdout
        with tarfile.open(fileobj=io.BytesIO(git_archive)) as tar:
            tar.extractall(source, filter="data")
        for path in (source / CORE / "suite.toml", source / "formats/suite.toml"):
            declared = tomllib.loads(path.read_text("utf-8"))
            if declared.get("language") != "0.1" or declared.get("version") != version:
                raise ValueError(f"{path}: source manifest disagrees with archive")
        inventory = compare_files(source, suite)
        operations = Counter(operation for operation in inventory.values())
        expected = {
            "language": "0.1",
            "version": version,
            "source_commit": commit,
            "total": len(inventory),
            "operations": dict(operations),
        }
        if manifest != expected:
            raise ValueError(f"manifest counts or fields disagree with source: expected {expected}")
        options = ["--driver-id", driver_id] if driver_id else []
        for pattern in skip:
            options.extend(["--skip", pattern])
        original = run(runner, driver, source, [CORE, "formats"], options, "live")
        # Mapping is explicit: core paths lose their version prefix; format paths
        # lose their intermediate 'cases' directory. Never identify by basename.
        original = {archive_path(path): status for path, status in original.items()}
        archived = run(runner, driver, suite, ["cases"], options, "archive")
        if set(original) != set(inventory) or set(archived) != set(inventory):
            raise ValueError("runner case identities disagree with the complete source inventory")
        if original != archived:
            changed = [path for path in original if original[path] != archived[path]]
            raise ValueError(f"case classifications differ: {changed}")
        print(
            f"Verified {version} from {commit}: {len(inventory)} distinct case identities; "
            f"{dict(Counter(archived.values()))}"
        )


def extract_archive(archive: Path, work: Path) -> Path:
    with tarfile.open(archive, "r:gz") as tar:
        members = tar.getmembers()
        names = [member.name for member in members]
        if names != sorted(set(names)):
            raise ValueError("archive members must be unique and sorted")
        roots = set()
        for member in members:
            path = PurePosixPath(member.name)
            if path.is_absolute() or ".." in path.parts or not path.parts:
                raise ValueError(f"unsafe archive path: {member.name}")
            roots.add(path.parts[0])
            if not (member.isfile() or member.isdir()):
                raise ValueError(f"archive contains a link or special file: {member.name}")
            if (
                member.mode != (0o755 if member.isdir() else 0o644)
                or member.uid
                or member.gid
                or member.uname
                or member.gname
            ):
                raise ValueError(f"noncanonical ownership or mode: {member.name}")
        if len(roots) != 1:
            raise ValueError("archive must have one top-level directory")
        tar.extractall(work, filter="data")
    return work / roots.pop()


def archive_path(source: str) -> str:
    parts = PurePosixPath(source).parts
    if source.startswith(f"{CORE}/"):
        return "cases/" + source.removeprefix(f"{CORE}/")
    if len(parts) >= 4 and parts[0] == "formats" and parts[2] == "cases":
        return "/".join(("cases", "formats", parts[1], *parts[3:]))
    raise ValueError(f"unexpected source case path: {source}")


def discover(root: Path) -> list[Path]:
    if any((root / marker).exists() for marker in ("spec.iris", "spec.bin", "case.toml")):
        return [root]
    return [
        case
        for child in sorted(root.iterdir())
        if child.is_dir() and not child.is_symlink()
        for case in discover(child)
    ]


def compare_files(source: Path, suite: Path) -> dict[str, str]:
    expected = {}
    inventory = {}
    for root in (source / CORE, source / "formats"):
        for case in discover(root):
            key = archive_path(case.relative_to(source).as_posix())
            metadata = case / "case.toml"
            operation = (
                tomllib.loads(metadata.read_text("utf-8")).get("operation", "read")
                if metadata.exists()
                else "read"
            )
            inventory[key] = operation
        for path in root.rglob("*"):
            if path.is_file() or path.is_symlink():
                relative = path.relative_to(source).as_posix()
                if relative == f"{CORE}/suite.toml":
                    continue
                if relative.startswith("formats/") and "/cases/" not in relative:
                    continue
                expected[archive_path(relative)] = path.read_bytes()
    for name in ("case", "data", "error"):
        expected[f"schema/{name}.schema.json"] = (
            source / f"spec/schema/{name}.schema.json"
        ).read_bytes()
    expected["LICENSE"] = (source / "LICENSE").read_bytes()
    expected["GECODE-LICENSE.md"] = (source / "formats/GECODE-LICENSE.md").read_bytes()
    actual = {
        p.relative_to(suite).as_posix(): p.read_bytes() for p in suite.rglob("*") if p.is_file()
    }
    expected_paths = set(expected) | {"suite.toml", "README.md"}
    if set(actual) != expected_paths:
        different = sorted(set(actual) ^ expected_paths)
        raise ValueError(f"archive file inventory differs from source: {different}")
    for path, content in expected.items():
        if actual[path] != content:
            raise ValueError(f"fixture or support bytes differ from Git: {path}")
    return inventory


def run(
    runner: Path, driver: str, cwd: Path, roots: list[str], options: list[str], label: str
) -> dict[str, str]:
    output = subprocess.run(
        [
            str(runner),
            "run",
            "--driver",
            driver,
            *options,
            "--counts-json",
            f"{label}-counts.json",
            *roots,
        ],
        cwd=cwd,
        capture_output=True,
        text=True,
    )
    if output.returncode:
        raise ValueError(
            f"{label} runner failed ({output.returncode}):\n{output.stderr}\n{output.stdout}"
        )
    counts = json.loads((cwd / f"{label}-counts.json").read_bytes())
    manifest_root = cwd if label == "archive" else cwd / CORE
    version = tomllib.loads((manifest_root / "suite.toml").read_text("utf-8"))["version"]
    if counts.get("suite_version") != version:
        raise ValueError(f"{label}: counts do not record suite version {version}")
    results = {}
    for line in output.stdout.splitlines():
        status, _, path = line.partition(" ")
        if status in STATUSES:
            if path in results:
                raise ValueError(f"duplicate case result: {path}")
            results[path] = status
    print(f"{label}: {output.stdout.splitlines()[-1]}")
    return results


if __name__ == "__main__":
    sys.exit(main())
