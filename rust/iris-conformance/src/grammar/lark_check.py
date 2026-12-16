"""Recognize case sources with a draft grammar; return one rejection or null per case."""

import json
import sys
from pathlib import Path
from typing import TypedDict

from lark import Lark, UnexpectedInput


class CaseSource(TypedDict):
    spec: str
    libraries: list[str]
    library_syntax_error: bool


def main() -> None:
    sources: list[CaseSource] = json.load(sys.stdin)
    grammar = Lark.open(sys.argv[1], parser="lalr")
    library_grammar = (
        Lark.open(sys.argv[1], parser="lalr", start="library_file")
        if any(case["libraries"] for case in sources)
        else None
    )
    results: list[str | None] = []
    for case in sources:
        rejection = recognize(grammar, case["spec"])
        if rejection is None:
            rejection = check_libraries(library_grammar, case)
        results.append(rejection)
    json.dump(results, sys.stdout)


def recognize(grammar: Lark, path: str) -> str | None:
    try:
        source = Path(path).read_bytes().decode("utf-8")
        if "\0" in source:
            return "NUL is forbidden in source"
        grammar.parse(source)
    except (UnexpectedInput, UnicodeError) as error:
        return str(error)
    return None


def check_libraries(grammar: Lark | None, case: CaseSource) -> str | None:
    for path in case["libraries"]:
        assert grammar is not None
        rejection = recognize(grammar, path)
        if rejection is not None:
            return None if case["library_syntax_error"] else f"{path}: {rejection}"
    return "expected invalid library syntax" if case["library_syntax_error"] else None


if __name__ == "__main__":
    main()
