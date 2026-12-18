import json
import sys
from pathlib import Path

# Test files of the 0.1 API stay out of collection until the tasks named in
# the inventory port them; tests/test_inventory.py checks the inventory.
INVENTORY = Path(__file__).resolve().parents[2] / "conformance/gaps/python-tests.json"
ARCHIVED = json.loads(INVENTORY.read_text(encoding="utf-8"))["families"]
collect_ignore = [
    Path(path).name
    for path in ARCHIVED
    if Path(path).parent.as_posix() == "python/tests" and Path(path).name.startswith("test_")
]

# t-strings are syntax from Python 3.14 on; older versions cannot parse these.
if sys.version_info < (3, 14):
    collect_ignore.append("test_build_tstrings.py")
