"""The Spec API: parsing, reading, parameters and rendering."""

from __future__ import annotations

import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import Any

import pytest

import gecode_iris as iris

REPOSITORY = Path(__file__).resolve().parents[2]
ROW_SPEC = "n: int\nrow: [n] int\n"
ROW_JSON = (
    '{"data":{"n":3,"row":[10,20,30]},"iris":"1.0",'
    '"schema":{"record":[["n","int"],["row",{"array":"int"}]]}}\n'
)
OPENING = REPOSITORY / "conformance/cases/1.0/spec-examples/README--opening-jobshop"


def read_row(spec: iris.Spec) -> str:
    return spec.read(b"3 10 20 30").to_json()


def test_parse_from_str() -> None:
    assert read_row(iris.Spec.parse(ROW_SPEC)) == ROW_JSON


def test_parse_from_bytes() -> None:
    assert read_row(iris.Spec.parse(ROW_SPEC.encode())) == ROW_JSON


def test_parse_origin_defaults_to_string_marker() -> None:
    with pytest.raises(iris.Error) as raised:
        iris.Spec.parse("x: integer")
    assert raised.value.origin == "<string>"


def test_parse_uses_the_given_origin() -> None:
    with pytest.raises(iris.Error) as raised:
        iris.Spec.parse("x: integer", origin="inline.iris")
    assert raised.value.origin == "inline.iris"


def test_parse_reports_invalid_utf8_in_bytes() -> None:
    with pytest.raises(iris.Error) as raised:
        iris.Spec.parse(b"n: int # \xff")
    assert raised.value.code == "E-SPEC-UTF8"


def test_parse_rejects_an_unbound_machine_bound_before_any_input() -> None:
    with pytest.raises(iris.Error) as raised:
        iris.Spec.parse("n: int\njobs: [n] { steps: [0] { machine: 0..<missing } }")
    assert raised.value.input_location is None


def test_load_uses_the_path_as_origin(tmp_path: Path) -> None:
    path = tmp_path / "row.iris"
    path.write_text(ROW_SPEC, newline="\n")
    assert read_row(iris.Spec.load(path)) == ROW_JSON
    path.write_text("x: integer", newline="\n")
    with pytest.raises(iris.Error) as raised:
        iris.Spec.load(str(path))
    assert raised.value.origin == str(path)


def test_read_from_str_and_pathlib_paths(tmp_path: Path) -> None:
    path = tmp_path / "row.txt"
    path.write_bytes(b"3 10 20 30")
    spec = iris.Spec.parse(ROW_SPEC)
    assert spec.read(str(path)).to_json() == ROW_JSON
    assert spec.read(path).to_json() == ROW_JSON


def test_read_path_uses_it_as_origin(tmp_path: Path) -> None:
    path = tmp_path / "short.txt"
    path.write_bytes(b"3 10")
    with pytest.raises(iris.Error) as raised:
        iris.Spec.parse(ROW_SPEC).read(path)
    assert raised.value.origin == str(path)


def test_read_bytes_origin_defaults_to_input_marker() -> None:
    with pytest.raises(iris.Error) as raised:
        iris.Spec.parse(ROW_SPEC).read(b"3 10")
    assert raised.value.origin == "<input>"


def test_read_bytes_uses_the_given_origin() -> None:
    with pytest.raises(iris.Error) as raised:
        iris.Spec.parse(ROW_SPEC).read(b"3 10", origin="row.txt")
    assert raised.value.origin == "row.txt"


def test_read_rejects_origin_with_a_path(tmp_path: Path) -> None:
    with pytest.raises(TypeError, match="origin"):
        iris.Spec.parse(ROW_SPEC).read(tmp_path / "row.txt", origin="row.txt")


def test_missing_file_raises_file_not_found(tmp_path: Path) -> None:
    missing = tmp_path / "missing.txt"
    with pytest.raises(FileNotFoundError) as raised:
        iris.Spec.parse(ROW_SPEC).read(missing)
    assert raised.value.filename == str(missing)
    assert str(missing) in str(raised.value)
    with pytest.raises(FileNotFoundError) as raised:
        iris.Spec.parse(ROW_SPEC).catalog(missing)
    assert str(missing) in str(raised.value)
    with pytest.raises(FileNotFoundError) as raised:
        iris.Spec.load(missing)
    assert str(missing) in str(raised.value)


def test_unreadable_file_names_its_path(tmp_path: Path) -> None:
    # A directory is unreadable as a file on every platform.
    spec = iris.Spec.parse(ROW_SPEC)
    for call in (spec.read, spec.catalog, iris.Spec.load):
        with pytest.raises(OSError) as raised:
            call(tmp_path)
        assert raised.value.filename == str(tmp_path)
        assert raised.value.errno is not None
        assert str(tmp_path) in str(raised.value)


def test_catalog_is_not_implemented_yet() -> None:
    with pytest.raises(NotImplementedError, match="v1-026"):
        iris.Spec.parse(ROW_SPEC).catalog(b"3 10 20 30")


@pytest.mark.parametrize(
    ("params", "message"),
    [
        ({"n": 3}, "parameter 'n' must be a str, not int"),
        ({3: "n"}, "parameter names must be str, not int"),
        ([("n", "3")], "params must be a mapping"),
    ],
)
def test_params_must_map_str_to_str(params: Any, message: str) -> None:
    spec = iris.Spec.parse(ROW_SPEC)
    with pytest.raises(TypeError, match=message):
        spec.read(b"1 1", params=params)


def test_unknown_param_is_a_language_error() -> None:
    with pytest.raises(iris.Error) as raised:
        iris.Spec.parse(ROW_SPEC).read(b"3 10 20 30", params={"m": "1"})
    assert raised.value.code == "E-CALL-PARAMETER"


def test_to_json_matches_the_opening_case() -> None:
    data = iris.Spec.load(OPENING / "spec.iris").read(OPENING / "input.bin")
    document = data.to_json()
    assert document.endswith("}\n")
    expected = (OPENING / "expected.json").read_text(encoding="utf-8")
    assert json.loads(document) == json.loads(expected)


def test_one_spec_reads_concurrently() -> None:
    spec = iris.Spec.parse(ROW_SPEC)
    with ThreadPoolExecutor(max_workers=8) as pool:
        results = list(pool.map(lambda _: read_row(spec), range(64)))
    assert results == [ROW_JSON] * 64


def test_reports_language_version() -> None:
    from gecode_iris import LANGUAGE_VERSION

    assert LANGUAGE_VERSION == "1.0"
