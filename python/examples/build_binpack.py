from __future__ import annotations

from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class Binpack(NamedTuple):
    """An OR-Library bin packing reader. A file holds several problems, and each
    is an instance named by its identifier, such as ``u120_00``."""

    spec: iris.Spec
    name: ib.StrField[str]
    capacity: ib.NumField[int | float]
    n_items: ib.IntField[int]
    best_bins: ib.IntField[int]
    size: ib.NumField[list[int | float]]


def binpack() -> Binpack:
    b = ib.SpecBuilder("binpack")
    problems = b.capture("problems", ib.at_least(1))
    b.line((problems,))
    with b.instances() as i:
        name = i.capture("name")
        i.line((name,))
        # The triplet files write the capacity and the sizes with one decimal,
        # so both are num: int in the uniform files and float in the triplet
        # files.
        capacity = i.capture("capacity", ib.num)
        n_items = i.capture("n_items", ib.at_least(1))
        best_bins = i.capture("best_bins", ib.int_range(1, n_items))
        i.line((capacity, " ", n_items, " ", best_bins))
        with i.repeat(n_items) as item:
            size = item.capture("size", ib.num)
            item.line((size,))
            item.check(
                (size > 0) & (size <= capacity),
                "an item must be larger than 0 and fit in a bin",
            )
    return Binpack(b.build(), name, capacity, n_items, best_bins, size)


def main() -> None:
    problem = binpack()
    reads = [
        ("uniform-by-name", {"instance": "u8_01"}),
        ("triplets", {}),
    ]
    for case, params in reads:
        data = problem.spec.read(f"formats/binpack/cases/{case}/input.txt", params=params)
        print(f"{data[problem.name]}: {data[problem.n_items]} items")
        print(f"  capacity {data[problem.capacity]}, at best {data[problem.best_bins]} bins")
        print(f"  sizes {data[problem.size]}")


if __name__ == "__main__":
    main()
