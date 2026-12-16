#!/usr/bin/env -S uv run --script
"""Run the shared draft freshness, document and grammar checks from any directory."""
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///

import subprocess
from pathlib import Path


def main() -> None:
    rust = Path(__file__).resolve().parents[2] / "rust"
    commands = [
        [
            "run",
            "--",
            "extract-examples",
            "../spec/1.0",
            "../conformance/cases/1.0/spec-examples",
            "--check",
        ],
        ["test", "--test", "case_schema", "--test", "draft"],
        [
            "run",
            "--",
            "check-grammar",
            "--version",
            "1.0",
            "--spec-dir",
            "../spec/1.0",
            "../conformance/cases/1.0",
        ],
    ]
    for action, *arguments in commands:
        subprocess.run(
            ["cargo", action, "--locked", "-p", "gecode-iris-conformance", *arguments],
            cwd=rust,
            check=True,
        )


if __name__ == "__main__":
    main()
