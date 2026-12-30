"""Recognize case sources with a draft grammar; return one rejection or null per case."""

import json
import sys
from collections.abc import Iterator
from pathlib import Path
from typing import TypedDict

from lark import Lark, Token, UnexpectedInput, UnexpectedToken


class CaseSource(TypedDict):
    spec: str
    libraries: list[str]
    library_syntax_error: bool


# A name has its own token, and these words start the readers that are no scalars.
NO_NAMES = ("NAME", "RAW", "LINE", "CHARS", "KEYED", "MATRIX", "CHOICE", "IF")


class Breaks:
    """Drop each line break inside parentheses or brackets, where it is a blank."""

    always_accept = ("_NL",)

    def process(self, stream: Iterator[Token]) -> Iterator[Token]:
        depth = 0
        for token in stream:
            if token.type in ("LPAR", "LSQB"):
                depth += 1
            elif token.type in ("RPAR", "RSQB"):
                depth = max(0, depth - 1)
            if token.type != "_NL" or depth == 0:
                yield token


def open_grammar(path: str, start: str = "start") -> Lark:
    return Lark.open(path, parser="lalr", start=start, postlex=Breaks())


def main() -> None:
    sources: list[CaseSource] = json.load(sys.stdin)
    grammar = open_grammar(sys.argv[1])
    library_grammar = (
        open_grammar(sys.argv[1], start="library_file")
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


def as_name(error: UnexpectedInput) -> bool:
    """Take a word that no rule can use at its place as a name, and go on.

    The lexer knows only the state before the word, where another rule may use
    it: after `required when n == 1` the word `at` is the name of an arm,
    although a check with this expression could go on with `at`. A word that
    starts a reader never names one, so it stays unexpected.
    """
    if not isinstance(error, UnexpectedToken) or not error.token.isidentifier():
        return False
    parser = error.interactive_parser
    if error.token.type in NO_NAMES or "NAME" not in parser.accepts():
        return False
    parser.feed_token(Token.new_borrow_pos("NAME", error.token, error.token))
    return True


def recognize(grammar: Lark, path: str) -> str | None:
    try:
        source = Path(path).read_bytes().decode("utf-8")
        if "\0" in source:
            return "NUL is forbidden in source"
        grammar.parse(source, on_error=as_name)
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
