"""Every test file and example is either active or archived with an owner.

conformance/gaps/python-tests.json names the files that still use the Iris
0.1 API, the task that ports each one and its live replacement. The saved
revision runs them unchanged.
"""

from __future__ import annotations

import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
INVENTORY = json.loads((ROOT / "conformance/gaps/python-tests.json").read_text(encoding="utf-8"))


def test_the_inventory_names_the_saved_revision() -> None:
    assert INVENTORY["revision"] == "e32d9f308c9593116505843ef1f3cb432250cd56"


def test_every_archived_file_exists_and_has_an_owner_and_a_live_replacement() -> None:
    for path, family in INVENTORY["families"].items():
        assert (ROOT / path).is_file(), f"stale archived family {path}"
        assert re.fullmatch(r"v1-\d{3}", family["task"]), path
        assert family["reason"].strip(), path
        replacement = family["replacement"]
        assert replacement not in INVENTORY["families"], path
        assert (ROOT / replacement).is_file(), path
