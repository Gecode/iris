#!/usr/bin/env python3
"""Check that gecode-iris can name every type in its public signatures.

Usage, from anywhere in the repository:

    python3 -I scripts/rust-public-types.py [--manifest FILE] [--target-dir DIR]

gecode-iris re-exports its API from implementation crates, whose own items
are outside the contract. A signature that names a type of rowan, or a type
of an implementation crate that gecode-iris does not re-export, ties callers
to that crate. This script reads the rustdoc JSON of gecode-iris and of the
workspace crates that it depends on, collects every item that a path through
gecode-iris names, and follows the signature, the generics, the public fields
and the variants of each, and the implementations on it. It prints every
type and trait there that comes from another crate than the standard library
or one of ALLOWED and has no path through gecode-iris, and then exits with
100. Items hidden from the documentation are not checked, and neither is the
trait `sealed::Sealed` of a crate, which callers must not name. See
scripts/README.md.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import sys
from collections.abc import Iterator
from pathlib import Path
from types import ModuleType
from typing import Any

ROOT = Path(__file__).resolve().parent.parent

UNNAMEABLE = 100

UMBRELLA = "gecode-iris"
STANDARD = {"std", "core", "alloc"}
# Dependencies that are part of the public API: results implement
# `serde::Serialize` and render `serde_json` values.
ALLOWED = {"serde", "serde_core", "serde_json"}
# The supertrait that keeps callers from implementing a trait.
SEALED = "::sealed::Sealed"


def load_reexports() -> ModuleType:
    """scripts/rust-reexports.py, which reads the rustdoc JSON."""
    path = ROOT / "scripts/rust-reexports.py"
    spec = importlib.util.spec_from_file_location("rust_reexports", path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


reexports = load_reexports()


def closure(manifest: Path) -> set[str]:
    """gecode-iris and the workspace packages that it depends on."""
    metadata = json.loads(
        reexports.cargo(manifest, "metadata", "--no-deps", "--format-version", "1", capture=True)
    )
    dependencies = {
        package["name"]: [entry["name"] for entry in package["dependencies"] if not entry["kind"]]
        for package in metadata["packages"]
    }
    found: set[str] = set()
    pending = [UMBRELLA]
    while pending:
        name = pending.pop()
        if name in dependencies and name not in found:
            found.add(name)
            pending += dependencies[name]
    return found


class Checker:
    """The items that gecode-iris names, and what their signatures name."""

    def __init__(self, crates: dict[str, dict[str, Any]]) -> None:
        self.crates = crates
        names = reexports.Docs(crates).names(UMBRELLA.replace("-", "_"))
        # The definition of each item, with the shortest path that names it.
        self.nameable: dict[str, str] = {}
        for path, _ in sorted(names, key=lambda key: (len(key[0]), key)):
            definition = names[path, _].definition
            self.nameable.setdefault(definition, f"gecode_iris::{path}")
        self.problems: set[str] = set()

    def run(self) -> None:
        for crate, docs in self.crates.items():
            for identifier, summary in docs["paths"].items():
                definition = "::".join(summary["path"])
                if summary["crate_id"] == 0 and definition in self.nameable:
                    self.item(crate, identifier, self.nameable[definition])
            for item in docs["index"].values():
                if item["crate_id"] == 0 and "impl" in item["inner"]:
                    self.implementation(crate, item["inner"]["impl"])

    def item(self, crate: str, identifier: str, place: str) -> None:
        """Check the item and the fields, variants and trait items below it."""
        item = self.crates[crate]["index"].get(identifier)
        if item is None:
            return
        ((kind, inner),) = item["inner"].items()
        # Modules list items that are nameable or not in their own right, and
        # implementations are checked apart.
        if kind in ("module", "impl", "use"):
            return
        self.references(crate, inner, place)
        for child in children(kind, inner):
            below = self.crates[crate]["index"].get(str(child))
            if below is not None:
                name = f"{place}::{below['name']}"
                self.item(crate, str(child), name)

    def implementation(self, crate: str, inner: dict[str, Any]) -> None:
        """Check an implementation that a caller of gecode-iris can use."""
        if inner["is_synthetic"] or inner["blanket_impl"] is not None:
            return
        target = inner["for"].get("resolved_path")
        subject = self.definition(crate, target) if target else None
        trait = self.definition(crate, inner["trait"]) if inner["trait"] else None
        if subject is not None and subject in self.nameable:
            place = self.nameable[subject]
        elif trait in self.nameable and not (subject and self.foreign(subject)):
            place = self.nameable[trait]
        else:
            return
        if trait is not None:
            place = f"impl {inner['trait']['path']} at {place}"
        self.references(crate, {key: inner[key] for key in ("for", "trait", "generics")}, place)
        for child in inner["items"]:
            below = self.crates[crate]["index"].get(str(child))
            if below is not None:
                self.item(crate, str(child), f"{place}::{below['name']}")

    def references(self, crate: str, signature: Any, place: str) -> None:
        """Report each type and trait of `signature` that callers cannot name."""
        for path in paths(signature):
            definition = self.definition(crate, path)
            if definition is not None and self.foreign(definition):
                self.problems.add(f"{place} names {definition}")

    def definition(self, crate: str, path: dict[str, Any]) -> str | None:
        summary = self.crates[crate]["paths"].get(str(path["id"]))
        return "::".join(summary["path"]) if summary else None

    def foreign(self, definition: str) -> bool:
        """Whether `definition` has no path in the API and is not allowed."""
        source = definition.split("::")[0]
        return (
            source not in STANDARD | ALLOWED
            and definition not in self.nameable
            and not definition.endswith(SEALED)
        )


def children(kind: str, inner: Any) -> list[int]:
    """The identifiers of the fields, variants or items of an item."""
    if kind == "enum":
        return inner["variants"]
    if kind == "union":
        return inner["fields"]
    if kind == "trait":
        return inner["items"]
    if kind not in ("struct", "variant") or not isinstance(inner["kind"], dict):
        return []
    ((shape, fields),) = inner["kind"].items()
    listed = fields if shape == "tuple" else fields["fields"]
    # A private or hidden field of a tuple is null.
    return [field for field in listed if field is not None]


def paths(value: Any) -> Iterator[dict[str, Any]]:
    """Every path to a type or trait in the JSON of a signature."""
    if isinstance(value, dict):
        if "path" in value and "id" in value and "args" in value:
            yield value
        for below in value.values():
            yield from paths(below)
    elif isinstance(value, list):
        for below in value:
            yield from paths(below)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--manifest", type=Path, default=ROOT / "rust/Cargo.toml")
    parser.add_argument("--target-dir", type=Path, default=ROOT / "rust/target/reexports/current")
    arguments = parser.parse_args()
    manifest = arguments.manifest.resolve()

    needed = closure(manifest)
    packages = [package for package in reexports.published(manifest, []) if package.name in needed]
    docs = reexports.document(
        manifest, packages, ["--all-features"], arguments.target_dir.resolve()
    )
    checker = Checker(docs.crates)
    checker.run()
    for problem in sorted(checker.problems):
        print(problem)
    print(
        f"{len(checker.nameable)} items of {len(packages)} crates checked, "
        f"{len(checker.problems)} references that gecode-iris cannot name"
    )
    return UNNAMEABLE if checker.problems else 0


if __name__ == "__main__":
    sys.exit(main())
