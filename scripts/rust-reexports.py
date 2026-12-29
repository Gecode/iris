#!/usr/bin/env python3
"""Compare the names that the published Rust crates re-export with a release.

Usage, from anywhere in the repository:

    python3 -I scripts/rust-reexports.py [--features all|default]
        [--exclude NAME]... [--manifest FILE] [--baseline FILE]
        [--target-dir DIR]

cargo-semver-checks compares the items that a crate defines, and does not
follow a `pub use` of another crate. gecode-iris defines almost nothing: its
API is what it re-exports from gecode-iris-core and gecode-iris-build. This
script completes the comparison. It follows every re-export of one published
crate by another through the crates' rustdoc JSON, and reports each public
path of the baseline that no longer names an item of the same kind.
cargo-semver-checks compares the item itself, in the crate that defines it.

The baseline is, for each crate, its newest release on crates.io that is not
newer than the version in the manifest, as for cargo-semver-checks. --baseline
names the Cargo.toml of another workspace with the crates instead. --exclude
leaves out a crate that has no release yet.

The script exits with 0 when no name is missing or the version allows a
break, with 100 when a name is missing and the version does not allow it, and
with another status when it cannot finish. See RELEASING.md.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent

INCOMPATIBLE = 100

# The namespaces of Rust: a macro, a type and a function can share a path.
NAMESPACES = {
    "macro": "macro",
    "proc_macro": "macro",
    "proc_attribute": "macro",
    "proc_derive": "macro",
    "function": "value",
    "constant": "value",
    "static": "value",
}


@dataclass(frozen=True)
class Item:
    """A public item: its kind and the path that defines it."""

    kind: str
    definition: str
    # The crate and path of the re-export of another crate that gives the
    # name, or None for an item that the crate itself defines.
    via: str | None


@dataclass
class Docs:
    """The rustdoc JSON of the compared crates, by crate name in Rust."""

    crates: dict[str, dict[str, Any]]
    # The modules whose names are being collected, to stop at a cycle of globs.
    active: set[tuple[str, str]] = field(default_factory=set)

    def names(self, crate: str) -> dict[tuple[str, str], Item]:
        """Every public path of `crate` and its namespace."""
        return self._module(crate, str(self.crates[crate]["root"]), None)

    def _module(self, crate: str, module: str, via: str | None) -> dict[tuple[str, str], Item]:
        """The public paths below a module, relative to it."""
        if (crate, module) in self.active:
            return {}
        self.active.add((crate, module))
        names: dict[tuple[str, str], Item] = {}
        globs: dict[tuple[str, str], Item] = {}
        index = self.crates[crate]["index"]
        for identifier in index[module]["inner"]["module"]["items"]:
            item = index.get(str(identifier))
            if item is None or item["visibility"] != "public":
                continue
            if "use" not in item["inner"]:
                names |= self._item(crate, str(identifier), item["name"], via)
                continue
            use = item["inner"]["use"]
            target = self._target(crate, use, via)
            if not use["is_glob"]:
                names |= self._item(*target[:2], use["name"], target[2])
            elif target[0] in self.crates:
                globs |= self._glob(*target)
            else:
                raise SystemExit(f"{crate}: cannot follow `pub use {use['source']}::*`")
        self.active.remove((crate, module))
        # An item of the module shadows one that a glob brings in.
        return globs | names

    def _target(self, crate: str, use: dict[str, Any], via: str | None) -> tuple[str, str, str]:
        """The crate, item and re-export that a `use` in `crate` names."""
        identifier = str(use["id"])
        docs = self.crates[crate]
        if identifier in docs["index"] and docs["index"][identifier]["crate_id"] == 0:
            return crate, identifier, via or ""
        path = docs["paths"].get(identifier)
        if path is None:
            raise SystemExit(f"{crate}: `{use['source']}` has no path in the rustdoc JSON")
        source = path["path"][0]
        via = via or use["source"]
        if source not in self.crates:
            return source, "::".join(path["path"]), via
        return source, self._defined(source, path["path"], path["kind"]), via

    def _defined(self, crate: str, path: list[str], kind: str) -> str:
        """The identifier in `crate` of the item that it defines at `path`."""
        for identifier, summary in self.crates[crate]["paths"].items():
            if summary["crate_id"] == 0 and (summary["path"], summary["kind"]) == (path, kind):
                return identifier
        raise SystemExit(f"{crate}: no {kind} {'::'.join(path)} in the rustdoc JSON")

    def _item(
        self, crate: str, identifier: str, name: str, via: str | None
    ) -> dict[tuple[str, str], Item]:
        """The paths of one item under `name`, with those below a module."""
        via = via or None
        if crate not in self.crates:
            return {(name, "type"): Item("external", identifier, via)}
        item = self.crates[crate]["index"].get(identifier)
        if item is None:
            raise SystemExit(f"{crate}: `{name}` has no item in the rustdoc JSON")
        (kind,) = item["inner"]
        if kind in ("impl", "extern_crate"):
            return {}
        path = self.crates[crate]["paths"].get(identifier)
        definition = "::".join(path["path"]) if path else f"{crate}::{name}"
        names = {(name, NAMESPACES.get(kind, "type")): Item(kind, definition, via)}
        if kind == "module":
            below = self._module(crate, identifier, via)
            names |= {(f"{name}::{path}", space): found for (path, space), found in below.items()}
        return names

    def _glob(self, crate: str, identifier: str, via: str | None) -> dict[tuple[str, str], Item]:
        """The names that a glob of a module or an enum brings in."""
        item = self.crates[crate]["index"][identifier]
        if "module" in item["inner"]:
            return self._module(crate, identifier, via or None)
        if "enum" not in item["inner"]:
            raise SystemExit(f"{crate}: cannot follow a glob of `{item['name']}`")
        names: dict[tuple[str, str], Item] = {}
        for variant in item["inner"]["enum"]["variants"]:
            names |= self._item(crate, str(variant), self._name(crate, str(variant)), via)
        return names

    def _name(self, crate: str, identifier: str) -> str:
        return str(self.crates[crate]["index"][identifier]["name"])


@dataclass(frozen=True)
class Package:
    name: str
    crate: str
    version: str


def published(manifest: Path, exclude: list[str]) -> list[Package]:
    """The library crates that cargo publishes from the workspace of `manifest`."""
    metadata = json.loads(
        cargo(manifest, "metadata", "--no-deps", "--format-version", "1", capture=True)
    )
    packages = []
    for package in metadata["packages"]:
        for target in package["targets"]:
            if package["publish"] == [] or package["name"] in exclude:
                continue
            if "lib" in target["kind"]:
                crate = target["name"].replace("-", "_")
                packages.append(Package(package["name"], crate, package["version"]))
    return sorted(packages, key=lambda package: package.name)


def cargo(manifest: Path, *arguments: str, capture: bool = False) -> str:
    """Run cargo on `manifest` in its directory, which selects the toolchain."""
    # rustdoc writes JSON only with unstable options, which cargo-semver-checks
    # enables on a stable toolchain the same way.
    environment = os.environ | {
        "RUSTC_BOOTSTRAP": "1",
        "RUSTDOCFLAGS": "-Z unstable-options --output-format json --cap-lints allow",
    }
    command, *options = arguments
    result = subprocess.run(
        ["cargo", command, "--manifest-path", str(manifest), *options],
        cwd=ROOT / "rust",
        env=environment,
        stdout=subprocess.PIPE if capture else None,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        raise SystemExit(f"cargo {command} exited with status {result.returncode}")
    return result.stdout or ""


def document(manifest: Path, packages: list[Package], options: list[str], target: Path) -> Docs:
    """The rustdoc JSON of `packages`, built from `manifest`."""
    selected = [option for package in packages for option in ("--package", package.name)]
    cargo(manifest, "doc", "--no-deps", *selected, *options, "--target-dir", str(target))
    return Docs(
        {
            package.crate: json.loads((target / "doc" / f"{package.crate}.json").read_bytes())
            for package in packages
        }
    )


def write_manifest(
    directory: Path, packages: list[Package], features: dict[str, list[str]]
) -> Path:
    """A package that depends on the newest release of each crate, up to its version."""
    lines = ["[package]", 'name = "released"', 'version = "0.0.0"', 'edition = "2024"', ""]
    lines += ["[workspace]", "", "[dependencies]"]
    for package in packages:
        enabled = json.dumps(features.get(package.name, []))
        lines.append(
            f'{package.name} = {{ version = "<={package.version}", features = {enabled} }}'
        )
    (directory / "src").mkdir(exist_ok=True)
    (directory / "src/lib.rs").write_text("")
    manifest = directory / "Cargo.toml"
    manifest.write_text("\n".join(lines) + "\n")
    return manifest


def releases(directory: Path, packages: list[Package], every: bool) -> tuple[Path, list[Package]]:
    """A manifest in `directory` for the releases of `packages`, and the releases.

    `every` enables each feature of the releases, which a dependency names in
    the manifest, since --all-features reaches only a workspace's own packages.
    """
    manifest = write_manifest(directory, packages, {})
    metadata = json.loads(cargo(manifest, "metadata", "--format-version", "1", capture=True))
    crates = {package.name: package.crate for package in packages}
    found = [package for package in metadata["packages"] if package["name"] in crates]
    if every:
        features = {package["name"]: sorted(package["features"]) for package in found}
        write_manifest(directory, packages, features)
    return manifest, sorted(
        (
            Package(package["name"], crates[package["name"]], package["version"])
            for package in found
        ),
        key=lambda package: package.name,
    )


def allows_break(released: str, current: str) -> bool:
    """Whether `current` may break the API of `released`, by Cargo's rules."""

    def compatible(version: str) -> tuple[int, ...]:
        match = re.match(r"(\d+)\.(\d+)\.(\d+)", version)
        if match is None:
            raise SystemExit(f"not a version: {version}")
        major, minor, patch = (int(part) for part in match.groups())
        return (major,) if major else (0, minor) if minor else (0, 0, patch)

    return compatible(released) != compatible(current)


def missing(before: Docs, after: Docs, crate: str) -> list[str]:
    """The re-exported names of `crate` that are gone or have another kind."""
    names = after.names(crate) if crate in after.crates else {}
    problems = []
    for key, item in sorted(before.names(crate).items()):
        if item.via is None:
            continue
        found = names.get(key)
        path = f"{crate}::{key[0]}"
        source = f"{item.kind} {path}, re-exported from {item.definition}"
        if found is None:
            problems.append(source)
        elif found.kind != item.kind:
            problems.append(f"{source}, now of kind {found.kind}")
    return problems


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--features", choices=["all", "default"], default="all")
    parser.add_argument("--exclude", action="append", default=[], metavar="NAME")
    parser.add_argument("--manifest", type=Path, default=ROOT / "rust/Cargo.toml")
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--target-dir", type=Path, default=ROOT / "rust/target/reexports")
    arguments = parser.parse_args()
    manifest = arguments.manifest.resolve()
    target = arguments.target_dir.resolve()

    options = ["--all-features"] if arguments.features == "all" else []
    current = published(manifest, arguments.exclude)
    with tempfile.TemporaryDirectory() as scratch:
        if arguments.baseline is None:
            baseline, released = releases(Path(scratch), current, arguments.features == "all")
            before = document(baseline, released, [], target / "baseline")
        else:
            baseline = arguments.baseline.resolve()
            released = published(baseline, arguments.exclude)
            before = document(baseline, released, options, target / "baseline")
    after = document(manifest, current, options, target / "current")

    versions = {package.crate: package.version for package in current}
    incompatible = False
    compared = 0
    for package in released:
        compared += sum(item.via is not None for item in before.names(package.crate).values())
        problems = missing(before, after, package.crate)
        if not problems:
            continue
        allowed = allows_break(package.version, versions.get(package.crate, package.version))
        incompatible |= not allowed
        verdict = "the version allows it" if allowed else "the version does not allow it"
        version = versions.get(package.crate, "removed")
        print(f"--- {package.name} {package.version} -> {version}: missing names, {verdict}")
        for problem in problems:
            print(f"  {problem}")
    print(f"{compared} re-exported names of {len(released)} crates compared")
    return INCOMPATIBLE if incompatible else 0


if __name__ == "__main__":
    sys.exit(main())
