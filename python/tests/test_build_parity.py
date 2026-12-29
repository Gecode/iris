"""Every test of the Rust spec builder has a Python counterpart, so that the
two builders keep the same checks."""

import re
from pathlib import Path

TESTS = Path(__file__).parent
RUST_TESTS = TESTS.parent.parent / "rust" / "iris-build" / "tests"

# A Rust test whose Python counterpart has another name, and why.
RENAMED = {
    "get_panics_on_a_mismatched_handle": (
        "reading_a_mismatched_handle_names_the_field",
        "Python raises TypeError instead of panicking",
    ),
}

# The Rust test files without Python counterparts, and why.
RUST_ONLY = {
    "memory.rs": "it measures the heap that iris-build retains for its names; Python keeps "
    "names as objects of the builder",
}


def rust_tests() -> list[str]:
    names: list[str] = []
    for path in sorted(RUST_TESTS.glob("*.rs")):
        if path.name in RUST_ONLY:
            continue
        text = path.read_text(encoding="utf-8")
        names += re.findall(r"#\[test\]\s*(?:#\[[^\]]*\]\s*)*fn (\w+)", text)
    return names


def python_tests() -> set[str]:
    names: set[str] = set()
    for path in TESTS.glob("test_build_*.py"):
        names.update(re.findall(r"^def test_(\w+)", path.read_text(encoding="utf-8"), re.MULTILINE))
    return names


def test_every_rust_builder_test_has_a_python_counterpart() -> None:
    rust = rust_tests()
    assert len(rust) >= 48, f"only {len(rust)} Rust tests were found"
    python = python_tests()
    missing = [name for name in rust if RENAMED.get(name, (name,))[0] not in python]
    assert not missing, f"Rust builder tests without a Python counterpart: {missing}"
    stale = [name for name in RENAMED if name not in rust]
    assert not stale, f"renamed tests that Rust no longer has: {stale}"
