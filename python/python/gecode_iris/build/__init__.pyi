# The overloads of a handle's depth overlap only in handles whose value is
# None, which no field reads, so the type checkers' overlap reports are off.
# mypy: disable-error-code="overload-overlap"
# pyright: reportOverlappingOverload=false

"""Build Iris 1.0 reader specs in Python, with typed handles to their fields.

A ``SpecBuilder`` records statements that read like the text they print:
``s.field("jobs").each(n).line().block()``, entered with ``with``, is
``jobs: [n] line { ... }``. Each field statement returns a handle whose type
says what ``data[handle]`` returns: ``IntField[list[int]]`` reads a
``list[int]``, with one list for each array its path crosses, and
``IntField[list[int | None] | None]`` one whose positions a successful read
can leave absent.

A block's class names its depth, ``Scope0`` to ``Scope8``, and its type
argument its presence: ``Required`` when its fields have a value on every
successful read and ``Maybe`` when they may not, as in a choice branch. Below
more than eight arrays, ``ScopeN`` gives ``DynField`` handles.

Python operators build Iris expressions, except for division and remainder,
which are ``div`` and ``rem``, and the logical operators, which are ``&``,
``|`` and ``~``. ``bool()`` of an expression is an error. Line patterns are
tuples of text and parts on every version, and t-strings on Python 3.14 and
later.

``build()`` raises ``BuildError`` at the call site of the first statement
that failed, whether the builder found the mistake, the language rejected
the text, or a handle does not fit its field. Errors while reading a built
spec name the call site of their statement in ``Error.call_site``.

This stub is written by ``scripts/build-stub.py``; edit that script and
``scripts/build-stub.pyi.in``, not this file.
"""

import enum
import sys
from collections.abc import Callable, Iterable, Mapping, Sequence
from types import TracebackType
from typing import Any, Generic, NoReturn, TypeAlias, TypeVar, overload

from typing_extensions import Self

import gecode_iris._handle as _data
from gecode_iris._error import CallSite as CallSite
from gecode_iris._native import Library, Spec
from gecode_iris._native import Matrix as Matrix
from gecode_iris._native import Record as Record
from gecode_iris.build._error import BuildError as BuildError
from gecode_iris.build._error import BuildErrorKind as BuildErrorKind

_T_co = TypeVar("_T_co", covariant=True)
_R_co = TypeVar("_R_co", covariant=True)
_C = TypeVar("_C", int, float)
_O = TypeVar("_O")
_P = TypeVar("_P")
_A = TypeVar("_A")
_B = TypeVar("_B")
_E = TypeVar("_E", bound=Expr)
_F = TypeVar("_F", bound=Field[Any])
_Fn = TypeVar("_Fn", bound=Callable[..., Any])

Required: TypeAlias = NoReturn
"""The presence of a handle whose field has a value on every successful read:
``Scope0[Required]`` and ``int``, not ``int | None``."""

Maybe: TypeAlias = None
"""The presence of a handle whose field a successful read can leave absent:
``Scope0[Maybe]`` and ``int | None``."""

# Expressions

_Int: TypeAlias = IntExpr | DynExpr | int
_BigInt: TypeAlias = BigIntExpr | DynExpr | int
_Float: TypeAlias = FloatExpr | DynExpr | float
_Str: TypeAlias = StrExpr | DynExpr | str
_Bool: TypeAlias = BoolExpr | DynExpr | bool
_Value: TypeAlias = Expr | int | float | str

class Expr:
    """An Iris expression. Operators build larger expressions; ``bool()`` is
    an error, so that a comparison is never taken for a Python condition."""

    def __bool__(self) -> NoReturn: ...
    def __hash__(self) -> int: ...
    def dynamic(self) -> DynExpr:
        """This expression with its value type left to the reader spec."""

class IntExpr(Expr):
    """An expression of Iris type ``int``."""

    def at(self, index: _Int) -> IntExpr:
        """``self[index]``: an element of an array."""

    def __add__(self, other: _Int) -> IntExpr: ...
    def __radd__(self, other: int) -> IntExpr: ...
    def __sub__(self, other: _Int) -> IntExpr: ...
    def __rsub__(self, other: int) -> IntExpr: ...
    def __mul__(self, other: _Int) -> IntExpr: ...
    def __rmul__(self, other: int) -> IntExpr: ...
    def __neg__(self) -> IntExpr: ...
    def __lt__(self, other: _Int) -> BoolExpr: ...
    def __le__(self, other: _Int) -> BoolExpr: ...
    def __gt__(self, other: _Int) -> BoolExpr: ...
    def __ge__(self, other: _Int) -> BoolExpr: ...
    def __eq__(self, other: _Int) -> BoolExpr: ...  # type: ignore[override]  # ty: ignore[invalid-method-override]
    def __ne__(self, other: _Int) -> BoolExpr: ...  # type: ignore[override]  # ty: ignore[invalid-method-override]

class BigIntExpr(Expr):
    """An expression of Iris type ``bigint``."""

    def at(self, index: _Int) -> BigIntExpr:
        """``self[index]``: an element of an array."""

    def __add__(self, other: _BigInt) -> BigIntExpr: ...
    def __radd__(self, other: int) -> BigIntExpr: ...
    def __sub__(self, other: _BigInt) -> BigIntExpr: ...
    def __rsub__(self, other: int) -> BigIntExpr: ...
    def __neg__(self) -> BigIntExpr: ...
    def __lt__(self, other: _BigInt) -> BoolExpr: ...
    def __le__(self, other: _BigInt) -> BoolExpr: ...
    def __gt__(self, other: _BigInt) -> BoolExpr: ...
    def __ge__(self, other: _BigInt) -> BoolExpr: ...
    def __eq__(self, other: _BigInt) -> BoolExpr: ...  # type: ignore[override]  # ty: ignore[invalid-method-override]
    def __ne__(self, other: _BigInt) -> BoolExpr: ...  # type: ignore[override]  # ty: ignore[invalid-method-override]

class FloatExpr(Expr):
    """An expression of Iris type ``float``."""

    def at(self, index: _Int) -> FloatExpr:
        """``self[index]``: an element of an array."""

    def __add__(self, other: _Float) -> FloatExpr: ...
    def __radd__(self, other: float) -> FloatExpr: ...
    def __sub__(self, other: _Float) -> FloatExpr: ...
    def __rsub__(self, other: float) -> FloatExpr: ...
    def __mul__(self, other: _Float) -> FloatExpr: ...
    def __rmul__(self, other: float) -> FloatExpr: ...
    def __neg__(self) -> FloatExpr: ...
    def __lt__(self, other: _Float) -> BoolExpr: ...
    def __le__(self, other: _Float) -> BoolExpr: ...
    def __gt__(self, other: _Float) -> BoolExpr: ...
    def __ge__(self, other: _Float) -> BoolExpr: ...
    def __eq__(self, other: _Float) -> BoolExpr: ...  # type: ignore[override]  # ty: ignore[invalid-method-override]
    def __ne__(self, other: _Float) -> BoolExpr: ...  # type: ignore[override]  # ty: ignore[invalid-method-override]

class BoolExpr(Expr):
    """An expression of Iris type ``bool``. ``&``, ``|`` and ``~`` are
    ``&&``, ``||`` and ``!``."""

    def at(self, index: _Int) -> BoolExpr:
        """``self[index]``: an element of an array."""

    def __and__(self, other: _Bool) -> BoolExpr: ...
    def __rand__(self, other: bool) -> BoolExpr: ...
    def __or__(self, other: _Bool) -> BoolExpr: ...
    def __ror__(self, other: bool) -> BoolExpr: ...
    def __invert__(self) -> BoolExpr: ...
    def __eq__(self, other: _Bool) -> BoolExpr: ...  # type: ignore[override]  # ty: ignore[invalid-method-override]
    def __ne__(self, other: _Bool) -> BoolExpr: ...  # type: ignore[override]  # ty: ignore[invalid-method-override]

class StrExpr(Expr):
    """An expression of Iris type ``string``."""

    def at(self, index: _Int) -> StrExpr:
        """``self[index]``: an element of an array."""

    def __lt__(self, other: _Str) -> BoolExpr: ...
    def __le__(self, other: _Str) -> BoolExpr: ...
    def __gt__(self, other: _Str) -> BoolExpr: ...
    def __ge__(self, other: _Str) -> BoolExpr: ...
    def __eq__(self, other: _Str) -> BoolExpr: ...  # type: ignore[override]  # ty: ignore[invalid-method-override]
    def __ne__(self, other: _Str) -> BoolExpr: ...  # type: ignore[override]  # ty: ignore[invalid-method-override]

class RecordExpr(Expr):
    """A record or a variant, with fields and tags."""

    def at(self, index: _Int) -> RecordExpr:
        """``self[index]``: an element of an array."""

    def is_(self, tag: str) -> BoolExpr:
        """``self is tag``: whether a variant has the arm ``tag``."""

    @overload
    def get(self, field: IntField[Any]) -> IntExpr: ...
    @overload
    def get(self, field: BigIntField[Any]) -> BigIntExpr: ...
    @overload
    def get(self, field: FloatField[Any]) -> FloatExpr: ...
    @overload
    def get(self, field: BoolField[Any]) -> BoolExpr: ...
    @overload
    def get(self, field: StrField[Any]) -> StrExpr: ...
    @overload
    def get(self, field: RecordField[Any]) -> RecordExpr: ...
    @overload
    def get(self, field: MatrixField[Any] | DynField) -> DynExpr:
        """``self.path``: the path from this record to ``field``'s
        definition."""

    def member(self, name: str) -> DynExpr:
        """``self.name``, for a field that has no handle here."""

class DynExpr(Expr):
    """An expression whose value type is left to the reader spec. It takes
    the place of an expression of any type."""

    def at(self, index: _Int) -> DynExpr:
        """``self[index]``: an element of an array, or a row of a matrix."""

    def is_(self, tag: str) -> BoolExpr:
        """``self is tag``: whether a variant has the arm ``tag``."""

    def get(self, field: Field[Any]) -> DynExpr:
        """``self.path``: the path from this record to ``field``'s
        definition."""

    def member(self, name: str) -> DynExpr:
        """``self.name``, for a field that has no handle here."""

    def __add__(self, other: _Value) -> DynExpr: ...
    def __radd__(self, other: float) -> DynExpr: ...
    def __sub__(self, other: _Value) -> DynExpr: ...
    def __rsub__(self, other: float) -> DynExpr: ...
    def __mul__(self, other: _Value) -> DynExpr: ...
    def __rmul__(self, other: float) -> DynExpr: ...
    def __neg__(self) -> DynExpr: ...
    def __and__(self, other: _Bool) -> BoolExpr: ...
    def __rand__(self, other: bool) -> BoolExpr: ...
    def __or__(self, other: _Bool) -> BoolExpr: ...
    def __ror__(self, other: bool) -> BoolExpr: ...
    def __invert__(self) -> BoolExpr: ...
    def __lt__(self, other: _Value) -> BoolExpr: ...
    def __le__(self, other: _Value) -> BoolExpr: ...
    def __gt__(self, other: _Value) -> BoolExpr: ...
    def __ge__(self, other: _Value) -> BoolExpr: ...
    def __eq__(self, other: _Value) -> BoolExpr: ...  # type: ignore[override]  # ty: ignore[invalid-method-override]
    def __ne__(self, other: _Value) -> BoolExpr: ...  # type: ignore[override]  # ty: ignore[invalid-method-override]

@overload
def lit(value: bool) -> BoolExpr: ...  # pyright: ignore[reportOverlappingOverload]
@overload
def lit(value: int) -> IntExpr: ...
@overload
def lit(value: float) -> FloatExpr: ...
@overload
def lit(value: str) -> StrExpr:
    """A literal: ``lit(3)``, ``lit(1.5)``, ``lit("x")`` or ``lit(True)``."""

def big(digits: int | str) -> BigIntExpr:
    """A bigint literal from an ``int`` or from its decimal digits, with an
    optional leading ``-``. It prints with the ``n`` suffix."""

@overload
def library(namespace: str, name: str) -> DynExpr: ...
@overload
def library(namespace: str, name: str, kind: type[_E]) -> _E:
    """The constant ``name`` of the host library ``namespace``, as
    ``namespace.name``, an expression of class ``kind``, such as
    ``ib.IntExpr``. ``build(libraries=...)`` checks the constant's type."""

def name(text: str) -> DynExpr:
    """A name written as given, for a binding that has no handle here, such
    as a section arm that a condition names before its declaration."""

def size(value: Expr) -> IntExpr:
    """``size(x)``: the number of elements, matrix rows or characters."""

def distinct(value: Expr) -> BoolExpr:
    """``distinct(x)``."""

def present(value: Expr) -> BoolExpr:
    """``present(x)``."""

@overload
def sum(value: IntExpr) -> IntExpr: ...
@overload
def sum(value: BigIntExpr) -> BigIntExpr: ...
@overload
def sum(value: FloatExpr) -> FloatExpr: ...
@overload
def sum(value: DynExpr) -> DynExpr:
    """``sum(x)``."""

@overload
def min(value: IntExpr) -> IntExpr: ...
@overload
def min(value: BigIntExpr) -> BigIntExpr: ...
@overload
def min(value: FloatExpr) -> FloatExpr: ...
@overload
def min(value: StrExpr) -> StrExpr: ...
@overload
def min(value: DynExpr) -> DynExpr:
    """``min(x)``."""

@overload
def max(value: IntExpr) -> IntExpr: ...
@overload
def max(value: BigIntExpr) -> BigIntExpr: ...
@overload
def max(value: FloatExpr) -> FloatExpr: ...
@overload
def max(value: StrExpr) -> StrExpr: ...
@overload
def max(value: DynExpr) -> DynExpr:
    """``max(x)``."""

@overload
def flatten(value: IntExpr) -> IntExpr: ...
@overload
def flatten(value: BigIntExpr) -> BigIntExpr: ...
@overload
def flatten(value: FloatExpr) -> FloatExpr: ...
@overload
def flatten(value: BoolExpr) -> BoolExpr: ...
@overload
def flatten(value: StrExpr) -> StrExpr: ...
@overload
def flatten(value: RecordExpr) -> RecordExpr: ...
@overload
def flatten(value: DynExpr) -> DynExpr:
    """``flatten(x)``."""

def floor(value: _Float) -> IntExpr:
    """``floor(x)``."""

def ceil(value: _Float) -> IntExpr:
    """``ceil(x)``."""

def round(value: _Float) -> IntExpr:
    """``round(x)``."""

@overload
def div(left: IntExpr | int, right: _Int) -> IntExpr: ...
@overload
def div(left: FloatExpr | float, right: _Float) -> FloatExpr: ...
@overload
def div(left: DynExpr, right: _Value) -> DynExpr:
    """``left / right``: Iris division, which truncates for ints."""

@overload
def rem(left: IntExpr | int, right: _Int) -> IntExpr: ...
@overload
def rem(left: DynExpr, right: _Value) -> DynExpr:
    """``left % right``: the Iris remainder."""

class Over(Generic[_E]):
    """A comprehension being written: ``f(x in domain where filter: body)``,
    finished by ``all``, ``any`` or ``sum``. The functions it takes get the
    binder, an expression of the domain's value type."""

    def named(self, name: str) -> Over[_E]:
        """Name the binder in the text. By default it gets a fresh name."""

    def filter(self, predicate: Callable[[_E], _Bool]) -> Over[_E]:
        """Keep only the elements for which ``predicate`` holds: ``where p``."""

    def all(self, predicate: Callable[[_E], _Bool]) -> BoolExpr:
        """``all(x in xs: p)``."""

    def any(self, predicate: Callable[[_E], _Bool]) -> BoolExpr:
        """``any(x in xs: p)``."""

    @overload
    def sum(self, body: Callable[[_E], IntExpr]) -> IntExpr: ...
    @overload
    def sum(self, body: Callable[[_E], BigIntExpr]) -> BigIntExpr: ...
    @overload
    def sum(self, body: Callable[[_E], FloatExpr]) -> FloatExpr: ...
    @overload
    def sum(self, body: Callable[[_E], DynExpr]) -> DynExpr:
        """``sum(x in xs: e)``."""

@overload
def over(domain: IntExpr) -> Over[IntExpr]: ...
@overload
def over(domain: BigIntExpr) -> Over[BigIntExpr]: ...
@overload
def over(domain: FloatExpr) -> Over[FloatExpr]: ...
@overload
def over(domain: BoolExpr) -> Over[BoolExpr]: ...
@overload
def over(domain: StrExpr) -> Over[StrExpr]: ...
@overload
def over(domain: RecordExpr) -> Over[RecordExpr]: ...
@overload
def over(domain: DynExpr) -> Over[DynExpr]:
    """A comprehension over the elements of ``domain``."""

# Handles

class Field(_data.Field[_T_co]):
    """A builder's handle: a typed handle that is also an expression of the
    builder that made it. ``data[handle]`` reads its value, of type
    ``_T_co``, as it reads a handle of ``gecode_iris``. A handle that
    ``gecode_iris.declared`` makes comes from no builder, so no builder takes
    it."""

    def dynamic(self) -> DynField:
        """The same field, with its value type and depth left to the data. It
        reads a field whose choice arms give it different value types or
        depths."""

class IntField(IntExpr, _data.IntField[_T_co], Field[_T_co]):
    """A handle of an ``int`` or decimal field."""

    def dynamic(self) -> DynField: ...

class BigIntField(BigIntExpr, _data.BigIntField[_T_co], Field[_T_co]):
    """A handle of a ``bigint`` field."""

    def dynamic(self) -> DynField: ...

class FloatField(FloatExpr, _data.FloatField[_T_co], Field[_T_co]):
    """A handle of a ``float`` field."""

    def dynamic(self) -> DynField: ...

class BoolField(BoolExpr, _data.BoolField[_T_co], Field[_T_co]):
    """A handle of a ``bool`` field."""

    def dynamic(self) -> DynField: ...

class StrField(StrExpr, _data.StrField[_T_co], Field[_T_co]):
    """A handle of a ``string`` field."""

    def dynamic(self) -> DynField: ...

class RecordField(RecordExpr, _data.RecordField[_T_co], Field[_T_co]):
    """A handle of a record or variant field, which reads ``Record`` views."""

    def dynamic(self) -> DynField: ...

class MatrixField(DynExpr, _data.MatrixField[_T_co], Field[_T_co]):
    """A handle of a matrix field, which reads ``Matrix`` views. In an
    expression its value type is left to the reader spec."""

    def dynamic(self) -> DynField: ...

class DynField(DynExpr, _data.DynField, Field[Any]):
    """A handle whose value type or depth is left to the data: variant arms
    that disagree, or more than eight arrays."""

    def dynamic(self) -> DynField: ...

@overload
def maybe(
    field: IntField[list[list[list[list[list[list[list[list[int]]]]]]]]], /
) -> IntField[
    list[
        list[
            list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ]
    | None
]: ...
@overload
def maybe(
    field: IntField[
        list[
            list[
                list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ],
    /,
) -> IntField[
    list[
        list[
            list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ]
    | None
]: ...
@overload
def maybe(
    field: IntField[list[list[list[list[list[list[list[int]]]]]]]], /
) -> IntField[
    list[list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None]
    | None
]: ...
@overload
def maybe(
    field: IntField[
        list[
            list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ],
    /,
) -> IntField[
    list[list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None]
    | None
]: ...
@overload
def maybe(
    field: IntField[list[list[list[list[list[list[int]]]]]]], /
) -> IntField[
    list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: IntField[
        list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
    ],
    /,
) -> IntField[
    list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: IntField[list[list[list[list[list[int]]]]]], /
) -> IntField[list[list[list[list[list[int | None] | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: IntField[list[list[list[list[list[int | None] | None] | None] | None] | None] | None], /
) -> IntField[list[list[list[list[list[int | None] | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: IntField[list[list[list[list[int]]]]], /
) -> IntField[list[list[list[list[int | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: IntField[list[list[list[list[int | None] | None] | None] | None] | None], /
) -> IntField[list[list[list[list[int | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: IntField[list[list[list[int]]]], /
) -> IntField[list[list[list[int | None] | None] | None] | None]: ...
@overload
def maybe(
    field: IntField[list[list[list[int | None] | None] | None] | None], /
) -> IntField[list[list[list[int | None] | None] | None] | None]: ...
@overload
def maybe(
    field: IntField[list[list[int]]], /
) -> IntField[list[list[int | None] | None] | None]: ...
@overload
def maybe(
    field: IntField[list[list[int | None] | None] | None], /
) -> IntField[list[list[int | None] | None] | None]: ...
@overload
def maybe(field: IntField[list[int]], /) -> IntField[list[int | None] | None]: ...
@overload
def maybe(field: IntField[list[int | None] | None], /) -> IntField[list[int | None] | None]: ...
@overload
def maybe(field: IntField[int], /) -> IntField[int | None]: ...
@overload
def maybe(field: IntField[int | None], /) -> IntField[int | None]: ...
@overload
def maybe(
    field: BigIntField[list[list[list[list[list[list[list[list[int]]]]]]]]], /
) -> BigIntField[
    list[
        list[
            list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ]
    | None
]: ...
@overload
def maybe(
    field: BigIntField[
        list[
            list[
                list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ],
    /,
) -> BigIntField[
    list[
        list[
            list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ]
    | None
]: ...
@overload
def maybe(
    field: BigIntField[list[list[list[list[list[list[list[int]]]]]]]], /
) -> BigIntField[
    list[list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None]
    | None
]: ...
@overload
def maybe(
    field: BigIntField[
        list[
            list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ],
    /,
) -> BigIntField[
    list[list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None]
    | None
]: ...
@overload
def maybe(
    field: BigIntField[list[list[list[list[list[list[int]]]]]]], /
) -> BigIntField[
    list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: BigIntField[
        list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
    ],
    /,
) -> BigIntField[
    list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: BigIntField[list[list[list[list[list[int]]]]]], /
) -> BigIntField[list[list[list[list[list[int | None] | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: BigIntField[list[list[list[list[list[int | None] | None] | None] | None] | None] | None],
    /,
) -> BigIntField[list[list[list[list[list[int | None] | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: BigIntField[list[list[list[list[int]]]]], /
) -> BigIntField[list[list[list[list[int | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: BigIntField[list[list[list[list[int | None] | None] | None] | None] | None], /
) -> BigIntField[list[list[list[list[int | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: BigIntField[list[list[list[int]]]], /
) -> BigIntField[list[list[list[int | None] | None] | None] | None]: ...
@overload
def maybe(
    field: BigIntField[list[list[list[int | None] | None] | None] | None], /
) -> BigIntField[list[list[list[int | None] | None] | None] | None]: ...
@overload
def maybe(
    field: BigIntField[list[list[int]]], /
) -> BigIntField[list[list[int | None] | None] | None]: ...
@overload
def maybe(
    field: BigIntField[list[list[int | None] | None] | None], /
) -> BigIntField[list[list[int | None] | None] | None]: ...
@overload
def maybe(field: BigIntField[list[int]], /) -> BigIntField[list[int | None] | None]: ...
@overload
def maybe(
    field: BigIntField[list[int | None] | None], /
) -> BigIntField[list[int | None] | None]: ...
@overload
def maybe(field: BigIntField[int], /) -> BigIntField[int | None]: ...
@overload
def maybe(field: BigIntField[int | None], /) -> BigIntField[int | None]: ...
@overload
def maybe(
    field: FloatField[list[list[list[list[list[list[list[list[float]]]]]]]]], /
) -> FloatField[
    list[
        list[
            list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ]
    | None
]: ...
@overload
def maybe(
    field: FloatField[
        list[
            list[
                list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ],
    /,
) -> FloatField[
    list[
        list[
            list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ]
    | None
]: ...
@overload
def maybe(
    field: FloatField[list[list[list[list[list[list[list[float]]]]]]]], /
) -> FloatField[
    list[list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None] | None]
    | None
]: ...
@overload
def maybe(
    field: FloatField[
        list[
            list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ],
    /,
) -> FloatField[
    list[list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None] | None]
    | None
]: ...
@overload
def maybe(
    field: FloatField[list[list[list[list[list[list[float]]]]]]], /
) -> FloatField[
    list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: FloatField[
        list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None] | None
    ],
    /,
) -> FloatField[
    list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: FloatField[list[list[list[list[list[float]]]]]], /
) -> FloatField[list[list[list[list[list[float | None] | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: FloatField[
        list[list[list[list[list[float | None] | None] | None] | None] | None] | None
    ],
    /,
) -> FloatField[list[list[list[list[list[float | None] | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: FloatField[list[list[list[list[float]]]]], /
) -> FloatField[list[list[list[list[float | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: FloatField[list[list[list[list[float | None] | None] | None] | None] | None], /
) -> FloatField[list[list[list[list[float | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: FloatField[list[list[list[float]]]], /
) -> FloatField[list[list[list[float | None] | None] | None] | None]: ...
@overload
def maybe(
    field: FloatField[list[list[list[float | None] | None] | None] | None], /
) -> FloatField[list[list[list[float | None] | None] | None] | None]: ...
@overload
def maybe(
    field: FloatField[list[list[float]]], /
) -> FloatField[list[list[float | None] | None] | None]: ...
@overload
def maybe(
    field: FloatField[list[list[float | None] | None] | None], /
) -> FloatField[list[list[float | None] | None] | None]: ...
@overload
def maybe(field: FloatField[list[float]], /) -> FloatField[list[float | None] | None]: ...
@overload
def maybe(
    field: FloatField[list[float | None] | None], /
) -> FloatField[list[float | None] | None]: ...
@overload
def maybe(field: FloatField[float], /) -> FloatField[float | None]: ...
@overload
def maybe(field: FloatField[float | None], /) -> FloatField[float | None]: ...
@overload
def maybe(
    field: BoolField[list[list[list[list[list[list[list[list[bool]]]]]]]]], /
) -> BoolField[
    list[
        list[
            list[list[list[list[list[list[bool | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ]
    | None
]: ...
@overload
def maybe(
    field: BoolField[
        list[
            list[
                list[list[list[list[list[list[bool | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ],
    /,
) -> BoolField[
    list[
        list[
            list[list[list[list[list[list[bool | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ]
    | None
]: ...
@overload
def maybe(
    field: BoolField[list[list[list[list[list[list[list[bool]]]]]]]], /
) -> BoolField[
    list[list[list[list[list[list[list[bool | None] | None] | None] | None] | None] | None] | None]
    | None
]: ...
@overload
def maybe(
    field: BoolField[
        list[
            list[list[list[list[list[list[bool | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ],
    /,
) -> BoolField[
    list[list[list[list[list[list[list[bool | None] | None] | None] | None] | None] | None] | None]
    | None
]: ...
@overload
def maybe(
    field: BoolField[list[list[list[list[list[list[bool]]]]]]], /
) -> BoolField[
    list[list[list[list[list[list[bool | None] | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: BoolField[
        list[list[list[list[list[list[bool | None] | None] | None] | None] | None] | None] | None
    ],
    /,
) -> BoolField[
    list[list[list[list[list[list[bool | None] | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: BoolField[list[list[list[list[list[bool]]]]]], /
) -> BoolField[list[list[list[list[list[bool | None] | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: BoolField[list[list[list[list[list[bool | None] | None] | None] | None] | None] | None],
    /,
) -> BoolField[list[list[list[list[list[bool | None] | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: BoolField[list[list[list[list[bool]]]]], /
) -> BoolField[list[list[list[list[bool | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: BoolField[list[list[list[list[bool | None] | None] | None] | None] | None], /
) -> BoolField[list[list[list[list[bool | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: BoolField[list[list[list[bool]]]], /
) -> BoolField[list[list[list[bool | None] | None] | None] | None]: ...
@overload
def maybe(
    field: BoolField[list[list[list[bool | None] | None] | None] | None], /
) -> BoolField[list[list[list[bool | None] | None] | None] | None]: ...
@overload
def maybe(
    field: BoolField[list[list[bool]]], /
) -> BoolField[list[list[bool | None] | None] | None]: ...
@overload
def maybe(
    field: BoolField[list[list[bool | None] | None] | None], /
) -> BoolField[list[list[bool | None] | None] | None]: ...
@overload
def maybe(field: BoolField[list[bool]], /) -> BoolField[list[bool | None] | None]: ...
@overload
def maybe(field: BoolField[list[bool | None] | None], /) -> BoolField[list[bool | None] | None]: ...
@overload
def maybe(field: BoolField[bool], /) -> BoolField[bool | None]: ...
@overload
def maybe(field: BoolField[bool | None], /) -> BoolField[bool | None]: ...
@overload
def maybe(
    field: StrField[list[list[list[list[list[list[list[list[str]]]]]]]]], /
) -> StrField[
    list[
        list[
            list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ]
    | None
]: ...
@overload
def maybe(
    field: StrField[
        list[
            list[
                list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ],
    /,
) -> StrField[
    list[
        list[
            list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ]
    | None
]: ...
@overload
def maybe(
    field: StrField[list[list[list[list[list[list[list[str]]]]]]]], /
) -> StrField[
    list[list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None] | None]
    | None
]: ...
@overload
def maybe(
    field: StrField[
        list[
            list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ],
    /,
) -> StrField[
    list[list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None] | None]
    | None
]: ...
@overload
def maybe(
    field: StrField[list[list[list[list[list[list[str]]]]]]], /
) -> StrField[
    list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: StrField[
        list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None] | None
    ],
    /,
) -> StrField[
    list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: StrField[list[list[list[list[list[str]]]]]], /
) -> StrField[list[list[list[list[list[str | None] | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: StrField[list[list[list[list[list[str | None] | None] | None] | None] | None] | None], /
) -> StrField[list[list[list[list[list[str | None] | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: StrField[list[list[list[list[str]]]]], /
) -> StrField[list[list[list[list[str | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: StrField[list[list[list[list[str | None] | None] | None] | None] | None], /
) -> StrField[list[list[list[list[str | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: StrField[list[list[list[str]]]], /
) -> StrField[list[list[list[str | None] | None] | None] | None]: ...
@overload
def maybe(
    field: StrField[list[list[list[str | None] | None] | None] | None], /
) -> StrField[list[list[list[str | None] | None] | None] | None]: ...
@overload
def maybe(
    field: StrField[list[list[str]]], /
) -> StrField[list[list[str | None] | None] | None]: ...
@overload
def maybe(
    field: StrField[list[list[str | None] | None] | None], /
) -> StrField[list[list[str | None] | None] | None]: ...
@overload
def maybe(field: StrField[list[str]], /) -> StrField[list[str | None] | None]: ...
@overload
def maybe(field: StrField[list[str | None] | None], /) -> StrField[list[str | None] | None]: ...
@overload
def maybe(field: StrField[str], /) -> StrField[str | None]: ...
@overload
def maybe(field: StrField[str | None], /) -> StrField[str | None]: ...
@overload
def maybe(
    field: RecordField[list[list[list[list[list[list[list[list[Record]]]]]]]]], /
) -> RecordField[
    list[
        list[
            list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ]
    | None
]: ...
@overload
def maybe(
    field: RecordField[
        list[
            list[
                list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ],
    /,
) -> RecordField[
    list[
        list[
            list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ]
    | None
]: ...
@overload
def maybe(
    field: RecordField[list[list[list[list[list[list[list[Record]]]]]]]], /
) -> RecordField[
    list[
        list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None] | None
    ]
    | None
]: ...
@overload
def maybe(
    field: RecordField[
        list[
            list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ],
    /,
) -> RecordField[
    list[
        list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None] | None
    ]
    | None
]: ...
@overload
def maybe(
    field: RecordField[list[list[list[list[list[list[Record]]]]]]], /
) -> RecordField[
    list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: RecordField[
        list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None] | None
    ],
    /,
) -> RecordField[
    list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: RecordField[list[list[list[list[list[Record]]]]]], /
) -> RecordField[
    list[list[list[list[list[Record | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: RecordField[
        list[list[list[list[list[Record | None] | None] | None] | None] | None] | None
    ],
    /,
) -> RecordField[
    list[list[list[list[list[Record | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: RecordField[list[list[list[list[Record]]]]], /
) -> RecordField[list[list[list[list[Record | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: RecordField[list[list[list[list[Record | None] | None] | None] | None] | None], /
) -> RecordField[list[list[list[list[Record | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: RecordField[list[list[list[Record]]]], /
) -> RecordField[list[list[list[Record | None] | None] | None] | None]: ...
@overload
def maybe(
    field: RecordField[list[list[list[Record | None] | None] | None] | None], /
) -> RecordField[list[list[list[Record | None] | None] | None] | None]: ...
@overload
def maybe(
    field: RecordField[list[list[Record]]], /
) -> RecordField[list[list[Record | None] | None] | None]: ...
@overload
def maybe(
    field: RecordField[list[list[Record | None] | None] | None], /
) -> RecordField[list[list[Record | None] | None] | None]: ...
@overload
def maybe(field: RecordField[list[Record]], /) -> RecordField[list[Record | None] | None]: ...
@overload
def maybe(
    field: RecordField[list[Record | None] | None], /
) -> RecordField[list[Record | None] | None]: ...
@overload
def maybe(field: RecordField[Record], /) -> RecordField[Record | None]: ...
@overload
def maybe(field: RecordField[Record | None], /) -> RecordField[Record | None]: ...
@overload
def maybe(
    field: MatrixField[list[list[list[list[list[list[list[list[Matrix[_C]]]]]]]]]], /
) -> MatrixField[
    list[
        list[
            list[list[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ]
    | None
]: ...
@overload
def maybe(
    field: MatrixField[
        list[
            list[
                list[
                    list[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None]
                    | None
                ]
                | None
            ]
            | None
        ]
        | None
    ],
    /,
) -> MatrixField[
    list[
        list[
            list[list[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ]
    | None
]: ...
@overload
def maybe(
    field: MatrixField[list[list[list[list[list[list[list[Matrix[_C]]]]]]]]], /
) -> MatrixField[
    list[
        list[list[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None] | None]
        | None
    ]
    | None
]: ...
@overload
def maybe(
    field: MatrixField[
        list[
            list[list[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ],
    /,
) -> MatrixField[
    list[
        list[list[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None] | None]
        | None
    ]
    | None
]: ...
@overload
def maybe(
    field: MatrixField[list[list[list[list[list[list[Matrix[_C]]]]]]]], /
) -> MatrixField[
    list[list[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: MatrixField[
        list[list[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None] | None]
        | None
    ],
    /,
) -> MatrixField[
    list[list[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: MatrixField[list[list[list[list[list[Matrix[_C]]]]]]], /
) -> MatrixField[
    list[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: MatrixField[
        list[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None] | None
    ],
    /,
) -> MatrixField[
    list[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None] | None
]: ...
@overload
def maybe(
    field: MatrixField[list[list[list[list[Matrix[_C]]]]]], /
) -> MatrixField[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: MatrixField[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None], /
) -> MatrixField[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: MatrixField[list[list[list[Matrix[_C]]]]], /
) -> MatrixField[list[list[list[Matrix[_C] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: MatrixField[list[list[list[Matrix[_C] | None] | None] | None] | None], /
) -> MatrixField[list[list[list[Matrix[_C] | None] | None] | None] | None]: ...
@overload
def maybe(
    field: MatrixField[list[list[Matrix[_C]]]], /
) -> MatrixField[list[list[Matrix[_C] | None] | None] | None]: ...
@overload
def maybe(
    field: MatrixField[list[list[Matrix[_C] | None] | None] | None], /
) -> MatrixField[list[list[Matrix[_C] | None] | None] | None]: ...
@overload
def maybe(
    field: MatrixField[list[Matrix[_C]]], /
) -> MatrixField[list[Matrix[_C] | None] | None]: ...
@overload
def maybe(
    field: MatrixField[list[Matrix[_C] | None] | None], /
) -> MatrixField[list[Matrix[_C] | None] | None]: ...
@overload
def maybe(field: MatrixField[Matrix[_C]], /) -> MatrixField[Matrix[_C] | None]: ...
@overload
def maybe(field: MatrixField[Matrix[_C] | None], /) -> MatrixField[Matrix[_C] | None]: ...
@overload
def maybe(field: DynField, /) -> DynField:
    """The same handle as possibly absent."""

# Readers

class Reader:
    """A reader written without a block: a scalar, a matrix, ``raw``,
    ``chars`` or a named reader. Its class names the value it reads."""

class IntReader(Reader):
    """A reader of an ``int``, such as ``ib.int_`` or a range."""

    def subtract(self, k: _Int) -> IntReader:
        """``subtract k``: the value read less ``k``."""

class Decimal(IntReader):
    """``decimal places p``, with an optional bound."""

    def lt(self, limit: _Int) -> IntReader:
        """``decimal places p < x``."""

    def le(self, limit: _Int) -> IntReader:
        """``decimal places p <= x``."""

    def gt(self, limit: _Int) -> IntReader:
        """``decimal places p > x``."""

    def ge(self, limit: _Int) -> IntReader:
        """``decimal places p >= x``."""

    def within(
        self, low: _Int, high: _Int | None = None, *, below: _Int | None = None
    ) -> IntReader:
        """``decimal places p in low..high``, or ``in low..<below``."""

class BigIntReader(Reader):
    """A reader of a ``bigint``."""

class FloatReader(Reader):
    """A reader of a ``float``."""

class StrReader(Reader):
    """A reader of a ``string``, such as ``ib.word``."""

class OneOf(StrReader):
    """``one of "a" | "b"``."""

    def as_indices_from(self, base: int) -> IntReader:
        """``... as indices from b``: the position of the label, counting
        from ``base``."""

class RecordReader(Reader):
    """A named reader of a record."""

class MatrixReader(Reader, Generic[_C]):
    """``matrix[rows, columns] cell``, with its layout."""

    def strict(self) -> MatrixReader[_C]:
        """``strict``: each row on its own line."""

    def wrapped(self) -> MatrixReader[_C]:
        """``wrapped``: rows across lines."""

    def layout(self, path: StrExpr | DynExpr) -> MatrixReader[_C]:
        """``layout path``: the packing that a ``layouts`` field names."""

class Array1(Reader, Generic[_R_co]):
    """A reader that adds one array, such as ``chars``."""

class Array2(Reader, Generic[_R_co]):
    """A named reader that adds two arrays."""

class Chars(Array1[_R_co]):
    """``chars``: one element per character of a line."""

    def as_indices_from(self, base: int) -> Array1[IntReader]:
        """``... as indices from b``: each character's position in the
        alphabet, counting from ``base``."""

class DynReader(Reader):
    """A named reader whose handle is a ``DynField``: one that adds more
    than two arrays, or reads a value of no static type."""

int_: IntReader
"""``int``."""
float_: FloatReader
"""``float``."""
bigint: BigIntReader
"""``bigint``."""
word: StrReader
"""``word``."""
rest: StrReader
"""``rest``: the rest of the line."""
raw: StrReader
"""``raw``: the line as it is."""
chars: Chars[StrReader]
"""``chars``: the characters of a line."""

def chars_of(alphabet: str) -> Chars[StrReader]:
    """``chars "abc"``: the characters of a line, each one of ``alphabet``."""

def int_range(
    low: _Int | None = None, high: _Int | None = None, *, below: _Int | None = None
) -> IntReader:
    """An int in a range: ``low..high``, ``low..<below``, or open at either
    end when that bound is ``None``."""

def float_range(
    low: _Float | None = None, high: _Float | None = None, *, below: _Float | None = None
) -> FloatReader:
    """A float in a range, as ``int_range`` writes it."""

def bigint_range(
    low: _BigInt | None = None, high: _BigInt | None = None, *, below: _BigInt | None = None
) -> BigIntReader:
    """A bigint in a range, as ``int_range`` writes it."""

def decimal(places: int) -> Decimal:
    """``decimal places p``: an exact decimal, read as an int in units of
    ``10^-places``."""

def one_of(*labels: str) -> OneOf:
    """``one of "a" | "b"``: one of the labels, as a string."""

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

@overload
def matrix(
    rows: _Int,
    columns: _Int,
    cell: FloatReader,
    *,
    strict: bool = False,
    wrapped: bool = False,
    layout: StrExpr | DynExpr | None = None,
) -> MatrixReader[float]: ...
@overload
def matrix(
    rows: _Int,
    columns: _Int,
    cell: IntReader | BigIntReader,
    *,
    strict: bool = False,
    wrapped: bool = False,
    layout: StrExpr | DynExpr | None = None,
) -> MatrixReader[int]:
    """``matrix[rows, columns] cell``, with ``strict``, ``wrapped`` or a
    ``layout`` path."""

# Patterns

class DiscardCapture:
    """``{_:T}``: a capture that checks its text and keeps nothing."""

def discard_capture(reader: IntReader | BigIntReader | FloatReader | StrReader) -> DiscardCapture:
    """``{_:T}``: a capture that reads ``reader`` and keeps nothing."""

_Part: TypeAlias = str | Field[Any] | DiscardCapture

if sys.version_info >= (3, 14):
    from string.templatelib import Template

    _Pattern: TypeAlias = str | tuple[_Part, ...] | Template
else:
    _Pattern: TypeAlias = str | tuple[_Part, ...]

class Until:
    """Where ``sections`` stop."""

def eof() -> Until:
    """``until eof``."""

def until(pattern: _Pattern) -> Until:
    """``until "pattern"``: a line matching a pattern, whose captures become
    fields after the arms."""

def track_caller(function: _Fn) -> _Fn:
    """Make a helper record its caller as the call site of its statements,
    as Rust's ``#[track_caller]`` does."""

# Blocks and statements

class Scope(Generic[_O]):
    """An open block: its statements become fields of one record. A block
    from a reader is entered with ``with``."""

    def __exit__(
        self,
        kind: type[BaseException] | None,
        error: BaseException | None,
        traceback: TracebackType | None,
    ) -> None: ...
    def discard(self) -> DiscardRead:
        """``_: reader``: a read whose value is not kept."""

    @overload
    def let(self, name: str, value: BoolExpr | bool) -> BoolExpr: ...  # pyright: ignore[reportOverlappingOverload]
    @overload
    def let(self, name: str, value: IntExpr | int) -> IntExpr: ...
    @overload
    def let(self, name: str, value: BigIntExpr) -> BigIntExpr: ...
    @overload
    def let(self, name: str, value: FloatExpr | float) -> FloatExpr: ...
    @overload
    def let(self, name: str, value: StrExpr | str) -> StrExpr: ...
    @overload
    def let(self, name: str, value: RecordExpr) -> RecordExpr: ...
    @overload
    def let(self, name: str, value: DynExpr) -> DynExpr:
        """``let name = expr``: a value for later expressions, absent from the
        result. It returns an expression, not a handle."""

    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], IntField[int]]
    ) -> IntReader: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], IntField[list[int]]]
    ) -> Array1[IntReader]: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], IntField[list[list[int]]]]
    ) -> Array2[IntReader]: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], BigIntField[int]]
    ) -> BigIntReader: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], BigIntField[list[int]]]
    ) -> Array1[BigIntReader]: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], BigIntField[list[list[int]]]]
    ) -> Array2[BigIntReader]: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], FloatField[float]]
    ) -> FloatReader: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], FloatField[list[float]]]
    ) -> Array1[FloatReader]: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], FloatField[list[list[float]]]]
    ) -> Array2[FloatReader]: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], StrField[str]]
    ) -> StrReader: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], StrField[list[str]]]
    ) -> Array1[StrReader]: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], StrField[list[list[str]]]]
    ) -> Array2[StrReader]: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], RecordField[Record]]
    ) -> RecordReader: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], RecordField[list[Record]]]
    ) -> Array1[RecordReader]: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], RecordField[list[list[Record]]]]
    ) -> Array2[RecordReader]: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], MatrixField[Matrix[int]]]
    ) -> MatrixReader[int]: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], MatrixField[list[Matrix[int]]]]
    ) -> Array1[MatrixReader[int]]: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], MatrixField[list[list[Matrix[int]]]]]
    ) -> Array2[MatrixReader[int]]: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], MatrixField[Matrix[float]]]
    ) -> MatrixReader[float]: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], MatrixField[list[Matrix[float]]]]
    ) -> Array1[MatrixReader[float]]: ...
    @overload
    def define_type(
        self, name: str, body: Callable[[Read0[NoReturn]], MatrixField[list[list[Matrix[float]]]]]
    ) -> Array2[MatrixReader[float]]: ...
    @overload
    def define_type(self, name: str, body: Callable[[Read0[NoReturn]], Field[Any]]) -> DynReader:
        """``type Name = reader``: a reader used by its name later. ``body``
        gets the reader to finish and returns its handle, whose value type
        and arrays the named reader keeps; a named reader of more arrays, or
        of a value of no static type, gives ``DynField`` handles."""

    def check(self, condition: _Bool, message: str) -> None:
        """``check cond "message"``: fail the read with ``message`` unless
        ``cond`` holds."""

    def check_at(self, condition: _Bool, at: Expr, message: str) -> None:
        """``check cond at path "message"``: as ``check``, reported at the
        field ``at``."""

    def expect(self, text: str) -> None:
        """``expect "text"``: the next token is ``text``."""

    def skip_blank_lines(self) -> None:
        """``skip blank lines``."""

    def line(self, pattern: _Pattern) -> None:
        """``line "pattern"``: one line, whose captures become fields of this
        record."""

    def line_of(self, text: str) -> None:
        """``line of "*"``: a line of copies of one text."""

    def pattern(self, pattern: _Pattern) -> None:
        """The pattern of a pattern reader or a choice branch."""

    @overload
    def required(
        self,
        field: IntField[
            list[
                list[
                    list[
                        list[list[list[list[list[int | None] | None] | None] | None] | None] | None
                    ]
                    | None
                ]
                | None
            ]
            | None
        ],
        /,
    ) -> IntField[list[list[list[list[list[list[list[list[int]]]]]]]]]: ...
    @overload
    def required(
        self,
        field: IntField[
            list[
                list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ],
        /,
    ) -> IntField[list[list[list[list[list[list[list[int]]]]]]]]: ...
    @overload
    def required(
        self,
        field: IntField[
            list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
        ],
        /,
    ) -> IntField[list[list[list[list[list[list[int]]]]]]]: ...
    @overload
    def required(
        self,
        field: IntField[
            list[list[list[list[list[int | None] | None] | None] | None] | None] | None
        ],
        /,
    ) -> IntField[list[list[list[list[list[int]]]]]]: ...
    @overload
    def required(
        self, field: IntField[list[list[list[list[int | None] | None] | None] | None] | None], /
    ) -> IntField[list[list[list[list[int]]]]]: ...
    @overload
    def required(
        self, field: IntField[list[list[list[int | None] | None] | None] | None], /
    ) -> IntField[list[list[list[int]]]]: ...
    @overload
    def required(
        self, field: IntField[list[list[int | None] | None] | None], /
    ) -> IntField[list[list[int]]]: ...
    @overload
    def required(self, field: IntField[list[int | None] | None], /) -> IntField[list[int]]: ...
    @overload
    def required(self, field: IntField[int | None], /) -> IntField[int]: ...
    @overload
    def required(
        self,
        field: BigIntField[
            list[
                list[
                    list[
                        list[list[list[list[list[int | None] | None] | None] | None] | None] | None
                    ]
                    | None
                ]
                | None
            ]
            | None
        ],
        /,
    ) -> BigIntField[list[list[list[list[list[list[list[list[int]]]]]]]]]: ...
    @overload
    def required(
        self,
        field: BigIntField[
            list[
                list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ],
        /,
    ) -> BigIntField[list[list[list[list[list[list[list[int]]]]]]]]: ...
    @overload
    def required(
        self,
        field: BigIntField[
            list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
        ],
        /,
    ) -> BigIntField[list[list[list[list[list[list[int]]]]]]]: ...
    @overload
    def required(
        self,
        field: BigIntField[
            list[list[list[list[list[int | None] | None] | None] | None] | None] | None
        ],
        /,
    ) -> BigIntField[list[list[list[list[list[int]]]]]]: ...
    @overload
    def required(
        self, field: BigIntField[list[list[list[list[int | None] | None] | None] | None] | None], /
    ) -> BigIntField[list[list[list[list[int]]]]]: ...
    @overload
    def required(
        self, field: BigIntField[list[list[list[int | None] | None] | None] | None], /
    ) -> BigIntField[list[list[list[int]]]]: ...
    @overload
    def required(
        self, field: BigIntField[list[list[int | None] | None] | None], /
    ) -> BigIntField[list[list[int]]]: ...
    @overload
    def required(
        self, field: BigIntField[list[int | None] | None], /
    ) -> BigIntField[list[int]]: ...
    @overload
    def required(self, field: BigIntField[int | None], /) -> BigIntField[int]: ...
    @overload
    def required(
        self,
        field: FloatField[
            list[
                list[
                    list[
                        list[list[list[list[list[float | None] | None] | None] | None] | None]
                        | None
                    ]
                    | None
                ]
                | None
            ]
            | None
        ],
        /,
    ) -> FloatField[list[list[list[list[list[list[list[list[float]]]]]]]]]: ...
    @overload
    def required(
        self,
        field: FloatField[
            list[
                list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ],
        /,
    ) -> FloatField[list[list[list[list[list[list[list[float]]]]]]]]: ...
    @overload
    def required(
        self,
        field: FloatField[
            list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None]
            | None
        ],
        /,
    ) -> FloatField[list[list[list[list[list[list[float]]]]]]]: ...
    @overload
    def required(
        self,
        field: FloatField[
            list[list[list[list[list[float | None] | None] | None] | None] | None] | None
        ],
        /,
    ) -> FloatField[list[list[list[list[list[float]]]]]]: ...
    @overload
    def required(
        self, field: FloatField[list[list[list[list[float | None] | None] | None] | None] | None], /
    ) -> FloatField[list[list[list[list[float]]]]]: ...
    @overload
    def required(
        self, field: FloatField[list[list[list[float | None] | None] | None] | None], /
    ) -> FloatField[list[list[list[float]]]]: ...
    @overload
    def required(
        self, field: FloatField[list[list[float | None] | None] | None], /
    ) -> FloatField[list[list[float]]]: ...
    @overload
    def required(
        self, field: FloatField[list[float | None] | None], /
    ) -> FloatField[list[float]]: ...
    @overload
    def required(self, field: FloatField[float | None], /) -> FloatField[float]: ...
    @overload
    def required(
        self,
        field: BoolField[
            list[
                list[
                    list[
                        list[list[list[list[list[bool | None] | None] | None] | None] | None] | None
                    ]
                    | None
                ]
                | None
            ]
            | None
        ],
        /,
    ) -> BoolField[list[list[list[list[list[list[list[list[bool]]]]]]]]]: ...
    @overload
    def required(
        self,
        field: BoolField[
            list[
                list[list[list[list[list[list[bool | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ],
        /,
    ) -> BoolField[list[list[list[list[list[list[list[bool]]]]]]]]: ...
    @overload
    def required(
        self,
        field: BoolField[
            list[list[list[list[list[list[bool | None] | None] | None] | None] | None] | None]
            | None
        ],
        /,
    ) -> BoolField[list[list[list[list[list[list[bool]]]]]]]: ...
    @overload
    def required(
        self,
        field: BoolField[
            list[list[list[list[list[bool | None] | None] | None] | None] | None] | None
        ],
        /,
    ) -> BoolField[list[list[list[list[list[bool]]]]]]: ...
    @overload
    def required(
        self, field: BoolField[list[list[list[list[bool | None] | None] | None] | None] | None], /
    ) -> BoolField[list[list[list[list[bool]]]]]: ...
    @overload
    def required(
        self, field: BoolField[list[list[list[bool | None] | None] | None] | None], /
    ) -> BoolField[list[list[list[bool]]]]: ...
    @overload
    def required(
        self, field: BoolField[list[list[bool | None] | None] | None], /
    ) -> BoolField[list[list[bool]]]: ...
    @overload
    def required(self, field: BoolField[list[bool | None] | None], /) -> BoolField[list[bool]]: ...
    @overload
    def required(self, field: BoolField[bool | None], /) -> BoolField[bool]: ...
    @overload
    def required(
        self,
        field: StrField[
            list[
                list[
                    list[
                        list[list[list[list[list[str | None] | None] | None] | None] | None] | None
                    ]
                    | None
                ]
                | None
            ]
            | None
        ],
        /,
    ) -> StrField[list[list[list[list[list[list[list[list[str]]]]]]]]]: ...
    @overload
    def required(
        self,
        field: StrField[
            list[
                list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ],
        /,
    ) -> StrField[list[list[list[list[list[list[list[str]]]]]]]]: ...
    @overload
    def required(
        self,
        field: StrField[
            list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None] | None
        ],
        /,
    ) -> StrField[list[list[list[list[list[list[str]]]]]]]: ...
    @overload
    def required(
        self,
        field: StrField[
            list[list[list[list[list[str | None] | None] | None] | None] | None] | None
        ],
        /,
    ) -> StrField[list[list[list[list[list[str]]]]]]: ...
    @overload
    def required(
        self, field: StrField[list[list[list[list[str | None] | None] | None] | None] | None], /
    ) -> StrField[list[list[list[list[str]]]]]: ...
    @overload
    def required(
        self, field: StrField[list[list[list[str | None] | None] | None] | None], /
    ) -> StrField[list[list[list[str]]]]: ...
    @overload
    def required(
        self, field: StrField[list[list[str | None] | None] | None], /
    ) -> StrField[list[list[str]]]: ...
    @overload
    def required(self, field: StrField[list[str | None] | None], /) -> StrField[list[str]]: ...
    @overload
    def required(self, field: StrField[str | None], /) -> StrField[str]: ...
    @overload
    def required(
        self,
        field: RecordField[
            list[
                list[
                    list[
                        list[list[list[list[list[Record | None] | None] | None] | None] | None]
                        | None
                    ]
                    | None
                ]
                | None
            ]
            | None
        ],
        /,
    ) -> RecordField[list[list[list[list[list[list[list[list[Record]]]]]]]]]: ...
    @overload
    def required(
        self,
        field: RecordField[
            list[
                list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ],
        /,
    ) -> RecordField[list[list[list[list[list[list[list[Record]]]]]]]]: ...
    @overload
    def required(
        self,
        field: RecordField[
            list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None]
            | None
        ],
        /,
    ) -> RecordField[list[list[list[list[list[list[Record]]]]]]]: ...
    @overload
    def required(
        self,
        field: RecordField[
            list[list[list[list[list[Record | None] | None] | None] | None] | None] | None
        ],
        /,
    ) -> RecordField[list[list[list[list[list[Record]]]]]]: ...
    @overload
    def required(
        self,
        field: RecordField[list[list[list[list[Record | None] | None] | None] | None] | None],
        /,
    ) -> RecordField[list[list[list[list[Record]]]]]: ...
    @overload
    def required(
        self, field: RecordField[list[list[list[Record | None] | None] | None] | None], /
    ) -> RecordField[list[list[list[Record]]]]: ...
    @overload
    def required(
        self, field: RecordField[list[list[Record | None] | None] | None], /
    ) -> RecordField[list[list[Record]]]: ...
    @overload
    def required(
        self, field: RecordField[list[Record | None] | None], /
    ) -> RecordField[list[Record]]: ...
    @overload
    def required(self, field: RecordField[Record | None], /) -> RecordField[Record]: ...
    @overload
    def required(
        self,
        field: MatrixField[
            list[
                list[
                    list[
                        list[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None]
                        | None
                    ]
                    | None
                ]
                | None
            ]
            | None
        ],
        /,
    ) -> MatrixField[list[list[list[list[list[list[list[list[Matrix[_C]]]]]]]]]]: ...
    @overload
    def required(
        self,
        field: MatrixField[
            list[
                list[
                    list[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None]
                    | None
                ]
                | None
            ]
            | None
        ],
        /,
    ) -> MatrixField[list[list[list[list[list[list[list[Matrix[_C]]]]]]]]]: ...
    @overload
    def required(
        self,
        field: MatrixField[
            list[list[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None] | None]
            | None
        ],
        /,
    ) -> MatrixField[list[list[list[list[list[list[Matrix[_C]]]]]]]]: ...
    @overload
    def required(
        self,
        field: MatrixField[
            list[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None] | None
        ],
        /,
    ) -> MatrixField[list[list[list[list[list[Matrix[_C]]]]]]]: ...
    @overload
    def required(
        self,
        field: MatrixField[list[list[list[list[Matrix[_C] | None] | None] | None] | None] | None],
        /,
    ) -> MatrixField[list[list[list[list[Matrix[_C]]]]]]: ...
    @overload
    def required(
        self, field: MatrixField[list[list[list[Matrix[_C] | None] | None] | None] | None], /
    ) -> MatrixField[list[list[list[Matrix[_C]]]]]: ...
    @overload
    def required(
        self, field: MatrixField[list[list[Matrix[_C] | None] | None] | None], /
    ) -> MatrixField[list[list[Matrix[_C]]]]: ...
    @overload
    def required(
        self, field: MatrixField[list[Matrix[_C] | None] | None], /
    ) -> MatrixField[list[Matrix[_C]]]: ...
    @overload
    def required(self, field: MatrixField[Matrix[_C] | None], /) -> MatrixField[Matrix[_C]]: ...
    @overload
    def required(self, field: DynField, /) -> DynField:
        """The same handle, asserted to be present whenever a read succeeds.
        ``build()`` checks the assertion against the reader spec's schema."""

class Read(Generic[_O]):
    """A field statement being written, left to right: ``name:``, then
    prefixes such as ``.each(n)`` and ``.line()``, then the reader that
    finishes it. Its class names the depth of the field so far."""

class DiscardRead:
    """A read whose value is not kept, ``_: reader``. Its blocks give
    ``DynField`` handles, which the result does not hold."""

    def each(self, count: _Int) -> DiscardRead:
        """``[n] reader``."""

    def each_as(self, count: _Int) -> tuple[DiscardRead, IntExpr]:
        """``[n as i] reader``."""

    def count(
        self, low: _Int | None = None, high: _Int | None = None, *, below: _Int | None = None
    ) -> DiscardRead:
        """``[low..high] reader``."""

    def open(self) -> DiscardRead:
        """``[] reader``."""

    def until_blank(self) -> DiscardRead:
        """``[until blank] reader``."""

    def until_blank_or_eof(self) -> DiscardRead:
        """``[until blank or eof] reader``."""

    def until(self, sentinel: str) -> DiscardRead:
        """``[until "END"] scalar``."""

    def until_number(self, sentinel: int) -> DiscardRead:
        """``[until -1] scalar``."""

    def until_bigint(self, sentinel: int | str) -> DiscardRead:
        """``[until 0n] scalar``."""

    def line(self) -> DiscardRead:
        """``line reader``."""

    def read(self, reader: Reader) -> None:
        """Finish with a reader written without a block."""

    def block(self) -> ScopeN[None]:
        """``{ ... }``, entered with ``with``."""

    def pattern(self) -> ScopeN[None]:
        """``line "pattern"``, entered with ``with``."""

    def keyed(self, count: _Int, by: str, base: int) -> ScopeN[None]:
        """``keyed n by NAME from b line { ... }``."""

    def choice(self) -> ChoiceN[None]:
        """``choice { ... }``."""

    def if_(
        self,
        condition: _Bool,
        then: Callable[[ReadN[None]], _A],
        otherwise: Callable[[ReadN[None]], _B],
    ) -> tuple[_A, _B]:
        """``if cond then A else B``."""

class Arms(Generic[_O]):
    """The arms of a ``sections`` statement, entered with ``with``."""

    def __exit__(
        self,
        kind: type[BaseException] | None,
        error: BaseException | None,
        traceback: TracebackType | None,
    ) -> None: ...
    def discard(self, *labels: str) -> DiscardArm:
        """``_: "LABEL" | "ALIAS" ...``: an arm whose value is not kept."""

class Arm(Generic[_O, _P]):
    """One arm being written. Its class names the depth of its field so far."""

class KeyedArm(Generic[_O]):
    """A keyed arm being written."""

class DiscardArm:
    """An arm whose value is not kept, ``_: "LABEL" reader``. It defines no
    field, so its readers return no handle."""

    def optional(self) -> DiscardArm:
        """``optional``: the section may be missing."""

    def many(self) -> DiscardArm:
        """``many``: any number of these sections, in order."""

    def required_when(self, condition: _Bool) -> DiscardArm:
        """``required when cond``."""

    def read(self, reader: Reader) -> None:
        """``_: "LABEL" reader``."""

    def read_or(self, reader: Reader, default: _Value) -> None:
        """``_: "LABEL" scalar default value``."""

    def block(self) -> ScopeN[None]:
        """``_: "LABEL" { ... }``, entered with ``with``."""

    def inline(self) -> DiscardRead:
        """``_: "LABEL" reader``, with a reader written with prefixes or a
        block, returned to be finished."""

    def after(self) -> DiscardRead:
        """``_: after "LABEL" reader``: the section's reader, returned to be
        finished, starts after its label line."""

    def keyed(self, low: _Int, high: _Int) -> KeyedDiscardArm:
        """``_: "LABEL" keyed lo..hi of ...``."""

class KeyedDiscardArm:
    """A keyed arm whose value is not kept, ``_: "LABEL" keyed lo..hi of
    ...``. Its readers return no handle."""

    def read(self, reader: Reader) -> None:
        """``... of reader``, with a reader written without a block."""

    def read_or(self, reader: Reader, default: _Value) -> None:
        """``... of scalar default value``."""

    def block(self) -> ScopeN[None]:
        """``... of { ... }``, entered with ``with``."""

    def inline(self) -> DiscardRead:
        """``... of reader``, with a reader written with prefixes or a block,
        returned to be finished."""

class Choice(Generic[_O]):
    """The branches of a ``choice``, entered with ``with``."""

    def __exit__(
        self,
        kind: type[BaseException] | None,
        error: BaseException | None,
        traceback: TracebackType | None,
    ) -> None: ...

class Scope0(Scope[_O]):
    """A block below 0 arrays. A handle it returns reads
    ``T | _O``."""

    def __enter__(self) -> Scope0[_O]: ...
    @property
    def record(self) -> RecordField[Record | _O]:
        """The handle of the field whose record this block reads."""

    def field(self, name: str) -> Read0[_O]:
        """``name: reader``: a field, finished by its reader."""

    @overload
    def compute(
        self, name: str, value: IntExpr | int, *, as_: None = None
    ) -> IntField[int | _O]: ...
    @overload
    def compute(
        self, name: str, value: BigIntExpr, *, as_: None = None
    ) -> BigIntField[int | _O]: ...
    @overload
    def compute(
        self, name: str, value: FloatExpr | float, *, as_: None = None
    ) -> FloatField[float | _O]: ...
    @overload
    def compute(
        self, name: str, value: BoolExpr | bool, *, as_: None = None
    ) -> BoolField[bool | _O]: ...
    @overload
    def compute(
        self, name: str, value: StrExpr | str, *, as_: None = None
    ) -> StrField[str | _O]: ...
    @overload
    def compute(
        self, name: str, value: RecordExpr, *, as_: None = None
    ) -> RecordField[Record | _O]: ...
    @overload
    def compute(self, name: str, value: DynExpr, *, as_: None = None) -> DynField: ...
    @overload
    def compute(self, name: str, value: _Value, *, as_: type[_F]) -> _F:
        """``name = expr``: a computed field. Its handle has the depth and
        presence of the block, unless ``as_`` gives its handle type, such as
        ``ib.IntField[list[int]]`` for a copy of the projection ``xs.x``.
        ``build()`` checks the handle against the reader spec's schema."""

    def line_block(self) -> Scope0[_O]:
        """``line { ... }``: one line read by a block, entered with
        ``with``, whose fields join this record."""

    @overload
    def capture(self, name: str, reader: IntReader) -> IntField[int | _O]: ...
    @overload
    def capture(self, name: str, reader: BigIntReader) -> BigIntField[int | _O]: ...
    @overload
    def capture(self, name: str, reader: FloatReader) -> FloatField[float | _O]: ...
    @overload
    def capture(self, name: str, reader: StrReader) -> StrField[str | _O]:
        """A capture for a pattern of this block: a field of its record that
        the pattern reads with the scalar ``reader``."""

    def sections(self, until: Until, *, skip_other: bool = False) -> Arms0[_O]:
        """``sections until ...``: sections in any order, each starting at
        one of its arm's labels, written in a ``with`` block of arms.
        ``skip_other`` skips sections whose label no arm has."""

class Scope1(Scope[_O]):
    """A block below 1 arrays. A handle it returns reads
    ``list[T | _O] | _O``."""

    def __enter__(self) -> Scope1[_O]: ...
    @property
    def record(self) -> RecordField[list[Record | _O] | _O]:
        """The handle of the field whose record this block reads."""

    def field(self, name: str) -> Read1[_O]:
        """``name: reader``: a field, finished by its reader."""

    @overload
    def compute(
        self, name: str, value: IntExpr | int, *, as_: None = None
    ) -> IntField[list[int | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: BigIntExpr, *, as_: None = None
    ) -> BigIntField[list[int | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: FloatExpr | float, *, as_: None = None
    ) -> FloatField[list[float | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: BoolExpr | bool, *, as_: None = None
    ) -> BoolField[list[bool | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: StrExpr | str, *, as_: None = None
    ) -> StrField[list[str | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: RecordExpr, *, as_: None = None
    ) -> RecordField[list[Record | _O] | _O]: ...
    @overload
    def compute(self, name: str, value: DynExpr, *, as_: None = None) -> DynField: ...
    @overload
    def compute(self, name: str, value: _Value, *, as_: type[_F]) -> _F:
        """``name = expr``: a computed field. Its handle has the depth and
        presence of the block, unless ``as_`` gives its handle type, such as
        ``ib.IntField[list[int]]`` for a copy of the projection ``xs.x``.
        ``build()`` checks the handle against the reader spec's schema."""

    def line_block(self) -> Scope1[_O]:
        """``line { ... }``: one line read by a block, entered with
        ``with``, whose fields join this record."""

    @overload
    def capture(self, name: str, reader: IntReader) -> IntField[list[int | _O] | _O]: ...
    @overload
    def capture(self, name: str, reader: BigIntReader) -> BigIntField[list[int | _O] | _O]: ...
    @overload
    def capture(self, name: str, reader: FloatReader) -> FloatField[list[float | _O] | _O]: ...
    @overload
    def capture(self, name: str, reader: StrReader) -> StrField[list[str | _O] | _O]:
        """A capture for a pattern of this block: a field of its record that
        the pattern reads with the scalar ``reader``."""

    def sections(self, until: Until, *, skip_other: bool = False) -> Arms1[_O]:
        """``sections until ...``: sections in any order, each starting at
        one of its arm's labels, written in a ``with`` block of arms.
        ``skip_other`` skips sections whose label no arm has."""

class Scope2(Scope[_O]):
    """A block below 2 arrays. A handle it returns reads
    ``list[list[T | _O] | _O] | _O``."""

    def __enter__(self) -> Scope2[_O]: ...
    @property
    def record(self) -> RecordField[list[list[Record | _O] | _O] | _O]:
        """The handle of the field whose record this block reads."""

    def field(self, name: str) -> Read2[_O]:
        """``name: reader``: a field, finished by its reader."""

    @overload
    def compute(
        self, name: str, value: IntExpr | int, *, as_: None = None
    ) -> IntField[list[list[int | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: BigIntExpr, *, as_: None = None
    ) -> BigIntField[list[list[int | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: FloatExpr | float, *, as_: None = None
    ) -> FloatField[list[list[float | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: BoolExpr | bool, *, as_: None = None
    ) -> BoolField[list[list[bool | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: StrExpr | str, *, as_: None = None
    ) -> StrField[list[list[str | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: RecordExpr, *, as_: None = None
    ) -> RecordField[list[list[Record | _O] | _O] | _O]: ...
    @overload
    def compute(self, name: str, value: DynExpr, *, as_: None = None) -> DynField: ...
    @overload
    def compute(self, name: str, value: _Value, *, as_: type[_F]) -> _F:
        """``name = expr``: a computed field. Its handle has the depth and
        presence of the block, unless ``as_`` gives its handle type, such as
        ``ib.IntField[list[int]]`` for a copy of the projection ``xs.x``.
        ``build()`` checks the handle against the reader spec's schema."""

    def line_block(self) -> Scope2[_O]:
        """``line { ... }``: one line read by a block, entered with
        ``with``, whose fields join this record."""

    @overload
    def capture(self, name: str, reader: IntReader) -> IntField[list[list[int | _O] | _O] | _O]: ...
    @overload
    def capture(
        self, name: str, reader: BigIntReader
    ) -> BigIntField[list[list[int | _O] | _O] | _O]: ...
    @overload
    def capture(
        self, name: str, reader: FloatReader
    ) -> FloatField[list[list[float | _O] | _O] | _O]: ...
    @overload
    def capture(self, name: str, reader: StrReader) -> StrField[list[list[str | _O] | _O] | _O]:
        """A capture for a pattern of this block: a field of its record that
        the pattern reads with the scalar ``reader``."""

    def sections(self, until: Until, *, skip_other: bool = False) -> Arms2[_O]:
        """``sections until ...``: sections in any order, each starting at
        one of its arm's labels, written in a ``with`` block of arms.
        ``skip_other`` skips sections whose label no arm has."""

class Scope3(Scope[_O]):
    """A block below 3 arrays. A handle it returns reads
    ``list[list[list[T | _O] | _O] | _O] | _O``."""

    def __enter__(self) -> Scope3[_O]: ...
    @property
    def record(self) -> RecordField[list[list[list[Record | _O] | _O] | _O] | _O]:
        """The handle of the field whose record this block reads."""

    def field(self, name: str) -> Read3[_O]:
        """``name: reader``: a field, finished by its reader."""

    @overload
    def compute(
        self, name: str, value: IntExpr | int, *, as_: None = None
    ) -> IntField[list[list[list[int | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: BigIntExpr, *, as_: None = None
    ) -> BigIntField[list[list[list[int | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: FloatExpr | float, *, as_: None = None
    ) -> FloatField[list[list[list[float | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: BoolExpr | bool, *, as_: None = None
    ) -> BoolField[list[list[list[bool | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: StrExpr | str, *, as_: None = None
    ) -> StrField[list[list[list[str | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: RecordExpr, *, as_: None = None
    ) -> RecordField[list[list[list[Record | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(self, name: str, value: DynExpr, *, as_: None = None) -> DynField: ...
    @overload
    def compute(self, name: str, value: _Value, *, as_: type[_F]) -> _F:
        """``name = expr``: a computed field. Its handle has the depth and
        presence of the block, unless ``as_`` gives its handle type, such as
        ``ib.IntField[list[int]]`` for a copy of the projection ``xs.x``.
        ``build()`` checks the handle against the reader spec's schema."""

    def line_block(self) -> Scope3[_O]:
        """``line { ... }``: one line read by a block, entered with
        ``with``, whose fields join this record."""

    @overload
    def capture(
        self, name: str, reader: IntReader
    ) -> IntField[list[list[list[int | _O] | _O] | _O] | _O]: ...
    @overload
    def capture(
        self, name: str, reader: BigIntReader
    ) -> BigIntField[list[list[list[int | _O] | _O] | _O] | _O]: ...
    @overload
    def capture(
        self, name: str, reader: FloatReader
    ) -> FloatField[list[list[list[float | _O] | _O] | _O] | _O]: ...
    @overload
    def capture(
        self, name: str, reader: StrReader
    ) -> StrField[list[list[list[str | _O] | _O] | _O] | _O]:
        """A capture for a pattern of this block: a field of its record that
        the pattern reads with the scalar ``reader``."""

    def sections(self, until: Until, *, skip_other: bool = False) -> Arms3[_O]:
        """``sections until ...``: sections in any order, each starting at
        one of its arm's labels, written in a ``with`` block of arms.
        ``skip_other`` skips sections whose label no arm has."""

class Scope4(Scope[_O]):
    """A block below 4 arrays. A handle it returns reads
    ``list[list[list[list[T | _O] | _O] | _O] | _O] | _O``."""

    def __enter__(self) -> Scope4[_O]: ...
    @property
    def record(self) -> RecordField[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O]:
        """The handle of the field whose record this block reads."""

    def field(self, name: str) -> Read4[_O]:
        """``name: reader``: a field, finished by its reader."""

    @overload
    def compute(
        self, name: str, value: IntExpr | int, *, as_: None = None
    ) -> IntField[list[list[list[list[int | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: BigIntExpr, *, as_: None = None
    ) -> BigIntField[list[list[list[list[int | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: FloatExpr | float, *, as_: None = None
    ) -> FloatField[list[list[list[list[float | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: BoolExpr | bool, *, as_: None = None
    ) -> BoolField[list[list[list[list[bool | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: StrExpr | str, *, as_: None = None
    ) -> StrField[list[list[list[list[str | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: RecordExpr, *, as_: None = None
    ) -> RecordField[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(self, name: str, value: DynExpr, *, as_: None = None) -> DynField: ...
    @overload
    def compute(self, name: str, value: _Value, *, as_: type[_F]) -> _F:
        """``name = expr``: a computed field. Its handle has the depth and
        presence of the block, unless ``as_`` gives its handle type, such as
        ``ib.IntField[list[int]]`` for a copy of the projection ``xs.x``.
        ``build()`` checks the handle against the reader spec's schema."""

    def line_block(self) -> Scope4[_O]:
        """``line { ... }``: one line read by a block, entered with
        ``with``, whose fields join this record."""

    @overload
    def capture(
        self, name: str, reader: IntReader
    ) -> IntField[list[list[list[list[int | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def capture(
        self, name: str, reader: BigIntReader
    ) -> BigIntField[list[list[list[list[int | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def capture(
        self, name: str, reader: FloatReader
    ) -> FloatField[list[list[list[list[float | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def capture(
        self, name: str, reader: StrReader
    ) -> StrField[list[list[list[list[str | _O] | _O] | _O] | _O] | _O]:
        """A capture for a pattern of this block: a field of its record that
        the pattern reads with the scalar ``reader``."""

    def sections(self, until: Until, *, skip_other: bool = False) -> Arms4[_O]:
        """``sections until ...``: sections in any order, each starting at
        one of its arm's labels, written in a ``with`` block of arms.
        ``skip_other`` skips sections whose label no arm has."""

class Scope5(Scope[_O]):
    """A block below 5 arrays. A handle it returns reads
    ``list[list[list[list[list[T | _O] | _O] | _O] | _O] | _O] | _O``."""

    def __enter__(self) -> Scope5[_O]: ...
    @property
    def record(
        self,
    ) -> RecordField[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O]:
        """The handle of the field whose record this block reads."""

    def field(self, name: str) -> Read5[_O]:
        """``name: reader``: a field, finished by its reader."""

    @overload
    def compute(
        self, name: str, value: IntExpr | int, *, as_: None = None
    ) -> IntField[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: BigIntExpr, *, as_: None = None
    ) -> BigIntField[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: FloatExpr | float, *, as_: None = None
    ) -> FloatField[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: BoolExpr | bool, *, as_: None = None
    ) -> BoolField[list[list[list[list[list[bool | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: StrExpr | str, *, as_: None = None
    ) -> StrField[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: RecordExpr, *, as_: None = None
    ) -> RecordField[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(self, name: str, value: DynExpr, *, as_: None = None) -> DynField: ...
    @overload
    def compute(self, name: str, value: _Value, *, as_: type[_F]) -> _F:
        """``name = expr``: a computed field. Its handle has the depth and
        presence of the block, unless ``as_`` gives its handle type, such as
        ``ib.IntField[list[int]]`` for a copy of the projection ``xs.x``.
        ``build()`` checks the handle against the reader spec's schema."""

    def line_block(self) -> Scope5[_O]:
        """``line { ... }``: one line read by a block, entered with
        ``with``, whose fields join this record."""

    @overload
    def capture(
        self, name: str, reader: IntReader
    ) -> IntField[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def capture(
        self, name: str, reader: BigIntReader
    ) -> BigIntField[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def capture(
        self, name: str, reader: FloatReader
    ) -> FloatField[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def capture(
        self, name: str, reader: StrReader
    ) -> StrField[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O]:
        """A capture for a pattern of this block: a field of its record that
        the pattern reads with the scalar ``reader``."""

    def sections(self, until: Until, *, skip_other: bool = False) -> Arms5[_O]:
        """``sections until ...``: sections in any order, each starting at
        one of its arm's labels, written in a ``with`` block of arms.
        ``skip_other`` skips sections whose label no arm has."""

class Scope6(Scope[_O]):
    """A block below 6 arrays. A handle it returns reads
    ``list[list[list[list[list[list[T | _O] | _O] | _O] | _O] | _O] | _O] | _O``."""

    def __enter__(self) -> Scope6[_O]: ...
    @property
    def record(
        self,
    ) -> RecordField[list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O]:
        """The handle of the field whose record this block reads."""

    def field(self, name: str) -> Read6[_O]:
        """``name: reader``: a field, finished by its reader."""

    @overload
    def compute(
        self, name: str, value: IntExpr | int, *, as_: None = None
    ) -> IntField[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: BigIntExpr, *, as_: None = None
    ) -> BigIntField[
        list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def compute(
        self, name: str, value: FloatExpr | float, *, as_: None = None
    ) -> FloatField[
        list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def compute(
        self, name: str, value: BoolExpr | bool, *, as_: None = None
    ) -> BoolField[list[list[list[list[list[list[bool | _O] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: StrExpr | str, *, as_: None = None
    ) -> StrField[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def compute(
        self, name: str, value: RecordExpr, *, as_: None = None
    ) -> RecordField[
        list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def compute(self, name: str, value: DynExpr, *, as_: None = None) -> DynField: ...
    @overload
    def compute(self, name: str, value: _Value, *, as_: type[_F]) -> _F:
        """``name = expr``: a computed field. Its handle has the depth and
        presence of the block, unless ``as_`` gives its handle type, such as
        ``ib.IntField[list[int]]`` for a copy of the projection ``xs.x``.
        ``build()`` checks the handle against the reader spec's schema."""

    def line_block(self) -> Scope6[_O]:
        """``line { ... }``: one line read by a block, entered with
        ``with``, whose fields join this record."""

    @overload
    def capture(
        self, name: str, reader: IntReader
    ) -> IntField[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def capture(
        self, name: str, reader: BigIntReader
    ) -> BigIntField[
        list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def capture(
        self, name: str, reader: FloatReader
    ) -> FloatField[
        list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def capture(
        self, name: str, reader: StrReader
    ) -> StrField[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O]:
        """A capture for a pattern of this block: a field of its record that
        the pattern reads with the scalar ``reader``."""

    def sections(self, until: Until, *, skip_other: bool = False) -> Arms6[_O]:
        """``sections until ...``: sections in any order, each starting at
        one of its arm's labels, written in a ``with`` block of arms.
        ``skip_other`` skips sections whose label no arm has."""

class Scope7(Scope[_O]):
    """A block below 7 arrays. A handle it returns reads
    ``list[list[list[list[list[list[list[T | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O``."""

    def __enter__(self) -> Scope7[_O]: ...
    @property
    def record(
        self,
    ) -> RecordField[
        list[list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]:
        """The handle of the field whose record this block reads."""

    def field(self, name: str) -> Read7[_O]:
        """``name: reader``: a field, finished by its reader."""

    @overload
    def compute(
        self, name: str, value: IntExpr | int, *, as_: None = None
    ) -> IntField[
        list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def compute(
        self, name: str, value: BigIntExpr, *, as_: None = None
    ) -> BigIntField[
        list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def compute(
        self, name: str, value: FloatExpr | float, *, as_: None = None
    ) -> FloatField[
        list[list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def compute(
        self, name: str, value: BoolExpr | bool, *, as_: None = None
    ) -> BoolField[
        list[list[list[list[list[list[list[bool | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def compute(
        self, name: str, value: StrExpr | str, *, as_: None = None
    ) -> StrField[
        list[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def compute(
        self, name: str, value: RecordExpr, *, as_: None = None
    ) -> RecordField[
        list[list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def compute(self, name: str, value: DynExpr, *, as_: None = None) -> DynField: ...
    @overload
    def compute(self, name: str, value: _Value, *, as_: type[_F]) -> _F:
        """``name = expr``: a computed field. Its handle has the depth and
        presence of the block, unless ``as_`` gives its handle type, such as
        ``ib.IntField[list[int]]`` for a copy of the projection ``xs.x``.
        ``build()`` checks the handle against the reader spec's schema."""

    def line_block(self) -> Scope7[_O]:
        """``line { ... }``: one line read by a block, entered with
        ``with``, whose fields join this record."""

    @overload
    def capture(
        self, name: str, reader: IntReader
    ) -> IntField[
        list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def capture(
        self, name: str, reader: BigIntReader
    ) -> BigIntField[
        list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def capture(
        self, name: str, reader: FloatReader
    ) -> FloatField[
        list[list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def capture(
        self, name: str, reader: StrReader
    ) -> StrField[
        list[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]:
        """A capture for a pattern of this block: a field of its record that
        the pattern reads with the scalar ``reader``."""

    def sections(self, until: Until, *, skip_other: bool = False) -> Arms7[_O]:
        """``sections until ...``: sections in any order, each starting at
        one of its arm's labels, written in a ``with`` block of arms.
        ``skip_other`` skips sections whose label no arm has."""

class Scope8(Scope[_O]):
    """A block below 8 arrays. A handle it returns reads
    ``list[list[list[list[list[list[list[list[T | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O``."""

    def __enter__(self) -> Scope8[_O]: ...
    @property
    def record(
        self,
    ) -> RecordField[
        list[
            list[list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
        ]
        | _O
    ]:
        """The handle of the field whose record this block reads."""

    def field(self, name: str) -> Read8[_O]:
        """``name: reader``: a field, finished by its reader."""

    @overload
    def compute(
        self, name: str, value: IntExpr | int, *, as_: None = None
    ) -> IntField[
        list[list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def compute(
        self, name: str, value: BigIntExpr, *, as_: None = None
    ) -> BigIntField[
        list[list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def compute(
        self, name: str, value: FloatExpr | float, *, as_: None = None
    ) -> FloatField[
        list[
            list[list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
        ]
        | _O
    ]: ...
    @overload
    def compute(
        self, name: str, value: BoolExpr | bool, *, as_: None = None
    ) -> BoolField[
        list[list[list[list[list[list[list[list[bool | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def compute(
        self, name: str, value: StrExpr | str, *, as_: None = None
    ) -> StrField[
        list[list[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def compute(
        self, name: str, value: RecordExpr, *, as_: None = None
    ) -> RecordField[
        list[
            list[list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
        ]
        | _O
    ]: ...
    @overload
    def compute(self, name: str, value: DynExpr, *, as_: None = None) -> DynField: ...
    @overload
    def compute(self, name: str, value: _Value, *, as_: type[_F]) -> _F:
        """``name = expr``: a computed field. Its handle has the depth and
        presence of the block, unless ``as_`` gives its handle type, such as
        ``ib.IntField[list[int]]`` for a copy of the projection ``xs.x``.
        ``build()`` checks the handle against the reader spec's schema."""

    def line_block(self) -> Scope8[_O]:
        """``line { ... }``: one line read by a block, entered with
        ``with``, whose fields join this record."""

    @overload
    def capture(
        self, name: str, reader: IntReader
    ) -> IntField[
        list[list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def capture(
        self, name: str, reader: BigIntReader
    ) -> BigIntField[
        list[list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def capture(
        self, name: str, reader: FloatReader
    ) -> FloatField[
        list[
            list[list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
        ]
        | _O
    ]: ...
    @overload
    def capture(
        self, name: str, reader: StrReader
    ) -> StrField[
        list[list[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]:
        """A capture for a pattern of this block: a field of its record that
        the pattern reads with the scalar ``reader``."""

    def sections(self, until: Until, *, skip_other: bool = False) -> Arms8[_O]:
        """``sections until ...``: sections in any order, each starting at
        one of its arm's labels, written in a ``with`` block of arms.
        ``skip_other`` skips sections whose label no arm has."""

class ScopeN(Scope[_O]):
    """A block below more than 8 arrays. A handle it returns reads
    ``Any``."""

    def __enter__(self) -> ScopeN[_O]: ...
    @property
    def record(self) -> DynField:
        """The handle of the field whose record this block reads."""

    def field(self, name: str) -> ReadN[_O]:
        """``name: reader``: a field, finished by its reader."""

    @overload
    def compute(self, name: str, value: _Value, *, as_: None = None) -> DynField: ...
    @overload
    def compute(self, name: str, value: _Value, *, as_: type[_F]) -> _F:
        """``name = expr``: a computed field. Its handle has the depth and
        presence of the block, unless ``as_`` gives its handle type, such as
        ``ib.IntField[list[int]]`` for a copy of the projection ``xs.x``.
        ``build()`` checks the handle against the reader spec's schema."""

    def line_block(self) -> ScopeN[_O]:
        """``line { ... }``: one line read by a block, entered with
        ``with``, whose fields join this record."""

    def capture(self, name: str, reader: Reader) -> DynField:
        """A capture for a pattern of this block: a field of its record that
        the pattern reads with the scalar ``reader``."""

    def sections(self, until: Until, *, skip_other: bool = False) -> ArmsN[_O]:
        """``sections until ...``: sections in any order, each starting at
        one of its arm's labels, written in a ``with`` block of arms.
        ``skip_other`` skips sections whose label no arm has."""

class Read0(Read[_O]):
    """A field statement below 0 arrays."""

    def each(self, count: _Int) -> Read1[_O]:
        """``[n] reader``: exactly ``n`` elements."""

    def each_as(self, count: _Int) -> tuple[Read1[_O], IntExpr]:
        """``[n as i] reader``: exactly ``n`` elements, with the index ``i``,
        an int expression, in reach of the element reader."""

    def count(
        self, low: _Int | None = None, high: _Int | None = None, *, below: _Int | None = None
    ) -> Read1[_O]:
        """``[low..high] reader``: as many elements as the range allows;
        ``below`` is an exclusive end."""

    def open(self) -> Read1[_O]:
        """``[] reader``: elements until the reader no longer applies."""

    def until_blank(self) -> Read1[_O]:
        """``[until blank] reader``."""

    def until_blank_or_eof(self) -> Read1[_O]:
        """``[until blank or eof] reader``."""

    def until(self, sentinel: str) -> Read1[_O]:
        """``[until "END"] scalar``: scalars up to a sentinel token."""

    def until_number(self, sentinel: int) -> Read1[_O]:
        """``[until -1] scalar``: scalars up to a sentinel number."""

    def until_bigint(self, sentinel: int | str) -> Read1[_O]:
        """``[until 0n] scalar``, with a bigint sentinel."""

    def line(self) -> Read0[_O]:
        """``line reader``: the reader reads one whole line."""

    @overload
    def read(self, reader: IntReader) -> IntField[int | _O]: ...
    @overload
    def read(self, reader: Array1[IntReader]) -> IntField[list[int | _O] | _O]: ...
    @overload
    def read(self, reader: Array2[IntReader]) -> IntField[list[list[int | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: BigIntReader) -> BigIntField[int | _O]: ...
    @overload
    def read(self, reader: Array1[BigIntReader]) -> BigIntField[list[int | _O] | _O]: ...
    @overload
    def read(self, reader: Array2[BigIntReader]) -> BigIntField[list[list[int | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: FloatReader) -> FloatField[float | _O]: ...
    @overload
    def read(self, reader: Array1[FloatReader]) -> FloatField[list[float | _O] | _O]: ...
    @overload
    def read(self, reader: Array2[FloatReader]) -> FloatField[list[list[float | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: StrReader) -> StrField[str | _O]: ...
    @overload
    def read(self, reader: Array1[StrReader]) -> StrField[list[str | _O] | _O]: ...
    @overload
    def read(self, reader: Array2[StrReader]) -> StrField[list[list[str | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: RecordReader) -> RecordField[Record | _O]: ...
    @overload
    def read(self, reader: Array1[RecordReader]) -> RecordField[list[Record | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[list[list[Record | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: MatrixReader[int]) -> MatrixField[Matrix[int] | _O]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[list[Matrix[int] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[list[list[Matrix[int] | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: MatrixReader[float]) -> MatrixField[Matrix[float] | _O]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[list[Matrix[float] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[list[list[Matrix[float] | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    def block(self) -> Scope0[_O]:
        """``{ ... }``: a block of statements, one record, entered with
        ``with``. Its ``record`` is the handle of this field."""

    def pattern(self) -> Scope0[_O]:
        """``line "pattern"``: one line matched against a pattern, whose
        captures are the fields of the record. Give the pattern with
        ``pattern`` in the block."""

    def keyed(self, count: _Int, by: str, base: int) -> Scope1[_O]:
        """``keyed n by NAME from b line { ... }``: ``n`` rows, placed by the
        key field ``by`` counting from ``base``."""

    def choice(self) -> Choice0[_O]:
        """``choice { ... }``: the first branch that matches, entered with
        ``with``."""

    def if_(
        self,
        condition: _Bool,
        then: Callable[[Read0[_O]], _A],
        otherwise: Callable[[Read0[_O]], _B],
    ) -> tuple[_A, _B]:
        """``if cond then A else B``. Each function finishes the same field
        and returns its handle as that arm reads it."""

class Read1(Read[_O]):
    """A field statement below 1 arrays."""

    def each(self, count: _Int) -> Read2[_O]:
        """``[n] reader``: exactly ``n`` elements."""

    def each_as(self, count: _Int) -> tuple[Read2[_O], IntExpr]:
        """``[n as i] reader``: exactly ``n`` elements, with the index ``i``,
        an int expression, in reach of the element reader."""

    def count(
        self, low: _Int | None = None, high: _Int | None = None, *, below: _Int | None = None
    ) -> Read2[_O]:
        """``[low..high] reader``: as many elements as the range allows;
        ``below`` is an exclusive end."""

    def open(self) -> Read2[_O]:
        """``[] reader``: elements until the reader no longer applies."""

    def until_blank(self) -> Read2[_O]:
        """``[until blank] reader``."""

    def until_blank_or_eof(self) -> Read2[_O]:
        """``[until blank or eof] reader``."""

    def until(self, sentinel: str) -> Read2[_O]:
        """``[until "END"] scalar``: scalars up to a sentinel token."""

    def until_number(self, sentinel: int) -> Read2[_O]:
        """``[until -1] scalar``: scalars up to a sentinel number."""

    def until_bigint(self, sentinel: int | str) -> Read2[_O]:
        """``[until 0n] scalar``, with a bigint sentinel."""

    def line(self) -> Read1[_O]:
        """``line reader``: the reader reads one whole line."""

    @overload
    def read(self, reader: IntReader) -> IntField[list[int | _O] | _O]: ...
    @overload
    def read(self, reader: Array1[IntReader]) -> IntField[list[list[int | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[list[list[list[int | _O] | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: BigIntReader) -> BigIntField[list[int | _O] | _O]: ...
    @overload
    def read(self, reader: Array1[BigIntReader]) -> BigIntField[list[list[int | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[list[list[list[int | _O] | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: FloatReader) -> FloatField[list[float | _O] | _O]: ...
    @overload
    def read(self, reader: Array1[FloatReader]) -> FloatField[list[list[float | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[list[list[list[float | _O] | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: StrReader) -> StrField[list[str | _O] | _O]: ...
    @overload
    def read(self, reader: Array1[StrReader]) -> StrField[list[list[str | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[list[list[list[str | _O] | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: RecordReader) -> RecordField[list[Record | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[list[list[Record | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[list[list[list[Record | _O] | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: MatrixReader[int]) -> MatrixField[list[Matrix[int] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[list[list[Matrix[int] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[list[list[list[Matrix[int] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: MatrixReader[float]) -> MatrixField[list[Matrix[float] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[list[list[Matrix[float] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[list[list[list[Matrix[float] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    def block(self) -> Scope1[_O]:
        """``{ ... }``: a block of statements, one record, entered with
        ``with``. Its ``record`` is the handle of this field."""

    def pattern(self) -> Scope1[_O]:
        """``line "pattern"``: one line matched against a pattern, whose
        captures are the fields of the record. Give the pattern with
        ``pattern`` in the block."""

    def keyed(self, count: _Int, by: str, base: int) -> Scope2[_O]:
        """``keyed n by NAME from b line { ... }``: ``n`` rows, placed by the
        key field ``by`` counting from ``base``."""

    def choice(self) -> Choice1[_O]:
        """``choice { ... }``: the first branch that matches, entered with
        ``with``."""

    def if_(
        self,
        condition: _Bool,
        then: Callable[[Read1[_O]], _A],
        otherwise: Callable[[Read1[_O]], _B],
    ) -> tuple[_A, _B]:
        """``if cond then A else B``. Each function finishes the same field
        and returns its handle as that arm reads it."""

class Read2(Read[_O]):
    """A field statement below 2 arrays."""

    def each(self, count: _Int) -> Read3[_O]:
        """``[n] reader``: exactly ``n`` elements."""

    def each_as(self, count: _Int) -> tuple[Read3[_O], IntExpr]:
        """``[n as i] reader``: exactly ``n`` elements, with the index ``i``,
        an int expression, in reach of the element reader."""

    def count(
        self, low: _Int | None = None, high: _Int | None = None, *, below: _Int | None = None
    ) -> Read3[_O]:
        """``[low..high] reader``: as many elements as the range allows;
        ``below`` is an exclusive end."""

    def open(self) -> Read3[_O]:
        """``[] reader``: elements until the reader no longer applies."""

    def until_blank(self) -> Read3[_O]:
        """``[until blank] reader``."""

    def until_blank_or_eof(self) -> Read3[_O]:
        """``[until blank or eof] reader``."""

    def until(self, sentinel: str) -> Read3[_O]:
        """``[until "END"] scalar``: scalars up to a sentinel token."""

    def until_number(self, sentinel: int) -> Read3[_O]:
        """``[until -1] scalar``: scalars up to a sentinel number."""

    def until_bigint(self, sentinel: int | str) -> Read3[_O]:
        """``[until 0n] scalar``, with a bigint sentinel."""

    def line(self) -> Read2[_O]:
        """``line reader``: the reader reads one whole line."""

    @overload
    def read(self, reader: IntReader) -> IntField[list[list[int | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[list[list[list[int | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[list[list[list[list[int | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: BigIntReader) -> BigIntField[list[list[int | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[list[list[list[int | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[list[list[list[list[int | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: FloatReader) -> FloatField[list[list[float | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[list[list[list[float | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[list[list[list[list[float | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: StrReader) -> StrField[list[list[str | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[list[list[list[str | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[list[list[list[list[str | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: RecordReader) -> RecordField[list[list[Record | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[list[list[list[Record | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[list[list[Matrix[int] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[list[list[list[Matrix[int] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[list[list[list[list[Matrix[int] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[list[list[Matrix[float] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[list[list[list[Matrix[float] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[list[list[list[list[Matrix[float] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    def block(self) -> Scope2[_O]:
        """``{ ... }``: a block of statements, one record, entered with
        ``with``. Its ``record`` is the handle of this field."""

    def pattern(self) -> Scope2[_O]:
        """``line "pattern"``: one line matched against a pattern, whose
        captures are the fields of the record. Give the pattern with
        ``pattern`` in the block."""

    def keyed(self, count: _Int, by: str, base: int) -> Scope3[_O]:
        """``keyed n by NAME from b line { ... }``: ``n`` rows, placed by the
        key field ``by`` counting from ``base``."""

    def choice(self) -> Choice2[_O]:
        """``choice { ... }``: the first branch that matches, entered with
        ``with``."""

    def if_(
        self,
        condition: _Bool,
        then: Callable[[Read2[_O]], _A],
        otherwise: Callable[[Read2[_O]], _B],
    ) -> tuple[_A, _B]:
        """``if cond then A else B``. Each function finishes the same field
        and returns its handle as that arm reads it."""

class Read3(Read[_O]):
    """A field statement below 3 arrays."""

    def each(self, count: _Int) -> Read4[_O]:
        """``[n] reader``: exactly ``n`` elements."""

    def each_as(self, count: _Int) -> tuple[Read4[_O], IntExpr]:
        """``[n as i] reader``: exactly ``n`` elements, with the index ``i``,
        an int expression, in reach of the element reader."""

    def count(
        self, low: _Int | None = None, high: _Int | None = None, *, below: _Int | None = None
    ) -> Read4[_O]:
        """``[low..high] reader``: as many elements as the range allows;
        ``below`` is an exclusive end."""

    def open(self) -> Read4[_O]:
        """``[] reader``: elements until the reader no longer applies."""

    def until_blank(self) -> Read4[_O]:
        """``[until blank] reader``."""

    def until_blank_or_eof(self) -> Read4[_O]:
        """``[until blank or eof] reader``."""

    def until(self, sentinel: str) -> Read4[_O]:
        """``[until "END"] scalar``: scalars up to a sentinel token."""

    def until_number(self, sentinel: int) -> Read4[_O]:
        """``[until -1] scalar``: scalars up to a sentinel number."""

    def until_bigint(self, sentinel: int | str) -> Read4[_O]:
        """``[until 0n] scalar``, with a bigint sentinel."""

    def line(self) -> Read3[_O]:
        """``line reader``: the reader reads one whole line."""

    @overload
    def read(self, reader: IntReader) -> IntField[list[list[list[int | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[list[list[list[list[int | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[list[list[list[int | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[list[list[list[list[int | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[list[list[list[float | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[list[list[list[list[float | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: StrReader) -> StrField[list[list[list[str | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[list[list[list[list[str | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[list[list[list[Record | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[list[list[list[Matrix[int] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[list[list[list[list[Matrix[int] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[list[list[list[list[list[Matrix[int] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[list[list[list[Matrix[float] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[list[list[list[list[Matrix[float] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[list[list[list[list[list[Matrix[float] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    def block(self) -> Scope3[_O]:
        """``{ ... }``: a block of statements, one record, entered with
        ``with``. Its ``record`` is the handle of this field."""

    def pattern(self) -> Scope3[_O]:
        """``line "pattern"``: one line matched against a pattern, whose
        captures are the fields of the record. Give the pattern with
        ``pattern`` in the block."""

    def keyed(self, count: _Int, by: str, base: int) -> Scope4[_O]:
        """``keyed n by NAME from b line { ... }``: ``n`` rows, placed by the
        key field ``by`` counting from ``base``."""

    def choice(self) -> Choice3[_O]:
        """``choice { ... }``: the first branch that matches, entered with
        ``with``."""

    def if_(
        self,
        condition: _Bool,
        then: Callable[[Read3[_O]], _A],
        otherwise: Callable[[Read3[_O]], _B],
    ) -> tuple[_A, _B]:
        """``if cond then A else B``. Each function finishes the same field
        and returns its handle as that arm reads it."""

class Read4(Read[_O]):
    """A field statement below 4 arrays."""

    def each(self, count: _Int) -> Read5[_O]:
        """``[n] reader``: exactly ``n`` elements."""

    def each_as(self, count: _Int) -> tuple[Read5[_O], IntExpr]:
        """``[n as i] reader``: exactly ``n`` elements, with the index ``i``,
        an int expression, in reach of the element reader."""

    def count(
        self, low: _Int | None = None, high: _Int | None = None, *, below: _Int | None = None
    ) -> Read5[_O]:
        """``[low..high] reader``: as many elements as the range allows;
        ``below`` is an exclusive end."""

    def open(self) -> Read5[_O]:
        """``[] reader``: elements until the reader no longer applies."""

    def until_blank(self) -> Read5[_O]:
        """``[until blank] reader``."""

    def until_blank_or_eof(self) -> Read5[_O]:
        """``[until blank or eof] reader``."""

    def until(self, sentinel: str) -> Read5[_O]:
        """``[until "END"] scalar``: scalars up to a sentinel token."""

    def until_number(self, sentinel: int) -> Read5[_O]:
        """``[until -1] scalar``: scalars up to a sentinel number."""

    def until_bigint(self, sentinel: int | str) -> Read5[_O]:
        """``[until 0n] scalar``, with a bigint sentinel."""

    def line(self) -> Read4[_O]:
        """``line reader``: the reader reads one whole line."""

    @overload
    def read(
        self, reader: IntReader
    ) -> IntField[list[list[list[list[int | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[list[list[list[list[int | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[
        list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[list[list[list[list[float | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[
        list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: StrReader
    ) -> StrField[list[list[list[list[str | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[
        list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[list[list[list[list[Matrix[int] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[list[list[list[list[list[Matrix[int] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[int] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[list[list[list[list[Matrix[float] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[list[list[list[list[list[Matrix[float] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[float] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    def block(self) -> Scope4[_O]:
        """``{ ... }``: a block of statements, one record, entered with
        ``with``. Its ``record`` is the handle of this field."""

    def pattern(self) -> Scope4[_O]:
        """``line "pattern"``: one line matched against a pattern, whose
        captures are the fields of the record. Give the pattern with
        ``pattern`` in the block."""

    def keyed(self, count: _Int, by: str, base: int) -> Scope5[_O]:
        """``keyed n by NAME from b line { ... }``: ``n`` rows, placed by the
        key field ``by`` counting from ``base``."""

    def choice(self) -> Choice4[_O]:
        """``choice { ... }``: the first branch that matches, entered with
        ``with``."""

    def if_(
        self,
        condition: _Bool,
        then: Callable[[Read4[_O]], _A],
        otherwise: Callable[[Read4[_O]], _B],
    ) -> tuple[_A, _B]:
        """``if cond then A else B``. Each function finishes the same field
        and returns its handle as that arm reads it."""

class Read5(Read[_O]):
    """A field statement below 5 arrays."""

    def each(self, count: _Int) -> Read6[_O]:
        """``[n] reader``: exactly ``n`` elements."""

    def each_as(self, count: _Int) -> tuple[Read6[_O], IntExpr]:
        """``[n as i] reader``: exactly ``n`` elements, with the index ``i``,
        an int expression, in reach of the element reader."""

    def count(
        self, low: _Int | None = None, high: _Int | None = None, *, below: _Int | None = None
    ) -> Read6[_O]:
        """``[low..high] reader``: as many elements as the range allows;
        ``below`` is an exclusive end."""

    def open(self) -> Read6[_O]:
        """``[] reader``: elements until the reader no longer applies."""

    def until_blank(self) -> Read6[_O]:
        """``[until blank] reader``."""

    def until_blank_or_eof(self) -> Read6[_O]:
        """``[until blank or eof] reader``."""

    def until(self, sentinel: str) -> Read6[_O]:
        """``[until "END"] scalar``: scalars up to a sentinel token."""

    def until_number(self, sentinel: int) -> Read6[_O]:
        """``[until -1] scalar``: scalars up to a sentinel number."""

    def until_bigint(self, sentinel: int | str) -> Read6[_O]:
        """``[until 0n] scalar``, with a bigint sentinel."""

    def line(self) -> Read5[_O]:
        """``line reader``: the reader reads one whole line."""

    @overload
    def read(
        self, reader: IntReader
    ) -> IntField[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[
        list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[
        list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[
        list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[
        list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[
        list[list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: StrReader
    ) -> StrField[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[
        list[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[
        list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[
        list[list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[list[list[list[list[list[Matrix[int] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[int] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[
        list[list[list[list[list[list[list[Matrix[int] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[list[list[list[list[list[Matrix[float] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[float] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[
        list[list[list[list[list[list[list[Matrix[float] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    def block(self) -> Scope5[_O]:
        """``{ ... }``: a block of statements, one record, entered with
        ``with``. Its ``record`` is the handle of this field."""

    def pattern(self) -> Scope5[_O]:
        """``line "pattern"``: one line matched against a pattern, whose
        captures are the fields of the record. Give the pattern with
        ``pattern`` in the block."""

    def keyed(self, count: _Int, by: str, base: int) -> Scope6[_O]:
        """``keyed n by NAME from b line { ... }``: ``n`` rows, placed by the
        key field ``by`` counting from ``base``."""

    def choice(self) -> Choice5[_O]:
        """``choice { ... }``: the first branch that matches, entered with
        ``with``."""

    def if_(
        self,
        condition: _Bool,
        then: Callable[[Read5[_O]], _A],
        otherwise: Callable[[Read5[_O]], _B],
    ) -> tuple[_A, _B]:
        """``if cond then A else B``. Each function finishes the same field
        and returns its handle as that arm reads it."""

class Read6(Read[_O]):
    """A field statement below 6 arrays."""

    def each(self, count: _Int) -> Read7[_O]:
        """``[n] reader``: exactly ``n`` elements."""

    def each_as(self, count: _Int) -> tuple[Read7[_O], IntExpr]:
        """``[n as i] reader``: exactly ``n`` elements, with the index ``i``,
        an int expression, in reach of the element reader."""

    def count(
        self, low: _Int | None = None, high: _Int | None = None, *, below: _Int | None = None
    ) -> Read7[_O]:
        """``[low..high] reader``: as many elements as the range allows;
        ``below`` is an exclusive end."""

    def open(self) -> Read7[_O]:
        """``[] reader``: elements until the reader no longer applies."""

    def until_blank(self) -> Read7[_O]:
        """``[until blank] reader``."""

    def until_blank_or_eof(self) -> Read7[_O]:
        """``[until blank or eof] reader``."""

    def until(self, sentinel: str) -> Read7[_O]:
        """``[until "END"] scalar``: scalars up to a sentinel token."""

    def until_number(self, sentinel: int) -> Read7[_O]:
        """``[until -1] scalar``: scalars up to a sentinel number."""

    def until_bigint(self, sentinel: int | str) -> Read7[_O]:
        """``[until 0n] scalar``, with a bigint sentinel."""

    def line(self) -> Read6[_O]:
        """``line reader``: the reader reads one whole line."""

    @overload
    def read(
        self, reader: IntReader
    ) -> IntField[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[
        list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[
        list[list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[
        list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[
        list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[
        list[list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[
        list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[
        list[list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[
        list[
            list[list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
        ]
        | _O
    ]: ...
    @overload
    def read(
        self, reader: StrReader
    ) -> StrField[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[
        list[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[
        list[list[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[
        list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[
        list[list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[
        list[
            list[list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
        ]
        | _O
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[int] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[
        list[list[list[list[list[list[list[Matrix[int] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[
        list[
            list[list[list[list[list[list[list[Matrix[int] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
            | _O
        ]
        | _O
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[float] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[
        list[list[list[list[list[list[list[Matrix[float] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[
        list[
            list[
                list[list[list[list[list[list[Matrix[float] | _O] | _O] | _O] | _O] | _O] | _O] | _O
            ]
            | _O
        ]
        | _O
    ]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    def block(self) -> Scope6[_O]:
        """``{ ... }``: a block of statements, one record, entered with
        ``with``. Its ``record`` is the handle of this field."""

    def pattern(self) -> Scope6[_O]:
        """``line "pattern"``: one line matched against a pattern, whose
        captures are the fields of the record. Give the pattern with
        ``pattern`` in the block."""

    def keyed(self, count: _Int, by: str, base: int) -> Scope7[_O]:
        """``keyed n by NAME from b line { ... }``: ``n`` rows, placed by the
        key field ``by`` counting from ``base``."""

    def choice(self) -> Choice6[_O]:
        """``choice { ... }``: the first branch that matches, entered with
        ``with``."""

    def if_(
        self,
        condition: _Bool,
        then: Callable[[Read6[_O]], _A],
        otherwise: Callable[[Read6[_O]], _B],
    ) -> tuple[_A, _B]:
        """``if cond then A else B``. Each function finishes the same field
        and returns its handle as that arm reads it."""

class Read7(Read[_O]):
    """A field statement below 7 arrays."""

    def each(self, count: _Int) -> Read8[_O]:
        """``[n] reader``: exactly ``n`` elements."""

    def each_as(self, count: _Int) -> tuple[Read8[_O], IntExpr]:
        """``[n as i] reader``: exactly ``n`` elements, with the index ``i``,
        an int expression, in reach of the element reader."""

    def count(
        self, low: _Int | None = None, high: _Int | None = None, *, below: _Int | None = None
    ) -> Read8[_O]:
        """``[low..high] reader``: as many elements as the range allows;
        ``below`` is an exclusive end."""

    def open(self) -> Read8[_O]:
        """``[] reader``: elements until the reader no longer applies."""

    def until_blank(self) -> Read8[_O]:
        """``[until blank] reader``."""

    def until_blank_or_eof(self) -> Read8[_O]:
        """``[until blank or eof] reader``."""

    def until(self, sentinel: str) -> Read8[_O]:
        """``[until "END"] scalar``: scalars up to a sentinel token."""

    def until_number(self, sentinel: int) -> Read8[_O]:
        """``[until -1] scalar``: scalars up to a sentinel number."""

    def until_bigint(self, sentinel: int | str) -> Read8[_O]:
        """``[until 0n] scalar``, with a bigint sentinel."""

    def line(self) -> Read7[_O]:
        """``line reader``: the reader reads one whole line."""

    @overload
    def read(
        self, reader: IntReader
    ) -> IntField[
        list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[
        list[list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read(self, reader: Array2[IntReader]) -> DynField: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[
        list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[
        list[list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read(self, reader: Array2[BigIntReader]) -> DynField: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[
        list[list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[
        list[
            list[list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
        ]
        | _O
    ]: ...
    @overload
    def read(self, reader: Array2[FloatReader]) -> DynField: ...
    @overload
    def read(
        self, reader: StrReader
    ) -> StrField[
        list[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[
        list[list[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read(self, reader: Array2[StrReader]) -> DynField: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[
        list[list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[
        list[
            list[list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
        ]
        | _O
    ]: ...
    @overload
    def read(self, reader: Array2[RecordReader]) -> DynField: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[
        list[list[list[list[list[list[list[Matrix[int] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[
        list[
            list[list[list[list[list[list[list[Matrix[int] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
            | _O
        ]
        | _O
    ]: ...
    @overload
    def read(self, reader: Array2[MatrixReader[int]]) -> DynField: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[
        list[list[list[list[list[list[list[Matrix[float] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[
        list[
            list[
                list[list[list[list[list[list[Matrix[float] | _O] | _O] | _O] | _O] | _O] | _O] | _O
            ]
            | _O
        ]
        | _O
    ]: ...
    @overload
    def read(self, reader: Array2[MatrixReader[float]]) -> DynField: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    def block(self) -> Scope7[_O]:
        """``{ ... }``: a block of statements, one record, entered with
        ``with``. Its ``record`` is the handle of this field."""

    def pattern(self) -> Scope7[_O]:
        """``line "pattern"``: one line matched against a pattern, whose
        captures are the fields of the record. Give the pattern with
        ``pattern`` in the block."""

    def keyed(self, count: _Int, by: str, base: int) -> Scope8[_O]:
        """``keyed n by NAME from b line { ... }``: ``n`` rows, placed by the
        key field ``by`` counting from ``base``."""

    def choice(self) -> Choice7[_O]:
        """``choice { ... }``: the first branch that matches, entered with
        ``with``."""

    def if_(
        self,
        condition: _Bool,
        then: Callable[[Read7[_O]], _A],
        otherwise: Callable[[Read7[_O]], _B],
    ) -> tuple[_A, _B]:
        """``if cond then A else B``. Each function finishes the same field
        and returns its handle as that arm reads it."""

class Read8(Read[_O]):
    """A field statement below 8 arrays."""

    def each(self, count: _Int) -> ReadN[_O]:
        """``[n] reader``: exactly ``n`` elements."""

    def each_as(self, count: _Int) -> tuple[ReadN[_O], IntExpr]:
        """``[n as i] reader``: exactly ``n`` elements, with the index ``i``,
        an int expression, in reach of the element reader."""

    def count(
        self, low: _Int | None = None, high: _Int | None = None, *, below: _Int | None = None
    ) -> ReadN[_O]:
        """``[low..high] reader``: as many elements as the range allows;
        ``below`` is an exclusive end."""

    def open(self) -> ReadN[_O]:
        """``[] reader``: elements until the reader no longer applies."""

    def until_blank(self) -> ReadN[_O]:
        """``[until blank] reader``."""

    def until_blank_or_eof(self) -> ReadN[_O]:
        """``[until blank or eof] reader``."""

    def until(self, sentinel: str) -> ReadN[_O]:
        """``[until "END"] scalar``: scalars up to a sentinel token."""

    def until_number(self, sentinel: int) -> ReadN[_O]:
        """``[until -1] scalar``: scalars up to a sentinel number."""

    def until_bigint(self, sentinel: int | str) -> ReadN[_O]:
        """``[until 0n] scalar``, with a bigint sentinel."""

    def line(self) -> Read8[_O]:
        """``line reader``: the reader reads one whole line."""

    @overload
    def read(
        self, reader: IntReader
    ) -> IntField[
        list[list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read(self, reader: Array1[IntReader]) -> DynField: ...
    @overload
    def read(self, reader: Array2[IntReader]) -> DynField: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[
        list[list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read(self, reader: Array1[BigIntReader]) -> DynField: ...
    @overload
    def read(self, reader: Array2[BigIntReader]) -> DynField: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[
        list[
            list[list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
        ]
        | _O
    ]: ...
    @overload
    def read(self, reader: Array1[FloatReader]) -> DynField: ...
    @overload
    def read(self, reader: Array2[FloatReader]) -> DynField: ...
    @overload
    def read(
        self, reader: StrReader
    ) -> StrField[
        list[list[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read(self, reader: Array1[StrReader]) -> DynField: ...
    @overload
    def read(self, reader: Array2[StrReader]) -> DynField: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[
        list[
            list[list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
        ]
        | _O
    ]: ...
    @overload
    def read(self, reader: Array1[RecordReader]) -> DynField: ...
    @overload
    def read(self, reader: Array2[RecordReader]) -> DynField: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[
        list[
            list[list[list[list[list[list[list[Matrix[int] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
            | _O
        ]
        | _O
    ]: ...
    @overload
    def read(self, reader: Array1[MatrixReader[int]]) -> DynField: ...
    @overload
    def read(self, reader: Array2[MatrixReader[int]]) -> DynField: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[
        list[
            list[
                list[list[list[list[list[list[Matrix[float] | _O] | _O] | _O] | _O] | _O] | _O] | _O
            ]
            | _O
        ]
        | _O
    ]: ...
    @overload
    def read(self, reader: Array1[MatrixReader[float]]) -> DynField: ...
    @overload
    def read(self, reader: Array2[MatrixReader[float]]) -> DynField: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    def block(self) -> Scope8[_O]:
        """``{ ... }``: a block of statements, one record, entered with
        ``with``. Its ``record`` is the handle of this field."""

    def pattern(self) -> Scope8[_O]:
        """``line "pattern"``: one line matched against a pattern, whose
        captures are the fields of the record. Give the pattern with
        ``pattern`` in the block."""

    def keyed(self, count: _Int, by: str, base: int) -> ScopeN[_O]:
        """``keyed n by NAME from b line { ... }``: ``n`` rows, placed by the
        key field ``by`` counting from ``base``."""

    def choice(self) -> Choice8[_O]:
        """``choice { ... }``: the first branch that matches, entered with
        ``with``."""

    def if_(
        self,
        condition: _Bool,
        then: Callable[[Read8[_O]], _A],
        otherwise: Callable[[Read8[_O]], _B],
    ) -> tuple[_A, _B]:
        """``if cond then A else B``. Each function finishes the same field
        and returns its handle as that arm reads it."""

class ReadN(Read[_O]):
    """A field statement below more than 8 arrays."""

    def each(self, count: _Int) -> ReadN[_O]:
        """``[n] reader``: exactly ``n`` elements."""

    def each_as(self, count: _Int) -> tuple[ReadN[_O], IntExpr]:
        """``[n as i] reader``: exactly ``n`` elements, with the index ``i``,
        an int expression, in reach of the element reader."""

    def count(
        self, low: _Int | None = None, high: _Int | None = None, *, below: _Int | None = None
    ) -> ReadN[_O]:
        """``[low..high] reader``: as many elements as the range allows;
        ``below`` is an exclusive end."""

    def open(self) -> ReadN[_O]:
        """``[] reader``: elements until the reader no longer applies."""

    def until_blank(self) -> ReadN[_O]:
        """``[until blank] reader``."""

    def until_blank_or_eof(self) -> ReadN[_O]:
        """``[until blank or eof] reader``."""

    def until(self, sentinel: str) -> ReadN[_O]:
        """``[until "END"] scalar``: scalars up to a sentinel token."""

    def until_number(self, sentinel: int) -> ReadN[_O]:
        """``[until -1] scalar``: scalars up to a sentinel number."""

    def until_bigint(self, sentinel: int | str) -> ReadN[_O]:
        """``[until 0n] scalar``, with a bigint sentinel."""

    def line(self) -> ReadN[_O]:
        """``line reader``: the reader reads one whole line."""

    def read(self, reader: Reader) -> DynField:
        """Finish with a reader written without a block."""

    def block(self) -> ScopeN[_O]:
        """``{ ... }``: a block of statements, one record, entered with
        ``with``. Its ``record`` is the handle of this field."""

    def pattern(self) -> ScopeN[_O]:
        """``line "pattern"``: one line matched against a pattern, whose
        captures are the fields of the record. Give the pattern with
        ``pattern`` in the block."""

    def keyed(self, count: _Int, by: str, base: int) -> ScopeN[_O]:
        """``keyed n by NAME from b line { ... }``: ``n`` rows, placed by the
        key field ``by`` counting from ``base``."""

    def choice(self) -> ChoiceN[_O]:
        """``choice { ... }``: the first branch that matches, entered with
        ``with``."""

    def if_(
        self,
        condition: _Bool,
        then: Callable[[ReadN[_O]], _A],
        otherwise: Callable[[ReadN[_O]], _B],
    ) -> tuple[_A, _B]:
        """``if cond then A else B``. Each function finishes the same field
        and returns its handle as that arm reads it."""

class Arms0(Arms[_O]):
    """The arms of a ``sections`` statement, entered with ``with``."""

    def __enter__(self) -> Arms0[_O]: ...
    def arm(self, name: str, *labels: str) -> Arm0[_O, _O]:
        """``name: "LABEL" | "ALIAS" ...``: an arm, finished by its reader."""

class Arms1(Arms[_O]):
    """The arms of a ``sections`` statement, entered with ``with``."""

    def __enter__(self) -> Arms1[_O]: ...
    def arm(self, name: str, *labels: str) -> Arm1[_O, _O]:
        """``name: "LABEL" | "ALIAS" ...``: an arm, finished by its reader."""

class Arms2(Arms[_O]):
    """The arms of a ``sections`` statement, entered with ``with``."""

    def __enter__(self) -> Arms2[_O]: ...
    def arm(self, name: str, *labels: str) -> Arm2[_O, _O]:
        """``name: "LABEL" | "ALIAS" ...``: an arm, finished by its reader."""

class Arms3(Arms[_O]):
    """The arms of a ``sections`` statement, entered with ``with``."""

    def __enter__(self) -> Arms3[_O]: ...
    def arm(self, name: str, *labels: str) -> Arm3[_O, _O]:
        """``name: "LABEL" | "ALIAS" ...``: an arm, finished by its reader."""

class Arms4(Arms[_O]):
    """The arms of a ``sections`` statement, entered with ``with``."""

    def __enter__(self) -> Arms4[_O]: ...
    def arm(self, name: str, *labels: str) -> Arm4[_O, _O]:
        """``name: "LABEL" | "ALIAS" ...``: an arm, finished by its reader."""

class Arms5(Arms[_O]):
    """The arms of a ``sections`` statement, entered with ``with``."""

    def __enter__(self) -> Arms5[_O]: ...
    def arm(self, name: str, *labels: str) -> Arm5[_O, _O]:
        """``name: "LABEL" | "ALIAS" ...``: an arm, finished by its reader."""

class Arms6(Arms[_O]):
    """The arms of a ``sections`` statement, entered with ``with``."""

    def __enter__(self) -> Arms6[_O]: ...
    def arm(self, name: str, *labels: str) -> Arm6[_O, _O]:
        """``name: "LABEL" | "ALIAS" ...``: an arm, finished by its reader."""

class Arms7(Arms[_O]):
    """The arms of a ``sections`` statement, entered with ``with``."""

    def __enter__(self) -> Arms7[_O]: ...
    def arm(self, name: str, *labels: str) -> Arm7[_O, _O]:
        """``name: "LABEL" | "ALIAS" ...``: an arm, finished by its reader."""

class Arms8(Arms[_O]):
    """The arms of a ``sections`` statement, entered with ``with``."""

    def __enter__(self) -> Arms8[_O]: ...
    def arm(self, name: str, *labels: str) -> Arm8[_O, _O]:
        """``name: "LABEL" | "ALIAS" ...``: an arm, finished by its reader."""

class ArmsN(Arms[_O]):
    """The arms of a ``sections`` statement, entered with ``with``."""

    def __enter__(self) -> ArmsN[_O]: ...
    def arm(self, name: str, *labels: str) -> ArmN[_O, _O]:
        """``name: "LABEL" | "ALIAS" ...``: an arm, finished by its reader."""

class Arm0(Arm[_O, _P]):
    """One arm being written; ``_O`` is the presence of the block and
    ``_P`` of the arm."""

    def optional(self) -> Arm0[_O, None]:
        """``optional``: the section may be missing."""

    def many(self) -> Arm1[_O, _P]:
        """``many``: any number of these sections, in order."""

    def required_when(self, condition: _Bool) -> Arm0[_O, None]:
        """``required when cond``: the section must be present when ``cond``
        holds, and may be missing otherwise."""

    @overload
    def read(self, reader: IntReader) -> IntField[int | _P]: ...
    @overload
    def read(self, reader: Array1[IntReader]) -> IntField[list[int | _P] | _P]: ...
    @overload
    def read(self, reader: Array2[IntReader]) -> IntField[list[list[int | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: BigIntReader) -> BigIntField[int | _P]: ...
    @overload
    def read(self, reader: Array1[BigIntReader]) -> BigIntField[list[int | _P] | _P]: ...
    @overload
    def read(self, reader: Array2[BigIntReader]) -> BigIntField[list[list[int | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: FloatReader) -> FloatField[float | _P]: ...
    @overload
    def read(self, reader: Array1[FloatReader]) -> FloatField[list[float | _P] | _P]: ...
    @overload
    def read(self, reader: Array2[FloatReader]) -> FloatField[list[list[float | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: StrReader) -> StrField[str | _P]: ...
    @overload
    def read(self, reader: Array1[StrReader]) -> StrField[list[str | _P] | _P]: ...
    @overload
    def read(self, reader: Array2[StrReader]) -> StrField[list[list[str | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: RecordReader) -> RecordField[Record | _P]: ...
    @overload
    def read(self, reader: Array1[RecordReader]) -> RecordField[list[Record | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[list[list[Record | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: MatrixReader[int]) -> MatrixField[Matrix[int] | _P]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[list[Matrix[int] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[list[list[Matrix[int] | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: MatrixReader[float]) -> MatrixField[Matrix[float] | _P]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[list[Matrix[float] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[list[list[Matrix[float] | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(self, reader: IntReader, default: _Int) -> IntField[int | _O]: ...
    @overload
    def read_or(self, reader: BigIntReader, default: _BigInt) -> BigIntField[int | _O]: ...
    @overload
    def read_or(self, reader: FloatReader, default: _Float) -> FloatField[float | _O]: ...
    @overload
    def read_or(self, reader: StrReader, default: _Str) -> StrField[str | _O]:
        """``name: "LABEL" scalar default value``: the value when the section
        is missing."""

    def block(self) -> Scope0[_P]:
        """``name: "LABEL" { ... }``, entered with ``with``; ``record`` is
        the arm's handle."""

    def inline(self) -> Read0[_P]:
        """``name: "LABEL" reader``, with a reader written with prefixes or a
        block, such as ``[n] int``, a ``choice`` or an ``if``, returned to be
        finished. It reads the rest of the label's line."""

    def after(self) -> Read0[_P]:
        """``name: after "LABEL" reader``: the section's reader, returned to
        be finished, starts after its label line."""

    def keyed(self, low: _Int, high: _Int) -> KeyedArm1[_O]:
        """``name: "LABEL" keyed lo..hi of ...``: sections keyed by a number
        in the label's line, one element per key."""

class Arm1(Arm[_O, _P]):
    """One arm being written; ``_O`` is the presence of the block and
    ``_P`` of the arm."""

    def optional(self) -> Arm1[_O, None]:
        """``optional``: the section may be missing."""

    def many(self) -> Arm2[_O, _P]:
        """``many``: any number of these sections, in order."""

    def required_when(self, condition: _Bool) -> Arm1[_O, None]:
        """``required when cond``: the section must be present when ``cond``
        holds, and may be missing otherwise."""

    @overload
    def read(self, reader: IntReader) -> IntField[list[int | _P] | _P]: ...
    @overload
    def read(self, reader: Array1[IntReader]) -> IntField[list[list[int | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[list[list[list[int | _P] | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: BigIntReader) -> BigIntField[list[int | _P] | _P]: ...
    @overload
    def read(self, reader: Array1[BigIntReader]) -> BigIntField[list[list[int | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[list[list[list[int | _P] | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: FloatReader) -> FloatField[list[float | _P] | _P]: ...
    @overload
    def read(self, reader: Array1[FloatReader]) -> FloatField[list[list[float | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[list[list[list[float | _P] | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: StrReader) -> StrField[list[str | _P] | _P]: ...
    @overload
    def read(self, reader: Array1[StrReader]) -> StrField[list[list[str | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[list[list[list[str | _P] | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: RecordReader) -> RecordField[list[Record | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[list[list[Record | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[list[list[list[Record | _P] | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: MatrixReader[int]) -> MatrixField[list[Matrix[int] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[list[list[Matrix[int] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[list[list[list[Matrix[int] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: MatrixReader[float]) -> MatrixField[list[Matrix[float] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[list[list[Matrix[float] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[list[list[list[Matrix[float] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(self, reader: IntReader, default: _Int) -> IntField[list[int | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: BigIntReader, default: _BigInt
    ) -> BigIntField[list[int | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: FloatReader, default: _Float
    ) -> FloatField[list[float | _O] | _O]: ...
    @overload
    def read_or(self, reader: StrReader, default: _Str) -> StrField[list[str | _O] | _O]:
        """``name: "LABEL" scalar default value``: the value when the section
        is missing."""

    def block(self) -> Scope1[_P]:
        """``name: "LABEL" { ... }``, entered with ``with``; ``record`` is
        the arm's handle."""

    def inline(self) -> Read1[_P]:
        """``name: "LABEL" reader``, with a reader written with prefixes or a
        block, such as ``[n] int``, a ``choice`` or an ``if``, returned to be
        finished. It reads the rest of the label's line."""

    def after(self) -> Read1[_P]:
        """``name: after "LABEL" reader``: the section's reader, returned to
        be finished, starts after its label line."""

    def keyed(self, low: _Int, high: _Int) -> KeyedArm2[_O]:
        """``name: "LABEL" keyed lo..hi of ...``: sections keyed by a number
        in the label's line, one element per key."""

class Arm2(Arm[_O, _P]):
    """One arm being written; ``_O`` is the presence of the block and
    ``_P`` of the arm."""

    def optional(self) -> Arm2[_O, None]:
        """``optional``: the section may be missing."""

    def many(self) -> Arm3[_O, _P]:
        """``many``: any number of these sections, in order."""

    def required_when(self, condition: _Bool) -> Arm2[_O, None]:
        """``required when cond``: the section must be present when ``cond``
        holds, and may be missing otherwise."""

    @overload
    def read(self, reader: IntReader) -> IntField[list[list[int | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[list[list[list[int | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[list[list[list[list[int | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: BigIntReader) -> BigIntField[list[list[int | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[list[list[list[int | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[list[list[list[list[int | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: FloatReader) -> FloatField[list[list[float | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[list[list[list[float | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[list[list[list[list[float | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: StrReader) -> StrField[list[list[str | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[list[list[list[str | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[list[list[list[list[str | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: RecordReader) -> RecordField[list[list[Record | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[list[list[list[Record | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[list[list[list[list[Record | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[list[list[Matrix[int] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[list[list[list[Matrix[int] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[list[list[list[list[Matrix[int] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[list[list[Matrix[float] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[list[list[list[Matrix[float] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[list[list[list[list[Matrix[float] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(
        self, reader: IntReader, default: _Int
    ) -> IntField[list[list[int | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: BigIntReader, default: _BigInt
    ) -> BigIntField[list[list[int | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: FloatReader, default: _Float
    ) -> FloatField[list[list[float | _O] | _O] | _O]: ...
    @overload
    def read_or(self, reader: StrReader, default: _Str) -> StrField[list[list[str | _O] | _O] | _O]:
        """``name: "LABEL" scalar default value``: the value when the section
        is missing."""

    def block(self) -> Scope2[_P]:
        """``name: "LABEL" { ... }``, entered with ``with``; ``record`` is
        the arm's handle."""

    def inline(self) -> Read2[_P]:
        """``name: "LABEL" reader``, with a reader written with prefixes or a
        block, such as ``[n] int``, a ``choice`` or an ``if``, returned to be
        finished. It reads the rest of the label's line."""

    def after(self) -> Read2[_P]:
        """``name: after "LABEL" reader``: the section's reader, returned to
        be finished, starts after its label line."""

    def keyed(self, low: _Int, high: _Int) -> KeyedArm3[_O]:
        """``name: "LABEL" keyed lo..hi of ...``: sections keyed by a number
        in the label's line, one element per key."""

class Arm3(Arm[_O, _P]):
    """One arm being written; ``_O`` is the presence of the block and
    ``_P`` of the arm."""

    def optional(self) -> Arm3[_O, None]:
        """``optional``: the section may be missing."""

    def many(self) -> Arm4[_O, _P]:
        """``many``: any number of these sections, in order."""

    def required_when(self, condition: _Bool) -> Arm3[_O, None]:
        """``required when cond``: the section must be present when ``cond``
        holds, and may be missing otherwise."""

    @overload
    def read(self, reader: IntReader) -> IntField[list[list[list[int | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[list[list[list[list[int | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[list[list[list[int | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[list[list[list[list[int | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[list[list[list[float | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[list[list[list[list[float | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[list[list[list[list[list[float | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: StrReader) -> StrField[list[list[list[str | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[list[list[list[list[str | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[list[list[list[list[list[str | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[list[list[list[Record | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[list[list[list[list[Record | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[list[list[list[list[list[Record | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[list[list[list[Matrix[int] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[list[list[list[list[Matrix[int] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[list[list[list[list[list[Matrix[int] | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[list[list[list[Matrix[float] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[list[list[list[list[Matrix[float] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[list[list[list[list[list[Matrix[float] | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(
        self, reader: IntReader, default: _Int
    ) -> IntField[list[list[list[int | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: BigIntReader, default: _BigInt
    ) -> BigIntField[list[list[list[int | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: FloatReader, default: _Float
    ) -> FloatField[list[list[list[float | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: StrReader, default: _Str
    ) -> StrField[list[list[list[str | _O] | _O] | _O] | _O]:
        """``name: "LABEL" scalar default value``: the value when the section
        is missing."""

    def block(self) -> Scope3[_P]:
        """``name: "LABEL" { ... }``, entered with ``with``; ``record`` is
        the arm's handle."""

    def inline(self) -> Read3[_P]:
        """``name: "LABEL" reader``, with a reader written with prefixes or a
        block, such as ``[n] int``, a ``choice`` or an ``if``, returned to be
        finished. It reads the rest of the label's line."""

    def after(self) -> Read3[_P]:
        """``name: after "LABEL" reader``: the section's reader, returned to
        be finished, starts after its label line."""

    def keyed(self, low: _Int, high: _Int) -> KeyedArm4[_O]:
        """``name: "LABEL" keyed lo..hi of ...``: sections keyed by a number
        in the label's line, one element per key."""

class Arm4(Arm[_O, _P]):
    """One arm being written; ``_O`` is the presence of the block and
    ``_P`` of the arm."""

    def optional(self) -> Arm4[_O, None]:
        """``optional``: the section may be missing."""

    def many(self) -> Arm5[_O, _P]:
        """``many``: any number of these sections, in order."""

    def required_when(self, condition: _Bool) -> Arm4[_O, None]:
        """``required when cond``: the section must be present when ``cond``
        holds, and may be missing otherwise."""

    @overload
    def read(
        self, reader: IntReader
    ) -> IntField[list[list[list[list[int | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[list[list[list[list[int | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[
        list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[list[list[list[list[float | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[list[list[list[list[list[float | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[
        list[list[list[list[list[list[float | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: StrReader
    ) -> StrField[list[list[list[list[str | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[list[list[list[list[list[str | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[list[list[list[list[list[list[str | _P] | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[list[list[list[list[Record | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[list[list[list[list[list[Record | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[
        list[list[list[list[list[list[Record | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[list[list[list[list[Matrix[int] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[list[list[list[list[list[Matrix[int] | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[int] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[list[list[list[list[Matrix[float] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[list[list[list[list[list[Matrix[float] | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[float] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(
        self, reader: IntReader, default: _Int
    ) -> IntField[list[list[list[list[int | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: BigIntReader, default: _BigInt
    ) -> BigIntField[list[list[list[list[int | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: FloatReader, default: _Float
    ) -> FloatField[list[list[list[list[float | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: StrReader, default: _Str
    ) -> StrField[list[list[list[list[str | _O] | _O] | _O] | _O] | _O]:
        """``name: "LABEL" scalar default value``: the value when the section
        is missing."""

    def block(self) -> Scope4[_P]:
        """``name: "LABEL" { ... }``, entered with ``with``; ``record`` is
        the arm's handle."""

    def inline(self) -> Read4[_P]:
        """``name: "LABEL" reader``, with a reader written with prefixes or a
        block, such as ``[n] int``, a ``choice`` or an ``if``, returned to be
        finished. It reads the rest of the label's line."""

    def after(self) -> Read4[_P]:
        """``name: after "LABEL" reader``: the section's reader, returned to
        be finished, starts after its label line."""

    def keyed(self, low: _Int, high: _Int) -> KeyedArm5[_O]:
        """``name: "LABEL" keyed lo..hi of ...``: sections keyed by a number
        in the label's line, one element per key."""

class Arm5(Arm[_O, _P]):
    """One arm being written; ``_O`` is the presence of the block and
    ``_P`` of the arm."""

    def optional(self) -> Arm5[_O, None]:
        """``optional``: the section may be missing."""

    def many(self) -> Arm6[_O, _P]:
        """``many``: any number of these sections, in order."""

    def required_when(self, condition: _Bool) -> Arm5[_O, None]:
        """``required when cond``: the section must be present when ``cond``
        holds, and may be missing otherwise."""

    @overload
    def read(
        self, reader: IntReader
    ) -> IntField[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[
        list[list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[
        list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[
        list[list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[list[list[list[list[list[float | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[
        list[list[list[list[list[list[float | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[
        list[list[list[list[list[list[list[float | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: StrReader
    ) -> StrField[list[list[list[list[list[str | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[list[list[list[list[list[list[str | _P] | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[
        list[list[list[list[list[list[list[str | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[list[list[list[list[list[Record | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[
        list[list[list[list[list[list[Record | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[
        list[list[list[list[list[list[list[Record | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[list[list[list[list[list[Matrix[int] | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[int] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[
        list[list[list[list[list[list[list[Matrix[int] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
        | _P
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[list[list[list[list[list[Matrix[float] | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[float] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[
        list[list[list[list[list[list[list[Matrix[float] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
        | _P
    ]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(
        self, reader: IntReader, default: _Int
    ) -> IntField[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: BigIntReader, default: _BigInt
    ) -> BigIntField[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: FloatReader, default: _Float
    ) -> FloatField[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: StrReader, default: _Str
    ) -> StrField[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O]:
        """``name: "LABEL" scalar default value``: the value when the section
        is missing."""

    def block(self) -> Scope5[_P]:
        """``name: "LABEL" { ... }``, entered with ``with``; ``record`` is
        the arm's handle."""

    def inline(self) -> Read5[_P]:
        """``name: "LABEL" reader``, with a reader written with prefixes or a
        block, such as ``[n] int``, a ``choice`` or an ``if``, returned to be
        finished. It reads the rest of the label's line."""

    def after(self) -> Read5[_P]:
        """``name: after "LABEL" reader``: the section's reader, returned to
        be finished, starts after its label line."""

    def keyed(self, low: _Int, high: _Int) -> KeyedArm6[_O]:
        """``name: "LABEL" keyed lo..hi of ...``: sections keyed by a number
        in the label's line, one element per key."""

class Arm6(Arm[_O, _P]):
    """One arm being written; ``_O`` is the presence of the block and
    ``_P`` of the arm."""

    def optional(self) -> Arm6[_O, None]:
        """``optional``: the section may be missing."""

    def many(self) -> Arm7[_O, _P]:
        """``many``: any number of these sections, in order."""

    def required_when(self, condition: _Bool) -> Arm6[_O, None]:
        """``required when cond``: the section must be present when ``cond``
        holds, and may be missing otherwise."""

    @overload
    def read(
        self, reader: IntReader
    ) -> IntField[list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[
        list[list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[
        list[list[list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
        | _P
    ]: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[
        list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[
        list[list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[
        list[list[list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
        | _P
    ]: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[
        list[list[list[list[list[list[float | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[
        list[list[list[list[list[list[list[float | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[
        list[
            list[list[list[list[list[list[list[float | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
        ]
        | _P
    ]: ...
    @overload
    def read(
        self, reader: StrReader
    ) -> StrField[list[list[list[list[list[list[str | _P] | _P] | _P] | _P] | _P] | _P] | _P]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[
        list[list[list[list[list[list[list[str | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[
        list[list[list[list[list[list[list[list[str | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
        | _P
    ]: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[
        list[list[list[list[list[list[Record | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[
        list[list[list[list[list[list[list[Record | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[
        list[
            list[list[list[list[list[list[list[Record | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
        ]
        | _P
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[int] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[
        list[list[list[list[list[list[list[Matrix[int] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
        | _P
    ]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[
        list[
            list[list[list[list[list[list[list[Matrix[int] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
            | _P
        ]
        | _P
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[float] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[
        list[list[list[list[list[list[list[Matrix[float] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
        | _P
    ]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[
        list[
            list[
                list[list[list[list[list[list[Matrix[float] | _P] | _P] | _P] | _P] | _P] | _P] | _P
            ]
            | _P
        ]
        | _P
    ]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(
        self, reader: IntReader, default: _Int
    ) -> IntField[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: BigIntReader, default: _BigInt
    ) -> BigIntField[
        list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read_or(
        self, reader: FloatReader, default: _Float
    ) -> FloatField[
        list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read_or(
        self, reader: StrReader, default: _Str
    ) -> StrField[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O]:
        """``name: "LABEL" scalar default value``: the value when the section
        is missing."""

    def block(self) -> Scope6[_P]:
        """``name: "LABEL" { ... }``, entered with ``with``; ``record`` is
        the arm's handle."""

    def inline(self) -> Read6[_P]:
        """``name: "LABEL" reader``, with a reader written with prefixes or a
        block, such as ``[n] int``, a ``choice`` or an ``if``, returned to be
        finished. It reads the rest of the label's line."""

    def after(self) -> Read6[_P]:
        """``name: after "LABEL" reader``: the section's reader, returned to
        be finished, starts after its label line."""

    def keyed(self, low: _Int, high: _Int) -> KeyedArm7[_O]:
        """``name: "LABEL" keyed lo..hi of ...``: sections keyed by a number
        in the label's line, one element per key."""

class Arm7(Arm[_O, _P]):
    """One arm being written; ``_O`` is the presence of the block and
    ``_P`` of the arm."""

    def optional(self) -> Arm7[_O, None]:
        """``optional``: the section may be missing."""

    def many(self) -> Arm8[_O, _P]:
        """``many``: any number of these sections, in order."""

    def required_when(self, condition: _Bool) -> Arm7[_O, None]:
        """``required when cond``: the section must be present when ``cond``
        holds, and may be missing otherwise."""

    @overload
    def read(
        self, reader: IntReader
    ) -> IntField[
        list[list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[
        list[list[list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
        | _P
    ]: ...
    @overload
    def read(self, reader: Array2[IntReader]) -> DynField: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[
        list[list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[
        list[list[list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
        | _P
    ]: ...
    @overload
    def read(self, reader: Array2[BigIntReader]) -> DynField: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[
        list[list[list[list[list[list[list[float | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[
        list[
            list[list[list[list[list[list[list[float | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
        ]
        | _P
    ]: ...
    @overload
    def read(self, reader: Array2[FloatReader]) -> DynField: ...
    @overload
    def read(
        self, reader: StrReader
    ) -> StrField[
        list[list[list[list[list[list[list[str | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[
        list[list[list[list[list[list[list[list[str | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
        | _P
    ]: ...
    @overload
    def read(self, reader: Array2[StrReader]) -> DynField: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[
        list[list[list[list[list[list[list[Record | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
    ]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[
        list[
            list[list[list[list[list[list[list[Record | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
        ]
        | _P
    ]: ...
    @overload
    def read(self, reader: Array2[RecordReader]) -> DynField: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[
        list[list[list[list[list[list[list[Matrix[int] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
        | _P
    ]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[
        list[
            list[list[list[list[list[list[list[Matrix[int] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
            | _P
        ]
        | _P
    ]: ...
    @overload
    def read(self, reader: Array2[MatrixReader[int]]) -> DynField: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[
        list[list[list[list[list[list[list[Matrix[float] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
        | _P
    ]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[
        list[
            list[
                list[list[list[list[list[list[Matrix[float] | _P] | _P] | _P] | _P] | _P] | _P] | _P
            ]
            | _P
        ]
        | _P
    ]: ...
    @overload
    def read(self, reader: Array2[MatrixReader[float]]) -> DynField: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(
        self, reader: IntReader, default: _Int
    ) -> IntField[
        list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read_or(
        self, reader: BigIntReader, default: _BigInt
    ) -> BigIntField[
        list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read_or(
        self, reader: FloatReader, default: _Float
    ) -> FloatField[
        list[list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read_or(
        self, reader: StrReader, default: _Str
    ) -> StrField[
        list[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]:
        """``name: "LABEL" scalar default value``: the value when the section
        is missing."""

    def block(self) -> Scope7[_P]:
        """``name: "LABEL" { ... }``, entered with ``with``; ``record`` is
        the arm's handle."""

    def inline(self) -> Read7[_P]:
        """``name: "LABEL" reader``, with a reader written with prefixes or a
        block, such as ``[n] int``, a ``choice`` or an ``if``, returned to be
        finished. It reads the rest of the label's line."""

    def after(self) -> Read7[_P]:
        """``name: after "LABEL" reader``: the section's reader, returned to
        be finished, starts after its label line."""

    def keyed(self, low: _Int, high: _Int) -> KeyedArm8[_O]:
        """``name: "LABEL" keyed lo..hi of ...``: sections keyed by a number
        in the label's line, one element per key."""

class Arm8(Arm[_O, _P]):
    """One arm being written; ``_O`` is the presence of the block and
    ``_P`` of the arm."""

    def optional(self) -> Arm8[_O, None]:
        """``optional``: the section may be missing."""

    def many(self) -> ArmN[_O, _P]:
        """``many``: any number of these sections, in order."""

    def required_when(self, condition: _Bool) -> Arm8[_O, None]:
        """``required when cond``: the section must be present when ``cond``
        holds, and may be missing otherwise."""

    @overload
    def read(
        self, reader: IntReader
    ) -> IntField[
        list[list[list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
        | _P
    ]: ...
    @overload
    def read(self, reader: Array1[IntReader]) -> DynField: ...
    @overload
    def read(self, reader: Array2[IntReader]) -> DynField: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[
        list[list[list[list[list[list[list[list[int | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
        | _P
    ]: ...
    @overload
    def read(self, reader: Array1[BigIntReader]) -> DynField: ...
    @overload
    def read(self, reader: Array2[BigIntReader]) -> DynField: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[
        list[
            list[list[list[list[list[list[list[float | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
        ]
        | _P
    ]: ...
    @overload
    def read(self, reader: Array1[FloatReader]) -> DynField: ...
    @overload
    def read(self, reader: Array2[FloatReader]) -> DynField: ...
    @overload
    def read(
        self, reader: StrReader
    ) -> StrField[
        list[list[list[list[list[list[list[list[str | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
        | _P
    ]: ...
    @overload
    def read(self, reader: Array1[StrReader]) -> DynField: ...
    @overload
    def read(self, reader: Array2[StrReader]) -> DynField: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[
        list[
            list[list[list[list[list[list[list[Record | _P] | _P] | _P] | _P] | _P] | _P] | _P] | _P
        ]
        | _P
    ]: ...
    @overload
    def read(self, reader: Array1[RecordReader]) -> DynField: ...
    @overload
    def read(self, reader: Array2[RecordReader]) -> DynField: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[
        list[
            list[list[list[list[list[list[list[Matrix[int] | _P] | _P] | _P] | _P] | _P] | _P] | _P]
            | _P
        ]
        | _P
    ]: ...
    @overload
    def read(self, reader: Array1[MatrixReader[int]]) -> DynField: ...
    @overload
    def read(self, reader: Array2[MatrixReader[int]]) -> DynField: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[
        list[
            list[
                list[list[list[list[list[list[Matrix[float] | _P] | _P] | _P] | _P] | _P] | _P] | _P
            ]
            | _P
        ]
        | _P
    ]: ...
    @overload
    def read(self, reader: Array1[MatrixReader[float]]) -> DynField: ...
    @overload
    def read(self, reader: Array2[MatrixReader[float]]) -> DynField: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(
        self, reader: IntReader, default: _Int
    ) -> IntField[
        list[list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read_or(
        self, reader: BigIntReader, default: _BigInt
    ) -> BigIntField[
        list[list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read_or(
        self, reader: FloatReader, default: _Float
    ) -> FloatField[
        list[
            list[list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
        ]
        | _O
    ]: ...
    @overload
    def read_or(
        self, reader: StrReader, default: _Str
    ) -> StrField[
        list[list[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]:
        """``name: "LABEL" scalar default value``: the value when the section
        is missing."""

    def block(self) -> Scope8[_P]:
        """``name: "LABEL" { ... }``, entered with ``with``; ``record`` is
        the arm's handle."""

    def inline(self) -> Read8[_P]:
        """``name: "LABEL" reader``, with a reader written with prefixes or a
        block, such as ``[n] int``, a ``choice`` or an ``if``, returned to be
        finished. It reads the rest of the label's line."""

    def after(self) -> Read8[_P]:
        """``name: after "LABEL" reader``: the section's reader, returned to
        be finished, starts after its label line."""

    def keyed(self, low: _Int, high: _Int) -> KeyedArmN[_O]:
        """``name: "LABEL" keyed lo..hi of ...``: sections keyed by a number
        in the label's line, one element per key."""

class ArmN(Arm[_O, _P]):
    """One arm being written; ``_O`` is the presence of the block and
    ``_P`` of the arm."""

    def optional(self) -> ArmN[_O, None]:
        """``optional``: the section may be missing."""

    def many(self) -> ArmN[_O, _P]:
        """``many``: any number of these sections, in order."""

    def required_when(self, condition: _Bool) -> ArmN[_O, None]:
        """``required when cond``: the section must be present when ``cond``
        holds, and may be missing otherwise."""

    def read(self, reader: Reader) -> DynField:
        """Finish with a reader written without a block."""

    def read_or(self, reader: Reader, default: Any) -> DynField:
        """``name: "LABEL" scalar default value``: the value when the section
        is missing."""

    def block(self) -> ScopeN[_P]:
        """``name: "LABEL" { ... }``, entered with ``with``; ``record`` is
        the arm's handle."""

    def inline(self) -> ReadN[_P]:
        """``name: "LABEL" reader``, with a reader written with prefixes or a
        block, such as ``[n] int``, a ``choice`` or an ``if``, returned to be
        finished. It reads the rest of the label's line."""

    def after(self) -> ReadN[_P]:
        """``name: after "LABEL" reader``: the section's reader, returned to
        be finished, starts after its label line."""

    def keyed(self, low: _Int, high: _Int) -> KeyedArmN[_O]:
        """``name: "LABEL" keyed lo..hi of ...``: sections keyed by a number
        in the label's line, one element per key."""

class KeyedArm0(KeyedArm[_O]):
    """A keyed arm being written: a slot without a section is absent
    unless the arm has a default."""

    @overload
    def read(self, reader: IntReader) -> IntField[int | None]: ...
    @overload
    def read(self, reader: Array1[IntReader]) -> IntField[list[int | None] | None]: ...
    @overload
    def read(self, reader: Array2[IntReader]) -> IntField[list[list[int | None] | None] | None]: ...
    @overload
    def read(self, reader: BigIntReader) -> BigIntField[int | None]: ...
    @overload
    def read(self, reader: Array1[BigIntReader]) -> BigIntField[list[int | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[list[list[int | None] | None] | None]: ...
    @overload
    def read(self, reader: FloatReader) -> FloatField[float | None]: ...
    @overload
    def read(self, reader: Array1[FloatReader]) -> FloatField[list[float | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[list[list[float | None] | None] | None]: ...
    @overload
    def read(self, reader: StrReader) -> StrField[str | None]: ...
    @overload
    def read(self, reader: Array1[StrReader]) -> StrField[list[str | None] | None]: ...
    @overload
    def read(self, reader: Array2[StrReader]) -> StrField[list[list[str | None] | None] | None]: ...
    @overload
    def read(self, reader: RecordReader) -> RecordField[Record | None]: ...
    @overload
    def read(self, reader: Array1[RecordReader]) -> RecordField[list[Record | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[list[list[Record | None] | None] | None]: ...
    @overload
    def read(self, reader: MatrixReader[int]) -> MatrixField[Matrix[int] | None]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[list[Matrix[int] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[list[list[Matrix[int] | None] | None] | None]: ...
    @overload
    def read(self, reader: MatrixReader[float]) -> MatrixField[Matrix[float] | None]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[list[Matrix[float] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[list[list[Matrix[float] | None] | None] | None]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(self, reader: IntReader, default: _Int) -> IntField[int | _O]: ...
    @overload
    def read_or(self, reader: BigIntReader, default: _BigInt) -> BigIntField[int | _O]: ...
    @overload
    def read_or(self, reader: FloatReader, default: _Float) -> FloatField[float | _O]: ...
    @overload
    def read_or(self, reader: StrReader, default: _Str) -> StrField[str | _O]:
        """``... of scalar default value``."""

    def block(self) -> Scope0[None]:
        """``... of { ... }``, entered with ``with``."""

    def inline(self) -> Read0[None]:
        """``... of reader``, with a reader written with prefixes or a block,
        such as ``[n] int``, returned to be finished."""

class KeyedArm1(KeyedArm[_O]):
    """A keyed arm being written: a slot without a section is absent
    unless the arm has a default."""

    @overload
    def read(self, reader: IntReader) -> IntField[list[int | None] | None]: ...
    @overload
    def read(self, reader: Array1[IntReader]) -> IntField[list[list[int | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[list[list[list[int | None] | None] | None] | None]: ...
    @overload
    def read(self, reader: BigIntReader) -> BigIntField[list[int | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[list[list[int | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[list[list[list[int | None] | None] | None] | None]: ...
    @overload
    def read(self, reader: FloatReader) -> FloatField[list[float | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[list[list[float | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[list[list[list[float | None] | None] | None] | None]: ...
    @overload
    def read(self, reader: StrReader) -> StrField[list[str | None] | None]: ...
    @overload
    def read(self, reader: Array1[StrReader]) -> StrField[list[list[str | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[list[list[list[str | None] | None] | None] | None]: ...
    @overload
    def read(self, reader: RecordReader) -> RecordField[list[Record | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[list[list[Record | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[list[list[list[Record | None] | None] | None] | None]: ...
    @overload
    def read(self, reader: MatrixReader[int]) -> MatrixField[list[Matrix[int] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[list[list[Matrix[int] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[list[list[list[Matrix[int] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[list[Matrix[float] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[list[list[Matrix[float] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[list[list[list[Matrix[float] | None] | None] | None] | None]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(self, reader: IntReader, default: _Int) -> IntField[list[int | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: BigIntReader, default: _BigInt
    ) -> BigIntField[list[int | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: FloatReader, default: _Float
    ) -> FloatField[list[float | _O] | _O]: ...
    @overload
    def read_or(self, reader: StrReader, default: _Str) -> StrField[list[str | _O] | _O]:
        """``... of scalar default value``."""

    def block(self) -> Scope1[None]:
        """``... of { ... }``, entered with ``with``."""

    def inline(self) -> Read1[None]:
        """``... of reader``, with a reader written with prefixes or a block,
        such as ``[n] int``, returned to be finished."""

class KeyedArm2(KeyedArm[_O]):
    """A keyed arm being written: a slot without a section is absent
    unless the arm has a default."""

    @overload
    def read(self, reader: IntReader) -> IntField[list[list[int | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[list[list[list[int | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[list[list[list[list[int | None] | None] | None] | None] | None]: ...
    @overload
    def read(self, reader: BigIntReader) -> BigIntField[list[list[int | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[list[list[list[int | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[list[list[list[list[int | None] | None] | None] | None] | None]: ...
    @overload
    def read(self, reader: FloatReader) -> FloatField[list[list[float | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[list[list[list[float | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[list[list[list[list[float | None] | None] | None] | None] | None]: ...
    @overload
    def read(self, reader: StrReader) -> StrField[list[list[str | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[list[list[list[str | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[list[list[list[list[str | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[list[list[Record | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[list[list[list[Record | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[list[list[list[list[Record | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[list[list[Matrix[int] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[list[list[list[Matrix[int] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[list[list[list[list[Matrix[int] | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[list[list[Matrix[float] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[list[list[list[Matrix[float] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[list[list[list[list[Matrix[float] | None] | None] | None] | None] | None]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(
        self, reader: IntReader, default: _Int
    ) -> IntField[list[list[int | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: BigIntReader, default: _BigInt
    ) -> BigIntField[list[list[int | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: FloatReader, default: _Float
    ) -> FloatField[list[list[float | _O] | _O] | _O]: ...
    @overload
    def read_or(self, reader: StrReader, default: _Str) -> StrField[list[list[str | _O] | _O] | _O]:
        """``... of scalar default value``."""

    def block(self) -> Scope2[None]:
        """``... of { ... }``, entered with ``with``."""

    def inline(self) -> Read2[None]:
        """``... of reader``, with a reader written with prefixes or a block,
        such as ``[n] int``, returned to be finished."""

class KeyedArm3(KeyedArm[_O]):
    """A keyed arm being written: a slot without a section is absent
    unless the arm has a default."""

    @overload
    def read(
        self, reader: IntReader
    ) -> IntField[list[list[list[int | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[list[list[list[list[int | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[list[list[list[list[list[int | None] | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[list[list[list[int | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[list[list[list[list[int | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[
        list[list[list[list[list[int | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[list[list[list[float | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[list[list[list[list[float | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[
        list[list[list[list[list[float | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: StrReader
    ) -> StrField[list[list[list[str | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[list[list[list[list[str | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[list[list[list[list[list[str | None] | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[list[list[list[Record | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[list[list[list[list[Record | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[
        list[list[list[list[list[Record | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[list[list[list[Matrix[int] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[list[list[list[list[Matrix[int] | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[
        list[list[list[list[list[Matrix[int] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[list[list[list[Matrix[float] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[list[list[list[list[Matrix[float] | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[
        list[list[list[list[list[Matrix[float] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(
        self, reader: IntReader, default: _Int
    ) -> IntField[list[list[list[int | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: BigIntReader, default: _BigInt
    ) -> BigIntField[list[list[list[int | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: FloatReader, default: _Float
    ) -> FloatField[list[list[list[float | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: StrReader, default: _Str
    ) -> StrField[list[list[list[str | _O] | _O] | _O] | _O]:
        """``... of scalar default value``."""

    def block(self) -> Scope3[None]:
        """``... of { ... }``, entered with ``with``."""

    def inline(self) -> Read3[None]:
        """``... of reader``, with a reader written with prefixes or a block,
        such as ``[n] int``, returned to be finished."""

class KeyedArm4(KeyedArm[_O]):
    """A keyed arm being written: a slot without a section is absent
    unless the arm has a default."""

    @overload
    def read(
        self, reader: IntReader
    ) -> IntField[list[list[list[list[int | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[list[list[list[list[list[int | None] | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[
        list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[list[list[list[list[int | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[
        list[list[list[list[list[int | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[
        list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[list[list[list[list[float | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[
        list[list[list[list[list[float | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[
        list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: StrReader
    ) -> StrField[list[list[list[list[str | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[list[list[list[list[list[str | None] | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[
        list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[list[list[list[list[Record | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[
        list[list[list[list[list[Record | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[
        list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[list[list[list[list[Matrix[int] | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[
        list[list[list[list[list[Matrix[int] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[int] | None] | None] | None] | None] | None] | None]
        | None
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[list[list[list[list[Matrix[float] | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[
        list[list[list[list[list[Matrix[float] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[float] | None] | None] | None] | None] | None] | None]
        | None
    ]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(
        self, reader: IntReader, default: _Int
    ) -> IntField[list[list[list[list[int | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: BigIntReader, default: _BigInt
    ) -> BigIntField[list[list[list[list[int | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: FloatReader, default: _Float
    ) -> FloatField[list[list[list[list[float | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: StrReader, default: _Str
    ) -> StrField[list[list[list[list[str | _O] | _O] | _O] | _O] | _O]:
        """``... of scalar default value``."""

    def block(self) -> Scope4[None]:
        """``... of { ... }``, entered with ``with``."""

    def inline(self) -> Read4[None]:
        """``... of reader``, with a reader written with prefixes or a block,
        such as ``[n] int``, returned to be finished."""

class KeyedArm5(KeyedArm[_O]):
    """A keyed arm being written: a slot without a section is absent
    unless the arm has a default."""

    @overload
    def read(
        self, reader: IntReader
    ) -> IntField[list[list[list[list[list[int | None] | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[
        list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[
        list[
            list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[
        list[list[list[list[list[int | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[
        list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[
        list[
            list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[
        list[list[list[list[list[float | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[
        list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[
        list[
            list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: StrReader
    ) -> StrField[list[list[list[list[list[str | None] | None] | None] | None] | None] | None]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[
        list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[
        list[
            list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[
        list[list[list[list[list[Record | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[
        list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[
        list[
            list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[
        list[list[list[list[list[Matrix[int] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[int] | None] | None] | None] | None] | None] | None]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[
        list[
            list[
                list[list[list[list[list[Matrix[int] | None] | None] | None] | None] | None] | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[
        list[list[list[list[list[Matrix[float] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[float] | None] | None] | None] | None] | None] | None]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[
        list[
            list[
                list[list[list[list[list[Matrix[float] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(
        self, reader: IntReader, default: _Int
    ) -> IntField[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: BigIntReader, default: _BigInt
    ) -> BigIntField[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: FloatReader, default: _Float
    ) -> FloatField[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: StrReader, default: _Str
    ) -> StrField[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O]:
        """``... of scalar default value``."""

    def block(self) -> Scope5[None]:
        """``... of { ... }``, entered with ``with``."""

    def inline(self) -> Read5[None]:
        """``... of reader``, with a reader written with prefixes or a block,
        such as ``[n] int``, returned to be finished."""

class KeyedArm6(KeyedArm[_O]):
    """A keyed arm being written: a slot without a section is absent
    unless the arm has a default."""

    @overload
    def read(
        self, reader: IntReader
    ) -> IntField[
        list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[
        list[
            list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[IntReader]
    ) -> IntField[
        list[
            list[
                list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[
        list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[
        list[
            list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[BigIntReader]
    ) -> BigIntField[
        list[
            list[
                list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[
        list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[
        list[
            list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[FloatReader]
    ) -> FloatField[
        list[
            list[
                list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: StrReader
    ) -> StrField[
        list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[
        list[
            list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[StrReader]
    ) -> StrField[
        list[
            list[
                list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[
        list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None] | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[
        list[
            list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[RecordReader]
    ) -> RecordField[
        list[
            list[
                list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[int] | None] | None] | None] | None] | None] | None]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[
        list[
            list[
                list[list[list[list[list[Matrix[int] | None] | None] | None] | None] | None] | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[int]]
    ) -> MatrixField[
        list[
            list[
                list[
                    list[list[list[list[list[Matrix[int] | None] | None] | None] | None] | None]
                    | None
                ]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[
        list[list[list[list[list[list[Matrix[float] | None] | None] | None] | None] | None] | None]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[
        list[
            list[
                list[list[list[list[list[Matrix[float] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array2[MatrixReader[float]]
    ) -> MatrixField[
        list[
            list[
                list[
                    list[list[list[list[list[Matrix[float] | None] | None] | None] | None] | None]
                    | None
                ]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(
        self, reader: IntReader, default: _Int
    ) -> IntField[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O]: ...
    @overload
    def read_or(
        self, reader: BigIntReader, default: _BigInt
    ) -> BigIntField[
        list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read_or(
        self, reader: FloatReader, default: _Float
    ) -> FloatField[
        list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read_or(
        self, reader: StrReader, default: _Str
    ) -> StrField[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O]:
        """``... of scalar default value``."""

    def block(self) -> Scope6[None]:
        """``... of { ... }``, entered with ``with``."""

    def inline(self) -> Read6[None]:
        """``... of reader``, with a reader written with prefixes or a block,
        such as ``[n] int``, returned to be finished."""

class KeyedArm7(KeyedArm[_O]):
    """A keyed arm being written: a slot without a section is absent
    unless the arm has a default."""

    @overload
    def read(
        self, reader: IntReader
    ) -> IntField[
        list[
            list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[IntReader]
    ) -> IntField[
        list[
            list[
                list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(self, reader: Array2[IntReader]) -> DynField: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[
        list[
            list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[BigIntReader]
    ) -> BigIntField[
        list[
            list[
                list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(self, reader: Array2[BigIntReader]) -> DynField: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[
        list[
            list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[FloatReader]
    ) -> FloatField[
        list[
            list[
                list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(self, reader: Array2[FloatReader]) -> DynField: ...
    @overload
    def read(
        self, reader: StrReader
    ) -> StrField[
        list[
            list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None] | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[StrReader]
    ) -> StrField[
        list[
            list[
                list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(self, reader: Array2[StrReader]) -> DynField: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[
        list[
            list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[RecordReader]
    ) -> RecordField[
        list[
            list[
                list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(self, reader: Array2[RecordReader]) -> DynField: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[
        list[
            list[
                list[list[list[list[list[Matrix[int] | None] | None] | None] | None] | None] | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[int]]
    ) -> MatrixField[
        list[
            list[
                list[
                    list[list[list[list[list[Matrix[int] | None] | None] | None] | None] | None]
                    | None
                ]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(self, reader: Array2[MatrixReader[int]]) -> DynField: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[
        list[
            list[
                list[list[list[list[list[Matrix[float] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(
        self, reader: Array1[MatrixReader[float]]
    ) -> MatrixField[
        list[
            list[
                list[
                    list[list[list[list[list[Matrix[float] | None] | None] | None] | None] | None]
                    | None
                ]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(self, reader: Array2[MatrixReader[float]]) -> DynField: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(
        self, reader: IntReader, default: _Int
    ) -> IntField[
        list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read_or(
        self, reader: BigIntReader, default: _BigInt
    ) -> BigIntField[
        list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read_or(
        self, reader: FloatReader, default: _Float
    ) -> FloatField[
        list[list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]: ...
    @overload
    def read_or(
        self, reader: StrReader, default: _Str
    ) -> StrField[
        list[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]:
        """``... of scalar default value``."""

    def block(self) -> Scope7[None]:
        """``... of { ... }``, entered with ``with``."""

    def inline(self) -> Read7[None]:
        """``... of reader``, with a reader written with prefixes or a block,
        such as ``[n] int``, returned to be finished."""

class KeyedArm8(KeyedArm[_O]):
    """A keyed arm being written: a slot without a section is absent
    unless the arm has a default."""

    @overload
    def read(
        self, reader: IntReader
    ) -> IntField[
        list[
            list[
                list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(self, reader: Array1[IntReader]) -> DynField: ...
    @overload
    def read(self, reader: Array2[IntReader]) -> DynField: ...
    @overload
    def read(
        self, reader: BigIntReader
    ) -> BigIntField[
        list[
            list[
                list[list[list[list[list[list[int | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(self, reader: Array1[BigIntReader]) -> DynField: ...
    @overload
    def read(self, reader: Array2[BigIntReader]) -> DynField: ...
    @overload
    def read(
        self, reader: FloatReader
    ) -> FloatField[
        list[
            list[
                list[list[list[list[list[list[float | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(self, reader: Array1[FloatReader]) -> DynField: ...
    @overload
    def read(self, reader: Array2[FloatReader]) -> DynField: ...
    @overload
    def read(
        self, reader: StrReader
    ) -> StrField[
        list[
            list[
                list[list[list[list[list[list[str | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(self, reader: Array1[StrReader]) -> DynField: ...
    @overload
    def read(self, reader: Array2[StrReader]) -> DynField: ...
    @overload
    def read(
        self, reader: RecordReader
    ) -> RecordField[
        list[
            list[
                list[list[list[list[list[list[Record | None] | None] | None] | None] | None] | None]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(self, reader: Array1[RecordReader]) -> DynField: ...
    @overload
    def read(self, reader: Array2[RecordReader]) -> DynField: ...
    @overload
    def read(
        self, reader: MatrixReader[int]
    ) -> MatrixField[
        list[
            list[
                list[
                    list[list[list[list[list[Matrix[int] | None] | None] | None] | None] | None]
                    | None
                ]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(self, reader: Array1[MatrixReader[int]]) -> DynField: ...
    @overload
    def read(self, reader: Array2[MatrixReader[int]]) -> DynField: ...
    @overload
    def read(
        self, reader: MatrixReader[float]
    ) -> MatrixField[
        list[
            list[
                list[
                    list[list[list[list[list[Matrix[float] | None] | None] | None] | None] | None]
                    | None
                ]
                | None
            ]
            | None
        ]
        | None
    ]: ...
    @overload
    def read(self, reader: Array1[MatrixReader[float]]) -> DynField: ...
    @overload
    def read(self, reader: Array2[MatrixReader[float]]) -> DynField: ...
    @overload
    def read(self, reader: DynReader) -> DynField:
        """Finish with a reader written without a block: a scalar, a
        matrix, ``raw``, ``chars`` or a named reader. The handle reads
        the reader's value at this depth."""

    @overload
    def read_or(
        self, reader: IntReader, default: _Int
    ) -> IntField[
        list[list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read_or(
        self, reader: BigIntReader, default: _BigInt
    ) -> BigIntField[
        list[list[list[list[list[list[list[list[int | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]: ...
    @overload
    def read_or(
        self, reader: FloatReader, default: _Float
    ) -> FloatField[
        list[
            list[list[list[list[list[list[list[float | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
        ]
        | _O
    ]: ...
    @overload
    def read_or(
        self, reader: StrReader, default: _Str
    ) -> StrField[
        list[list[list[list[list[list[list[list[str | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O]
        | _O
    ]:
        """``... of scalar default value``."""

    def block(self) -> Scope8[None]:
        """``... of { ... }``, entered with ``with``."""

    def inline(self) -> Read8[None]:
        """``... of reader``, with a reader written with prefixes or a block,
        such as ``[n] int``, returned to be finished."""

class KeyedArmN(KeyedArm[_O]):
    """A keyed arm being written: a slot without a section is absent
    unless the arm has a default."""

    def read(self, reader: Reader) -> DynField:
        """Finish with a reader written without a block."""

    def read_or(self, reader: Reader, default: Any) -> DynField:
        """``... of scalar default value``."""

    def block(self) -> ScopeN[None]:
        """``... of { ... }``, entered with ``with``."""

    def inline(self) -> ReadN[None]:
        """``... of reader``, with a reader written with prefixes or a block,
        such as ``[n] int``, returned to be finished."""

class Choice0(Choice[_O]):
    """The branches of a ``choice``, entered with ``with``."""

    def __enter__(self) -> Choice0[_O]: ...
    @property
    def record(self) -> RecordField[Record | _O]:
        """The handle of the variant field."""

    def token(self, tag: str) -> Scope0[None]:
        """``"pattern" => tag { ... }``: a branch that matches one token,
        entered with ``with``. Give the pattern with ``pattern``."""

    def line(self, tag: str) -> Scope0[None]:
        """``line "pattern" => tag { ... }``: a branch that matches a whole
        line."""

    def otherwise(self, tag: str) -> Scope0[None]:
        """``otherwise => tag { ... }``: the branch when no other matches."""

class Choice1(Choice[_O]):
    """The branches of a ``choice``, entered with ``with``."""

    def __enter__(self) -> Choice1[_O]: ...
    @property
    def record(self) -> RecordField[list[Record | _O] | _O]:
        """The handle of the variant field."""

    def token(self, tag: str) -> Scope1[None]:
        """``"pattern" => tag { ... }``: a branch that matches one token,
        entered with ``with``. Give the pattern with ``pattern``."""

    def line(self, tag: str) -> Scope1[None]:
        """``line "pattern" => tag { ... }``: a branch that matches a whole
        line."""

    def otherwise(self, tag: str) -> Scope1[None]:
        """``otherwise => tag { ... }``: the branch when no other matches."""

class Choice2(Choice[_O]):
    """The branches of a ``choice``, entered with ``with``."""

    def __enter__(self) -> Choice2[_O]: ...
    @property
    def record(self) -> RecordField[list[list[Record | _O] | _O] | _O]:
        """The handle of the variant field."""

    def token(self, tag: str) -> Scope2[None]:
        """``"pattern" => tag { ... }``: a branch that matches one token,
        entered with ``with``. Give the pattern with ``pattern``."""

    def line(self, tag: str) -> Scope2[None]:
        """``line "pattern" => tag { ... }``: a branch that matches a whole
        line."""

    def otherwise(self, tag: str) -> Scope2[None]:
        """``otherwise => tag { ... }``: the branch when no other matches."""

class Choice3(Choice[_O]):
    """The branches of a ``choice``, entered with ``with``."""

    def __enter__(self) -> Choice3[_O]: ...
    @property
    def record(self) -> RecordField[list[list[list[Record | _O] | _O] | _O] | _O]:
        """The handle of the variant field."""

    def token(self, tag: str) -> Scope3[None]:
        """``"pattern" => tag { ... }``: a branch that matches one token,
        entered with ``with``. Give the pattern with ``pattern``."""

    def line(self, tag: str) -> Scope3[None]:
        """``line "pattern" => tag { ... }``: a branch that matches a whole
        line."""

    def otherwise(self, tag: str) -> Scope3[None]:
        """``otherwise => tag { ... }``: the branch when no other matches."""

class Choice4(Choice[_O]):
    """The branches of a ``choice``, entered with ``with``."""

    def __enter__(self) -> Choice4[_O]: ...
    @property
    def record(self) -> RecordField[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O]:
        """The handle of the variant field."""

    def token(self, tag: str) -> Scope4[None]:
        """``"pattern" => tag { ... }``: a branch that matches one token,
        entered with ``with``. Give the pattern with ``pattern``."""

    def line(self, tag: str) -> Scope4[None]:
        """``line "pattern" => tag { ... }``: a branch that matches a whole
        line."""

    def otherwise(self, tag: str) -> Scope4[None]:
        """``otherwise => tag { ... }``: the branch when no other matches."""

class Choice5(Choice[_O]):
    """The branches of a ``choice``, entered with ``with``."""

    def __enter__(self) -> Choice5[_O]: ...
    @property
    def record(
        self,
    ) -> RecordField[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O]:
        """The handle of the variant field."""

    def token(self, tag: str) -> Scope5[None]:
        """``"pattern" => tag { ... }``: a branch that matches one token,
        entered with ``with``. Give the pattern with ``pattern``."""

    def line(self, tag: str) -> Scope5[None]:
        """``line "pattern" => tag { ... }``: a branch that matches a whole
        line."""

    def otherwise(self, tag: str) -> Scope5[None]:
        """``otherwise => tag { ... }``: the branch when no other matches."""

class Choice6(Choice[_O]):
    """The branches of a ``choice``, entered with ``with``."""

    def __enter__(self) -> Choice6[_O]: ...
    @property
    def record(
        self,
    ) -> RecordField[list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O]:
        """The handle of the variant field."""

    def token(self, tag: str) -> Scope6[None]:
        """``"pattern" => tag { ... }``: a branch that matches one token,
        entered with ``with``. Give the pattern with ``pattern``."""

    def line(self, tag: str) -> Scope6[None]:
        """``line "pattern" => tag { ... }``: a branch that matches a whole
        line."""

    def otherwise(self, tag: str) -> Scope6[None]:
        """``otherwise => tag { ... }``: the branch when no other matches."""

class Choice7(Choice[_O]):
    """The branches of a ``choice``, entered with ``with``."""

    def __enter__(self) -> Choice7[_O]: ...
    @property
    def record(
        self,
    ) -> RecordField[
        list[list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
    ]:
        """The handle of the variant field."""

    def token(self, tag: str) -> Scope7[None]:
        """``"pattern" => tag { ... }``: a branch that matches one token,
        entered with ``with``. Give the pattern with ``pattern``."""

    def line(self, tag: str) -> Scope7[None]:
        """``line "pattern" => tag { ... }``: a branch that matches a whole
        line."""

    def otherwise(self, tag: str) -> Scope7[None]:
        """``otherwise => tag { ... }``: the branch when no other matches."""

class Choice8(Choice[_O]):
    """The branches of a ``choice``, entered with ``with``."""

    def __enter__(self) -> Choice8[_O]: ...
    @property
    def record(
        self,
    ) -> RecordField[
        list[
            list[list[list[list[list[list[list[Record | _O] | _O] | _O] | _O] | _O] | _O] | _O] | _O
        ]
        | _O
    ]:
        """The handle of the variant field."""

    def token(self, tag: str) -> Scope8[None]:
        """``"pattern" => tag { ... }``: a branch that matches one token,
        entered with ``with``. Give the pattern with ``pattern``."""

    def line(self, tag: str) -> Scope8[None]:
        """``line "pattern" => tag { ... }``: a branch that matches a whole
        line."""

    def otherwise(self, tag: str) -> Scope8[None]:
        """``otherwise => tag { ... }``: the branch when no other matches."""

class ChoiceN(Choice[_O]):
    """The branches of a ``choice``, entered with ``with``."""

    def __enter__(self) -> ChoiceN[_O]: ...
    @property
    def record(self) -> DynField:
        """The handle of the variant field."""

    def token(self, tag: str) -> ScopeN[None]:
        """``"pattern" => tag { ... }``: a branch that matches one token,
        entered with ``with``. Give the pattern with ``pattern``."""

    def line(self, tag: str) -> ScopeN[None]:
        """``line "pattern" => tag { ... }``: a branch that matches a whole
        line."""

    def otherwise(self, tag: str) -> ScopeN[None]:
        """``otherwise => tag { ... }``: the branch when no other matches."""

class Instances(Scope0[NoReturn]):
    """The block of ``instances``, entered with ``with``, whose fields
    belong to each instance."""

    def __enter__(self) -> Self: ...
    def count(self, count: _Int) -> None:
        """``instances n { ... }``: exactly ``n`` instances. A count that is a
        path whose first name is ``key`` prints in parentheses,
        ``instances (key)``, since a bare ``key`` there begins the key clause."""

    def key(self, key: Expr) -> None:
        """``instances key path { ... }``: instances selected by the field
        that the path ``key`` names."""

class SpecBuilder(Scope0[NoReturn]):
    """A reader spec being built. Its statements go to the root block; the
    settings are its own methods. Errors of the built spec name
    ``origin``."""

    def __init__(self, origin: str = "builder") -> None: ...
    def __enter__(self) -> NoReturn:
        """A builder is open already; it needs no ``with``."""

    def format(self, name: str) -> SpecBuilder:
        """``format "name"``."""

    def comment(self, *prefixes: str) -> SpecBuilder:
        """``comment "#" "%"``: lines that start with one of ``prefixes`` are
        comments."""

    def stop(self, text: str) -> SpecBuilder:
        """``stop "text"``: reading stops at a line that is ``text``."""

    def ignore_blank_lines(self) -> SpecBuilder:
        """``ignore blank lines``."""

    def separators(self, characters: str) -> SpecBuilder:
        """``separators ",;"``: extra characters that separate tokens."""

    @overload
    def param(self, name: str, reader: IntReader) -> IntExpr: ...
    @overload
    def param(self, name: str, reader: BigIntReader) -> BigIntExpr: ...
    @overload
    def param(self, name: str, reader: FloatReader) -> FloatExpr: ...
    @overload
    def param(self, name: str, reader: StrReader) -> StrExpr:
        """``param name: scalar``: a value the caller sets for each read, as
        an expression."""

    @overload
    def param_or(self, name: str, reader: IntReader, default: _Int) -> IntExpr: ...
    @overload
    def param_or(self, name: str, reader: BigIntReader, default: _BigInt) -> BigIntExpr: ...
    @overload
    def param_or(self, name: str, reader: FloatReader, default: _Float) -> FloatExpr: ...
    @overload
    def param_or(self, name: str, reader: StrReader, default: _Str) -> StrExpr:
        """``param name: scalar = default``."""

    def instances(self) -> Instances:
        """``instances { ... }``: the input holds instances, each read by the
        block, entered with ``with``. Set a count and a key with ``count``
        and ``key``."""

    def source(self) -> str:
        """The text of the reader spec so far."""

    def build(self, *, libraries: Sequence[Library] = ()) -> Spec:
        """Check the builder, print the reader spec and parse it, with host
        ``libraries`` for qualified names.

        Raises ``BuildError`` at the call site of the first statement that
        failed: a builder check, text the language rejects, or a handle that
        does not fit its field in the schema."""
