from collections.abc import Iterable, Iterator, Mapping, Sequence
from os import PathLike
from typing import (
    Any,
    ClassVar,
    Generic,
    Literal,
    Protocol,
    SupportsIndex,
    TypeAlias,
    TypeVar,
    final,
    overload,
)

from numpy.typing import NDArray

from gecode_iris._data import BigInt, PathStep, PlainValue, Value
from gecode_iris._error import Error
from gecode_iris._schema import Schema

LANGUAGE_VERSION: str

Constant: TypeAlias = bool | int | BigInt | float | str
"""A library constant: Iris ``bool``, ``int``, ``bigint``, ``float`` or
``string``."""

_T_co = TypeVar("_T_co", covariant=True)

class _Handle(Protocol[_T_co]):
    """A typed handle, such as ``gecode_iris.IntField[int]``, which reads its
    field of a ``Data``. The protocol is internal; the handle classes of
    ``gecode_iris`` and of ``gecode_iris.build`` implement it."""

    def _iris_read(self, data: Data, /) -> _T_co: ...

class _DType(Protocol):
    """A numpy dtype, such as ``numpy.dtype("int32")``."""

    @property
    def name(self) -> str: ...

Target: TypeAlias = (
    Literal["int8", "int16", "int32", "int64", "uint8", "uint16", "uint32", "uint64"]
    | type[SupportsIndex]
    | _DType
)
"""An integer type to narrow to: its numpy name, a numpy integer type such as
``numpy.int32``, or its dtype."""

Key: TypeAlias = str | int | tuple[PathStep, ...]
"""A field name, an index, or a path of names and indices."""

_T = TypeVar("_T")

@final
class Library:
    """A library of typed constants that a reader spec reads as
    ``namespace.name``.

    ``constants`` is a mapping or an iterable of ``(name, value)`` pairs, in
    declaration order. A ``bool`` is an Iris ``bool``, an ``int`` an Iris
    ``int``, which must fit in 64 signed bits, a ``BigInt`` an Iris
    ``bigint``, a ``float`` an Iris ``float`` and a ``str`` an Iris
    ``string``. Raises ``OverflowError`` for an ``int`` outside 64 bits,
    ``TypeError`` for another type, and ``gecode_iris.Error`` for an invalid
    namespace, name or value.
    """

    @overload
    def __new__(cls, namespace: str, constants: Mapping[str, Constant]) -> Library: ...
    @overload
    def __new__(cls, namespace: str, constants: Iterable[tuple[str, Constant]]) -> Library: ...
    @staticmethod
    def parse(text: str | bytes | bytearray, origin: str = "<library>") -> Library:
        """Parse a portable library declaration, such as the text of a
        ``--library`` file."""

    @property
    def namespace(self) -> str:
        """The namespace that the reader spec names the constants with."""

    @property
    def origin(self) -> str:
        """The origin of the declaration, such as its path."""

    @property
    def declaration(self) -> str:
        """The portable declaration text, which ``parse`` and the command
        line's ``--library`` accept; a typed library has one too."""

    @property
    def constants(self) -> dict[str, Constant]:
        """The constants in declaration order, with a bigint as ``BigInt``."""

    def __eq__(self, other: object, /) -> bool: ...
    __hash__: ClassVar[None]  # type: ignore[assignment]

@final
class CancellationToken:
    """Stops the reads given it when cancelled, from any thread.

    A stopped operation raises ``gecode_iris.ResourceStop`` with reason
    ``"cancelled"``. Operations release the GIL, so another Python thread
    can cancel a running read.
    """

    def __new__(cls) -> CancellationToken: ...
    def cancel(self) -> None:
        """Cancel every operation that holds the token, now and later."""

    @property
    def cancelled(self) -> bool:
        """Whether ``cancel`` has been called."""

@final
class Spec:
    """A parsed and checked reader spec.

    One ``Spec`` can read any number of inputs, and threads can share it.
    """

    @staticmethod
    def parse(
        text: str | bytes | bytearray,
        origin: str = "<string>",
        *,
        libraries: Iterable[Library] | None = None,
    ) -> Spec:
        """Parse and check a reader spec given as ``str`` or ``bytes``.

        ``libraries`` are registered in order before any name resolves.
        """

    @staticmethod
    def _parse_built(
        text: str, origin: str, call_sites: Any, libraries: Iterable[Library] | None = None
    ) -> Spec: ...
    @property
    def _call_sites(self) -> Any: ...
    @staticmethod
    def load(path: str | PathLike[str], *, libraries: Iterable[Library] | None = None) -> Spec:
        """Read and parse a reader spec file, with ``libraries`` as for
        ``parse``; the path is the error origin."""

    @property
    def source(self) -> str:
        """The text the reader spec was parsed from."""

    @property
    def libraries(self) -> tuple[Library, ...]:
        """The libraries the reader spec was parsed with, in order."""

    @property
    def schema(self) -> Schema:
        """The schema of the record that a read gives."""

    @property
    def key_schema(self) -> Schema | None:
        """The schema of the instance key, or ``None`` without a key path."""

    def read(
        self,
        source: bytes | bytearray | str | PathLike[str],
        params: Mapping[str, str] | None = None,
        *,
        origin: str | None = None,
        index: int | None = None,
        key: int | str | None = None,
        max_work: int | None = None,
        cancellation: CancellationToken | None = None,
    ) -> Data:
        """Read one instance from input bytes or from a path.

        ``index`` selects the instance at a zero-based index and ``key`` the
        one whose key is an ``int`` or a ``str``; without either, the input
        must hold exactly one instance. Passing both raises ``TypeError``,
        and a negative index ``ValueError``.

        ``max_work`` bounds the work of the read, in implementation-defined
        units, and ``cancellation`` stops it when cancelled; either stop
        raises ``gecode_iris.ResourceStop``.
        """

    def read_all(
        self,
        source: bytes | bytearray | str | PathLike[str],
        params: Mapping[str, str] | None = None,
        *,
        origin: str | None = None,
        max_work: int | None = None,
        cancellation: CancellationToken | None = None,
    ) -> Instances:
        """Read every instance of the input, with the same arguments as
        ``read`` but no selector."""

    def catalog(
        self,
        source: bytes | bytearray | str | PathLike[str],
        params: Mapping[str, str] | None = None,
        *,
        origin: str | None = None,
        max_work: int | None = None,
        cancellation: CancellationToken | None = None,
    ) -> Catalog:
        """List the instances in the input, with the same arguments as
        ``read_all``."""

@final
class Instances:
    """Every instance of an input in input order, each a complete record
    with the shared prefix fields."""

    def __len__(self) -> int: ...
    def __getitem__(self, index: int, /) -> Data:
        """The item at an index, which counts from the end when negative."""

    def __iter__(self) -> Iterator[Data]: ...
    @property
    def schema(self) -> Schema:
        """The schema of each instance's record."""

    def to_json(self) -> str:
        """The canonical JSON document of every instance, ending in a newline."""

@final
class Catalog:
    """The instances of an input in input order, with their keys and first
    failed checks. It holds no instance data."""

    def __len__(self) -> int: ...
    def __getitem__(self, index: int, /) -> CatalogEntry:
        """The item at an index, which counts from the end when negative."""

    def __iter__(self) -> Iterator[CatalogEntry]: ...
    def to_json(self) -> str:
        """The canonical JSON catalog document, ending in a newline."""

@final
class CatalogEntry:
    """One instance of a ``Catalog``."""

    @property
    def index(self) -> int:
        """The zero-based index of the instance in the input."""

    @property
    def key(self) -> int | str | None:
        """The instance's key, or ``None`` without a key path or when the
        key's optional value is absent."""

    @property
    def rejection(self) -> Error | None:
        """The instance's first failed check, or ``None`` when every check
        held."""

class Record:
    """A view of a record, or of a variant's selected arm.

    ``record.name`` and ``record["name"]`` give a field's value, and
    ``record["a", 0, "b"]`` the value at a path of names and indices from
    the record. A scalar is an ``int``, ``float``, ``bool`` or ``str``, with
    an exact decimal as an ``int`` in its stored units and a bigint as an
    exact ``int``; a record, array or matrix is another view of the same
    data, which nothing copies.

    An absent optional field is ``None`` as an attribute, while mapping
    access raises ``KeyError`` for it, and ``in``, ``iter`` and ``len``
    count only the present fields. ``"$tag"`` names a variant's tag. The
    class has no public members of its own, so every field is reachable as
    an attribute; the module functions ``fields``, ``tag``, ``schema_of``,
    ``to_python`` and ``narrow`` inspect it.
    """

    def __getattr__(self, name: str, /) -> Any:
        """The value of a field, ``None`` for an absent optional field.

        Raises ``AttributeError`` for an unknown field, a field of an arm
        that is not selected, and a name that starts with two underscores.
        """

    def __getitem__(self, key: str | tuple[PathStep, ...], /) -> Value:
        """The value at a field name or at a path.

        Raises ``KeyError`` for an unknown or absent field, a field of an arm
        that is not selected or a step past an absent value, ``IndexError``
        for an index outside its array or matrix, and ``TypeError`` for a
        step that does not fit the value, such as an index into a record.
        """

    def __contains__(self, key: object, /) -> bool:
        """Whether the record has a present field with this name."""

    def __iter__(self) -> Iterator[str]:
        """The names of the present fields, in field order."""

    def __len__(self) -> int:
        """The number of present fields."""

@final
class Data(Record):
    """The data from one read: the root record of the reader spec's fields.

    It is a ``Record`` with a few methods of its own; a field named like one
    of them is reachable by mapping access. A ``Data`` and its views stay
    valid after the ``Spec``, a later read or the ``Instances`` it came from
    are gone, and threads can share them.
    """

    def project(self, *names: str) -> PlainValue:
        """A copy of the values that a path of field names reaches, with one
        list for each array on the way.

        ``data.project("jobs", "steps", "duration")`` is the durations of each
        job's steps, an empty list for a job without steps. Raises ``KeyError``
        for a name off the schema, and for a path through a variant of more
        than one arm.
        """

    def column(self, *names: str) -> Column:
        """The leaves that a path of field names reaches, gathered into one
        flat buffer with offsets; see ``Column``."""

    def to_dict(self) -> dict[str, PlainValue]:
        """A copy of the record as a ``dict`` from field name to value, in
        field order; see ``to_python``."""

    def to_json(self) -> str:
        """The canonical JSON document, ending in a newline."""

    def to_dzn(
        self, *, max_work: int | None = None, cancellation: CancellationToken | None = None
    ) -> str:
        """The MiniZinc data text of the Specification's dzn section.

        ``max_work`` continues the read's work budget. Raises
        ``gecode_iris.Error`` with ``E-EXPORT-SCHEMA``, ``E-EXPORT-NAME`` or
        ``E-EXPORT-VALUE`` when the data has no dzn form, and
        ``gecode_iris.ResourceStop`` at a limit.
        """

    @property
    def schema(self) -> Schema:
        """The schema of the record."""

    @overload
    def __getitem__(self, key: str | tuple[PathStep, ...], /) -> Value: ...
    @overload
    def __getitem__(self, key: _Handle[_T], /) -> _T:
        """The field of a typed handle, such as
        ``iris.IntField[list[int]]``, as its type says: one list for each
        array its path crosses, and ``None`` at an absent position of a
        ``Maybe`` handle.

        The handle is checked against the schema first: ``KeyError`` for a
        field the data lacks and ``TypeError`` for another value type or
        depth. A handle that is not ``Maybe`` raises ``KeyError`` when the
        field is absent. The lists are copies, as ``project`` makes them;
        records and matrices in them are views.
        """

@final
class Array(Generic[_T]):
    """A view of an array: a sequence of its elements, with ``None`` for an
    absent optional element."""

    def __len__(self) -> int: ...
    @overload
    def __getitem__(self, key: int, /) -> _T:
        """The element at an index, which counts from the end when negative."""

    @overload
    def __getitem__(self, key: slice, /) -> list[_T]:
        """A list of the elements of a slice."""

    @overload
    def __getitem__(self, key: tuple[PathStep, ...], /) -> Value:
        """The value at a path from the array."""

    def __iter__(self) -> Iterator[_T]: ...
    def to_list(self) -> list[PlainValue]:
        """A copy of the array; see ``to_python``."""

    def column(self, *names: str) -> Column:
        """The leaves that a path of field names reaches from each element;
        see ``Column``."""

    def to_numpy(self, dtype: Target | None = None, *, fill: object = None) -> NDArray[Any]:
        """The scalar leaves of the array as a numpy array:
        ``self.column().to_numpy(dtype, fill=fill)``."""

@final
class Matrix(Generic[_T]):
    """A view of a matrix: a sequence of rows.

    The cells are ``int``s for ints, for decimals in their stored units and
    for bigints of any size, or ``float``s. ``matrix[i]`` is a row as a list,
    ``matrix[i:j]`` a list of rows and ``matrix[i, j]`` a cell. A matrix
    keeps its column count when it has no rows.
    """

    @property
    def shape(self) -> tuple[int, int]:
        """The number of rows and of columns."""

    @property
    def strides(self) -> tuple[int, int]:
        """The step between rows and between cells, in cells, row-major."""

    def __len__(self) -> int:
        """The number of rows."""

    @overload
    def __getitem__(self, key: int, /) -> list[_T]:
        """The row at an index, which counts from the end when negative."""

    @overload
    def __getitem__(self, key: slice, /) -> list[list[_T]]:
        """A list of the rows of a slice."""

    @overload
    def __getitem__(self, key: tuple[int, int], /) -> _T:
        """The cell at a row and column."""

    def __iter__(self) -> Iterator[list[_T]]: ...
    def to_list(self) -> list[list[_T]]:
        """A copy of the rows as lists."""

    def to_numpy(self, dtype: Target | None = None) -> NDArray[Any]:
        """The cells as a numpy array of ``shape``; ``dtype`` narrows ints or
        bigints to an integer type, checked as for ``narrow``."""

@final
class Column:
    """The leaves that a path of field names reaches, gathered in one pass.

    The leaves are in the order of ``Data.project``, flat, with ``offsets``
    splitting them into the arrays of each level below the outermost. The
    column owns copies of the leaves and keeps no reference to the read.
    """

    @property
    def names(self) -> tuple[str, ...]:
        """The field names given."""

    @property
    def kind(self) -> Literal["int", "bigint", "float", "bool", "string"]:
        """The leaves' type; an exact decimal is ``"int"`` with ``places``."""

    @property
    def places(self) -> int | None:
        """The decimal places of exact decimal leaves, or ``None``."""

    @property
    def rank(self) -> int:
        """The number of array levels."""

    @property
    def offsets(self) -> tuple[list[int], ...]:
        """For each array level below the outermost, where each array's items
        start, followed by the number of items, so that a ragged row is the
        range between two offsets."""

    @property
    def shape(self) -> tuple[int, ...] | None:
        """The length of each level, or ``None`` when some arrays of a level
        differ in length."""

    @property
    def strides(self) -> tuple[int, ...] | None:
        """The step between items of each level, in leaves, when ``shape`` is
        known."""

    @property
    def mask(self) -> list[bool] | None:
        """Whether each leaf is present, or ``None`` when all are."""

    @property
    def values(self) -> list[int | float | bool | str | None]:
        """The leaves in order, ``None`` for an absent one."""

    def __len__(self) -> int:
        """The number of items of the outermost array."""

    def to_list(self) -> list[PlainValue]:
        """The leaves nested in one list for each array, as ``project`` gives
        them."""

    def to_numpy(self, dtype: Target | None = None, *, fill: object = None) -> NDArray[Any]:
        """The leaves as a numpy array of ``shape``, or flat when ragged.

        Ints and decimals are ``int64``, floats ``float64``, bools ``bool``,
        strings numpy Unicode and bigints ``object``, unless ``dtype`` names an
        integer type to narrow ints or bigints to; a value that does not fit
        raises ``gecode_iris.NarrowingError``. ``fill`` replaces absent
        leaves, which raise ``ValueError`` without it. Raises ``ImportError``
        without numpy.
        """

def fields(record: Record, /) -> tuple[str, ...]:
    """The names of a record's fields, or of a variant's selected arm's, in
    declaration order, absent ones included."""

def tag(record: Record, /) -> str | None:
    """The tag of a variant's selected arm, or ``None`` for a plain record."""

def schema_of(value: Record | Array[Any] | Matrix[Any], /) -> Schema:
    """The schema of a view's value."""

@overload
def to_python(value: Record, /) -> dict[str, PlainValue]:
    """A deep copy of a view as ``dict``s, lists and scalars; a scalar is
    returned as it is.

    A record is a ``dict`` in field order without its absent fields, a
    variant the ``dict`` of its selected arm with the tag at ``"$tag"``
    first, an array a list with ``None`` for an absent element, and a matrix
    a list of rows. The copy shares nothing with the read.
    """

@overload
def to_python(value: Array[Any] | Matrix[Any], /) -> list[PlainValue]: ...
@overload
def to_python(value: _T, /) -> _T: ...
def narrow(container: Record | Array[Any] | Matrix[Any], key: Key, target: Target, /) -> int:
    """The int at ``key`` from ``container``, checked to fit the integer
    ``target``, such as ``"int32"``.

    Raises ``gecode_iris.NarrowingError`` with the value's full path when it
    does not fit, and ``TypeError`` when the value is not an int.
    """

def _handle_values(data: Data, path: Sequence[str], /) -> Any: ...
def run_cli(argv: Sequence[str]) -> int:
    """Run the ``iris`` command line on ``argv``, program name first; return its exit status."""
