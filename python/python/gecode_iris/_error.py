"""The exception for Iris language errors."""

from __future__ import annotations

from typing import NamedTuple


class CallSite(NamedTuple):
    """A place in the host program: where a builder statement was called.

    ``str(site)`` is ``file:line``.
    """

    filename: str
    """The file of the calling code, as its code object names it."""
    line: int
    """The line of the call, counting from 1."""
    function: str
    """The name of the calling function, such as ``<module>``."""

    def __str__(self) -> str:
        return f"{self.filename}:{self.line}"


class Location(NamedTuple):
    """A position in a reader spec or an input; each field is ``None`` when
    unknown."""

    origin: str | None
    """The origin of the reader spec or input, such as its path."""
    line: int | None
    """The line, counting from 1."""
    column: int | None
    """The byte column, counting from 1."""


# The package exports these classes, so pickles name them there.
CallSite.__module__ = "gecode_iris"
Location.__module__ = "gecode_iris"


class Error(Exception):
    """A language error from parsing a reader spec or reading an input.

    ``str(error)`` is the full diagnostic. ``input_location`` is where in the
    input the error was found, ``spec_location`` the reader spec location
    responsible, and ``context`` what was being read. ``line``, ``column``
    and ``origin`` give the input location when there is one, and otherwise
    the reader spec location. Each of these is ``None`` when unknown.
    ``path`` is the path of the value the error is about, and
    ``input_span`` and ``spec_span`` are the byte ranges the error selects,
    and ``instance`` is the index of the instance the error was found in.

    Host failures, such as a missing file, raise built-in exceptions
    instead and have no error code.
    """

    # The package exports this class, so pickles and tracebacks name it there.
    __module__ = "gecode_iris"

    code: str
    """The stable error code, such as ``E-CHECK-FAILED``."""
    message: str
    """The message, without location or excerpt."""
    line: int | None
    """The line of the location, counting from 1."""
    column: int | None
    """The byte column of the location, counting from 1."""
    path: tuple[str | int, ...] | None
    """The path of the value the error is about, as field names and indices,
    such as ``("jobs", 0, "steps", 1, "machine")``."""
    origin: str | None
    """The input or reader spec origin of the location, such as its path."""
    input_location: Location | None
    """The input location, for an error found while reading an input."""
    spec_location: Location | None
    """The reader spec location responsible for the error."""
    context: str | None
    """What was being read, when the reader reports it."""
    input_span: range | None
    """The input bytes the error selects, for an error found while reading an
    input; empty where something is missing."""
    spec_span: range | None
    """The reader spec bytes responsible for the error."""
    call_site: CallSite | None
    """Where the statement the error belongs to was called, for a spec built
    with ``gecode_iris.build``; ``None`` for a spec parsed from text."""
    instance: int | None
    """The zero-based index of the instance the error was found in, for an
    error inside the body of ``instances``."""

    def __init__(
        self,
        text: str,
        code: str,
        message: str,
        line: int | None,
        column: int | None,
        path: tuple[str | int, ...] | None,
        origin: str | None,
        document: str,
        call_site: CallSite | None = None,
        input_location: Location | None = None,
        spec_location: Location | None = None,
        context: str | None = None,
        input_span: range | None = None,
        spec_span: range | None = None,
        instance: int | None = None,
    ) -> None:
        super().__init__(text)
        self.code = code
        self.message = message
        self.line = line
        self.column = column
        self.path = path
        self.origin = origin
        self.call_site = call_site
        self.input_location = input_location
        self.spec_location = spec_location
        self.context = context
        self.input_span = input_span
        self.spec_span = spec_span
        self.instance = instance
        self._document = document

    def to_json(self) -> str:
        """Return the canonical JSON error document."""
        return self._document

    def __reduce__(self) -> tuple[type[Error], tuple[object, ...]]:
        text = self.args[0]
        fields = (self.code, self.message, self.line, self.column, self.path, self.origin)
        locations = (self.input_location, self.spec_location, self.context)
        spans = (self.input_span, self.spec_span, self.instance)
        return type(self), (text, *fields, self._document, self.call_site, *locations, *spans)
