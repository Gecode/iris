"""Readers: scalars, matrices and named readers, and the fluent field
statement that a reader finishes."""

from __future__ import annotations

import enum
from collections.abc import Callable, Iterable, Mapping
from typing import TYPE_CHECKING, Any, Generic, TypeVar, cast

from gecode_iris._error import CallSite
from gecode_iris._handle import DEEPEST_STATIC
from gecode_iris.build._expr import Expr, IntExpr, integer, operand
from gecode_iris.build._handle import Field, make
from gecode_iris.build._print import quoted
from gecode_iris.build._site import caller
from gecode_iris.build._state import ATOM, EXPR, SUM, State, Token

if TYPE_CHECKING:
    from gecode_iris.build._scope import Choice, Scope

_R_co = TypeVar("_R_co", covariant=True)
_C = TypeVar("_C")
_O = TypeVar("_O")


class Reader:
    """A reader written without a block: a scalar, a matrix, ``raw``,
    ``chars`` or a named reader. Its class names the value type it reads."""

    __slots__ = ("_arrays", "_tokens", "_value")

    def __init__(self, tokens: tuple[Token, ...], value: str, arrays: int | None = 0) -> None:
        self._tokens = tokens
        self._value = value
        self._arrays = arrays

    def __repr__(self) -> str:
        return f"<{type(self).__name__}>"


class IntReader(Reader):
    """A reader of an ``int``, such as ``ib.int_`` or a range."""

    __slots__ = ()

    def subtract(self, k: object) -> IntReader:
        """``subtract k``: the value read less ``k``."""
        return IntReader(
            (*self._tokens, ("text", " subtract "), ("expr", operand(k, "int"), ATOM)), "int"
        )


class BigIntReader(Reader):
    """A reader of a ``bigint``."""

    __slots__ = ()


class FloatReader(Reader):
    """A reader of a ``float``."""

    __slots__ = ()


class StrReader(Reader):
    """A reader of a ``string``, such as ``ib.word``."""

    __slots__ = ()


class OneOf(StrReader):
    """``one of "a" | "b"``."""

    __slots__ = ()

    def as_indices_from(self, base: int) -> IntReader:
        """``... as indices from b``: the position of the label, counting
        from ``base``."""
        return IntReader((*self._tokens, ("text", f" as indices from {integer(base)}")), "int")


class Decimal(IntReader):
    """``decimal places p``, with an optional bound."""

    __slots__ = ()

    def _bound(self, symbol: str, limit: object) -> IntReader:
        return IntReader(
            (*self._tokens, ("text", f" {symbol} "), ("expr", operand(limit, "int"), SUM)), "int"
        )

    def lt(self, limit: object) -> IntReader:
        """``decimal places p < x``."""
        return self._bound("<", limit)

    def le(self, limit: object) -> IntReader:
        """``decimal places p <= x``."""
        return self._bound("<=", limit)

    def gt(self, limit: object) -> IntReader:
        """``decimal places p > x``."""
        return self._bound(">", limit)

    def ge(self, limit: object) -> IntReader:
        """``decimal places p >= x``."""
        return self._bound(">=", limit)

    def within(self, low: object, high: object = None, *, below: object = None) -> IntReader:
        """``decimal places p in low..high``, or ``in low..<below``."""
        tokens = _range_tokens(low, high, below, "int")
        if low is None or (high is None and below is None):
            raise ValueError("within takes a range with both ends")
        return IntReader((*self._tokens, ("text", " in "), *tokens), "int")


class RecordReader(Reader):
    """A named reader of a record."""

    __slots__ = ()


class MatrixReader(Reader, Generic[_C]):
    """``matrix[rows, columns] cell``, with its layout."""

    __slots__ = ()

    def _with(self, tokens: tuple[Token, ...]) -> MatrixReader[_C]:
        return MatrixReader((*self._tokens, *tokens), self._value)

    def strict(self) -> MatrixReader[_C]:
        """``strict``: each row on its own line."""
        return self._with((("text", " strict"),))

    def wrapped(self) -> MatrixReader[_C]:
        """``wrapped``: rows across lines."""
        return self._with((("text", " wrapped"),))

    def layout(self, path: object) -> MatrixReader[_C]:
        """``layout path``: the packing that a ``layouts`` field names."""
        if not isinstance(path, Expr):
            raise TypeError("layout takes the handle of a layouts field")
        return self._with((("text", " layout "), ("expr", path._ops, ATOM)))


class Array1(Reader, Generic[_R_co]):
    """A reader that adds one array, such as ``chars``."""

    __slots__ = ()


class Array2(Reader, Generic[_R_co]):
    """A named reader that adds two arrays."""

    __slots__ = ()


class Chars(Array1[_R_co]):
    """``chars``: one element per character of a line."""

    __slots__ = ()

    def as_indices_from(self, base: int) -> Array1[IntReader]:
        """``... as indices from b``: each character's position in the
        alphabet, counting from ``base``."""
        return Array1((*self._tokens, ("text", f" as indices from {integer(base)}")), "int", 1)


class DynReader(Reader):
    """A named reader whose handle is a ``DynField``: one that adds more
    than two arrays, or reads a value of no static type."""

    __slots__ = ()


int_ = IntReader((("text", "int"),), "int")
"""``int``."""
float_ = FloatReader((("text", "float"),), "float")
"""``float``."""
bigint = BigIntReader((("text", "bigint"),), "bigint")
"""``bigint``."""
word = StrReader((("text", "word"),), "str")
"""``word``."""
rest = StrReader((("text", "rest"),), "str")
"""``rest``: the rest of the line."""
raw = StrReader((("text", "raw"),), "str")
"""``raw``: the line as it is."""
chars: Chars[StrReader] = Chars((("text", "chars"),), "str", 1)
"""``chars``: the characters of a line."""


def chars_of(alphabet: str) -> Chars[StrReader]:
    """``chars "abc"``: the characters of a line, each one of ``alphabet``."""
    return Chars((("text", f"chars {quoted(alphabet)}"),), "str", 1)


def _range_tokens(low: object, high: object, below: object, kind: str) -> tuple[Token, ...]:
    if high is not None and below is not None:
        raise ValueError("a range takes either high or below, not both")
    tokens: list[Token] = []
    if low is not None:
        tokens.append(("expr", operand(low, kind), SUM))
    tokens.append(("text", "..<" if below is not None else ".."))
    end = below if below is not None else high
    if end is not None:
        tokens.append(("expr", operand(end, kind), SUM))
    return tuple(tokens)


def int_range(low: object = None, high: object = None, *, below: object = None) -> IntReader:
    """An int in a range: ``low..high``, ``low..<below``, or open at either
    end when that bound is ``None``."""
    return IntReader(_range_tokens(low, high, below, "int"), "int")


def float_range(low: object = None, high: object = None, *, below: object = None) -> FloatReader:
    """A float in a range, as ``int_range`` writes it."""
    return FloatReader(_range_tokens(low, high, below, "float"), "float")


def bigint_range(low: object = None, high: object = None, *, below: object = None) -> BigIntReader:
    """A bigint in a range, as ``int_range`` writes it."""
    return BigIntReader(_range_tokens(low, high, below, "bigint"), "bigint")


def decimal(places: int) -> Decimal:
    """``decimal places p``: an exact decimal, read as an int in units of
    ``10^-places``."""
    return Decimal((("text", f"decimal places {integer(places)}"),), "int")


def one_of(*labels: str) -> OneOf:
    """``one of "a" | "b"``: one of the labels, as a string."""
    return OneOf((("text", "one of " + " | ".join(quoted(label) for label in labels)),), "str")


class Packing(enum.Enum):
    """A packing of a matrix layout, named as Iris writes it."""

    FULL = "full"
    LOWER_BY_ROWS = "lower by rows"
    LOWER_BY_COLUMNS = "lower by columns"
    LOWER_DIAGONAL_BY_ROWS = "lower diagonal by rows"
    LOWER_DIAGONAL_BY_COLUMNS = "lower diagonal by columns"
    UPPER_BY_ROWS = "upper by rows"
    UPPER_BY_COLUMNS = "upper by columns"
    UPPER_DIAGONAL_BY_ROWS = "upper diagonal by rows"
    UPPER_DIAGONAL_BY_COLUMNS = "upper diagonal by columns"


def layouts(packings: Mapping[str, Packing] | Iterable[tuple[str, Packing]]) -> StrReader:
    """``layouts { "LABEL" => packing ... }``: a label naming a matrix
    layout."""
    site = caller()
    pairs = cast(
        "Iterable[tuple[str, Packing]]",
        packings.items() if isinstance(packings, Mapping) else packings,
    )
    tokens: list[Token] = [("text", "layouts"), ("open",)]
    for label, packing in pairs:
        if not isinstance(packing, Packing):
            raise TypeError(f"layouts takes ib.Packing values, not {type(packing).__name__}")
        tokens.append(("statement", site))
        tokens.append(("text", f"{quoted(label)} => {packing.value}"))
    tokens.append(("close",))
    return StrReader(tuple(tokens), "str")


def matrix(
    rows: object,
    columns: object,
    cell: Reader,
    *,
    strict: bool = False,
    wrapped: bool = False,
    layout: object = None,
) -> MatrixReader[Any]:
    """``matrix[rows, columns] cell``, with ``strict``, ``wrapped`` or a
    ``layout`` path."""
    if not isinstance(cell, IntReader | FloatReader | BigIntReader):
        raise TypeError("a matrix cell is an int, float or bigint reader")
    value = "matrix_float" if isinstance(cell, FloatReader) else "matrix_int"
    reader: MatrixReader[Any] = MatrixReader(
        (
            ("text", "matrix["),
            ("expr", operand(rows, "int"), EXPR),
            ("text", ", "),
            ("expr", operand(columns, "int"), EXPR),
            ("text", "] "),
            *cell._tokens,
        ),
        value,
    )
    if strict:
        reader = reader.strict()
    if wrapped:
        reader = reader.wrapped()
    if layout is not None:
        reader = reader.layout(layout)
    return reader


_SCALARS: dict[str, type[Reader]] = {
    "int": IntReader,
    "bigint": BigIntReader,
    "float": FloatReader,
    "str": StrReader,
    "record": RecordReader,
    "matrix_int": MatrixReader,
    "matrix_float": MatrixReader,
}


def named(name: str, handle: Field[Any]) -> Reader:
    """The reader a ``type`` defines, of the shape of the handle its body
    returned."""
    tokens: tuple[Token, ...] = (("text", name),)
    depth = handle._depth
    value = handle._value
    if handle._maybe or depth is None or depth > 2 or value not in _SCALARS:
        return DynReader(tokens, "dyn", None)
    if depth == 0:
        return _SCALARS[value](tokens, value, 0)
    return (Array1 if depth == 1 else Array2)(tokens, value, depth)


# Field statements.


class _Named:
    """A named field, ``name: reader``."""

    __slots__ = ("name",)

    def __init__(self, name: str) -> None:
        self.name = name

    def define(self, state: State, home: int, opens: bool, site: CallSite) -> _Inline:
        definition = state.define(home, self.name, "field", site)
        parent = state.scopes[home].record
        own = state.record(parent, self.name) if opens else None
        state.definitions[definition].own = own
        return _Inline(
            state.path(parent, self.name),
            state.origin(definition),
            own if own is not None else parent,
            parent,
        )


class _Discard:
    """A read whose value is not kept, ``_: reader``."""

    __slots__ = ()

    def define(self, state: State, home: int, opens: bool, site: CallSite) -> _Inline | None:
        del site
        if not opens:
            return None
        record = state.record(state.scopes[home].record, "_")
        return _Inline((), ("declared", ()), record, record)


class _Inline:
    """A field defined already, finished by an inner reader: an ``if`` arm,
    an ``after`` arm or a type. ``parent`` is the record that holds it."""

    __slots__ = ("origin", "parent", "path", "record")

    def __init__(self, path: tuple[str, ...], origin: Any, record: int, parent: int) -> None:
        self.path = path
        self.origin = origin
        self.record = record
        self.parent = parent


def deeper(depth: int | None, arrays: int | None) -> int | None:
    """The depth below ``arrays`` more arrays; ``None`` when either is not
    static or the sum is past the deepest static depth."""
    if depth is None or arrays is None or depth + arrays > DEEPEST_STATIC:
        return None
    return depth + arrays


def handle(
    state: State,
    record: int,
    path: tuple[str, ...],
    origin: Any,
    site: CallSite,
    value: str,
    depth: int | None,
    maybe: bool,
) -> Field[Any]:
    """The handle of a field defined in ``record``, kept for ``build()`` to
    check when it is part of the result."""
    field = make(path, origin, value, depth, maybe)
    state.returned_handle(record, path, origin, site, field._value, field._depth, field._maybe)
    return field


class Read(Generic[_O]):
    """A field statement being written, left to right: ``name:``, then
    prefixes such as ``.each(n)`` and ``.line()``, then the reader that
    finishes it. The class names the depth of the field so far."""

    __slots__ = ("_depth", "_home", "_maybe", "_reader", "_scope", "_site", "_state", "_target")

    def __init__(
        self,
        state: State,
        scope: int,
        home: int,
        reader: int,
        site: CallSite,
        target: _Named | _Discard | _Inline | None,
        depth: int | None,
        maybe: bool,
    ) -> None:
        self._state = state
        self._scope = scope
        """The scope that names handles in this statement."""
        self._home = home
        """The scope that receives the field."""
        self._reader = reader
        self._site = site
        self._target = target
        self._depth = depth
        self._maybe = maybe

    @classmethod
    def _begin(
        cls,
        state: State,
        scope: int,
        target: _Named | _Discard,
        site: CallSite,
        text: str,
        depth: int | None,
        maybe: bool,
    ) -> Read[Any]:
        state.check_open(scope, site)
        reader = state.begin_reader(site, scope)
        state.tokens.append(("statement", site))
        state.tokens.append(("text", text))
        made = read_class(depth) if cls is Read else cls
        return made(state, scope, scope, reader, site, target, depth, maybe)

    def __repr__(self) -> str:
        return f"<{type(self).__name__}>"

    def _push(self, tokens: Iterable[Token]) -> None:
        state = self._state
        for token in tokens:
            if token[0] == "expr":
                token = ("expr", state.resolve(self._scope, token[1], self._site), token[2])
            state.tokens.append(token)

    def _take(self) -> _Named | _Discard | _Inline:
        target = self._target
        if target is None:
            raise RuntimeError("this reader is finished already; a reader finishes once")
        self._target = None
        return target

    def _moved(self, arrays: int | None) -> Read[Any]:
        depth = deeper(self._depth, arrays)
        return read_class(depth)(
            self._state,
            self._scope,
            self._home,
            self._reader,
            self._site,
            self._take(),
            depth,
            self._maybe,
        )

    def _prefix(self, tokens: Iterable[Token]) -> Read[Any]:
        if self._target is None:
            self._take()
        self._push(tokens)
        return self._moved(1)

    def each(self, count: object) -> Read[Any]:
        """``[n] reader``: exactly ``n`` elements."""
        return self._prefix((("text", "["), ("expr", operand(count, "int"), EXPR), ("text", "] ")))

    def each_as(self, count: object) -> tuple[Read[Any], IntExpr]:
        """``[n as i] reader``: exactly ``n`` elements, with the index ``i``,
        an int expression, in reach of the element reader."""
        if self._target is None:
            self._take()
        self._push((("text", "["), ("expr", operand(count, "int"), EXPR), ("text", " as ")))
        state = self._state
        scope = state.scope(self._scope, state.scopes[self._scope].record)
        definition = state.define(scope, None, "index", self._site)
        origin = state.origin(definition)
        read = self._moved(1)
        read._scope = scope
        read._push((("expr", (("ref", origin),), ATOM), ("text", "] ")))
        return read, IntExpr((("ref", origin),))

    def count(self, low: object = None, high: object = None, *, below: object = None) -> Read[Any]:
        """``[low..high] reader``: as many elements as the range allows;
        ``below`` is an exclusive end."""
        return self._prefix(
            (("text", "["), *_range_tokens(low, high, below, "int"), ("text", "] "))
        )

    def open(self) -> Read[Any]:
        """``[] reader``: elements until the reader no longer applies."""
        return self._prefix((("text", "[] "),))

    def until_blank(self) -> Read[Any]:
        """``[until blank] reader``."""
        return self._prefix((("text", "[until blank] "),))

    def until_blank_or_eof(self) -> Read[Any]:
        """``[until blank or eof] reader``."""
        return self._prefix((("text", "[until blank or eof] "),))

    def until(self, sentinel: str) -> Read[Any]:
        """``[until "END"] scalar``: scalars up to a sentinel token."""
        return self._prefix((("text", f"[until {quoted(sentinel)}] "),))

    def until_number(self, sentinel: int) -> Read[Any]:
        """``[until -1] scalar``: scalars up to a sentinel number."""
        return self._prefix((("text", f"[until {integer(sentinel)}] "),))

    def until_bigint(self, sentinel: int | str) -> Read[Any]:
        """``[until 0n] scalar``, with a bigint sentinel."""
        return self._prefix(
            (("text", "[until "), ("expr", (("bigint", str(sentinel)),), EXPR), ("text", "] "))
        )

    def line(self) -> Read[Any]:
        """``line reader``: the reader reads one whole line."""
        if self._target is None:
            self._take()
        self._push((("text", "line "),))
        return self

    def _finish(self, value: str, opens: bool) -> tuple[Field[Any] | None, int | None]:
        """Finish the field with a value of ``value`` type at this depth:
        its handle, and the record it opens."""
        target = self._take()
        state = self._state
        state.finish_reader(self._reader)
        site = self._site
        if isinstance(target, _Named):
            inline = target.define(state, self._home, opens, site)
            out = handle(
                state,
                inline.parent,
                inline.path,
                inline.origin,
                site,
                value,
                self._depth,
                self._maybe,
            )
            return out, inline.record if opens else None
        if isinstance(target, _Discard):
            discarded = target.define(state, self._home, opens, site)
            return None, discarded.record if discarded is not None else None
        out = handle(
            state, target.record, target.path, target.origin, site, value, self._depth, self._maybe
        )
        return out, target.record if opens else None

    def read(self, reader: Reader) -> Any:
        """Finish with a reader written without a block: a scalar, a matrix,
        ``raw``, ``chars`` or a named reader."""
        if not isinstance(reader, Reader):
            raise TypeError(f"read takes a reader, such as ib.int_, not {type(reader).__name__}")
        if self._target is None:
            self._take()
        self._push(reader._tokens)
        moved = self._moved(reader._arrays)
        return moved._finish(reader._value, False)[0]

    def block(self) -> Scope[Any]:
        """``{ ... }``: a block of statements, one record, entered with
        ``with``. Its ``record`` is the handle of this field."""
        from gecode_iris.build._scope import Scope

        return Scope._opened(self, (), False, True, self._depth)

    def pattern(self) -> Scope[Any]:
        """``line "pattern"``: one line matched against a pattern, whose
        captures are the fields of the record. Give the pattern with
        ``pattern`` in the block."""
        from gecode_iris.build._scope import Scope

        return Scope._opened(self, (("text", "line "),), True, False, self._depth)

    def keyed(self, count: object, by: str, base: int) -> Scope[Any]:
        """``keyed n by NAME from b line { ... }``: ``n`` rows, placed by the
        key field ``by`` counting from ``base``."""
        from gecode_iris.build._scope import Scope, checked_name

        checked_name(self._state, by, self._site)
        opened = (
            ("text", "keyed "),
            ("expr", operand(count, "int"), ATOM),
            ("text", f" by {by} from {integer(base)} line"),
        )
        if self._target is None:
            self._take()
        moved = self._moved(1)
        return Scope._opened(moved, opened, False, True, moved._depth)

    def choice(self) -> Choice[Any]:
        """``choice { ... }``: the first branch that matches, entered with
        ``with``. Its fields belong to the branch, so their handles are
        ``Maybe``."""
        from gecode_iris.build._scope import choice_class

        return choice_class(self._depth)(self)

    def if_(
        self,
        condition: object,
        then: Callable[[Read[Any]], Any],
        otherwise: Callable[[Read[Any]], Any],
    ) -> tuple[Any, Any]:
        """``if cond then A else B``. Each function finishes the same field
        and returns its handle as that arm reads it."""
        self._push(
            (("text", "if "), ("expr", operand(condition, "bool"), EXPR), ("text", " then "))
        )
        target = self._take()
        state = self._state
        state.finish_reader(self._reader)
        site = self._site
        if isinstance(target, _Inline):
            inline = target
        else:
            defined = target.define(state, self._home, True, site)
            assert defined is not None
            inline = defined

        def branch() -> Read[Any]:
            reader = state.begin_reader(site, self._scope)
            return read_class(self._depth)(
                state, self._scope, self._scope, reader, site, inline, self._depth, self._maybe
            )

        first = then(branch())
        state.tokens.append(("text", " else "))
        second = otherwise(branch())
        return first, second


class Read0(Read[_O]):
    """A field statement at depth 0."""

    __slots__ = ()


class Read1(Read[_O]):
    """A field statement below 1 array."""

    __slots__ = ()


class Read2(Read[_O]):
    """A field statement below 2 arrays."""

    __slots__ = ()


class Read3(Read[_O]):
    """A field statement below 3 arrays."""

    __slots__ = ()


class Read4(Read[_O]):
    """A field statement below 4 arrays."""

    __slots__ = ()


class Read5(Read[_O]):
    """A field statement below 5 arrays."""

    __slots__ = ()


class Read6(Read[_O]):
    """A field statement below 6 arrays."""

    __slots__ = ()


class Read7(Read[_O]):
    """A field statement below 7 arrays."""

    __slots__ = ()


class Read8(Read[_O]):
    """A field statement below 8 arrays."""

    __slots__ = ()


class ReadN(Read[_O]):
    """A field statement below more than 8 arrays, whose handles are
    ``DynField``."""

    __slots__ = ()


class DiscardRead(Read[None]):
    """A read whose value is not kept, ``_: reader``. Its prefixes keep this
    class, and its blocks give ``DynField`` handles, which the result does
    not hold."""

    __slots__ = ()

    def _moved(self, arrays: int | None) -> Read[Any]:
        del arrays
        return DiscardRead(
            self._state,
            self._scope,
            self._home,
            self._reader,
            self._site,
            self._take(),
            None,
            True,
        )


_READS: tuple[type[Read[Any]], ...] = (
    Read0,
    Read1,
    Read2,
    Read3,
    Read4,
    Read5,
    Read6,
    Read7,
    Read8,
)


def read_class(depth: int | None) -> type[Read[Any]]:
    return ReadN if depth is None else _READS[depth]
