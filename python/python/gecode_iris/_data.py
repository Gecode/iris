"""The Python types of what ``Data`` holds."""

from __future__ import annotations

from typing import TypeAlias

Value: TypeAlias = int | bool | str | list["Value"] | dict[str, "Value"]
"""A copied value: an ``int``, ``bool`` or ``str`` for a scalar, a list for an
array, a list of rows, each a list of ``int``, for an int matrix and a ``dict``
from field name to value, in field order, for a record."""

PathStep: TypeAlias = str | int
"""One step of a path: a field name, or an index that counts from the end when
negative, as for a list."""
