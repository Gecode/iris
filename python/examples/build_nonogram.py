from __future__ import annotations

from collections.abc import Callable
from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib


class Nonogram(NamedTuple):
    """A nonogram reader for the sections of the webpbn export: the size,
    under either of two names, then a line of clues per row and per column.
    Other sections, such as a title, are skipped."""

    spec: iris.Spec
    width: ib.IntField[int]
    height: ib.IntField[int]
    rows: ib.IntField[list[list[int]]]
    cols: ib.IntField[list[list[int]]]


def read_size(reader: ib.Read0[ib.Required]) -> ib.IntField[int]:
    return reader.read(ib.int_range(1))


def well_formed(clues: ib.IntExpr) -> ib.BoolExpr:
    """A lone 0 for an empty line, or positive clues."""
    return (ib.size(clues) == 1) | (ib.size(clues) > 1) & (ib.min(clues) > 0)


def fits_in(length: ib.IntExpr) -> Callable[[ib.IntExpr], ib.BoolExpr]:
    """Whether the blocks of a line's clues, with their gaps, fit in ``length`` cells."""

    def fits(clues: ib.IntExpr) -> ib.BoolExpr:
        return ib.sum(clues) + ib.size(clues) - 1 <= length

    return fits


def nonogram() -> Nonogram:
    b = ib.SpecBuilder("nonogram")
    b.separators(",")
    size = b.define_type("Size", read_size)
    with b.sections(ib.eof(), skip_other=True) as arms:
        width = arms.arm("width", "width", "columns").read(size)
        height = arms.arm("height", "height", "rows").read(size)
        clue = ib.int_range(0)
        rows = arms.arm("rows", "rows").after().each(height).line().open().read(clue)
        cols = arms.arm("cols", "columns").after().each(width).line().open().read(clue)
    b.check(height <= ib.div(1000000, width), "board too large")
    b.check(ib.over(rows).all(well_formed), "bad row clues")
    b.check(ib.over(cols).all(well_formed), "bad column clues")
    b.check(ib.over(rows).all(fits_in(width)), "row does not fit")
    b.check(ib.over(cols).all(fits_in(height)), "column does not fit")
    return Nonogram(b.build(), width, height, rows, cols)


def main() -> None:
    puzzle = nonogram()
    for case in ["five-by-five", "columns-alias"]:
        data = puzzle.spec.read(f"formats/nonogram/cases/{case}/input.txt")
        print(f"{case}: {data[puzzle.width]}x{data[puzzle.height]} board")
        print(f"  rows: {data[puzzle.rows]}")
        print(f"  columns: {data[puzzle.cols]}")


if __name__ == "__main__":
    main()
