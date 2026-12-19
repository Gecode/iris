"""The same calls give the same text, whatever else the process has done:
fresh names come from print order, never from a global counter."""

from concurrent.futures import ThreadPoolExecutor

import gecode_iris.build as ib


def program() -> str:
    b = ib.SpecBuilder()
    n = b.field("n").read(ib.int_)
    xs = b.field("xs").each(n).read(ib.int_)
    r, i = b.field("ys").each_as(n)
    r.read(ib.int_range(0, i))
    b.check(ib.over(xs).all(lambda a: ib.over(xs).sum(lambda c: a * c) >= 0), "non-negative")
    return b.source()


def test_the_same_program_prints_the_same_text() -> None:
    first = program()
    assert first == program()
    assert "all(x in xs: sum(x2 in xs: x * x2) >= 0)" in first
    assert "[n as i]" in first


def test_concurrent_builders_print_the_same_text() -> None:
    expected = program()
    with ThreadPoolExecutor(max_workers=2) as pool:
        texts = list(pool.map(lambda _: program(), range(400)))
    assert texts == [expected] * 400
