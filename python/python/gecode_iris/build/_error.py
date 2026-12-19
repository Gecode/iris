"""What ``build()`` raises."""

from __future__ import annotations

import unicodedata
from typing import Literal, TypeAlias

from gecode_iris._error import CallSite, Error

BuildErrorKind: TypeAlias = Literal[
    "scope", "provenance", "printable", "reference", "presence", "handle", "language"
]

_ESCAPES = {"\t": "\\t", "\r": "\\r", "\n": "\\n"}


def escape_controls(text: str) -> str:
    """Escape control characters as the Rust reader does, so that a terminal
    never acts on them."""
    if text.isprintable():
        return text
    return "".join(
        _ESCAPES.get(c, f"\\u{{{ord(c):x}}}") if unicodedata.category(c) == "Cc" else c
        for c in text
    )


class Issue:
    """A builder check that failed, kept until ``build()``."""

    __slots__ = ("kind", "message", "other", "site")

    def __init__(
        self,
        kind: BuildErrorKind,
        message: str,
        site: CallSite,
        other: CallSite | None = None,
    ) -> None:
        self.kind = kind
        self.message = message
        self.site = site
        self.other = other


class BuildError(Exception):
    """The first failure of a builder, or of parsing the text it emitted.

    ``kind`` names the builder check that failed, or is ``"language"`` when
    the emitted text failed to parse; then ``error`` is the language error,
    which is also the ``__cause__``. ``str(error)`` shows the language code
    and message, the line of emitted text, and the call sites.
    """

    kind: BuildErrorKind
    """The check that failed: ``scope``, ``provenance``, ``printable``,
    ``reference``, ``presence``, ``handle``, or ``language`` for a language
    error."""
    message: str
    """The message, without the call sites."""
    call_site: CallSite | None
    """The host code of the statement that failed."""
    other_call_site: CallSite | None
    """A second call site the error names, such as the definition that
    shadows a handle's name."""
    text: str | None
    """The emitted text, when ``build()`` printed it."""
    error: Error | None
    """The language error, when the emitted text was rejected."""

    def __init__(
        self,
        kind: BuildErrorKind,
        message: str,
        call_site: CallSite | None,
        text: str | None = None,
        error: Error | None = None,
        other_call_site: CallSite | None = None,
    ) -> None:
        super().__init__(kind, message, call_site, text, error, other_call_site)
        self.kind = kind
        self.message = message
        self.call_site = call_site
        self.text = text
        self.error = error
        self.other_call_site = other_call_site

    @classmethod
    def from_issue(cls, issue: Issue, text: str) -> BuildError:
        """The error for a builder check that failed."""
        return cls(issue.kind, issue.message, issue.site, text, None, issue.other)

    @classmethod
    def from_error(cls, error: Error, text: str) -> BuildError:
        """The error for emitted text that the language rejected."""
        message = str(error)
        if error.call_site is not None:
            line = "\ncall site: " + escape_controls(str(error.call_site))
            message = message.replace(line, "", 1)
        return cls("language", message, error.call_site, text, error)

    @property
    def emitted_line(self) -> tuple[int, str] | None:
        """The number and text of the line of emitted text that the language
        error points at."""
        if self.text is None or self.error is None or self.error.spec_span is None:
            return None
        data = self.text.encode()
        offset = min(self.error.spec_span.start, len(data))
        start = data.rfind(b"\n", 0, offset) + 1
        number = data.count(b"\n", 0, start) + 1
        end = data.find(b"\n", start)
        line = data[start : len(data) if end < 0 else end].decode(errors="replace")
        return number, line.removesuffix("\r")

    def __str__(self) -> str:
        parts = [f"{self.error.code}: " if self.error is not None else "", self.message]
        emitted = self.emitted_line
        if emitted is not None:
            parts.append(f"\n{emitted[0]:>6} | {escape_controls(emitted[1])}")
        if self.call_site is not None:
            parts.append(f"\ncall site: {escape_controls(str(self.call_site))}")
        if self.other_call_site is not None:
            parts.append(f"\nother call site: {escape_controls(str(self.other_call_site))}")
        return "".join(parts)
