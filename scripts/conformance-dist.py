#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Build iris-conformance-VERSION.tar.gz from a Git commit, never the worktree."""

from __future__ import annotations

import argparse
import gzip
import hashlib
import io
import posixpath
import re
import subprocess
import sys
import tarfile
import tomllib
from collections import Counter
from dataclasses import dataclass
from pathlib import Path
from urllib.parse import urljoin

ROOT = Path(__file__).resolve().parent.parent
CORE = "conformance/cases/0.1/"
OPERATIONS = ("parse", "read", "catalog", "dzn")


@dataclass(frozen=True)
class Entry:
    mode: str
    content: bytes


@dataclass
class Tree:
    commit: str
    timestamp: int
    entries: dict[str, Entry]

    @classmethod
    def load(cls, revision: str) -> Tree:
        def git(*args: str, input: bytes | None = None) -> bytes:
            return subprocess.run(
                ["git", "-C", str(ROOT), *args], input=input, capture_output=True, check=True
            ).stdout

        commit = git("rev-parse", "--verify", f"{revision}^{{commit}}").decode().strip()
        timestamp = int(git("show", "-s", "--format=%ct", commit))
        records = []
        for record in git("ls-tree", "-rz", commit).split(b"\0"):
            if record:
                info, path = record.split(b"\t", 1)
                mode, kind, oid = info.decode().split()
                if kind != "blob":
                    continue
                records.append((path.decode(), mode, oid))
        # Batch raw blobs: Git archive attributes must not rewrite fixture bytes.
        oids = sorted({oid for _, _, oid in records})
        stream = io.BytesIO(git("cat-file", "--batch", input="\n".join(oids).encode() + b"\n"))
        blobs = {}
        for oid in oids:
            header = stream.readline().split()
            if len(header) != 3 or header[:2] != [oid.encode(), b"blob"]:
                raise ValueError(f"cannot read blob {oid}")
            blobs[oid] = stream.read(int(header[2]))
            if stream.read(1) != b"\n":
                raise ValueError(f"truncated blob {oid}")
        return cls(commit, timestamp, {p: Entry(mode, blobs[oid]) for p, mode, oid in records})

    def read(self, path: str, seen: tuple[str, ...] = ()) -> bytes:
        if path.startswith("/") or path == ".." or path.startswith("../") or path in seen:
            raise ValueError(f"invalid or cyclic symlink target: {path}")
        entry = self.entries.get(path)
        if entry is None:
            raise ValueError(f"missing Git input: {path}")
        if entry.mode == "120000":
            target = posixpath.normpath(
                posixpath.join(posixpath.dirname(path), entry.content.decode())
            )
            return self.read(target, (*seen, path))
        return entry.content


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version")
    parser.add_argument("outdir", type=Path)
    parser.add_argument("revision", nargs="?", default="HEAD")
    args = parser.parse_args()
    try:
        archive = build(Tree.load(args.revision), args.version, args.outdir)
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        print(f"conformance-dist: {error}", file=sys.stderr)
        return 1
    print(archive)
    print(f"{archive}.sha256")
    return 0


def build(tree: Tree, version: str, outdir: Path) -> Path:
    if not re.fullmatch(r"0\.1\.(0|[1-9][0-9]*)", version):
        raise ValueError("this builder packages frozen Iris 0.1 suites only")
    for path in (f"{CORE}suite.toml", "formats/suite.toml"):
        manifest = tomllib.loads(tree.read(path).decode())
        if manifest.get("language") != "0.1" or manifest.get("version") != version:
            raise ValueError(f"{path}: expected language 0.1 and suite version {version}")
    payload = {}
    for source in sorted(tree.entries):
        target = archive_path(source)
        if target is None:
            continue
        if target.endswith("/suite.toml"):
            raise ValueError(f"nested manifest: {source}")
        if target in payload:
            raise ValueError(f"duplicate archive path: {target}")
        payload[target] = tree.read(source)
    inventory = case_inventory(payload)
    counts = Counter(inventory.values())
    for name in ("case", "data", "error"):
        payload[f"schema/{name}.schema.json"] = tree.read(f"spec/schema/{name}.schema.json")
    payload["LICENSE"] = tree.read("LICENSE")
    payload["GECODE-LICENSE.md"] = tree.read("formats/GECODE-LICENSE.md")
    payload["README.md"] = standalone_readme(tree, version)
    payload["suite.toml"] = (
        f'language = "0.1"\nversion = "{version}"\nsource_commit = "{tree.commit}"\n'
        f"total = {len(inventory)}\n\n[operations]\n"
        + "".join(f"{operation} = {counts[operation]}\n" for operation in OPERATIONS)
    ).encode()
    return write_archive(payload, f"iris-conformance-{version}", tree.timestamp, outdir)


def write_archive(payload: dict[str, bytes], name: str, timestamp: int, outdir: Path) -> Path:
    outdir.mkdir(parents=True, exist_ok=True)
    archive = outdir / f"{name}.tar.gz"
    temporary = archive.with_suffix(".gz.tmp")
    directories = {name}
    for path in payload:
        parent = posixpath.dirname(f"{name}/{path}")
        while parent:
            directories.add(parent)
            parent = posixpath.dirname(parent)
    with temporary.open("wb") as output:
        with gzip.GzipFile(
            filename="", mode="wb", fileobj=output, mtime=0, compresslevel=9
        ) as zipped:
            with tarfile.open(fileobj=zipped, mode="w", format=tarfile.USTAR_FORMAT) as tar:
                members = {f"{name}/{path}": content for path, content in payload.items()}
                for path in sorted(directories | members.keys()):
                    info = tarfile.TarInfo(path)
                    info.mtime = timestamp
                    if path in directories:
                        info.type = tarfile.DIRTYPE
                        info.mode = 0o755
                        tar.addfile(info)
                    else:
                        content = members[path]
                        info.mode = 0o644
                        info.size = len(content)
                        tar.addfile(info, io.BytesIO(content))
    temporary.replace(archive)
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    Path(f"{archive}.sha256").write_text(f"{digest}  {archive.name}\n", encoding="ascii")
    return archive


def archive_path(source: str) -> str | None:
    if source.startswith(CORE) and source != f"{CORE}suite.toml":
        return f"cases/{source.removeprefix(CORE)}"
    match = re.fullmatch(r"formats/([^/]+)/cases/(.+)", source)
    if match:
        return f"cases/formats/{match[1]}/{match[2]}"
    return None


def case_inventory(payload: dict[str, bytes]) -> dict[str, str]:
    cases = sorted(
        {
            posixpath.dirname(p)
            for p in payload
            if posixpath.basename(p) in ("spec.iris", "spec.bin", "case.toml")
        }
    )
    inventory = {}
    for case in cases:
        if any(case.startswith(f"{parent}/") for parent in inventory):
            continue
        metadata = tomllib.loads(payload.get(f"{case}/case.toml", b"").decode())
        operation = metadata.get("operation", "read")
        if operation not in OPERATIONS:
            raise ValueError(f"{case}: unknown operation {operation}")
        for names in (("spec.iris", "spec.bin"), ("expected.json", "expected.dzn", "error.json")):
            if sum(f"{case}/{name}" in payload for name in names) != 1:
                raise ValueError(f"{case}: requires exactly one of {names}")
        if (
            operation != "parse"
            and sum(f"{case}/{name}" in payload for name in ("input.txt", "input.bin")) != 1
        ):
            raise ValueError(f"{case}: missing or ambiguous required input")
        for known in metadata.get("known_failure", []):
            alternate = known.get("expected_file")
            if alternate is not None and f"{case}/{alternate}" not in payload:
                raise ValueError(f"{case}: missing alternate expectation {alternate}")
        inventory[case] = operation
    if not inventory:
        raise ValueError("no conformance cases")
    return inventory


def standalone_readme(tree: Tree, version: str) -> bytes:
    source_url = f"https://github.com/Gecode/iris/blob/{tree.commit}/conformance/README.md"
    readme = tree.read("conformance/README.md").decode()
    case_format = readme.split("## Case files and discovery\n", 1)[1].split(
        "## Suite version and archive\n", 1
    )[0]
    protocol = readme.split("## Parameters\n", 1)[1].split(
        "## Specification examples and extraction\n", 1
    )[0]
    text = "## Case files and discovery\n" + case_format + "## Parameters\n" + protocol

    # Keep local schema links usable; all other source links name this commit.
    def link(match: re.Match[str]) -> str:
        target = match[1]
        if target.startswith("../spec/schema/"):
            return f"]({target.replace('../spec/schema/', 'schema/', 1)})"
        return f"]({urljoin(source_url, target)})"

    text = re.sub(r"\]\(([^)]+)\)", link, text)
    return (
        f"# Iris conformance suite {version}\n\n"
        f"Language: Iris 0.1. Source commit: `{tree.commit}`.\n\n"
        "Verify the adjacent checksum before extracting. Install a 0.x Iris CLI from\n"
        "[the Rust releases](https://github.com/Gecode/iris/releases?q=rust-v).\n"
        "From this directory, supply an absolute driver command:\n\n"
        "```sh\n"
        "iris conformance '/absolute/path/to/driver' cases --counts-json counts.json\n```\n\n"
        "The CLI takes DRIVER positionally. The standalone runner uses\n"
        "`iris-conformance run --driver CMD cases`. Both compare the same outcomes.\n"
        "`suite.toml` records the suite version, source commit, total and operation counts.\n"
        "Core case paths are relative to `cases/`; original\n"
        "`formats/<format>/cases/<case>` paths become `cases/formats/<format>/<case>`.\n"
        "All symlinks are replaced with their target bytes from the source commit.\n"
        "Case metadata links are repository-relative references to that commit,\n"
        f"available from [the source tree](https://github.com/Gecode/iris/tree/{tree.commit}/).\n\n"
        + text
    ).encode()


if __name__ == "__main__":
    sys.exit(main())
