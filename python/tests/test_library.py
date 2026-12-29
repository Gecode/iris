"""Libraries: typed tables, portable declarations and their errors."""

from __future__ import annotations

import decimal
import sys
import threading
from pathlib import Path
from typing import Any

import pytest

import gecode_iris as iris

EXAMPLES = Path(__file__).resolve().parents[2] / "conformance/cases/1.0/spec-examples"
ALL_SCALARS = EXAMPLES / "cases--library-all-scalars"
PORTABLE = EXAMPLES / "cases--portable-library"
LIMITS = {
    "total": iris.BigInt(2**64 - 1),
    "scale": 1.5,
    "label": "ok",
    "enabled": True,
}


def portable(case: Path) -> iris.Library:
    path = case / "library-0.iris-library"
    return iris.Library.parse(path.read_bytes(), str(path))


@pytest.mark.parametrize(
    ("case", "typed"),
    [
        pytest.param(ALL_SCALARS, iris.Library("Limits", LIMITS), id="all scalars"),
        pytest.param(PORTABLE, iris.Library("Gecode", [("max_int", 2)]), id="portable"),
    ],
)
def test_typed_and_portable_libraries_read_alike(case: Path, typed: iris.Library) -> None:
    spec = (case / "spec.iris").read_bytes()
    from_text = iris.Spec.parse(spec, libraries=[portable(case)]).read(case / "input.bin")
    from_table = iris.Spec.parse(spec, libraries=[typed]).read(case / "input.bin")
    assert from_table.to_json() == from_text.to_json()
    assert typed.constants == portable(case).constants


def test_a_library_keeps_its_types_and_order() -> None:
    library = iris.Library("Limits", LIMITS)
    assert (library.namespace, library.origin) == ("Limits", "<library Limits>")
    assert library.constants == LIMITS
    assert list(library.constants) == list(LIMITS)
    assert type(library.constants["enabled"]) is bool
    assert repr(library) == "<gecode_iris.Library Limits: 4 constants>"
    data = iris.Spec.parse("x = Limits.total\nb = Limits.enabled", libraries=[library]).read(b"")
    assert data.schema.fields == (("x", iris.Schema("bigint")), ("b", iris.Schema("bool")))
    assert (data.x, data.b) == (2**64 - 1, True)


def test_a_declaration_round_trips() -> None:
    library = iris.Library("Limits", LIMITS)
    assert library.declaration == (
        "library Limits\nlet total = 18446744073709551615n\nlet scale = 1.5\n"
        'let label = "ok"\nlet enabled = true\n'
    )
    again = iris.Library.parse(library.declaration, library.origin)
    assert again == library
    assert again.constants == library.constants
    assert iris.Library.parse(library.declaration, "other") != library


def test_a_small_bigint_stays_a_bigint() -> None:
    library = iris.Library("Sizes", {"small": iris.BigInt(1), "two": 2})
    assert library.constants == {"small": iris.BigInt(1), "two": 2}
    spec = iris.Spec.parse("a = Sizes.small\nb = Sizes.two", libraries=[library])
    assert spec.schema.fields == (("a", iris.Schema("bigint")), ("b", iris.Schema("int")))


EXACT = decimal.Context(prec=decimal.MAX_PREC, Emax=decimal.MAX_EMAX, traps=[decimal.Inexact])


@pytest.mark.parametrize(
    ("base", "exponent", "offset"),
    [
        pytest.param(2, 4095, -1, id="the last int that str converts at once"),
        pytest.param(2, 4096, 0, id="the first split"),
        pytest.param(-3, 10_001, 7, id="negative, beyond the digit limit"),
        pytest.param(7, 40_000, -1, id="33,802 digits"),
    ],
)
def test_a_bigint_of_any_size_round_trips(base: int, exponent: int, offset: int) -> None:
    # The expected digits come from decimal, since str refuses ints of more
    # than 4,300 digits.
    text = str(EXACT.add(EXACT.power(decimal.Decimal(base), exponent), offset))
    value = base**exponent + offset
    library = iris.Library("Big", {"huge": iris.BigInt(value)})
    assert library.constants == {"huge": iris.BigInt(value)}
    assert library.declaration == f"library Big\nlet huge = {text}n\n"
    assert iris.Library.parse(library.declaration, library.origin) == library
    assert repr(iris.BigInt(value)) == f"BigInt({text})"
    data = iris.Spec.parse("x = Big.huge", libraries=[library]).read(b"")
    assert data.x == value
    assert f'"x":"{text}"' in data.to_json()


def test_a_bigint_converts_under_a_lowered_digit_limit() -> None:
    # A value below the split threshold but above a lowered str limit.
    value = 2**3000 + 12345
    text = str(EXACT.add(EXACT.power(decimal.Decimal(2), 3000), 12345))
    limit = sys.get_int_max_str_digits()
    sys.set_int_max_str_digits(640)
    try:
        library = iris.Library("Big", {"huge": iris.BigInt(-value)})
        assert library.declaration == f"library Big\nlet huge = -{text}n\n"
        assert repr(iris.BigInt(value)) == f"BigInt({text})"
    finally:
        sys.set_int_max_str_digits(limit)


def test_bool_is_not_taken_as_an_int() -> None:
    library = iris.Library("Flags", {"on": True})
    assert library.declaration == "library Flags\nlet on = true\n"
    with pytest.raises(TypeError, match="bool"):
        iris.BigInt(True)


@pytest.mark.parametrize(
    ("constants", "error", "match"),
    [
        pytest.param({"big": 2**63}, OverflowError, "BigInt", id="int above 64 bits"),
        pytest.param({"small": -(2**63) - 1}, OverflowError, "BigInt", id="int below 64 bits"),
        pytest.param({"thing": object()}, TypeError, "object", id="object"),
        pytest.param({"none": None}, TypeError, "NoneType", id="none"),
    ],
)
def test_constants_of_other_types_or_ranges_are_rejected(
    constants: dict[str, Any], error: type[Exception], match: str
) -> None:
    with pytest.raises(error, match=match):
        iris.Library("Bad", constants)


@pytest.mark.parametrize(
    ("namespace", "constants", "code"),
    [
        pytest.param("Bad", {"x": float("inf")}, "E-LIBRARY-CONSTANT", id="infinite"),
        pytest.param("Bad", {"x": float("nan")}, "E-LIBRARY-CONSTANT", id="nan"),
        pytest.param("Bad", {"1x": 1}, "E-LIBRARY-CONSTANT", id="name"),
        pytest.param("a b", {}, "E-SOURCE-LIBRARY", id="namespace"),
    ],
)
def test_invalid_tables_are_language_errors(
    namespace: str, constants: dict[str, Any], code: str
) -> None:
    with pytest.raises(iris.Error) as raised:
        iris.Library(namespace, constants)
    assert raised.value.code == code


def test_declaration_errors_are_language_errors() -> None:
    with pytest.raises(iris.Error) as raised:
        iris.Library.parse("library A\nlet x = 1 + 1\n", "a.iris")
    assert (raised.value.code, raised.value.origin) == ("E-LIBRARY-SYNTAX", "a.iris")


@pytest.mark.parametrize(
    "libraries",
    [
        pytest.param([iris.Library("Shop", {"n": 1}), iris.Library("Shop", {"n": 2})], id="twice"),
        pytest.param([iris.Library("iris", {"n": 1})], id="reserved"),
    ],
)
def test_preparation_rejects_duplicate_and_reserved_namespaces(
    libraries: list[iris.Library],
) -> None:
    with pytest.raises(iris.Error) as raised:
        iris.Spec.parse("n = 1", libraries=libraries)
    assert raised.value.code == "E-SOURCE-LIBRARY"


def test_an_unknown_member_is_a_language_error() -> None:
    with pytest.raises(iris.Error) as raised:
        iris.Spec.parse("n = Shop.m", libraries=[iris.Library("Shop", {"n": 1})])
    assert raised.value.error_class == "source"


def test_threads_share_a_spec_with_libraries() -> None:
    spec = iris.Spec.parse(
        (PORTABLE / "spec.iris").read_bytes(), libraries=[iris.Library("Gecode", {"max_int": 2})]
    )
    results: list[list[int]] = []

    def read() -> None:
        for _ in range(50):
            results.append(spec.read(b"2 5 7").values.to_list())

    threads = [threading.Thread(target=read) for _ in range(4)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert results == [[5, 7]] * 200
