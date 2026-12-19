"""The Python types of what ``Data`` holds."""

from __future__ import annotations

import decimal
from dataclasses import dataclass
from functools import cache
from typing import Any, TypeAlias

from gecode_iris._native import Array, Matrix, Record

Value: TypeAlias = int | float | bool | str | Record | Array[Any] | Matrix[Any] | None
"""A value as mapping access gives it: an ``int``, ``float``, ``bool`` or
``str`` for a scalar, with an exact decimal as an ``int`` in its stored units
and a bigint as an exact ``int``, a ``Record`` view for a record or variant, an
``Array`` view for an array, a ``Matrix`` view for a matrix, and ``None`` for
an absent optional element. Views share the read's data; nothing is copied."""

PlainValue: TypeAlias = (
    int | float | bool | str | list["PlainValue"] | dict[str, "PlainValue"] | None
)
"""A copied value, as ``to_python``, ``Data.to_dict`` and ``Data.project``
give it: scalars as for ``Value``, a list for an array, a list of rows, each a
list of ``int`` or ``float``, for a matrix, a ``dict`` from field name to
value, in field order, for a record, the ``dict`` of its selected arm's record
with the arm's tag at ``"$tag"`` first for a variant, and ``None`` for an
absent optional array element. An absent field has no key in its record's
``dict``."""

PathStep: TypeAlias = str | int
"""One step of a path: a field name, or an index that counts from the end when
negative, as for a list."""


@dataclass(frozen=True)
class BigInt:
    """A library constant of Iris type ``bigint``.

    ``Library`` takes a plain ``int`` as an Iris ``int``, which must fit in 64
    signed bits; wrap a value in ``BigInt`` to declare it a bigint, whatever
    its size. ``Library.constants`` gives bigint constants back in this
    wrapper, so a typed table keeps its declared types.
    """

    value: int
    """The exact value."""

    def __post_init__(self) -> None:
        if type(self.value) is not int:
            raise TypeError(f"BigInt value must be an int, not {type(self.value).__name__}")

    def __repr__(self) -> str:
        return f"BigInt({_decimal_text(self.value)})"


# The package exports this class, so pickles and reprs name it there.
BigInt.__module__ = "gecode_iris"


# Exact integer arithmetic of any size: every result fits the precision, and
# an inexact one would be a bug, so it traps.
_EXACT = decimal.Context(
    prec=decimal.MAX_PREC,
    Emax=decimal.MAX_EMAX,
    Emin=decimal.MIN_EMIN,
    traps=[decimal.Inexact, decimal.Rounded, decimal.InvalidOperation],
)

# Below this many bits an int has fewer decimal digits than Python's default
# limit on converting an int to text, 4300, so ``str`` converts it.
_STR_BITS = 4096


def _decimal_text(value: int) -> str:
    """The decimal digits of ``value``, with a leading ``-`` when negative.

    ``str`` refuses an int beyond ``sys.get_int_max_str_digits()`` digits and
    takes quadratic time on Python before 3.12. This splits the bits in
    halves, converts each with ``decimal``, whose conversion from ``int``
    has no digit limit, and joins them as ``high * 2**w + low`` with
    ``decimal``'s subquadratic multiplication, so a long value converts in
    subquadratic time whatever the limit.
    """
    if value.bit_length() < _STR_BITS:
        return str(decimal.Decimal(value))
    magnitude = abs(value)

    @cache
    def power(bits: int) -> decimal.Decimal:
        return _EXACT.power(decimal.Decimal(2), bits)

    def convert(part: int, bits: int) -> decimal.Decimal:
        if bits < _STR_BITS:
            return decimal.Decimal(part)
        low_bits = bits // 2
        high = part >> low_bits
        low = part - (high << low_bits)
        return _EXACT.add(
            _EXACT.multiply(convert(high, bits - low_bits), power(low_bits)),
            convert(low, low_bits),
        )

    digits = str(convert(magnitude, magnitude.bit_length()))
    return "-" + digits if value < 0 else digits
