"""Expressions: postfix operations typed by their value type.

An expression is a flat tuple of operations in postfix order, so building,
printing and dropping one never recurses. Its class names its value type;
whether a value is a scalar or an array is the language's business, which
``build()`` checks.

An operation is a tuple whose first item names it:

- ``("int", value)``, ``("bigint", digits)``, ``("float", value)``,
  ``("str", text)`` and ``("bool", value)`` are literals;
- ``("ref", origin)`` is a field, local, parameter or index of a builder,
  named where it is used, and ``("binder", id, domain)`` the binder of a
  comprehension, with the origin of the field it ranges over;
- ``("name", text)`` and ``("library", namespace, name)`` are written as
  given;
- ``("unary", symbol)``, ``("binary", symbol)``, ``("is", tag)``,
  ``("member", path)``, ``("member_of", origin)``, ``("at",)`` and
  ``("call", function)`` apply to the operands before them;
- ``("comprehension", quantifier, binder, name, filter)`` pops its body, its
  filter when there is one, then its domain;
- ``("path", text)`` and ``("index", definition)`` are references resolved
  where their statement was recorded.
"""

from __future__ import annotations

import itertools
import operator
from collections.abc import Callable
from typing import Any, Generic, NoReturn, SupportsIndex, TypeVar

from gecode_iris._handle import Field as DataField

Op = tuple[Any, ...]
Ops = tuple[Op, ...]

_E = TypeVar("_E", bound="Expr")

_binders = itertools.count()


class Expr:
    """An Iris expression. Operators build larger expressions; ``bool()`` is
    an error, so that a comparison is never taken for a Python condition."""

    __slots__ = ("_ops",)
    _kind = "dyn"

    def __init__(self, ops: Ops) -> None:
        self._ops = ops

    def __bool__(self) -> NoReturn:
        raise TypeError(
            "an Iris expression has no truth value; use & | ~ for logic and "
            "build() to evaluate the reader spec"
        )

    __hash__ = object.__hash__

    def __repr__(self) -> str:
        return f"<{type(self).__name__}>"

    def dynamic(self) -> DynExpr:
        """This expression with its value type left to the reader spec."""
        return DynExpr(self._ops)

    def at(self, index: object) -> Any:
        """``self[index]``: an element of an array, or a row of a matrix."""
        return _of_kind(self._kind, self._ops + operand(index, "int") + (("at",),))

    def _binary(self, other: object, symbol: str, kind: str | None) -> Any:
        right = operand(other, self._kind)
        return _of_kind(kind or self._kind, self._ops + right + (("binary", symbol),))

    def _reflected(self, other: object, symbol: str) -> Any:
        left = operand(other, self._kind)
        return _of_kind(self._kind, left + self._ops + (("binary", symbol),))

    def __add__(self, other: object) -> Any:
        return self._binary(other, "+", None)

    def __radd__(self, other: object) -> Any:
        return self._reflected(other, "+")

    def __sub__(self, other: object) -> Any:
        return self._binary(other, "-", None)

    def __rsub__(self, other: object) -> Any:
        return self._reflected(other, "-")

    def __mul__(self, other: object) -> Any:
        return self._binary(other, "*", None)

    def __rmul__(self, other: object) -> Any:
        return self._reflected(other, "*")

    def __neg__(self) -> Any:
        return _of_kind(self._kind, (*self._ops, ("unary", "-")))

    def __and__(self, other: object) -> Any:
        return self._binary(other, "&&", "bool")

    def __rand__(self, other: object) -> Any:
        return BoolExpr(operand(other, "bool") + self._ops + (("binary", "&&"),))

    def __or__(self, other: object) -> Any:
        return self._binary(other, "||", "bool")

    def __ror__(self, other: object) -> Any:
        return BoolExpr(operand(other, "bool") + self._ops + (("binary", "||"),))

    def __invert__(self) -> Any:
        return BoolExpr((*self._ops, ("unary", "!")))

    def __lt__(self, other: object) -> Any:
        return self._binary(other, "<", "bool")

    def __le__(self, other: object) -> Any:
        return self._binary(other, "<=", "bool")

    def __gt__(self, other: object) -> Any:
        return self._binary(other, ">", "bool")

    def __ge__(self, other: object) -> Any:
        return self._binary(other, ">=", "bool")

    def __eq__(self, other: object) -> Any:  # type: ignore[override]
        return self._binary(other, "==", "bool")

    def __ne__(self, other: object) -> Any:  # type: ignore[override]
        return self._binary(other, "!=", "bool")


class IntExpr(Expr):
    """An expression of Iris type ``int``."""

    __slots__ = ()
    _kind = "int"


class BigIntExpr(Expr):
    """An expression of Iris type ``bigint``."""

    __slots__ = ()
    _kind = "bigint"


class FloatExpr(Expr):
    """An expression of Iris type ``float``."""

    __slots__ = ()
    _kind = "float"


class BoolExpr(Expr):
    """An expression of Iris type ``bool``."""

    __slots__ = ()
    _kind = "bool"


class StrExpr(Expr):
    """An expression of Iris type ``string``."""

    __slots__ = ()
    _kind = "str"


class _Members(Expr):
    """The members of a record, a variant and a value of no static type."""

    __slots__ = ()

    def is_(self, tag: str) -> BoolExpr:
        """``self is tag``: whether a variant has the arm ``tag``."""
        return BoolExpr((*self._ops, ("is", _name(tag))))

    def get(self, field: Any) -> Any:
        """``self.path``: the path from this record to ``field``'s
        definition."""
        from gecode_iris.build._handle import Field

        if not isinstance(field, Field):
            raise TypeError(f"get takes a builder's field handle, not {described(field)}")
        return _of_kind(_expression_kind(field._value), (*self._ops, ("member_of", field._origin)))

    def member(self, name: str) -> DynExpr:
        """``self.name``, for a field that has no handle here."""
        return DynExpr((*self._ops, ("member", _name(name))))


class RecordExpr(_Members):
    """A record or a variant, with fields and tags."""

    __slots__ = ()
    _kind = "record"


class DynExpr(_Members):
    """An expression whose value type is left to the reader spec."""

    __slots__ = ()


_CLASSES: dict[str, type[Expr]] = {
    "int": IntExpr,
    "bigint": BigIntExpr,
    "float": FloatExpr,
    "bool": BoolExpr,
    "str": StrExpr,
    "record": RecordExpr,
    "dyn": DynExpr,
}


def _name(name: str) -> str:
    """``name``, which must be a ``str``; ``build()`` reports one that is
    not a name."""
    if not isinstance(name, str):
        raise TypeError(f"a name is a str, not {type(name).__name__}")
    return name


def _of_kind(kind: str, ops: Ops) -> Any:
    return _CLASSES[kind](ops)


def _expression_kind(value: str) -> str:
    """The value type of a field in an expression: a matrix's is left to the
    reader spec."""
    return "dyn" if value.startswith("matrix") else value


def operand(value: object, kind: str) -> Ops:
    """The operations of ``value`` where an expression of ``kind`` is
    expected: an expression as it is, and a Python literal of that type."""
    if isinstance(value, Expr):
        return value._ops
    if isinstance(value, bool):
        return (("bool", value),)
    if isinstance(value, int):
        if kind == "float":
            return (("float", float(value)),)
        if kind == "bigint":
            return (("bigint", str(value)),)
        return (("int", value),)
    if isinstance(value, float):
        return (("float", value),)
    if isinstance(value, str):
        return (("str", value),)
    raise TypeError(f"{described(value)} is not an Iris expression")


def integer(value: object) -> int:
    """``value`` as an ``int``, where a reader is written with a number: a
    float, a string or a bool is an error, never a rounded number."""
    if isinstance(value, bool) or not isinstance(value, SupportsIndex):
        raise TypeError(f"{described(value)} is not an integer")
    return operator.index(value)


def described(value: object) -> str:
    """How an error names ``value``: its class, or for a handle of the data
    API, which no builder made, the field it declares."""
    if isinstance(value, DataField):
        return f"the declared handle of '{'.'.join(value.path)}'"
    return type(value).__name__


def kind_of(value: object) -> str:
    """The value type of an expression or a Python literal."""
    if isinstance(value, Expr):
        return value._kind
    if isinstance(value, bool):
        return "bool"
    if isinstance(value, int):
        return "int"
    if isinstance(value, float):
        return "float"
    if isinstance(value, str):
        return "str"
    raise TypeError(f"{described(value)} is not an Iris expression")


def expression(value: object) -> Expr:
    """``value`` as an expression of its own value type."""
    if isinstance(value, Expr):
        return value
    kind = kind_of(value)
    return _of_kind(kind, operand(value, kind))


def lit(value: bool | float | str) -> Any:
    """A literal: ``lit(3)``, ``lit(1.5)``, ``lit("x")`` or ``lit(True)``."""
    if isinstance(value, Expr):
        raise TypeError("lit takes a Python literal, not an expression")
    return expression(value)


def big(digits: int | str) -> BigIntExpr:
    """A bigint literal from an ``int`` or from its decimal digits, with an
    optional leading ``-``. It prints with the ``n`` suffix."""
    return BigIntExpr((("bigint", str(digits)),))


def library(namespace: str, name: str, kind: type[Expr] = DynExpr) -> Any:
    """The constant ``name`` of the host library ``namespace``, as
    ``namespace.name``, an expression of class ``kind``, such as
    ``ib.IntExpr``. ``build()`` checks the constant's type."""
    if not (isinstance(kind, type) and issubclass(kind, Expr)):
        raise TypeError("library takes an expression class, such as ib.IntExpr")
    return kind((("library", _name(namespace), _name(name)),))


def name(text: str) -> DynExpr:
    """A name written as given, for a binding that has no handle here, such
    as a section arm that a condition names before its declaration."""
    return DynExpr((("name", _name(text)),))


def _call(function: str, value: object, kind: str | None) -> Any:
    argument = expression(value)
    return _of_kind(kind or argument._kind, (*argument._ops, ("call", function)))


def size(value: object) -> IntExpr:
    """``size(x)``: the number of elements, matrix rows or characters."""
    return _call("size", value, "int")


def distinct(value: object) -> BoolExpr:
    """``distinct(x)``."""
    return _call("distinct", value, "bool")


def present(value: object) -> BoolExpr:
    """``present(x)``."""
    return _call("present", value, "bool")


def sum(value: object) -> Any:
    """``sum(x)``."""
    return _call("sum", value, None)


def min(value: object) -> Any:
    """``min(x)``."""
    return _call("min", value, None)


def max(value: object) -> Any:
    """``max(x)``."""
    return _call("max", value, None)


def flatten(value: object) -> Any:
    """``flatten(x)``."""
    return _call("flatten", value, None)


def floor(value: object) -> IntExpr:
    """``floor(x)``."""
    return IntExpr((*operand(value, "float"), ("call", "floor")))


def ceil(value: object) -> IntExpr:
    """``ceil(x)``."""
    return IntExpr((*operand(value, "float"), ("call", "ceil")))


def round(value: object) -> IntExpr:
    """``round(x)``."""
    return IntExpr((*operand(value, "float"), ("call", "round")))


def div(left: object, right: object) -> Any:
    """``left / right``: Iris division, which truncates for ints."""
    return expression(left)._binary(right, "/", None)


def rem(left: object, right: object) -> Any:
    """``left % right``: the Iris remainder."""
    return expression(left)._binary(right, "%", None)


class Over(Generic[_E]):
    """A comprehension being written: ``f(x in domain where filter: body)``,
    finished by ``all``, ``any`` or ``sum``. The functions it takes get the
    binder, an expression of the domain's value type."""

    __slots__ = ("_binder", "_domain", "_filter", "_kind", "_name")

    def __init__(
        self, domain: Ops, kind: str, binder: Op, name: str | None, filter: Ops | None
    ) -> None:
        self._domain = domain
        self._kind = kind
        self._binder = binder
        self._name = name
        self._filter = filter

    def _item(self) -> Any:
        return _of_kind(self._kind, (self._binder,))

    def named(self, name: str) -> Over[_E]:
        """Name the binder in the text. By default it gets a fresh name."""
        return Over(self._domain, self._kind, self._binder, _name(name), self._filter)

    def filter(self, predicate: Callable[[_E], object]) -> Over[_E]:
        """Keep only the elements for which ``predicate`` holds: ``where p``."""
        condition = operand(predicate(self._item()), "bool")
        return Over(self._domain, self._kind, self._binder, self._name, condition)

    def _finish(self, quantifier: str, body: Ops, kind: str) -> Any:
        ops = self._domain
        if self._filter is not None:
            ops += self._filter
        ops += body
        ops += (
            ("comprehension", quantifier, self._binder[1], self._name, self._filter is not None),
        )
        return _of_kind(kind, ops)

    def all(self, predicate: Callable[[_E], object]) -> BoolExpr:
        """``all(x in xs: p)``."""
        return self._finish("all", operand(predicate(self._item()), "bool"), "bool")

    def any(self, predicate: Callable[[_E], object]) -> BoolExpr:
        """``any(x in xs: p)``."""
        return self._finish("any", operand(predicate(self._item()), "bool"), "bool")

    def sum(self, body: Callable[[_E], object]) -> Any:
        """``sum(x in xs: e)``."""
        value = expression(body(self._item()))
        return self._finish("sum", value._ops, value._kind)


def over(domain: object) -> Over[Any]:
    """A comprehension over the elements of ``domain``."""
    value = expression(domain)
    # A binder's elements are the records of the field that its domain ends
    # with, which its paths start from.
    last = value._ops[-1] if value._ops else None
    field = None
    if last is not None and ((len(value._ops) == 1 and last[0] == "ref") or last[0] == "member_of"):
        field = last[1]
    return Over(value._ops, value._kind, ("binder", next(_binders), field), None, None)
