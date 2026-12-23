"""The schema of a reader spec's output."""

import json
from collections.abc import Callable
from dataclasses import dataclass
from functools import partial
from typing import Literal


@dataclass(frozen=True, repr=False, eq=False)
class Schema:
    """The type of a value in a read's result.

    ``kind`` names the type. An exact decimal is kind ``"int"`` with its
    number of decimal ``places``; its values are ``int`` in stored units, so
    ``Decimal(units).scaleb(-places)`` is the exact decimal. ``element`` is
    the element type of an optional, array or matrix, ``fields`` the
    ``(name, schema)`` pairs of a record in declaration order, and ``arms``
    the ``(tag, record schema)`` pairs of a variant.
    """

    kind: Literal[
        "int",
        "bigint",
        "float",
        "bool",
        "string",
        "optional",
        "array",
        "matrix",
        "record",
        "variant",
    ]
    """The kind of value."""
    places: int | None = None
    """The decimal places of an exact decimal, otherwise ``None``."""
    element: "Schema | None" = None
    """The element type of an optional, array or matrix."""
    fields: "tuple[tuple[str, Schema], ...]" = ()
    """The fields of a record, in declaration order."""
    arms: "tuple[tuple[str, Schema], ...]" = ()
    """The arms of a variant, each a tag and a record schema."""

    def __repr__(self) -> str:
        return f"<gecode_iris.Schema {self.to_json()}>"

    def __eq__(self, other: object) -> bool:
        """Compare every attribute, as a dataclass does, with an explicit
        stack so that deep schemas do not recurse."""
        if not isinstance(other, Schema):
            return NotImplemented
        pending: list[tuple[Schema, Schema]] = [(self, other)]
        while pending:
            left, right = pending.pop()
            if left is right:
                continue
            if (
                left.kind != right.kind
                or left.places != right.places
                or (left.element is None) != (right.element is None)
                or len(left.fields) != len(right.fields)
                or len(left.arms) != len(right.arms)
            ):
                return False
            if left.element is not None and right.element is not None:
                pending.append((left.element, right.element))
            for (left_name, left_child), (right_name, right_child) in zip(
                (*left.fields, *left.arms), (*right.fields, *right.arms), strict=True
            ):
                if left_name != right_name:
                    return False
                pending.append((left_child, right_child))
        return True

    def __hash__(self) -> int:
        """Hash the attributes that ``__eq__`` compares, without recursion."""
        parts: list[object] = []
        pending: list[Schema] = [self]
        while pending:
            schema = pending.pop()
            parts += (schema.kind, schema.places, schema.element is None)
            parts += (len(schema.fields), len(schema.arms))
            if schema.element is not None:
                pending.append(schema.element)
            for name, child in (*schema.fields, *schema.arms):
                parts.append(name)
                pending.append(child)
        return hash(tuple(parts))

    def to_json(self) -> str:
        """Return the canonical schema JSON, as in a read's JSON output."""
        return json.dumps(_json_value(self), separators=(",", ":"), ensure_ascii=False)


def _json_value(root: Schema) -> object:
    """The JSON value of ``root``, built with an explicit stack so that deep
    schemas do not recurse."""
    result: list[object] = [None]
    # Each pending schema comes with the function that stores its JSON value.
    pending: list[tuple[Schema, Callable[[object], None]]] = [
        (root, partial(result.__setitem__, 0))
    ]
    while pending:
        schema, store = pending.pop()
        if schema.kind in ("optional", "array", "matrix"):
            if schema.element is None:
                raise ValueError(f"a {schema.kind} schema needs an element")
            wrapper: dict[str, object] = {}
            pending.append((schema.element, partial(wrapper.__setitem__, schema.kind)))
            store(wrapper)
        elif schema.kind in ("record", "variant"):
            pairs: list[object] = []
            for name, child in schema.fields if schema.kind == "record" else schema.arms:
                pair: list[object] = [name, None]
                pending.append((child, partial(pair.__setitem__, 1)))
                pairs.append(pair)
            store({schema.kind: pairs})
        elif schema.places is not None:
            store({"type": "int", "places": schema.places})
        else:
            store(schema.kind)
    return result[0]


# The package exports this class, so pickles and reprs name it there.
Schema.__module__ = "gecode_iris"
