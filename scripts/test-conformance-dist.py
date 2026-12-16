#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Focused archive integration test; requires the built runner and Rust driver."""

from __future__ import annotations

import argparse
import hashlib
import io
import runpy
import shlex
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# These are command scripts, not a package. Load the builder's Git input seam
# only to exercise unavailable inputs without staging or manufacturing commits.
BUILDER = runpy.run_path(str(ROOT / "scripts/conformance-dist.py"))


class ArchiveTest(unittest.TestCase):
    def test_archive(self) -> None:
        tree = BUILDER["Tree"].load(ARGS.revision)
        with tempfile.TemporaryDirectory(prefix="iris-conformance-test-") as temporary:
            work = Path(temporary)
            archive = BUILDER["build"](tree, "0.1.0", work / "first")
            second = BUILDER["build"](tree, "0.1.0", work / "second")
            self.assertEqual(archive.read_bytes(), second.read_bytes())
            self.assertEqual(
                Path(f"{archive}.sha256").read_bytes(), Path(f"{second}.sha256").read_bytes()
            )
            with tarfile.open(archive) as tar:
                payload = {}
                for member in tar:
                    if member.isfile():
                        content = tar.extractfile(member)
                        assert content is not None
                        payload[member.name] = content.read()
            prefix = "iris-conformance-0.1.0/"
            manifest = tomllib.loads(payload[f"{prefix}suite.toml"].decode())
            self.assertEqual(manifest["total"], 971)
            self.assertEqual(
                manifest["operations"], {"parse": 158, "read": 764, "catalog": 30, "dzn": 19}
            )
            reader_specs = [
                p
                for p in payload
                if p.startswith(f"{prefix}cases/formats/") and p.endswith("/spec.iris")
            ]
            self.assertEqual(len(reader_specs), 49)
            self.assertEqual(
                payload[f"{prefix}cases/formats/jobshop/jsplib/spec.iris"],
                tree.read("formats/jobshop/jobshop.iris"),
            )
            # Missing inputs and link targets, absent/wrong manifests, and suite
            # version mismatch fail before any archive can be published.
            entries = tree.entries.copy()
            bad_inputs = [
                ("conformance/cases/0.1/smoke/data/input.bin", None),
                ("formats/jobshop/jobshop.iris", None),
                ("formats/suite.toml", None),
                ("formats/suite.toml", b'language = "1.0"\nversion = "1.0.0"\n'),
                ("formats/suite.toml", b'language = "0.1"\nversion = "0.1.1"\n'),
            ]
            for path, replacement in bad_inputs:
                with self.subTest(input=path, replacement=replacement):
                    tree.entries = entries.copy()
                    if replacement is None:
                        del tree.entries[path]
                    else:
                        tree.entries[path] = BUILDER["Entry"]("100644", replacement)
                    with self.assertRaises((ValueError, KeyError)):
                        BUILDER["build"](tree, "0.1.0", work / "invalid")
            tree.entries = entries
            with self.assertRaises(ValueError):
                BUILDER["build"](tree, "0.1.1", work / "invalid")
            marker = work / "driver-ran"
            sentinel = shlex.join(
                [sys.executable, "-c", f"from pathlib import Path; Path({str(marker)!r}).touch()"]
            )
            checker = [sys.executable, "-I", str(ROOT / "scripts/check-conformance-dist.py")]

            def reject(path: Path, expected: str) -> None:
                result = subprocess.run(
                    [*checker, str(path), sentinel, "--runner", str(ARGS.runner)],
                    capture_output=True,
                    text=True,
                )
                self.assertNotEqual(result.returncode, 0, result.stdout)
                self.assertIn(expected, result.stderr)
                self.assertFalse(marker.exists(), "invalid inputs reached the driver")

            corrupt = work / archive.name
            corrupt.write_bytes(archive.read_bytes() + b"corrupt")
            reject(corrupt, ".sha256")
            Path(f"{corrupt}.sha256").write_bytes(Path(f"{archive}.sha256").read_bytes())
            reject(corrupt, "checksum mismatch")
            for removed, replacement in [
                (f"{prefix}suite.toml", None),
                (f"{prefix}suite.toml", b'language = "1.0"\nversion = "0.1.0"\n'),
                (reader_specs[0], b"damaged reader spec"),
            ]:
                with self.subTest(archive_member=removed):
                    with (
                        tarfile.open(archive) as original,
                        tarfile.open(corrupt, "w:gz") as modified,
                    ):
                        for member in original:
                            if member.name == removed and replacement is None:
                                continue
                            content = (
                                replacement if member.name == removed else payload.get(member.name)
                            )
                            if content is not None:
                                member.size = len(content)
                            modified.addfile(
                                member, io.BytesIO(content) if content is not None else None
                            )
                    digest = hashlib.sha256(corrupt.read_bytes()).hexdigest()
                    Path(f"{corrupt}.sha256").write_text(f"{digest}  {corrupt.name}\n")
                    reject(
                        corrupt,
                        "suite.toml"
                        if replacement is None
                        else "manifest"
                        if removed.endswith("suite.toml")
                        else "bytes differ",
                    )
            # The runner itself must load every case before starting any driver.
            extracted = work / "extracted"
            with tarfile.open(archive) as tar:
                tar.extractall(extracted, filter="data")
            suite = extracted / "iris-conformance-0.1.0"
            input_file = suite / "cases/smoke/data/input.bin"
            input_file.unlink()
            result = subprocess.run(
                [str(ARGS.runner), "run", "--driver", sentinel, "cases"],
                cwd=suite,
                capture_output=True,
                text=True,
            )
            self.assertEqual(result.returncode, 2, result.stdout)
            self.assertFalse(marker.exists())
            subprocess.run(
                [*checker, str(archive), ARGS.driver, "--runner", str(ARGS.runner)], check=True
            )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--revision", default="HEAD")
    parser.add_argument("--runner", type=Path, default=ROOT / "rust/target/debug/iris-conformance")
    parser.add_argument(
        "--driver", default=shlex.quote(str(ROOT / "rust/target/debug/iris-driver"))
    )
    ARGS = parser.parse_args()
    ARGS.runner = ARGS.runner.resolve()
    unittest.main(argv=[sys.argv[0]])
