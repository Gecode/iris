"""Recognize case sources with a draft grammar; return one rejection or null per case."""

import json
import sys
from pathlib import Path

from lark import Lark, UnexpectedInput


def main() -> None:
    paths: list[str] = json.load(sys.stdin)
    grammar = Lark.open(sys.argv[1], parser="lalr")
    results: list[str | None] = []
    for path in paths:
        try:
            grammar.parse(Path(path).read_bytes().decode("utf-8"))
        except (UnexpectedInput, UnicodeError) as error:
            results.append(str(error))
        else:
            results.append(None)
    json.dump(results, sys.stdout)


if __name__ == "__main__":
    main()
