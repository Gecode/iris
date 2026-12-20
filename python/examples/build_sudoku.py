from __future__ import annotations

from typing import NamedTuple

import gecode_iris as iris
import gecode_iris.build as ib

# A cell's character; its position is the digit, so "." is 0, an empty cell.
DIGITS = ".123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0"


class Sudoku(NamedTuple):
    """A reader of Sudoku puzzles, any number to a file: a header line with
    the size and the box shape, then one line of cells per row."""

    spec: iris.Spec
    n: ib.IntField[int]
    width: ib.IntField[int]
    height: ib.IntField[int]
    cells: ib.IntField[list[list[int]]]


def read_size(reader: ib.Read0[ib.Required]) -> ib.IntField[int]:
    return reader.read(ib.int_range(1, 36))


def sudoku() -> Sudoku:
    b = ib.SpecBuilder("sudoku")
    size = b.define_type("Size", read_size)
    with b.instances() as puzzle:
        n = puzzle.capture("n", size)
        width = puzzle.capture("width", size)
        height = puzzle.capture("height", size)
        puzzle.line(("# size=", n, " box=", width, "x", height))
        puzzle.check(width * height == n, "wrong box area")
        digits = ib.chars_of(DIGITS).as_indices_from(0)
        cells = puzzle.field("cells").each(n).line().read(digits)
        rows = ib.over(cells).named("row")
        puzzle.check(rows.all(lambda row: ib.size(row) == n), "wrong row width")
        puzzle.check(
            rows.all(lambda row: ib.over(row).named("cell").all(lambda cell: cell <= n)),
            "digit too large",
        )
    return Sudoku(b.build(), n, width, height, cells)


def main() -> None:
    puzzle = sudoku()
    for data in puzzle.spec.read_all("formats/sudoku/cases/four-by-four/input.txt"):
        n = data[puzzle.n]
        print(f"{n}x{n} grid with {data[puzzle.width]}x{data[puzzle.height]} boxes")
        for row in data[puzzle.cells]:
            print("  " + " ".join(DIGITS[digit] for digit in row))


if __name__ == "__main__":
    main()
