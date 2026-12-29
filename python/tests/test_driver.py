"""Driver misuse, which the conformance runner never sends, and version refusal."""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

import pytest

DRIVER = Path(__file__).with_name("conformance_driver.py")


@pytest.fixture
def spec(tmp_path: Path) -> str:
    path = tmp_path / "spec.iris"
    path.write_text("n: int\n", newline="\n")
    return str(path)


@pytest.fixture
def instance(tmp_path: Path) -> str:
    path = tmp_path / "input.txt"
    path.write_text("3\n", newline="\n")
    return str(path)


def run_driver(*args: str) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run(
        [sys.executable, "-I", str(DRIVER), *args], capture_output=True, check=False
    )


@pytest.mark.parametrize(
    "options",
    [
        pytest.param(["--verbose", "1"], id="unknown option"),
        pytest.param(["--version", "1.0", "--version", "1.0"], id="duplicate option"),
        pytest.param(["--params"], id="missing option value"),
        pytest.param(["--format", "dzn"], id="format outside catalog"),
        pytest.param(["--params", '{"p": "1", "p": "2"}'], id="duplicate parameter"),
        pytest.param(["--selector", "{}"], id="empty selector"),
        pytest.param(["--selector", '{"index": 0, "key_int": 1}'], id="two selectors"),
        pytest.param(["--selector", '{"index": -1}'], id="negative index"),
        pytest.param(["--selector", '{"index": 9223372036854775808}'], id="index past int64"),
        pytest.param(["--selector", '{"index": true}'], id="boolean index"),
        pytest.param(["--selector", '{"key_int": "1"}'], id="string int key"),
        pytest.param(["--selector", '{"key_string": 1}'], id="int string key"),
        pytest.param(["--selector", '{"key": "a"}'], id="unknown selector"),
        pytest.param(["--selector", "[0]"], id="selector array"),
        pytest.param(["--library"], id="missing library"),
        pytest.param(["--params", '{"p": 1}'], id="non-string parameter"),
        pytest.param(["--params", '{"p": "\\ud800"}'], id="lone surrogate"),
    ],
)
def test_misuse_exits_2_with_empty_stdout(spec: str, instance: str, options: list[str]) -> None:
    result = run_driver("read", spec, instance, *options)
    assert (result.returncode, result.stdout) == (2, b"")
    assert result.stderr.startswith(b"conformance-driver: ")


def test_parse_rejects_parameters(spec: str) -> None:
    result = run_driver("parse", spec, "--params", '{"p": "2"}')
    assert (result.returncode, result.stdout) == (2, b"")


def test_parse_accepts_an_empty_parameter_map(spec: str) -> None:
    result = run_driver("parse", spec, "--params", "{}", "--version", "1.0")
    assert (result.returncode, result.stdout) == (0, b'{"iris":"1.0","parsed":true}\n')


@pytest.mark.parametrize(
    "args",
    [
        pytest.param([], id="no operation"),
        pytest.param(["check"], id="unknown operation"),
        pytest.param(["read_all", "spec.iris"], id="read all without input"),
        pytest.param(["read"], id="missing spec"),
        pytest.param(["read", "spec.iris"], id="missing input"),
        pytest.param(["read", "spec.iris", "--params", "{}"], id="option as input"),
    ],
)
def test_missing_arguments_are_misuse(args: list[str]) -> None:
    result = run_driver(*args)
    assert (result.returncode, result.stdout) == (2, b"")


@pytest.mark.parametrize("version", ["0.1", "99.0"])
@pytest.mark.parametrize("operation", ["parse", "read", "read_all", "catalog", "dzn"])
def test_version_is_refused_before_opening_sources(version: str, operation: str) -> None:
    args = [operation, "missing-spec.iris"]
    if operation != "parse":
        args.append("missing-input.txt")
    result = run_driver(*args, "--version", version)
    assert (result.returncode, result.stderr) == (1, b"")
    document = json.loads(result.stdout)
    assert (document["iris"], document["code"], document["class"]) == (
        "1.0",
        "E-CALL-VERSION",
        "caller",
    )


@pytest.mark.parametrize("operation", ["read_all", "catalog"])
def test_only_read_and_dzn_take_a_selector(spec: str, instance: str, operation: str) -> None:
    result = run_driver(operation, spec, instance, "--selector", '{"index": 0}')
    assert (result.returncode, result.stdout) == (2, b"")


@pytest.fixture
def keyed(tmp_path: Path) -> tuple[str, str]:
    spec = tmp_path / "keyed.iris"
    spec.write_text("instances key name {\n  name: word\n  n: 0..\n}\n", newline="\n")
    instances = tmp_path / "keyed.txt"
    instances.write_text("a 1\nb 2\n", newline="\n")
    return str(spec), str(instances)


@pytest.mark.parametrize("selector", ['{"index": 1}', '{"key_string": "b"}'], ids=["index", "key"])
def test_a_selector_picks_one_instance(keyed: tuple[str, str], selector: str) -> None:
    result = run_driver("read", *keyed, "--selector", selector)
    assert result.returncode == 0
    assert json.loads(result.stdout)["data"] == {"name": "b", "n": 2}


def test_read_all_and_catalog_answer_with_their_documents(keyed: tuple[str, str]) -> None:
    every = run_driver("read_all", *keyed)
    assert every.returncode == 0
    assert json.loads(every.stdout)["data"] == [{"name": "a", "n": 1}, {"name": "b", "n": 2}]
    catalog = run_driver("catalog", *keyed)
    assert catalog.returncode == 0
    assert [entry["key"]["value"] for entry in json.loads(catalog.stdout)["catalog"]] == ["a", "b"]
    dzn = run_driver("catalog", *keyed, "--format", "dzn")
    assert (dzn.returncode, dzn.stdout) == (2, b"")
    assert b"no dzn form" in dzn.stderr


def test_dzn_renders_the_selected_instance(keyed: tuple[str, str]) -> None:
    result = run_driver("dzn", *keyed, "--selector", '{"index": 1}')
    assert (result.returncode, result.stdout) == (0, b'name = "b";\nn = 2;\n')


def test_libraries_register_in_order(tmp_path: Path, instance: str) -> None:
    reader = tmp_path / "bounded.iris"
    reader.write_text("n: 0..Shop.max_jobs\n", newline="\n")
    shop = tmp_path / "shop.iris"
    shop.write_text("library Shop\nlet max_jobs = 3\n", newline="\n")
    again = tmp_path / "again.iris"
    again.write_text("library Shop\nlet max_jobs = 9\n", newline="\n")
    parsed = run_driver("parse", str(reader), "--library", str(shop))
    assert parsed.returncode == 0
    read = run_driver("dzn", str(reader), instance, "--library", str(shop))
    assert (read.returncode, read.stdout) == (0, b"n = 3;\n")
    twice = run_driver("parse", str(reader), "--library", str(shop), "--library", str(again))
    assert twice.returncode == 1
    assert json.loads(twice.stdout)["code"] == "E-SOURCE-LIBRARY"
    missing = run_driver("parse", str(reader))
    assert json.loads(missing.stdout)["code"] == "E-SOURCE-LIBRARY"
    broken = tmp_path / "broken.iris"
    broken.write_text("library Shop\nlet max_jobs = 1 + 1\n", newline="\n")
    syntax = run_driver("parse", str(reader), "--library", str(broken))
    assert syntax.returncode == 1
    assert json.loads(syntax.stdout)["code"] == "E-LIBRARY-SYNTAX"


def test_a_stop_writes_its_document(spec: str, instance: str, tmp_path: Path) -> None:
    missing = run_driver("read", spec, str(tmp_path / "missing.txt"))
    assert missing.returncode == 3
    document = json.loads(missing.stdout)
    message = document["stop"]["message"]
    assert document == {"iris": "1.0", "stop": {"kind": "io", "message": message}}
    assert "missing.txt" in message
    # Standard error is text, whose line ends in \r\n on Windows.
    assert missing.stderr.decode().splitlines() == [f"conformance-driver: {message}"]

    nested = tmp_path / "nested.iris"
    nested.write_text("x = " + "(" * 100_000 + "1" + ")" * 100_000 + "\n", newline="\n")
    stopped = run_driver("read", str(nested), instance)
    assert stopped.returncode == 3
    assert json.loads(stopped.stdout)["stop"]["kind"] == "resource"
