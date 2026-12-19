# Sudoku

[sudoku.iris](sudoku.iris) is the reader of the
[Sudoku](../../spec/1.0/formats.md#sudoku) section of the Specification.
It reads a `# size=N box=WxH` header followed by an N×N grid, one row per
line. The alphabet `.123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0` maps its
characters to 0–36 in order, so `.` is 0 for a blank cell and the final `0`
is 36. Data contains `n`, `width`, `height` and `cells`. Checks require the
box area to equal N, every row to have N cells and every given value to be
at most N; solving the puzzle and checking its uniqueness belong to the
host.

The format source is the
[scaled sudoku corpus README](https://github.com/zayenz/scaled-sudoku-instances#puzzle-example).
The reader started as the reader spec of
[Gecode's sudoku-instances.hh](https://github.com/Gecode/gecode/blob/599f977b7855dba2a1a5f67db1892722372067d3/examples/sudoku-instances.hh#L1890).

- [four-by-four](cases/four-by-four/) uses a 4×4 grid with 2×2 boxes
  and blank cells; its first row is `[1,0,0,4]`.
- [bad-box-size](cases/bad-box-size/) changes the box dimensions to
  3×2. It fails with `E-CHECK-FAILED` at the size `n` in the header.

A file may hold several puzzles; these samples each contain one. These are
hand-made samples under the repository's MIT license, and their
expectations follow from the Specification. See the
[library README](../README.md) for case layout and Gecode notices.

## From Iris 0.1

The Iris 0.1 reader named the box sides `box_width` and `box_height` and
bounded the size only from below. In Iris 1.0 each row is one line, so a
short row cannot take a digit from its neighbour, and the size is at most
36, the length of the alphabet
([physical lines](../../spec/1.0/appendix-a-from-0.1.md#physical-lines-are-explicit-boundaries)).
The 0.1 reader and its cases are at the saved revision, as the
[library README](../README.md#the-iris-01-library) describes.
