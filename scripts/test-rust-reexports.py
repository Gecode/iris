#!/usr/bin/env python3
"""Tests of scripts/rust-reexports.py; needs Python 3.10 or newer and Cargo.

Each test writes two scratch workspaces, a release and a later state of a core
crate and of an umbrella crate that re-exports it, and compares them. Neither
has a dependency from crates.io.
"""

from __future__ import annotations

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "rust-reexports.py"

CORE = """\
pub struct Spec;
pub mod handle {
    pub struct Field;
    pub fn field() {}
}
"""
UMBRELLA = """\
pub use core_crate::Spec;
pub use core_crate::handle::{self, *};
pub struct Own;
"""


def write(workspace: Path, version: str, core: str, umbrella: str) -> Path:
    """A workspace of the two crates at one version; returns its manifest."""
    manifests = {
        "core-crate": f'[package]\nname = "core-crate"\nversion = "{version}"\nedition = "2024"\n',
        "umbrella": (
            f'[package]\nname = "umbrella"\nversion = "{version}"\nedition = "2024"\n'
            '[features]\nextra = []\n[dependencies]\ncore-crate = { path = "../core-crate" }\n'
        ),
    }
    for name, source in (("core-crate", core), ("umbrella", umbrella)):
        (workspace / name / "src").mkdir(parents=True)
        (workspace / name / "Cargo.toml").write_text(manifests[name])
        (workspace / name / "src/lib.rs").write_text(source)
    manifest = workspace / "Cargo.toml"
    manifest.write_text('[workspace]\nresolver = "3"\nmembers = ["core-crate", "umbrella"]\n')
    return manifest


class Reexports(unittest.TestCase):
    def compare(
        self,
        *,
        version: str = "0.1.1",
        core: str = CORE,
        umbrella: str = UMBRELLA,
        features: str = "all",
    ) -> tuple[int, str]:
        """The status and output for a later state of version 0.1.0."""
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            baseline = write(root / "before", "0.1.0", CORE, UMBRELLA)
            manifest = write(root / "after", version, core, umbrella)
            command = [sys.executable, "-I", str(SCRIPT), "--features", features]
            command += ["--baseline", str(baseline), "--manifest", str(manifest)]
            command += ["--target-dir", str(root / "target")]
            result = subprocess.run(command, capture_output=True, text=True, check=False)
        self.assertIn(result.returncode, (0, 100), result.stderr)
        return result.returncode, result.stdout

    def test_unchanged(self) -> None:
        # Spec, handle, the two items below it, and the two that the glob
        # brings to the root.
        self.assertEqual(self.compare(), (0, "6 re-exported names of 2 crates compared\n"))

    def test_removed_reexport(self) -> None:
        umbrella = UMBRELLA.replace("pub use core_crate::Spec;\n", "")
        status, output = self.compare(umbrella=umbrella)
        self.assertEqual(status, 100, output)
        self.assertIn(
            "--- umbrella 0.1.0 -> 0.1.1: missing names, the version does not allow it\n"
            "  struct umbrella::Spec, re-exported from core_crate::Spec\n",
            output,
        )
        self.assertNotIn("Field", output)
        status, output = self.compare(umbrella=umbrella, version="0.2.0")
        self.assertEqual(status, 0, output)
        self.assertIn("struct umbrella::Spec", output)
        self.assertIn("the version allows it", output)

    def test_name_lost_through_a_glob_and_a_module(self) -> None:
        status, output = self.compare(core=CORE.replace("fn field", "fn renamed"))
        self.assertEqual(status, 100, output)
        self.assertIn("function umbrella::field, re-exported", output)
        self.assertIn("function umbrella::handle::field, re-exported", output)
        # The core crate's own items are cargo-semver-checks's to compare.
        self.assertNotIn("--- core-crate", output)

    def test_changed_kind(self) -> None:
        status, output = self.compare(core=CORE.replace("struct Spec;", "enum Spec {}"))
        self.assertEqual(status, 100, output)
        self.assertIn("umbrella::Spec, re-exported from core_crate::Spec, now of kind enum", output)

    def test_name_moved_behind_a_feature(self) -> None:
        umbrella = '#[cfg(feature = "extra")]\n' + UMBRELLA
        self.assertEqual(self.compare(umbrella=umbrella)[0], 0)
        status, output = self.compare(umbrella=umbrella, features="default")
        self.assertEqual(status, 100, output)
        self.assertIn("struct umbrella::Spec", output)

    def test_defined_in_place_of_the_reexport(self) -> None:
        umbrella = UMBRELLA.replace("pub use core_crate::Spec;", "pub struct Spec;")
        self.assertEqual(self.compare(umbrella=umbrella)[0], 0)


if __name__ == "__main__":
    unittest.main()
