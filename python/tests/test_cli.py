"""The installed ``iris`` console script, compared with the Rust binary's recorded output."""

from __future__ import annotations

import json
import os
import re
import shutil
import signal
import subprocess
import sys
import sysconfig
from collections.abc import Callable
from pathlib import Path
from types import FrameType
from typing import Any

import pytest

from gecode_iris import _cli

ROOT = Path(__file__).resolve().parents[2]
OPENING = "conformance/cases/1.0/spec-examples/README--opening-jobshop"
SPEC = f"{OPENING}/spec.iris"
DUPLICATE = "conformance/cases/1.0/read/opening-jobshop-duplicate/input.bin"


def script() -> str:
    """Return the path of the installed console script."""
    path = shutil.which("iris", path=sysconfig.get_path("scripts"))
    assert path is not None, "the iris console script is not installed"
    # which() takes Windows suffixes from PATHEXT, in capitals, and the launcher
    # strips only a lowercase ".exe" from sys.argv[0].
    return str(Path(path).with_suffix(Path(path).suffix.lower()))


def iris(*args: str, stdin: bytes = b"") -> subprocess.CompletedProcess[bytes]:
    """Run the console script from the repository root, so origins are relative paths."""
    return subprocess.run(
        [script(), *args], cwd=ROOT, input=stdin, capture_output=True, check=False
    )


def test_check_accepts_a_reader_spec() -> None:
    result = iris("check", SPEC)
    assert (result.returncode, result.stdout, result.stderr) == (0, f"{SPEC}: ok\n".encode(), b"")


def test_check_renders_a_language_error(tmp_path: Path) -> None:
    spec = tmp_path / "bad.iris"
    spec.write_text("x: array[k] of int\n", newline="\n")
    result = iris("check", str(spec))
    assert (result.returncode, result.stdout) == (1, b"")
    assert result.stderr.decode() == (
        f"{spec}:1:13: expected a numeric range, found 'of' [E-SOURCE-SYNTAX]\n"
        "1 | x: array[k] of int\n"
        "  |             ^\n"
    )


def test_read_json_prints_the_data() -> None:
    result = iris("read", SPEC, f"{OPENING}/input.bin", "--json")
    assert (result.returncode, result.stderr) == (0, b"")
    expected = json.loads((ROOT / OPENING / "expected.json").read_bytes())["data"]
    assert result.stdout.endswith(b"}\n")
    assert json.loads(result.stdout) == expected


def test_read_json_reports_a_failed_check() -> None:
    result = iris("read", SPEC, DUPLICATE, "--json")
    assert (result.returncode, result.stdout) == (1, b"")
    assert (
        result.stderr
        == (
            f"{DUPLICATE}:2:7: machine used twice [E-CHECK-FAILED]\n"
            "     2 | 2 0 4 0 3\n"
            "       |       ^\n"
            f"spec: {SPEC}:8\n"
            '8 |   check distinct(steps.machine) "machine used twice"\n'
            "  |   ^\n"
        ).encode()
    )


def test_read_error_format_json_prints_the_canonical_error() -> None:
    result = iris("read", SPEC, DUPLICATE, "--error-format", "json")
    assert (result.returncode, result.stdout) == (1, b"")
    expected = json.loads((ROOT / DUPLICATE).with_name("error.json").read_bytes())
    # The runner does not compare origins, so the case leaves them null.
    expected["input_span"]["origin"] = DUPLICATE
    expected["spec_span"]["origin"] = SPEC
    assert json.loads(result.stderr) == expected | {"message": "machine used twice"}


def test_list_names_the_instances() -> None:
    catalog = "conformance/cases/1.0/spec-examples/cases--taillard-catalog-spans"
    result = iris("list", f"{catalog}/spec.iris", f"{catalog}/input.bin")
    listing = (
        f"{catalog}/input.bin: 3 instances\n"
        "  0 1111\n"
        "  1 3333 (rejected: machine repeated)\n"
        "  2 5555 (rejected: bounds reversed)\n"
    )
    assert (result.returncode, result.stdout.decode(), result.stderr) == (0, listing, b"")


@pytest.fixture
def keyed(tmp_path: Path) -> tuple[str, str]:
    """Return a reader spec with a string key and an input with a repeated key."""
    spec = tmp_path / "keys.iris"
    spec.write_text("instances key name { name: word\n  v: int }\n", newline="\n")
    data = tmp_path / "keys.txt"
    data.write_text("A 1\nB 2\nA 3\n", newline="\n")
    return str(spec), str(data)


def test_read_selects_by_index_and_by_key(keyed: tuple[str, str]) -> None:
    by_index = iris("read", *keyed, "--index", "1", "--json")
    by_key = iris("read", *keyed, "--key", "B", "--json")
    for result in (by_index, by_key):
        assert (result.returncode, result.stdout, result.stderr) == (
            0,
            b'{"name":"B","v":2}\n',
            b"",
        )


def test_read_refuses_a_key_of_two_instances(keyed: tuple[str, str]) -> None:
    result = iris("read", *keyed, "--key", "A")
    assert (result.returncode, result.stdout) == (1, b"")
    assert result.stderr.decode() == (
        f'{keyed[1]}: 2 instances have the key "A"; select one by index [E-CALL-SELECTION]\n'
    )


def test_read_all_prints_an_array_of_records(keyed: tuple[str, str], tmp_path: Path) -> None:
    empty = tmp_path / "empty.txt"
    empty.write_bytes(b"")
    result = iris("read", keyed[0], keyed[1], str(empty), "--all", "--json")
    assert (result.returncode, result.stderr) == (0, b"")
    assert result.stdout == (b'[{"name":"A","v":1},{"name":"B","v":2},{"name":"A","v":3}]\n[]\n')


def test_read_dzn_renders_the_selected_instance(keyed: tuple[str, str]) -> None:
    result = iris("read", *keyed, "--index", "2", "--dzn")
    assert (result.returncode, result.stdout, result.stderr) == (0, b'name = "A";\nv = 3;\n', b"")


def test_list_json_prints_the_catalog_document(keyed: tuple[str, str]) -> None:
    result = iris("list", *keyed, "--json")
    assert (result.returncode, result.stderr) == (0, b"")
    catalog = json.loads(result.stdout)
    assert catalog["iris"] == "1.0"
    assert [entry["key"]["value"] for entry in catalog["catalog"]] == ["A", "B", "A"]


def test_read_registers_a_library() -> None:
    case = "conformance/cases/1.0/spec-examples/operations--library-limit"
    result = iris(
        "read",
        f"{case}/spec.iris",
        f"{case}/input.bin",
        "--library",
        f"{case}/library-0.iris-library",
        "--json",
    )
    assert (result.returncode, result.stderr) == (0, b"")
    assert json.loads(result.stdout) == {"n": 2, "values": [5, 7]}


def test_a_repeated_parameter_is_a_usage_error() -> None:
    result = iris("read", SPEC, f"{OPENING}/input.bin", "--param", "n=1", "--param", "n=2")
    assert (result.returncode, result.stdout, result.stderr) == (
        2,
        b"",
        b"iris read: the parameter 'n' is given more than once\n",
    )


def test_a_read_stops_at_the_work_limit() -> None:
    data = f"{OPENING}/input.bin"
    result = iris("read", SPEC, data, "--max-work", "1", "--error-format", "json")
    assert (result.returncode, result.stdout) == (1, b"")
    message = f"{data}: stopped at the work limit of 1 unit (raise it with --max-work)"
    assert json.loads(result.stderr) == {
        "iris": "1.0",
        "stop": {"kind": "resource", "message": message},
    }


def test_completions_and_man_pages_name_the_new_options(tmp_path: Path) -> None:
    completions = iris("completions", "bash")
    assert completions.returncode == 0
    assert b"--library" in completions.stdout
    assert b"--max-work" in completions.stdout
    pages = tmp_path / "man1"
    result = iris("man-pages", str(pages))
    assert (result.returncode, result.stderr) == (0, b"")
    assert b"\\-\\-index" in (pages / "iris-read.1").read_bytes()


def test_fmt_check_accepts_a_formatted_spec() -> None:
    result = iris("fmt", "--check", SPEC)
    assert (result.returncode, result.stdout, result.stderr) == (0, b"", b"")


def test_fmt_check_reports_an_unformatted_spec(tmp_path: Path) -> None:
    spec = tmp_path / "spec.iris"
    spec.write_text("n:int\n", newline="\n")
    result = iris("fmt", "--check", str(spec))
    assert (result.returncode, result.stdout, result.stderr.decode()) == (
        1,
        b"",
        f"{spec}: would reformat\n",
    )
    assert spec.read_bytes() == b"n:int\n"


def test_fmt_reads_standard_input() -> None:
    result = iris("fmt", "-", stdin=b"n:int\n")
    assert (result.returncode, result.stdout, result.stderr) == (0, b"n: int\n", b"")


def test_usage_errors_name_the_program_and_exit_2() -> None:
    result = iris("read", "spec.iris")
    assert (result.returncode, result.stdout) == (2, b"")
    # The name is the file name of the script, as for the Rust binary. On
    # Windows the console-script launcher strips ".exe" from sys.argv[0].
    assert result.stderr == (
        b"error: the following required arguments were not provided:\n"
        b"  <INPUT>...\n"
        b"\n"
        b"Usage: iris read <SPEC> <INPUT>...\n"
        b"\n"
        b"For more information, try '--help'.\n"
    )


@pytest.mark.parametrize("option", ["--version", "-V"])
def test_version_goes_to_standard_output(option: str) -> None:
    result = iris(option)
    assert (result.returncode, result.stderr) == (0, b"")
    assert re.fullmatch(rb"iris \d+\.\d+\.\d+\S* \(languages: 1\.0\)\n", result.stdout)


def test_a_lost_result_exits_1_without_a_python_traceback() -> None:
    read_end, write_end = os.pipe()
    os.close(read_end)
    try:
        result = subprocess.run(
            [script(), "check", SPEC],
            cwd=ROOT,
            stdout=write_end,
            stderr=subprocess.PIPE,
            check=False,
        )
    finally:
        os.close(write_end)
    assert result.returncode == 1
    # Windows describes the closed pipe in its own words.
    broken_pipe = b"The pipe is being closed" if sys.platform == "win32" else b"Broken pipe"
    assert result.stderr.startswith(b"iris check: " + broken_pipe)
    assert b"Traceback" not in result.stderr


@pytest.mark.parametrize(
    ("inherited", "expected"),
    [
        (signal.default_int_handler, signal.SIG_DFL),
        (signal.SIG_IGN, signal.SIG_IGN),
        (signal.SIG_DFL, signal.SIG_DFL),
    ],
)
def test_sigint_handling_follows_the_inherited_handler(
    monkeypatch: pytest.MonkeyPatch,
    inherited: Callable[[int, FrameType | None], Any] | int,
    expected: object,
) -> None:
    seen: list[object] = []

    def run_cli(argv: list[str]) -> int:
        seen.append(signal.getsignal(signal.SIGINT))
        return 0

    monkeypatch.setattr(_cli, "run_cli", run_cli)
    previous = signal.signal(signal.SIGINT, inherited)
    try:
        with pytest.raises(SystemExit) as exit_info:
            _cli.main()
    finally:
        signal.signal(signal.SIGINT, previous)
    assert (exit_info.value.code, seen) == (0, [expected])
