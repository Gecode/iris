# QAPLIB

[qaplib.iris](qaplib.iris) reads the instance files (`.dat`) of QAPLIB, the
library of quadratic assignment problems. Data contains the size `n` and
the n×n matrices `a` and `b`, as the file gives them.

QAPLIB is described in R.E. Burkard, S.E. Karisch and F. Rendl, "QAPLIB –
A quadratic assignment problem library", *Journal of Global Optimization*
10 (1997) 391–403, and is published on the
[QAPLIB home page](https://coral.ise.lehigh.edu/data-sets/qaplib/) at
Lehigh University. Its
[problem instances page](https://coral.ise.lehigh.edu/data-sets/qaplib/qaplib-problem-instances-and-solutions/)
gives the format of the problem data as `n`, then `A`, then `B`, "where
*n* is the size of the instance, and *A* and *B* are either flow or
distance matrix". It does not say which matrix is which, nor anything
about white space or line breaks, so the reader spec names the matrices
`a` and `b` and reads their numbers across line ends. The QAPLIB mirrors
at Graz University of Technology and Polytechnique Montréal did not serve
it while this reader spec was written: one returned 404, and the other's
host name did not resolve.

The layout was checked against all 136 files of `qapdata.tar.gz` from
that page. Each file starts with `n` alone on its line, followed by
`2 n²` integers, with no tabs or carriage returns. In 97 files every
matrix row is one line. In the other 39 each row starts on a new line and
spans several: kra30a and the lipa files write ten numbers per line, the
sko files twenty, ste36a ten, ten, ten and six, and els19, bur26c, nug30
and scr20 wrap only one of the two matrices. Blank lines fall only after
`n` and between the matrices, never inside one: 92 files have both, 16
only the first, 12 only the second and 16 none. No file has a negative
number; the reader spec still accepts any integer, since the page states
no range. Ten files, such as bur26a and tai64c, have non-zero diagonal
entries.

The page states no licence or terms of use for the instances, so none was
copied: every case is written by hand in the layouts above. The reader
spec was written for this repository; it does not come from Gecode.

The page also publishes solution files (`.sln`): `n` and the objective
value on one line, then a permutation, numbered from 1 in the file that
was checked, nug12.sln. The reader spec does not read them. A solution
file is a second kind of file with its own layout, and the format library
holds one reader spec per format that reads its instances; a solution
reader would be a separate spec of three statements and a `distinct`
check, and would add no evidence that the instance files do not.

- [one-row-per-line](cases/one-row-per-line/) has four facilities, one
  matrix row per line, and blank lines after `n` and between the matrices,
  as most files do.
- [wrapped-rows](cases/wrapped-rows/) has five facilities. A's rows span
  two lines of three and two numbers, B's two lines of four and one; `n`
  is indented, as in kra30a, a blank line separates the matrices, and two
  blank lines end the file.
- [short-row](cases/short-row/) has three facilities, and the second row
  of A lacks a value. The reference reports `E-EXPECTED-VALUE` at the end
  of the input, while reading `b`.
- [size-too-small](cases/size-too-small/) gives `n` as 2 for 3×3
  matrices. `a` and `b` take the first eight numbers, and the reference
  reports `E-TRAILING-INPUT` at the ninth, the last number of A's third
  row.

These are hand-made samples under the repository's MIT license. Their
expected results come from the Rust implementation and agree with the pinned
Gecode reference, as the [library README](../README.md) describes.

## What Iris 0.1 makes awkward

Iris 0.1 reads the format as it is: a declaration reads tokens across
line ends and blank lines, so three statements read all 136 layouts.
QAPLIB is evidence that a free read must remain in 1.0: an array of
line-bound rows, or an [ADR 0015](../../docs/adr/0015-line-local-reads.md)
line block per row, would reject the 39 files whose rows wrap. The rest is
recorded in [Iris 1.0 ideas](../../docs/1.0-ideas.md):

- Every file starts each matrix row on a new line, but a free read cannot
  say so. A row that lacks a value shifts every later number, so `a`
  takes B's first number and the read fails only at the end of the input,
  while reading `b`. A size smaller than the matrices reads both from the
  wrong numbers and fails with `E-TRAILING-INPUT`, which names neither the
  size nor a row. A read whose rows each start on a new line and may span
  lines would reject both at the row where they go wrong
  ([lines in the reading model](../../docs/1.0-ideas.md#make-lines-part-of-the-reading-model)).

With that proposal, the reader spec could read like this sketch, which is
not Iris 0.1:

```text
n: 1..
a[n][n]: int rows from line start
b[n][n]: int rows from line start
```

A row that ends early then fails at the next row's first number, which
starts a line, and a row that ends in the middle of a line fails there.
