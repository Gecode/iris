"""Check the draft examples with uv run spec/1.0/check.py."""
# /// script
# requires-python = ">=3.11"
# dependencies = ["lark==1.3.1"]
# ///

import json
import re
from pathlib import Path

from lark import Lark, UnexpectedInput

root = Path(__file__).parent
grammar = Lark.open(root / "grammar.lark", parser="lalr")
for page in sorted(root.glob("*.md")):
    count = 0
    for block in re.finditer(r"^```(iris|json)\n(.*?)^```$", page.read_text(), re.M | re.S):
        kind, source = block.groups()
        line = block.string.count("\n", 0, block.start()) + 2
        try:
            if kind == "iris":
                grammar.parse(source)
            else:
                json.loads(source)
        except (UnexpectedInput, ValueError) as error:
            raise SystemExit(f"{page.name}:{line} in {kind} example\n{error}") from error
        count += 1
    print(f"{page.name}: {count} examples")
