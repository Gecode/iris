"""Handles: typed names of result fields, and how they read data.

A handle knows its path, its value type, the arrays its path crosses (its
depth) and whether a successful read can leave a position absent. Builders
make handles for the statements they record; ``declared`` writes one out
for a field of a text spec. Either kind reads ``Data`` through
``data[handle]``, which checks the handle against the data's schema first.
"""

from __future__ import annotations

import types
import typing
from typing import Any, ClassVar, Generic, TypeVar

from gecode_iris._native import Data, Matrix, Record, _handle_values
from gecode_iris._schema import Schema
from gecode_iris.build._expr import Expr, _Members

_T_co = TypeVar("_T_co", covariant=True)

DEEPEST_STATIC = 8
"""The deepest handle with a static depth; deeper ones are ``DynField``."""


class Field(Generic[_T_co]):
    """A typed handle: the name of a result field. ``data[handle]`` reads its
    value, of type ``_T_co``.

    In a builder a handle is an expression; after reading it is a key.

    The stubs make ``IntField`` an ``IntExpr``, and so on. At run time each
    handle class derives from ``Expr`` alone: Python tries the reflected
    comparison of a right operand whose class derives from the left one's
    first, so ``x.at(0) < handle`` would print as ``handle > x[0]``.
    """

    _value = "dyn"

    def __init__(
        self, path: tuple[str, ...], origin: Any, value: str, depth: int | None, maybe: bool
    ) -> None:
        self._ops = (("ref", origin),)
        self._path = path
        self._origin = origin
        self._value = value
        self._depth = depth
        self._maybe = maybe

    @property
    def path(self) -> tuple[str, ...]:
        """The field names from the root record to the field."""
        return self._path

    def __repr__(self) -> str:
        return f"<{type(self).__name__} {'.'.join(self._path)}>"

    def _iris_read(self, data: Data) -> Any:
        return read(data, self._path, self._value, self._depth, self._maybe)


class IntField(Field[_T_co], Expr):
    """A handle of an ``int`` or decimal field."""

    _value = "int"
    _kind = "int"


class BigIntField(Field[_T_co], Expr):
    """A handle of a ``bigint`` field."""

    _value = "bigint"
    _kind = "bigint"


class FloatField(Field[_T_co], Expr):
    """A handle of a ``float`` field."""

    _value = "float"
    _kind = "float"


class BoolField(Field[_T_co], Expr):
    """A handle of a ``bool`` field."""

    _value = "bool"
    _kind = "bool"


class StrField(Field[_T_co], Expr):
    """A handle of a ``string`` field."""

    _value = "str"
    _kind = "str"


class RecordField(Field[_T_co], _Members):
    """A handle of a record or variant field."""

    _value = "record"
    _kind = "record"


class MatrixField(Field[_T_co], _Members):
    """A handle of a matrix field. In an expression its value type is left
    to the reader spec, which indexes it like an array of rows."""

    _value = "matrix_int"


class DynField(Field[Any], _Members):
    """A handle whose value type or depth is left to the data: variant arms
    that disagree, or more than eight arrays."""

    _value = "dyn"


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
    if depth is None or depth > DEEPEST_STATIC:
        value, depth, maybe = "dyn", None, True
    return _FIELDS[value](path, origin, value, depth, maybe)


def _is_none(argument: object) -> bool:
    return argument is type(None) or argument is None


def _shape(argument: object) -> tuple[object, int, bool]:
    """The leaf, the lists and whether ``None`` wraps a level of the type
    argument of a handle class, such as ``list[int | None] | None``."""
    depth = 0
    maybe = False
    while True:
        origin = typing.get_origin(argument)
        if origin is typing.Union or origin is types.UnionType:
            options = [option for option in typing.get_args(argument) if not _is_none(option)]
            if len(options) != len(typing.get_args(argument)):
                maybe = True
            if len(options) != 1:
                raise TypeError(f"{argument} is not a value type of a handle")
            argument = options[0]
            continue
        if origin is list:
            (argument,) = typing.get_args(argument)
            depth += 1
            continue
        return argument, depth, maybe


_LEAVES: dict[type[Field[Any]], tuple[object, ...]] = {
    IntField: (int,),
    BigIntField: (int,),
    FloatField: (float,),
    BoolField: (bool,),
    StrField: (str,),
    RecordField: (Record,),
}


def parse(kind: object) -> tuple[type[Field[Any]], str, int | None, bool]:
    """The class, value type, depth and presence of a handle type such as
    ``ib.IntField[list[int]]``."""
    if kind is DynField:
        return DynField, "dyn", None, True
    cls = typing.get_origin(kind)
    if not (isinstance(cls, type) and issubclass(cls, Field)) or cls is Field:
        raise TypeError(
            "a handle type is a handle class with its value type, "
            f"such as ib.IntField[list[int]], not {kind!r}"
        )
    (argument,) = typing.get_args(kind)
    leaf, depth, maybe = _shape(argument)
    if cls is MatrixField:
        if typing.get_origin(leaf) is not Matrix:
            raise TypeError(f"{kind!r} does not read a Matrix")
        (cell,) = typing.get_args(leaf)
        if cell not in (int, float):
            raise TypeError(f"{kind!r} has cells of neither int nor float")
        return cls, "matrix_float" if cell is float else "matrix_int", depth, maybe
    if leaf not in _LEAVES[cls]:
        raise TypeError(f"{kind!r} does not read {getattr(leaf, '__name__', leaf)}")
    return cls, cls._value, depth, maybe


def declared(path: tuple[str, ...], kind: Any) -> Any:
    """A handle for the field at ``path`` of a text spec, of the handle type
    ``kind``, such as ``ib.IntField[list[int]]`` or ``ib.DynField``.

    ``iris gen --lang python SPEC`` prints one per field. The handle reads
    data as a builder's handle does, but no builder accepts it in an
    expression, since it comes from none."""
    path = tuple(path)
    if not path or not all(isinstance(name, str) for name in path):
        raise TypeError("a declared path is a non-empty tuple of field names")
    _, value, depth, maybe = parse(kind)
    return make(path, ("declared", path), value, depth, maybe)


# Checks against a schema, ported from iris-core's handle module.


class AccessError(Exception):
    """Why a handle does not fit its field: ``absent``, ``depth``,
    ``value_type``, ``unknown_entry`` or ``expected_record``."""

    _MESSAGES: ClassVar[dict[str, str]] = {
        "absent": "the field has no value",
        "value_type": "the handle's value type differs from the field's",
        "depth": "the handle's depth differs from the field's",
        "expected_record": "expected a record",
    }

    def __init__(self, reason: str, message: str | None = None) -> None:
        super().__init__(message or self._MESSAGES[reason])
        self.reason = reason


def _accepts(value: str, schema: Schema) -> bool:
    kind = schema.kind
    if value == "dyn":
        return True
    if value == "str":
        return kind == "string"
    if value == "record":
        return kind in ("record", "variant")
    if value in ("matrix_int", "matrix_float"):
        if kind != "matrix" or schema.element is None:
            return False
        cell = schema.element.kind
        return cell == "float" if value == "matrix_float" else cell in ("int", "bigint")
    return kind == value


def _reach(schema: Schema, path: tuple[str, ...]) -> list[tuple[Schema, int]]:
    """The schemas at the end of ``path``, each with the arrays the path
    crosses to it: one for each arm of a variant that has the next field.
    Below an arm, a field that the arm lacks reaches nothing."""
    leaves: list[tuple[Schema, int]] = []
    pending: list[tuple[Schema, int, int, bool]] = [(schema, 0, 0, False)]
    while pending:
        current, at, arrays, in_arm = pending.pop()
        while current.kind in ("optional", "array"):
            if current.kind == "array":
                arrays += 1
            assert current.element is not None
            current = current.element
        if at == len(path):
            leaves.append((current, arrays))
            continue
        name = path[at]
        if current.kind == "record":
            found = [child for field, child in current.fields if field == name]
            if found:
                pending.append((found[0], at + 1, arrays, in_arm))
            elif not in_arm:
                raise AccessError("unknown_entry", f"unknown entry '{name}'")
        elif current.kind == "variant":
            for _, arm in reversed(current.arms):
                for field, child in arm.fields:
                    if field == name:
                        pending.append((child, at + 1, arrays, True))
                        break
        else:
            raise AccessError("expected_record")
    return leaves


def fits(schema: Schema, path: tuple[str, ...], value: str, depth: int | None) -> None:
    """Raise ``AccessError`` unless the field at ``path`` has value type
    ``value`` and, when it is static, ``depth``, in every arm of a variant
    that has it."""
    for leaf, arrays in _reach(schema, path):
        if not _accepts(value, leaf):
            raise AccessError("value_type")
        if depth is not None and depth != arrays:
            raise AccessError("depth")


def always_present(schema: Schema, path: tuple[str, ...]) -> bool:
    """Whether every successful read gives the field at ``path`` a value at
    each of its positions."""
    pending: list[tuple[Schema, int]] = [(schema, 0)]
    while pending:
        current, at = pending.pop()
        while True:
            kind = current.kind
            if kind == "optional":
                return False
            if kind in ("array", "matrix"):
                assert current.element is not None
                current = current.element
                continue
            if at == len(path):
                break
            if kind == "record":
                found = [child for field, child in current.fields if field == path[at]]
                if not found:
                    return False
                current, at = found[0], at + 1
                continue
            if kind == "variant":
                if not current.arms:
                    return False
                for _, arm in current.arms:
                    found = [child for field, child in arm.fields if field == path[at]]
                    if not found:
                        return False
                    pending.append((found[0], at + 1))
                break
            return False
    return True


def check(
    schema: Schema, path: tuple[str, ...], value: str, depth: int | None, maybe: bool
) -> None:
    """What ``data[handle]`` checks before any data, and for a handle that
    is not ``Maybe`` that every successful read gives the field a value at
    each of its positions."""
    fits(schema, path, value, depth)
    if not maybe and not always_present(schema, path):
        raise AccessError("absent")


def _has_absent(values: object, depth: int) -> bool:
    level: list[object] = [values]
    for at in range(depth + 1):
        if any(value is None for value in level):
            return True
        if at < depth:
            level = [item for value in level for item in typing.cast("list[object]", value)]
    return False


def read(data: Data, path: tuple[str, ...], value: str, depth: int | None, maybe: bool) -> Any:
    """The field at ``path`` of ``data``, as a handle of ``value`` type at
    ``depth`` reads it: one list for each array, with ``None`` at an absent
    position."""
    dotted = ".".join(path)
    if not isinstance(data, Data):
        raise TypeError(f"a handle reads Data, not {type(data).__name__}")
    try:
        fits(data.schema, path, value, depth)
    except AccessError as error:
        if error.reason == "unknown_entry":
            raise KeyError(f"field '{dotted}' is not in the data") from None
        raise TypeError(f"field '{dotted}' does not match its handle: {error}") from None
    values = _handle_values(data, path)
    if not maybe and depth is not None and _has_absent(values, depth):
        raise KeyError(f"field '{dotted}' is absent; its handle is not Maybe")
    return values
