# Nonogram

[nonogram.iris](nonogram.iris) is the reader of the
[Nonogram](../../spec/1.0/formats.md#nonogram) section of the
Specification. It reads the `.non` subset exported by webpbn: the
dimensions, given as `width` and `height` or as their aliases `columns N`
and `rows N`, and the `rows` and `columns` sections, with comma-separated
clues on one line per row or column. A bare `rows` or `columns` line starts
its section. Data contains `width`, `height` and the ragged `rows` and
`cols` arrays. A single `0` denotes an empty row or column and remains
`[0]` in the data. Other keyword lines are skipped.

The format source is Steven Simpson's
[puzzle-file format](https://stevocity.me.uk/nonogram/fmt2), also available
through [webpbn's export tool](https://webpbn.com/export.cgi). The reader
started as the reader spec of
[Gecode's nonogram.cpp](https://github.com/Gecode/gecode/blob/599f977b7855dba2a1a5f67db1892722372067d3/examples/nonogram.cpp#L61).

- [five-by-five](cases/five-by-five/) describes a 5×5 X.
- [columns-alias](cases/columns-alias/) gives the width as `columns 5`
  and reads the same X.
- [row-too-wide](cases/row-too-wide/) gives its first row a clue of 6.
  It fails with `E-CHECK-FAILED` at `rows[0]`, the row on line 5.
- [width-and-columns](cases/width-and-columns/) gives both `width 5` and
  `columns 5`. The second is the same section again and fails with
  `E-STRUCTURE-REPEATED` at `columns`.

These are hand-made samples under the repository's MIT license, and their
expectations follow from the Specification. See the
[library README](../README.md) for case layout and Gecode notices.

## From Iris 0.1

The Iris 0.1 reader required explicit `width` and `height` lines rather
than the format's aliases, and its clue checks could apply `min` to an
empty clue line. In Iris 1.0 a section arm accepts both spellings, and an
empty clue line is a rejected row
([sections, keys and matrices](../../spec/1.0/appendix-a-from-0.1.md#sections-keys-and-matrices)).
The 0.1 reader and its cases are at the saved revision, as the
[library README](../README.md#the-iris-01-library) describes.
