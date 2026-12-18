"""The Python types of what ``Data`` holds."""

from __future__ import annotations

from typing import TypeAlias

Value: TypeAlias = int | float | bool | str | list["Value"] | dict[str, "Value"] | None
"""A copied value: an ``int``, ``float``, ``bool`` or ``str`` for a scalar,
with an exact decimal as an ``int`` in its stored units, a list for an
array, a list of rows, each a list of ``int`` or ``float``, for a matrix, a
``dict`` from field name to value, in field order, for a record, and ``None``
for an absent optional value, which has no key in its record's ``dict``."""

PathStep: TypeAlias = str | int
"""One step of a path: a field name, or an index that counts from the end when
negative, as for a list."""
