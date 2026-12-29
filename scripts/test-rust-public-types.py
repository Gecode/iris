#!/usr/bin/env python3
"""Tests of scripts/rust-public-types.py; needs Python 3.10 or newer and Cargo.

Each test writes a scratch workspace with an umbrella crate named gecode-iris,
an implementation crate that it re-exports from, and a crate named rowan
outside the workspace. None has a dependency from crates.io.
"""

from __future__ import annotations

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "rust-public-types.py"

ROWAN = "pub struct TextRange;\n"
CORE = """\
pub struct Hidden;
pub struct Error {
    pub line: Option<usize>,
    range: rowan::TextRange,
}
impl Error {
    pub fn span(&self) -> std::ops::Range<usize> {
        let _ = &self.range;
        0..0
    }
    #[doc(hidden)]
    pub fn plumbing(&self) -> Option<Hidden> {
        None
    }
}
impl From<std::fmt::Error> for Error {
    fn from(_: std::fmt::Error) -> Self {
        Self { line: None, range: rowan::TextRange }
    }
}
mod sealed {
    pub trait Sealed {}
}
pub trait Narrow: sealed::Sealed {}
impl sealed::Sealed for i32 {}
impl Narrow for i32 {}
pub fn internal(_: Hidden) {}
"""
UMBRELLA = "pub use iris_core::{Error, Narrow};\n"


def package(directory: Path, name: str, source: str, dependencies: str = "") -> None:
    (directory / "src").mkdir(parents=True)
    (directory / "src/lib.rs").write_text(source)
    (directory / "Cargo.toml").write_text(
        f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2024"\n'
        f"[dependencies]\n{dependencies}"
    )


class PublicTypes(unittest.TestCase):
    def check(self, *, core: str = "", umbrella: str = UMBRELLA) -> tuple[int, list[str]]:
        """The status and problems with `core` added to the implementation crate."""
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            package(root / "rowan", "rowan", ROWAN)
            rust = root / "rust"
            package(rust / "core", "iris-core", CORE + core, 'rowan = { path = "../../rowan" }\n')
            package(rust / "iris", "gecode-iris", umbrella, 'iris-core = { path = "../core" }\n')
            manifest = rust / "Cargo.toml"
            manifest.write_text('[workspace]\nresolver = "3"\nmembers = ["core", "iris"]\n')
            command = [sys.executable, "-I", str(SCRIPT), "--manifest", str(manifest)]
            command += ["--target-dir", str(root / "target")]
            result = subprocess.run(command, capture_output=True, text=True, check=False)
        self.assertIn(result.returncode, (0, 100), result.stderr)
        *problems, _ = result.stdout.splitlines()
        return result.returncode, problems

    def test_nameable(self) -> None:
        # Private fields, hidden methods, sealed traits and items that the
        # umbrella crate does not re-export are not part of its signatures.
        self.assertEqual(self.check(), (0, []))

    def test_dependency_and_implementation_types(self) -> None:
        core = """
impl Error {
    pub fn range(&self) -> Option<&rowan::TextRange> { None }
}
impl From<Hidden> for Error {
    fn from(_: Hidden) -> Self { std::fmt::Error.into() }
}
pub enum Kind { Known, Other { range: rowan::TextRange } }
pub fn all<T: Into<Hidden>>(_: T) {}
"""
        umbrella = "pub use iris_core::{Error, Kind, Narrow, all};\n"
        self.assertEqual(
            self.check(core=core, umbrella=umbrella),
            (
                100,
                [
                    "gecode_iris::Error::range names rowan::TextRange",
                    "gecode_iris::Kind::Other::range names rowan::TextRange",
                    "gecode_iris::all names iris_core::Hidden",
                    "impl From at gecode_iris::Error names iris_core::Hidden",
                    "impl From at gecode_iris::Error::from names iris_core::Hidden",
                ],
            ),
        )

    def test_reexport_makes_a_type_nameable(self) -> None:
        core = "impl Error {\n    pub fn hidden(&self) -> Option<Hidden> { None }\n}\n"
        self.assertEqual(
            self.check(core=core), (100, ["gecode_iris::Error::hidden names iris_core::Hidden"])
        )
        umbrella = UMBRELLA + "pub mod internal {\n    pub use iris_core::Hidden;\n}\n"
        self.assertEqual(self.check(core=core, umbrella=umbrella), (0, []))


if __name__ == "__main__":
    unittest.main()
