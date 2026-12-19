from collections.abc import Mapping, Sequence
from os import PathLike
from typing import Any, final

from gecode_iris._data import PathStep, Value

LANGUAGE_VERSION: str

@final
class Spec:
    """A parsed and checked reader spec.

    One ``Spec`` can read any number of inputs, and threads can share it.
    """

    @staticmethod
    def parse(text: str | bytes | bytearray, origin: str = "<string>") -> Spec:
        """Parse and check a reader spec given as ``str`` or ``bytes``."""

    @staticmethod
    def _parse_built(text: str, origin: str, call_sites: Any) -> Spec: ...
    @property
    def _call_sites(self) -> Any: ...
    @staticmethod
    def load(path: str | PathLike[str]) -> Spec:
        """Read and parse a reader spec file; the path is the error origin."""

    def read(
        self,
        source: bytes | bytearray | str | PathLike[str],
        params: Mapping[str, str] | None = None,
        *,
        origin: str | None = None,
    ) -> Data:
        """Read one instance from input bytes or from a path."""

    def catalog(
        self,
        source: bytes | bytearray | str | PathLike[str],
        params: Mapping[str, str] | None = None,
        *,
        origin: str | None = None,
    ) -> Data:
        """List the instances in the input, with the same arguments as ``read``.

        Raises ``NotImplementedError`` until the reader lists instances.
        """

@final
class Data:
    """The data from one read: a record of the reader spec's fields.

    ``data["n"]`` returns a field's value and ``data["jobs", 0, "steps"]`` the
    value at a path of field names and indices. Values are copied into Python
    objects on each access: an ``int``, ``float``, ``bool`` or ``str`` for a
    scalar, with an exact decimal as an ``int`` in its stored units and a
    bigint as an exact ``int``, a list for an array, a list of rows, each a
    list of ``int`` or ``float``, for a matrix, a ``dict`` in field order for a
    record, the ``dict`` of its selected arm's record with the arm's tag at
    ``"$tag"`` first for a variant, and ``None`` for an absent optional value,
    which has no key in its record's ``dict``. The copies share nothing with
    the data, so they stay valid whatever is read next.
    """

    def __getitem__(self, key: str | tuple[PathStep, ...], /) -> Value:
        """The value at a field name or a path.

        Indices select the rows and cells of a matrix as of its list of rows.
        A name selects a field of a record or of a variant's selected arm, and
        ``"$tag"`` the tag of that arm. Raises ``KeyError`` for an unknown
        field, a field of an arm that is not selected or a step past an absent
        value, ``IndexError`` for an index outside its array or matrix, and
        ``TypeError`` for a step that does not fit the value, such as an index
        into a record.
        """

    def __contains__(self, key: object, /) -> bool:
        """Whether the record has a field with this name."""

    def project(self, *names: str) -> Value:
        """The values that a path of field names reaches, with one list for each
        array on the way.

        ``data.project("jobs", "steps", "duration")`` is the durations of each
        job's steps, an empty list for a job without steps. Raises ``KeyError``
        for a name off the schema, and for a path through a variant of more
        than one arm.
        """

    def to_dict(self) -> dict[str, Value]:
        """The record as a ``dict`` from field name to value, in field order."""

    def to_json(self) -> str:
        """The canonical JSON document, ending in a newline."""

    def to_dzn(self) -> str:
        """The MiniZinc data text defined in the Specification's appendix B.

        Raises ``NotImplementedError`` until the reader exports records.
        """

def run_cli(argv: Sequence[str]) -> int:
    """Run the ``iris`` command line on ``argv``, program name first; return its exit status."""
