# Bin packing (OR-Library)

[binpack.iris](binpack.iris) is the reader of the
[bin packing](../../spec/1.0/formats.md#bin-packing) section of the
Specification. It reads the one-dimensional bin packing files of J. E.
Beasley's OR-Library, binpack1 to binpack8. A file starts with the number of
problems and then holds exactly that many problems, one after another. Each
problem is an instance keyed by its identifier, so a caller selects a
problem by its index or by its identifier, and the catalog lists the
identifiers.

Data for a problem contains `problems`, the count at the head of the file,
and `name`, `capacity`, `n`, `best_bins` and `sizes`. `name` is the
problem's identifier, such as `u120_00`; `best_bins` is the number of bins
in the best known solution; `sizes` holds one size per item. `capacity` and
the sizes are exact decimals with one place, so the uniform files, which
write integers, and the triplet files, which write one decimal, give values
in the same unit, tenths; the schema records `places = 1`.

The format is described on OR-Library's
[bin packing page](https://people.brunel.ac.uk/~mastjjb/jeb/orlib/binpackinfo.html):
the number of test problems P, then for each problem its identifier, a line
with the bin capacity, the number of items n and the number of bins in the
current best known solution, then the size of each item. The files contain
the instances of E. Falkenauer, "A Hybrid Grouping Genetic Algorithm for
Bin Packing" (working paper, CRIF, Brussels, 1994), contributed by
Falkenauer. OR-Library is described in J. E. Beasley, "OR-Library:
distributing test problems by electronic mail", *Journal of the
Operational Research Society* 41(11) (1990) 1069–1072.

The page describes two classes. binpack1 to binpack4 hold "uniform"
problems, with identifiers beginning with `u`: item sizes uniformly
distributed in (20,100) and bins of size 150. binpack5 to binpack8 hold
"triplets", with identifiers beginning with `t`: items from (25,50) and
bins of size 100, constructed so that the optimal solution has exactly
three items per bin. All eight files were downloaded from OR-Library's
[files directory](https://people.brunel.ac.uk/~mastjjb/jeb/orlib/files/)
while this reader spec was written, and agree with the description and with
each other on this:

- The first line holds P, which is 20 in every file.
- The identifier line has a space before the identifier and one or two
  after it, such as ` u120_00 `.
- The header line has the three numbers separated by single spaces. In
  binpack1 four of the 20 header lines start with a space; in binpack2,
  binpack3 and the triplet files all of them do, and in binpack4 none does.
- Each item size is on a line of its own, without surrounding spaces. In
  the uniform files the capacity and the sizes are integers, such as
  `150` and `42`; in the triplet files they have exactly one decimal, such
  as `100.0` and `36.6`, and 16,486 of the 18,600 sizes have a nonzero
  decimal.
- binpack1 and binpack2 end without a line feed after the last size; the
  others end with one. No file has a carriage return, a tab, a blank line
  or a comment.

The Iris 0.1 reader of the saved revision read all 160 problems of the
eight files, and the Rust implementation and the pinned Gecode reference
returned the same catalog for each file and the same data for its first and
last problem. In every uniform problem the sizes sum to at most `best_bins`
times the capacity, and in every triplet problem they sum to exactly that,
counted in decimal.

OR-Library's [legal page](https://people.brunel.ac.uk/~mastjjb/jeb/orlib/legal.html)
says that all of its material is freely available and that the MIT licence
applies, with the notice "Copyright (c) (2010) (J E Beasley}". That would
allow copying the files with the notice. The bin packing files were
contributed by Falkenauer, though, and the page does not say whether
Beasley's notice covers contributed data, and a real problem has at least
60 items. So no problem was copied: every case is written by hand in the
layout above, mirroring the spacing of the real files. The reader spec was
written for this repository; it does not come from Gecode.

The reader checks that the problem count is positive, that there is at
least one item, that `best_bins` is at most the number of items, that every
size is positive and fits in a bin, and that the sizes fit in `best_bins`
bins. The sum is exact, so it holds in the triplet files too. Each size is
on a line of its own, so a missing size line makes the next identifier
fail as a size, and an extra one fails as the next identifier's line.

- [uniform-by-name](cases/uniform-by-name/) has two uniform problems with
  eight items. Its selector picks the second by its identifier, `u8_01`.
- [triplets](cases/triplets/) has one triplet problem with six items
  written with one decimal, read without a selector: capacity 1000 and
  sizes totalling 2000, in tenths. Like binpack1, the file has no line feed
  after the last size.
- [catalog](cases/catalog/) catalogs three uniform problems whose header
  lines have no leading space, as in binpack4. The second has an item of
  size 160, so the catalog lists the three identifiers and rejects the
  second with `E-CHECK-FAILED` at `sizes[1]`.
- [oversized-item](cases/oversized-item/) selects that second problem by
  its identifier and fails the same check at the size's line.
- [missing-item](cases/missing-item/) has a first problem that promises
  four items and gives three, so the next identifier, `u4_01`, fails as
  `sizes[3]` with `E-INPUT-TOKEN`.

These are hand-made samples under the repository's MIT license, and their
expectations follow from the Specification, as the
[library README](../README.md) describes.

## From Iris 0.1

The Iris 0.1 reader read `num` values, so a host got integers from a
uniform file and floats from a triplet file, and could not state the
capacity check, which fails in binary floating point. It read instances
until the end of the input and could not check the problem count. In
Iris 1.0 sizes are exact decimals with a range, the count bounds the
instances, and the identifier is a declared key
([exact numbers](../../spec/1.0/appendix-a-from-0.1.md#exact-numbers-and-checked-arithmetic),
[complete files](../../spec/1.0/appendix-a-from-0.1.md#parameters-libraries-and-complete-files)).
The 0.1 reader and its cases are at the saved revision, as the
[library README](../README.md#the-iris-01-library) describes.
