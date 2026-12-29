"""The forms in which a reader spec nests, on a thread with a small stack."""

from __future__ import annotations

import json
import threading
from pathlib import Path
from typing import Any

import pytest

import gecode_iris as iris

TABLE = Path(__file__).parents[2] / "conformance" / "nesting.toml"

# The stack of a thread that Rust starts, which fits a debug build of the
# extension. A release build needs less than 512 KiB.
STACK_BYTES = 2 << 20


def forms() -> list[dict[str, Any]]:
    """The forms of the table, whose values JSON writes in the same way."""
    forms: list[dict[str, Any]] = []
    for line in TABLE.read_text(encoding="utf-8").splitlines():
        if line == "[[form]]":
            forms.append({})
        elif line and not line.startswith("#"):
            key, _, value = line.partition(" = ")
            forms[-1][key] = json.loads(value)
    return forms


def nested(form: dict[str, Any], depth: int) -> str:
    """The reader spec of ``form`` nested ``depth`` deep."""

    def part(key: str, at: int) -> str:
        text = form.get(key, "").replace("$i", str(at)).replace("$p", str(at - 1))
        return text.replace("$n", str(depth))

    def repeated(key: str) -> str:
        return "".join(part(key, at) for at in range(1, depth + 1))

    opened = part("before", 0) + repeated("open") + part("inner", 0)
    closed = opened + repeated("close") + part("after", 0)
    return closed + repeated("again") + part("end", 0)


def outcome(form: dict[str, Any], depth: int) -> str:
    """What comes of ``form`` nested ``depth`` deep, in the terms of the table."""
    source = (form.get("header", "") * depth + form.get("input", "")).encode()
    try:
        spec = iris.Spec.parse(nested(form, depth))
        if form.get("result") == "reads all":
            spec.read_all(source).to_json()
            return "reads all"
        spec.read(source).to_json()
    except iris.ResourceStop as stop:
        return stop.reason
    except iris.Error as error:
        return error.code
    return "reads"


def test_every_form_reads_at_the_maximum_and_stops_above_it() -> None:
    checked = 0
    failures = []

    def check() -> None:
        nonlocal checked
        for form in forms():
            deepest = form["deepest"]
            depths = {deepest: form.get("result", "reads"), deepest + 1: "nesting"}
            for depth, expected in depths.items():
                result = outcome(form, depth)
                if result != expected:
                    failures.append(f"{form['name']} at {depth}: {result}, not {expected}")
            checked += 1

    default = threading.stack_size(STACK_BYTES)
    try:
        thread = threading.Thread(target=check)
        thread.start()
    finally:
        threading.stack_size(default)
    thread.join()
    assert failures == []
    assert checked == len(forms()) > 0


@pytest.mark.parametrize("depth", [257, 2_000])
def test_a_stop_has_the_location(depth: int) -> None:
    blocks = "r: {\n" * depth + "x: int\n" + "}\n" * depth
    with pytest.raises(iris.ResourceStop) as raised:
        iris.Spec.parse(blocks, origin="deep.iris")
    assert raised.value.reason == "nesting"
    assert str(raised.value).startswith("deep.iris:258:4:")
