from __future__ import annotations

from decimal import Decimal
from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class Binpack(NamedTuple):
    """An OR-Library bin packing reader. A file counts its problems, and each
    is an instance named by its identifier, such as ``u120_00``. Capacities
    and sizes are exact decimals, read as ints in tenths."""

    spec: iris.Spec
    name: ib.StrField[str]
    capacity: ib.IntField[int]
    n: ib.IntField[int]
    best_bins: ib.IntField[int]
    sizes: ib.IntField[list[int]]


def read_count(reader: ib.Read0[ib.Required]) -> ib.IntField[int]:
    return reader.read(ib.int_range(1))


def read_tenths(reader: ib.Read0[ib.Required]) -> ib.IntField[int]:
    return reader.read(ib.decimal(1).gt(0))


def binpack() -> Binpack:
    b = ib.SpecBuilder("binpack")
    count = b.define_type("Count", read_count)
    tenths = b.define_type("Tenths", read_tenths)
    problems = b.field("problems").line().read(count)
    with b.instances() as problem:
        problem.count(problems)
        name = problem.field("name").line().read(ib.word)
        capacity = problem.capture("capacity", tenths)
        n = problem.capture("n", count)
        best_bins = problem.capture("best_bins", count)
        problem.line((capacity, " ", n, " ", best_bins))
        problem.check(best_bins <= n, "more bins than items")
        sizes = problem.field("sizes").each(n).line().read(tenths)
        problem.check(ib.over(sizes).all(lambda size: size <= capacity), "item does not fit")
        problem.check(ib.sum(sizes) <= best_bins * capacity, "too much for the stated bins")
        problem.key(name)
    return Binpack(b.build(), name, capacity, n, best_bins, sizes)


def in_tenths(units: int) -> Decimal:
    """The exact decimal that ``units`` tenths stand for."""
    return Decimal(units).scaleb(-1)


def main() -> None:
    problem = binpack()
    by_name = problem.spec.read("formats/binpack/cases/uniform-by-name/input.txt", key="u8_01")
    only = problem.spec.read("formats/binpack/cases/triplets/input.txt")
    for data in [by_name, only]:
        print(f"{data[problem.name]}: {data[problem.n]} items")
        capacity = in_tenths(data[problem.capacity])
        print(f"  capacity {capacity}, at best {data[problem.best_bins]} bins")
        print(f"  sizes {', '.join(str(in_tenths(size)) for size in data[problem.sizes])}")

    print("catalog:")
    for entry in problem.spec.catalog("formats/binpack/cases/catalog/input.txt"):
        rejection = entry.rejection
        verdict = "ok" if rejection is None else f"{rejection.code} {rejection.message}"
        print(f"  {entry.index} {entry.key}: {verdict}")


if __name__ == "__main__":
    main()
