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
        iris.Spec.parse(ROW_SPEC).read_all(missing)
    assert str(missing) in str(raised.value)
    with pytest.raises(FileNotFoundError) as raised:
        iris.Spec.parse(ROW_SPEC).read(missing, index=0)
    assert raised.value.filename == str(missing)
    with pytest.raises(FileNotFoundError) as raised:
        iris.Spec.load(missing)
    assert str(missing) in str(raised.value)


def test_unreadable_file_names_its_path(tmp_path: Path) -> None:
    # A directory is unreadable as a file on every platform.
    spec = iris.Spec.parse(ROW_SPEC)
    for call in (spec.read, spec.read_all, spec.catalog, iris.Spec.load):
        with pytest.raises(OSError) as raised:
            call(tmp_path)
        assert raised.value.filename == str(tmp_path)
        assert raised.value.errno is not None
        assert str(tmp_path) in str(raised.value)


KEYED_SPEC = 'instances key name {\n  name: word\n  n: 0..\n  check n > 0 "n is zero"\n}\n'
THREE = b"a 1\nb 0\nc 2\n"


def test_a_selector_picks_one_instance_by_index_or_key() -> None:
    spec = iris.Spec.parse(KEYED_SPEC)
    assert spec.read(THREE, index=2).to_dict() == {"name": "c", "n": 2}
    assert spec.read(THREE, key="a").to_dict() == {"name": "a", "n": 1}
    with pytest.raises(iris.Error) as raised:
        spec.read(THREE, key="b")
    assert (raised.value.code, raised.value.instance) == ("E-CHECK-FAILED", 1)
    with pytest.raises(iris.Error) as raised:
        spec.read(THREE)
    assert raised.value.code == "E-CALL-SELECTION"


def test_a_key_selector_must_have_the_key_type() -> None:
    with pytest.raises(iris.Error) as raised:
        iris.Spec.parse(KEYED_SPEC).read(THREE, key=1)
    assert (raised.value.code, raised.value.instance) == ("E-CALL-SELECTOR", None)


@pytest.mark.parametrize(
    ("arguments", "error"),
    [
        ({"index": 0, "key": "a"}, TypeError),
        ({"index": True}, TypeError),
        ({"index": "0"}, TypeError),
        ({"key": False}, TypeError),
        ({"key": 1.0}, TypeError),
        ({"index": -1}, ValueError),
        ({"index": 2**63}, ValueError),
        ({"key": 2**63}, ValueError),
    ],
)
def test_selector_arguments_are_checked(arguments: dict[str, Any], error: type[Exception]) -> None:
    with pytest.raises(error):
        iris.Spec.parse(KEYED_SPEC).read(THREE, **arguments)


def test_read_all_returns_every_instance() -> None:
    every = iris.Spec.parse("instances key name {\n  name: word\n  n: 0..\n}\n").read_all(THREE)
    assert len(every) == 3
    assert [item["name"] for item in every] == ["a", "b", "c"]
    assert every[-1].to_dict() == {"name": "c", "n": 2}
    with pytest.raises(IndexError):
        every[3]
    assert json.loads(every.to_json()) == {
        "iris": "1.0",
        "schema": {"array": {"record": [["name", "string"], ["n", "int"]]}},
        "data": [{"name": "a", "n": 1}, {"name": "b", "n": 0}, {"name": "c", "n": 2}],
    }


def test_a_path_selects_its_instance_with_its_origin(tmp_path: Path) -> None:
    path = tmp_path / "three.txt"
    path.write_bytes(THREE)
    spec = iris.Spec.parse(KEYED_SPEC)
    assert spec.read(path, key="c")["n"] == 2
    with pytest.raises(iris.Error) as raised:
        spec.read(path, index=1)
    assert raised.value.origin == str(path)


def test_read_all_fails_on_a_rejected_instance() -> None:
    with pytest.raises(iris.Error) as raised:
        iris.Spec.parse(KEYED_SPEC).read_all(THREE)
    assert (raised.value.code, raised.value.instance) == ("E-CHECK-FAILED", 1)


def test_a_catalog_lists_keys_and_rejections() -> None:
    catalog = iris.Spec.parse(KEYED_SPEC).catalog(THREE)
    assert [(entry.index, entry.key) for entry in catalog] == [(0, "a"), (1, "b"), (2, "c")]
    assert catalog[0].rejection is None
    rejection = catalog[1].rejection
    assert isinstance(rejection, iris.Error)
    assert (rejection.code, rejection.message, rejection.instance) == (
        "E-CHECK-FAILED",
        "n is zero",
        1,
    )
    assert rejection.input_span == range(6, 7)
    document = json.loads(catalog.to_json())
    assert document["catalog"][1]["rejection"] == json.loads(rejection.to_json())
    assert document["catalog"][0] == {
        "index": 0,
        "key": {"type": "string", "value": "a"},
        "rejection": None,
    }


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


def test_a_declared_parameter_takes_a_str_argument_or_its_default() -> None:
    spec = iris.Spec.parse("param n: 0..5 = 2\nrow: [n] int\n")
    assert spec.read(b"10 20").to_dict() == {"row": [10, 20]}
    assert spec.read(b"10", params={"n": "1"}).to_dict() == {"row": [10]}
    with pytest.raises(iris.Error) as raised:
        spec.read(b"10", params={"n": "6"})
    assert raised.value.code == "E-CALL-PARAMETER"


def test_libraries_register_in_order_and_load_takes_them(tmp_path: Path) -> None:
    shop = iris.Library.parse("library Shop\nlet max_jobs = 3\n", "shop.iris")
    bounded = "n: 0..Shop.max_jobs\n"
    spec = iris.Spec.parse(bounded, libraries=[shop])
    assert spec.read(b"3").to_dict() == {"n": 3}
    assert spec.libraries == (shop,)
    path = tmp_path / "bounded.iris"
    path.write_text(bounded, newline="\n")
    spec = iris.Spec.load(path, libraries=[iris.Library("Shop", {"max_jobs": 1})])
    with pytest.raises(iris.Error) as raised:
        spec.read(b"3")
    assert raised.value.code == "E-INPUT-BOUNDS"
    for libraries, code in [([], "E-SOURCE-LIBRARY"), ([shop, shop], "E-SOURCE-LIBRARY")]:
        with pytest.raises(iris.Error) as raised:
            iris.Spec.parse(bounded, libraries=libraries)
        assert raised.value.code == code


@pytest.mark.parametrize(
    "libraries",
    [
        pytest.param([("library Shop\nlet max_jobs = 3\n", "shop")], id="pairs"),
        pytest.param(3, id="not iterable"),
    ],
)
def test_libraries_must_be_library_objects(libraries: Any) -> None:
    with pytest.raises(TypeError, match="Library"):
        iris.Spec.parse("n: 0..Shop.max_jobs\n", libraries=libraries)


def test_a_spec_has_the_schema_of_its_record_and_key() -> None:
    spec = iris.Spec.parse('sections until "END" {\n  optional name: "N" word\n  n: "C" int\n}\n')
    name = iris.Schema("optional", element=iris.Schema("string"))
    assert spec.schema == iris.Schema("record", fields=(("name", name), ("n", iris.Schema("int"))))
    assert spec.key_schema is None
    assert spec.read(b"C 3\nEND\n").schema == spec.schema
    keyed = iris.Spec.parse("instances key name {\n  name: line word\n  value: line int\n}\n")
    assert keyed.key_schema == iris.Schema("string")
    assert keyed.read_all(b"a\n1\n").schema == keyed.schema


def test_a_key_of_the_wrong_kind_is_a_selector_error() -> None:
    spec = iris.Spec.parse("n: int\n")
    with pytest.raises(iris.Error) as raised:
        spec.read(b"3", key="first")
    assert raised.value.code == "E-CALL-SELECTOR"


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
