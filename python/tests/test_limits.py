"""Resource limits: work budgets and cancellation."""

from __future__ import annotations

import threading
import time
from collections.abc import Callable
from typing import Any

import pytest

import gecode_iris as iris

RECORDS = "n: int\nxs: [n] { a: int, b: int }"
INPUT = ("200" + "".join(f" {value} {value}" for value in range(200))).encode()
SHOPS = 'instances 3 {\n  n: line int\n  check n > 0 "empty"\n}\n'
SHOP_INPUT = b"1\n0\n2\n"


def operations() -> dict[str, Callable[..., object]]:
    """Each operation that takes limits, on an input it can read."""
    records = iris.Spec.parse(RECORDS)
    shops = iris.Spec.parse(SHOPS)
    return {
        "read": lambda **limits: records.read(INPUT, **limits),
        "read_all": lambda **limits: shops.read_all(b"1\n2\n3\n", **limits),
        "catalog": lambda **limits: shops.catalog(SHOP_INPUT, **limits),
        "to_dzn": lambda **limits: records.read(INPUT).to_dzn(**limits),
    }


@pytest.mark.parametrize("operation", ["read", "read_all", "catalog", "to_dzn"])
def test_a_work_budget_stops_each_operation(operation: str) -> None:
    run = operations()[operation]
    assert run(max_work=None) is not None
    with pytest.raises(iris.ResourceStop) as raised:
        run(max_work=1)
    assert raised.value.reason == "work"
    assert not isinstance(raised.value, iris.Error)


@pytest.mark.parametrize("operation", ["read", "read_all", "catalog", "to_dzn"])
def test_a_cancelled_token_stops_each_operation(operation: str) -> None:
    token = iris.CancellationToken()
    assert not token.cancelled
    token.cancel()
    assert token.cancelled
    with pytest.raises(iris.ResourceStop) as raised:
        operations()[operation](cancellation=token)
    assert raised.value.reason == "cancelled"


def least_work(run: Callable[[int], object]) -> int:
    """The smallest budget with which ``run`` completes."""
    low, high = 0, 1
    while True:
        try:
            run(high)
            break
        except iris.ResourceStop:
            low, high = high, high * 2
    while low + 1 < high:
        middle = (low + high) // 2
        try:
            run(middle)
            high = middle
        except iris.ResourceStop:
            low = middle
    return high


def test_rendering_continues_the_read_budget() -> None:
    spec = iris.Spec.parse(RECORDS)
    budget = least_work(lambda limit: spec.read(INPUT, max_work=limit))
    data = spec.read(INPUT, max_work=budget)
    with pytest.raises(iris.ResourceStop) as raised:
        data.to_dzn(max_work=budget)
    assert raised.value.reason == "work"
    assert data.to_dzn(max_work=budget + 3 * 400 + 200) == data.to_dzn()


def test_a_budget_also_counts_discarded_instances() -> None:
    spec = iris.Spec.parse(SHOPS)
    catalog = spec.catalog(SHOP_INPUT)
    assert [entry.rejection is not None for entry in catalog] == [False, True, False]
    budget = least_work(lambda limit: spec.catalog(SHOP_INPUT, max_work=limit))
    with pytest.raises(iris.ResourceStop):
        spec.catalog(SHOP_INPUT, max_work=budget - 1)
    limited = spec.catalog(SHOP_INPUT, max_work=budget)
    assert limited.to_json() == catalog.to_json()


@pytest.mark.parametrize(
    ("max_work", "error"),
    [
        pytest.param(-1, ValueError, id="negative"),
        pytest.param(2**64, ValueError, id="beyond 64 bits"),
        pytest.param(True, TypeError, id="bool"),
        pytest.param("10", TypeError, id="str"),
        pytest.param(1.5, TypeError, id="float"),
    ],
)
def test_a_budget_is_a_nonnegative_int(max_work: Any, error: type[Exception]) -> None:
    with pytest.raises(error):
        iris.Spec.parse(RECORDS).read(INPUT, max_work=max_work)


def test_a_budget_of_the_largest_u64_reads() -> None:
    assert iris.Spec.parse(RECORDS).read(INPUT, max_work=2**64 - 1).n == 200


def test_cancellation_must_be_a_token() -> None:
    not_a_token: Any = object()
    with pytest.raises(TypeError):
        iris.Spec.parse(RECORDS).read(INPUT, cancellation=not_a_token)


def test_another_thread_cancels_a_running_read() -> None:
    # Skipped lines keep the read long but its storage small.
    spec = iris.Spec.parse('sections until "END" skip other {\n  optional x: "X" int\n}\n')
    source = b"junk\n" * 5_000_000 + b"END\n"
    token = iris.CancellationToken()
    outcome: list[BaseException | None] = []

    def read() -> None:
        try:
            spec.read(source, cancellation=token)
            outcome.append(None)
        except BaseException as error:  # noqa: BLE001 - the test inspects it
            outcome.append(error)

    thread = threading.Thread(target=read)
    started = time.monotonic()
    thread.start()
    time.sleep(0.05)
    token.cancel()
    thread.join(timeout=60)
    assert not thread.is_alive()
    assert time.monotonic() - started < 60
    stop = outcome[0]
    assert isinstance(stop, iris.ResourceStop)
    assert stop.reason == "cancelled"


def test_a_token_is_shared_by_reference() -> None:
    token = iris.CancellationToken()
    spec = iris.Spec.parse(RECORDS)
    assert spec.read(INPUT, cancellation=token).n == 200
    token.cancel()
    with pytest.raises(iris.ResourceStop):
        spec.read(INPUT, cancellation=token)
    assert repr(token) == "<gecode_iris.CancellationToken: cancelled=True>"


def test_a_spec_nested_too_deeply_is_a_located_stop() -> None:
    blocks = "r: {\n" * 257 + "x: int\n" + "}\n" * 257
    with pytest.raises(iris.ResourceStop) as raised:
        iris.Spec.parse(blocks, origin="deep.iris")
    assert raised.value.reason == "nesting"
    assert str(raised.value).startswith("deep.iris:258:1:")
