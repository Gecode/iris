"""Line patterns: a ``str``, a tuple of text and parts, or a t-string on
Python 3.14 and later."""

from __future__ import annotations

import sys
from typing import Any

from gecode_iris._error import CallSite
from gecode_iris.build._expr import described
from gecode_iris.build._handle import Field
from gecode_iris.build._print import quoted
from gecode_iris.build._state import State, Token


class DiscardCapture:
    """``{_:T}``: a capture that checks its text and keeps nothing."""

    __slots__ = ("_tokens",)

    def __init__(self, tokens: tuple[Token, ...]) -> None:
        self._tokens = tokens

    def __repr__(self) -> str:
        return "<DiscardCapture>"


def discard_capture(reader: Any) -> DiscardCapture:
    """``{_:T}``: a capture that reads ``reader``, a scalar reader, and keeps
    nothing."""
    from gecode_iris.build._reader import Reader

    if not isinstance(reader, Reader):
        raise TypeError(f"discard_capture takes a reader, not {type(reader).__name__}")
    return DiscardCapture(reader._tokens)


def _parts(pattern: object) -> list[object]:
    if isinstance(pattern, str):
        return [pattern]
    if isinstance(pattern, tuple):
        return list(pattern)
    if sys.version_info >= (3, 14):
        from string.templatelib import Interpolation, Template

        if isinstance(pattern, Template):
            parts: list[object] = []
            for item in pattern:
                if isinstance(item, Interpolation):
                    if item.conversion is not None or item.format_spec:
                        raise TypeError(
                            f"the pattern interpolation {{{item.expression}}} has a "
                            "conversion or format spec, which patterns do not take"
                        )
                    parts.append(item.value)
                else:
                    parts.append(item)
            return parts
    raise TypeError(
        "a pattern is a str, a tuple of text and parts, or a t-string on Python 3.14 "
        f"or later, not {type(pattern).__name__}"
    )


def check_pattern(pattern: object) -> list[object]:
    """The parts of ``pattern``, checked to be text, capture handles or
    discarded captures."""
    parts = _parts(pattern)
    for part in parts:
        if not isinstance(part, str | Field | DiscardCapture):
            raise TypeError(
                "a pattern part is text, a capture handle or ib.discard_capture(reader), "
                f"not {described(part)}"
            )
    return [part for part in parts if not (isinstance(part, str) and part == "")]


def pattern_tokens(parts: list[object], state: State, scope: int, site: CallSite) -> list[Token]:
    """The pattern as a string literal, binding its captures. Problems
    become issues of ``state``."""
    tokens: list[Token] = [("text", '"')]
    previous_capture = False
    for part in parts:
        if isinstance(part, str):
            literal = quoted(part)[1:-1]
            tokens.append(("text", literal.replace("{", "{{").replace("}", "}}")))
            previous_capture = False
            continue
        if previous_capture:
            state.issue("printable", "a pattern cannot hold two adjacent captures", site)
        previous_capture = True
        if isinstance(part, Field):
            bound = state.bind_capture(part._origin, site)
            if bound is None:
                tokens.append(("text", "{_:word}"))
            else:
                name, scalar = bound
                tokens.append(("text", f"{{{name}:"))
                tokens.append(("in_string", True))
                tokens.extend(scalar)
                tokens.append(("in_string", False))
                tokens.append(("text", "}"))
        else:
            assert isinstance(part, DiscardCapture)
            tokens.append(("text", "{_:"))
            tokens.append(("in_string", True))
            for token in part._tokens:
                if token[0] == "expr":
                    token = ("expr", state.resolve(scope, token[1], site), token[2])
                tokens.append(token)
            tokens.append(("in_string", False))
            tokens.append(("text", "}"))
    tokens.append(("text", '"'))
    return tokens
