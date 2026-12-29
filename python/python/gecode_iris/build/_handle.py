"""The builder's handles: data handles that are also expressions.

Each class derives from the data API's class of the same name, which reads
``Data``, and adds the builder's ``Field`` base and expression behaviour.
Builders make these handles for the statements they record; a handle that
``gecode_iris.declared`` makes comes from no builder, so no builder takes it.
"""

from __future__ import annotations

from typing import Any, TypeVar

import gecode_iris._handle as data
from gecode_iris._handle import static
from gecode_iris.build._expr import Expr, _Members

_T_co = TypeVar("_T_co", covariant=True)


class Field(data.Field[_T_co]):
    """A builder's handle: a typed handle that is also an expression of the
    builder that made it.

    The stubs make ``IntField`` an ``IntExpr``, and so on. At run time each
    handle class derives from ``Expr`` alone: Python tries the reflected
    comparison of a right operand whose class derives from the left one's
    first, so ``x.at(0) < handle`` would print as ``handle > x[0]``.
    """

    def __init__(
        self, path: tuple[str, ...], origin: Any, value: str, depth: int | None, maybe: bool
    ) -> None:
        super().__init__(path, value, depth, maybe)
        self._ops = (("ref", origin),)
        self._origin = origin

    def dynamic(self) -> DynField:
        """The same field, with its value type and depth left to the data. It
        reads a field whose choice arms give it different value types or
        depths."""
        return DynField(self._path, self._origin, "dyn", None, True)


class IntField(data.IntField[_T_co], Field[_T_co], Expr):
    """A handle of an ``int`` or decimal field."""

    _kind = "int"


class BigIntField(data.BigIntField[_T_co], Field[_T_co], Expr):
    """A handle of a ``bigint`` field."""

    _kind = "bigint"


class FloatField(data.FloatField[_T_co], Field[_T_co], Expr):
    """A handle of a ``float`` field."""

    _kind = "float"


class BoolField(data.BoolField[_T_co], Field[_T_co], Expr):
    """A handle of a ``bool`` field."""

    _kind = "bool"


class StrField(data.StrField[_T_co], Field[_T_co], Expr):
    """A handle of a ``string`` field."""

    _kind = "str"


class RecordField(data.RecordField[_T_co], Field[_T_co], _Members):
    """A handle of a record or variant field."""

    _kind = "record"


class MatrixField(data.MatrixField[_T_co], Field[_T_co], _Members):
    """A handle of a matrix field. In an expression its value type is left
    to the reader spec, which indexes it like an array of rows."""


class DynField(data.DynField, Field[Any], _Members):
    """A handle whose value type or depth is left to the data: variant arms
    that disagree, or more than eight arrays."""


CLASSES: tuple[type[Field[Any]], ...] = (
    IntField,
    BigIntField,
    FloatField,
    BoolField,
    StrField,
    RecordField,
    MatrixField,
    DynField,
)

_FIELDS: dict[str, type[Field[Any]]] = {
    "int": IntField,
    "bigint": BigIntField,
    "float": FloatField,
    "bool": BoolField,
    "str": StrField,
    "record": RecordField,
    "matrix_int": MatrixField,
    "matrix_float": MatrixField,
    "dyn": DynField,
}


def make(
    path: tuple[str, ...], origin: Any, value: str, depth: int | None, maybe: bool
) -> Field[Any]:
    """The handle of ``value`` type at ``depth``: a ``DynField`` beyond the
    deepest static depth."""
    value, depth, maybe = static(value, depth, maybe)
    return _FIELDS[value](path, origin, value, depth, maybe)


def parse(kind: object) -> tuple[type[data.Field[Any]], str, int | None, bool]:
    """The class, value type, depth and presence of a builder's handle type
    such as ``ib.IntField[list[int]]``."""
    return data.parse(kind, CLASSES, "ib.IntField[list[int]]")
