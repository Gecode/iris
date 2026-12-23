#!/usr/bin/env python3
"""Tests of scripts/versions.py release-check; needs Python 3.9 or newer and Git.

Each test copies the script into a scratch Git repository that holds only the
files it reads, so it never touches this repository's index, tags or history.
"""

from __future__ import annotations

import os
import runpy
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "versions.py"
COMPONENTS = ("rust", "python", "typescript", "java", "cpp")

RUST_LANGUAGE = """\
impl LanguageVersion {{
    /// The one language version this package reads.
    pub const SUPPORTED: Self = Self::V{major}_{minor};
}}
"""
JAVA_LANGUAGE = """\
  public static String languageVersion() {{
    return "{major}.{minor}";
  }}
"""
CPP_LANGUAGE = """\
  [[nodiscard]] static constexpr std::string_view language_version() noexcept {{
    return "{major}.{minor}";
  }}
"""


def tree(version: str, language: str) -> dict[str, str]:
    """The files release-check reads, for every component at one version."""
    major, minor = language.split(".")
    return {
        "rust/Cargo.toml": f'[workspace.package]\nversion = "{version}"\n',
        "rust/Cargo.lock": "version = 4\n",
        "rust/iris-syntax/src/lib.rs": RUST_LANGUAGE.format(major=major, minor=minor),
        "python/Cargo.toml": f'[package]\nname = "gecode-iris-python"\nversion = "{version}"\n',
        "python/Cargo.lock": "version = 4\n",
        "typescript/package.json": f'{{\n  "name": "gecode-iris",\n  "version": "{version}"\n}}\n',
        "typescript/package-lock.json": (
            f'{{\n  "name": "gecode-iris",\n  "version": "{version}",\n  "packages": {{\n'
            f'    "": {{\n      "name": "gecode-iris",\n      "version": "{version}"\n    }}\n'
            "  }\n}\n"
        ),
        "java/gradle.properties": f"version={version}\n",
        "java/iris/src/main/java/dev/gecode/iris/Spec.java": JAVA_LANGUAGE.format(
            major=major, minor=minor
        ),
        "cpp/CMakeLists.txt": f"project(iris VERSION {version} LANGUAGES CXX)\n",
        "cpp/include/iris/spec.hpp": CPP_LANGUAGE.format(major=major, minor=minor),
    }


class ReleaseCheckTest(unittest.TestCase):
    def release_check(
        self, version: str, language: str, tag: str, drop: str | None = None
    ) -> subprocess.CompletedProcess[str]:
        """Run release-check TAG in a scratch repository with a rust-vVERSION tag."""
        with tempfile.TemporaryDirectory(prefix="iris-versions-test-") as temporary:
            root = Path(temporary)
            for path, text in tree(version, language).items():
                if path != drop:
                    (root / path).parent.mkdir(parents=True, exist_ok=True)
                    (root / path).write_text(text)
            (root / "scripts").mkdir()
            shutil.copy(SCRIPT, root / "scripts/versions.py")
            env = {**os.environ, "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
            identity = ["-c", "user.name=test", "-c", "user.email=test@example.invalid"]
            for command in (
                ["init", "--quiet"],
                ["add", "--all"],
                [*identity, "commit", "--quiet", "--message", "tree"],
                ["tag", f"rust-v{version}"],
            ):
                subprocess.run(["git", *command], cwd=root, env=env, check=True)
            return subprocess.run(
                [sys.executable, "-I", "scripts/versions.py", "release-check", tag],
                cwd=root,
                env=env,
                capture_output=True,
                text=True,
            )

    def test_tag_major_must_match_language(self) -> None:
        for component in COMPONENTS:
            for version, language, accepted in (
                ("0.2.0", "0.1", True),
                ("0.2.0", "1.0", False),
                ("1.0.0", "1.0", True),
                ("1.0.0", "0.1", False),
            ):
                with self.subTest(component=component, version=version, language=language):
                    tag = f"{component}-v{version}"
                    result = self.release_check(version, language, tag)
                    if accepted:
                        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                        self.assertEqual(result.stdout, f"{tag}: ok\n")
                    else:
                        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                        self.assertIn(f"{tag}: the source reads Iris {language} (", result.stdout)

    def test_missing_language_source_is_refused(self) -> None:
        sources = runpy.run_path(str(SCRIPT))["LANGUAGE"]
        for component in COMPONENTS:
            with self.subTest(component=component):
                path = sources[component][0]
                result = self.release_check("1.0.0", "1.0", f"{component}-v1.0.0", drop=path)
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertIn(f"no language version found in {path}", result.stdout)

    def test_this_source_states_its_language(self) -> None:
        # Fails when a component's source moves the version the check reads.
        language = runpy.run_path(str(SCRIPT))["language"]
        for component in COMPONENTS:
            with self.subTest(component=component):
                self.assertIsNotNone(language(component))


if __name__ == "__main__":
    unittest.main()
