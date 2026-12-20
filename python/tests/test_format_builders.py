"""The hand-written builders in ``python/examples``, one per format in
``formats/``.

Every case of a format is read through the spec that the format's builder
builds and judged as rust/gecode-iris/tests/round_trip/mod.rs judges a built
spec: its data or error document must equal the expected one, spec spans
aside. A builder prints one statement to a line, so the spans of its spec
differ from those of the format's text, which the conformance runner
compares. In their place, an error whose expected document has a spec span
must name its statement's line in the builder's file as ``call_site``, and
an error without one must have none. The Python attributes of each error
must agree with its document, so that the offending token and field path
reach the caller.
"""

from __future__ import annotations

import functools
import importlib.util
import json
import re
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import pytest

import gecode_iris as iris

ROOT = Path(__file__).resolve().parents[2]
FORMATS = ROOT / "formats"
EXAMPLES = ROOT / "python/examples"
BUILDERS = [
    "binpack",
    "cvrplib",
    "dimacs-cnf",
    "dimacs-col",
    "jobshop",
    "nonogram",
    "psplib",
    "qaplib",
    "sudoku",
    "taillard",
    "tsplib",
    "tsptw",
    "wcnf",
]
CASES = sorted(path for path in FORMATS.glob("*/cases/*") if path.is_dir())
# The selector of a case, the one form of case.toml's inline table that the
# formats use; Python 3.10 has no tomllib.
SELECTOR = re.compile(r"^selector = \{ (index|key_int|key_string) = (.+) \}$", re.MULTILINE)

Document = dict[str, Any]


@dataclass(frozen=True)
class Builder:
    spec: iris.Spec
    path: Path


@dataclass(frozen=True)
class Outcome:
    """The document of a case's operation, and its errors in the document's
    order: the error that ended it, or the rejections of a catalog."""

    document: Document
    errors: list[iris.Error]


@functools.cache
def builder(format_name: str) -> Builder:
    """Build the spec with the function of the format's name, ``dimacs_cnf``
    in ``build_dimacs_cnf.py``. ``functools.cache`` keeps one module, and so
    one call site file, for each format."""
    function = format_name.replace("-", "_")
    path = EXAMPLES / f"build_{function}.py"
    module_spec = importlib.util.spec_from_file_location(f"build_{function}", path)
    assert module_spec is not None and module_spec.loader is not None, path
    module = importlib.util.module_from_spec(module_spec)
    # The site's build requires every file in python/examples to appear in
    # the guide, so no __pycache__ may appear beside them.
    setting = sys.dont_write_bytecode
    sys.dont_write_bytecode = True
    try:
        module_spec.loader.exec_module(module)
    finally:
        sys.dont_write_bytecode = setting
    spec: iris.Spec = getattr(module, function)().spec
    return Builder(spec, path)


def test_there_is_one_builder_per_format() -> None:
    formats = sorted(path.name for path in FORMATS.iterdir() if path.is_dir())
    assert formats == BUILDERS
    builders = sorted(path.stem for path in EXAMPLES.glob("build_*.py"))
    assert builders == sorted(f"build_{name.replace('-', '_')}" for name in BUILDERS)
    assert {case.parent.parent.name for case in CASES} == set(BUILDERS)


@pytest.mark.parametrize("format_name", BUILDERS)
def test_the_builder_has_the_schema_of_the_format(format_name: str) -> None:
    built = builder(format_name).spec
    text = iris.Spec.load(FORMATS / format_name / f"{format_name}.iris")
    assert (built.schema, built.key_schema) == (text.schema, text.key_schema)


@pytest.mark.parametrize("case", CASES, ids=lambda case: f"{case.parent.parent.name}/{case.name}")
def test_every_case_reads_through_the_builder(case: Path) -> None:
    built = builder(case.parent.parent.name)
    outcome = perform(built.spec, case)
    expected_file = case / "expected.json"
    if not expected_file.exists():
        expected_file = case / "error.json"
    expected = json.loads(expected_file.read_text(encoding="utf-8"))
    assert judged(outcome.document) == judged(expected)
    for error, expected_error in zip(outcome.errors, errors_of(expected), strict=True):
        check_error(error, expected_error, built.path)


def perform(spec: iris.Spec, case: Path) -> Outcome:
    """Run the case's operation with its input, parameters and selector."""
    manifest = (case / "case.toml").read_text(encoding="utf-8")
    operation = re.search(r'^operation = "(\w+)"$', manifest, re.MULTILINE)
    assert operation is not None, case
    params_file = case / "params.json"
    params = json.loads(params_file.read_text(encoding="utf-8")) if params_file.exists() else None
    source = case / "input.txt"
    try:
        match operation[1]:
            case "read":
                index, key = selector(manifest)
                data = spec.read(source, params, index=index, key=key)
                return Outcome(json.loads(data.to_json()), [])
            case "catalog":
                catalog = spec.catalog(source, params)
                rejections = [entry.rejection for entry in catalog if entry.rejection is not None]
                return Outcome(json.loads(catalog.to_json()), rejections)
            case other:
                raise AssertionError(f"no format case uses {other}: {case}")
    except iris.Error as error:
        return Outcome(json.loads(error.to_json()), [error])


def selector(manifest: str) -> tuple[int | None, int | str | None]:
    """The index or key that the manifest selects an instance with."""
    found = SELECTOR.search(manifest)
    if found is None:
        return None, None
    kind, value = found[1], found[2]
    if kind == "index":
        return int(value), None
    key: int | str = json.loads(value)
    return None, key


def judged(document: Document) -> Document:
    """The document as it is judged: without spec spans, messages or the
    origins of input spans, which the expected documents leave out."""
    if "code" in document:
        return judged_error(document)
    if "catalog" in document:
        entries = [
            {**entry, "rejection": entry["rejection"] and judged_error(entry["rejection"])}
            for entry in document["catalog"]
        ]
        return {**document, "catalog": entries}
    return document


def judged_error(error: Document) -> Document:
    kept = {name: value for name, value in error.items() if name != "spec_span"}
    context = [
        {**witness, "input_span": without_origin(witness["input_span"])}
        for witness in error["context"]
    ]
    return {
        **kept,
        "message": "",
        "input_span": without_origin(error["input_span"]),
        "context": context,
    }


def without_origin(span: Document | None) -> Document | None:
    return None if span is None else {**span, "origin": None}


def errors_of(document: Document) -> list[Document]:
    """The error documents in ``document``, in the order of ``Outcome.errors``."""
    if "code" in document:
        return [document]
    rejections = (entry["rejection"] for entry in document.get("catalog", []))
    return [rejection for rejection in rejections if rejection is not None]


def check_error(error: iris.Error, expected: Document, builder_file: Path) -> None:
    """The error's attributes carry what its document says, and its call
    site is the builder's statement whenever the spec has a place for it."""
    path = expected["path"]
    span = expected["input_span"]
    assert error.code == expected["code"]
    assert error.path == (None if path is None else tuple(path))
    assert error.input_span == (None if span is None else range(span["start"], span["end"]))
    assert error.instance == expected["instance"]
    if expected["spec_span"] is None:
        assert error.call_site is None
    else:
        assert error.call_site is not None
        assert Path(error.call_site.filename) == builder_file
