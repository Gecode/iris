# QAPLIB

[qaplib.iris](qaplib.iris) is the reader of the
[QAPLIB](../../spec/1.0/formats.md#qaplib) section of the Specification.
It reads the instance files (`.dat`) of QAPLIB, the library of quadratic
assignment problems. Data contains the size `n` and the n×n matrices `a`
and `b`, as the file gives them. Both matrices are `wrapped`: each row
starts on a fresh nonblank line and may continue on the following lines,
and it ends with the last line it uses.

QAPLIB is described in R.E. Burkard, S.E. Karisch and F. Rendl, "QAPLIB –
A quadratic assignment problem library", *Journal of Global Optimization*
10 (1997) 391–403, and is published on the
[QAPLIB home page](https://coral.ise.lehigh.edu/data-sets/qaplib/) at
Lehigh University. Its
[problem instances page](https://coral.ise.lehigh.edu/data-sets/qaplib/qaplib-problem-instances-and-solutions/)
gives the format of the problem data as `n`, then `A`, then `B`, "where
*n* is the size of the instance, and *A* and *B* are either flow or
distance matrix". It does not say which matrix is which, nor anything
about white space or line breaks, so the reader names the matrices
`a` and `b`. The QAPLIB mirrors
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
number; the reader still accepts any integer, since the page states no
range. Ten files, such as bur26a and tai64c, have non-zero diagonal
entries.

The page states no licence or terms of use for the instances, so none was
copied: every case is written by hand in the layouts above. The reader was
written for this repository; it does not come from Gecode.

The page also publishes solution files (`.sln`): `n` and the objective
value on one line, then a permutation, numbered from 1 in the file that
was checked, nug12.sln. The reader does not read them. A solution
file is a second kind of file with its own layout, and the format library
holds one reader per format that reads its instances; a solution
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
  of A lacks a value, so it takes `7` from the next line. The first
  detectable error is the extra `2` on that line, which fails with
  `E-INPUT-LINE-EXTRA` as `a[1]`.
- [size-too-small](cases/size-too-small/) gives `n` as 2 for 3×3
  matrices. The first row of `a` ends after two numbers, so the third
  number of its line, the `7` on line 3, fails with `E-INPUT-LINE-EXTRA`.

These are hand-made samples under the repository's MIT license, and their
expectations follow from the Specification, as the
[library README](../README.md) describes.

## From Iris 0.1

The Iris 0.1 reader read the numbers of each matrix across line ends, so a
short row or a small size went unnoticed until the input ran out or had
numbers left. In Iris 1.0 a wrapped row starts on its own line and ends
with it, so the error is reported on the line where the row goes wrong
([physical lines](../../spec/1.0/appendix-a-from-0.1.md#physical-lines-are-explicit-boundaries)).
The 0.1 reader and its cases are at the saved revision, as the
[library README](../README.md#the-iris-01-library) describes.
