# Bin packing (OR-Library)

[binpack.iris](binpack.iris) reads the one-dimensional bin packing files of
J. E. Beasley's OR-Library, binpack1 to binpack8. A file starts with the
number of problems and then holds the problems one after another; the
reader spec reads one problem per pass of an `instances` block, so a
caller selects a problem by its ordinal or by its identifier, and the
catalog lists the identifiers.

Data for a problem contains `problems`, the count at the head of the file,
and `name`, `capacity`, `n_items`, `best_bins` and `size`. `name` is the
problem's identifier, such as `u120_00`; `best_bins` is the number of bins
in the best known solution; `size` holds one size per item. `capacity` and
`size` are `int` in the uniform files and `float` in the triplet files,
which write them with one decimal.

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

The reader spec reads all 160 problems of the eight files; the Rust
implementation and the pinned Gecode reference return the same catalog for
each file and the same data for its first and last problem. In every
uniform problem the sizes sum to at most `best_bins` times the capacity,
and in every triplet problem they sum to exactly that, counted in decimal.

OR-Library's [legal page](https://people.brunel.ac.uk/~mastjjb/jeb/orlib/legal.html)
says that all of its material is freely available and that the MIT licence
applies, with the notice "Copyright (c) (2010) (J E Beasley}". That would
allow copying the files with the notice. The bin packing files were
contributed by Falkenauer, though, and the page does not say whether
Beasley's notice covers contributed data, and a real problem has at least
60 items. So no problem was copied: every case is written by hand in the
layout above, mirroring the spacing of the real files. The reader spec was
written for this repository; it does not come from Gecode.

The identifier line is read as a word capture, the header line as three
captures, and each size as a line of its own. The reader spec checks that
the problem count is positive, that there is at least one item, that
`best_bins` is between 1 and the number of items, and that every size is
positive and fits in a bin. A missing size line makes the next
identifier line fail the size pattern. An extra one is read as the next
identifier, since any word is one, so the identifier line after it fails
the header pattern. Both report `E-LINE-MATCH`.

- [uniform-by-name](cases/uniform-by-name/) has two uniform problems with
  eight items. Its `params.json` selects the second by its identifier,
  `u8_01`.
- [triplets](cases/triplets/) has one triplet problem with six items
  written with one decimal, read without a selector. Like binpack1, the
  file has no line feed after the last size.
- [catalog](cases/catalog/) catalogs three uniform problems whose header
  lines have no leading space, as in binpack4. The second has an item of
  size 160, so the catalog lists the three identifiers and one failure
  summary.
- [oversized-item](cases/oversized-item/) selects that second problem by
  its identifier. The reference reports `E-CHECK-FAILED` at the size's line.
- [missing-item](cases/missing-item/) has a first problem that promises
  four items and gives three, so the next identifier line, ` u4_01 `, fails
  the size pattern with `E-LINE-MATCH`.

These are hand-made samples under the repository's MIT license. Their
expected results come from the Rust implementation and agree with the pinned
Gecode reference, as the [library README](../README.md) describes.

## What Iris 0.1 makes awkward

Unlike [Taillard](../taillard/), the identifier is a word that does not
look like an integer, so a selector such as `u120_00` selects by name.
The rest is recorded in [Iris 1.0 ideas](../../docs/1.0-ideas.md):

- `capacity` and `size` are `num`, the only use of `num` in the library,
  so a host gets integers from a uniform file and floats from a triplet
  file through the same reader spec. There is no range for `num` or
  `float`, so "positive and at most the capacity" is a check rather than
  the read's type
  ([enumerations and bounded numeric types](../../docs/1.0-ideas.md#add-enumerations-and-bounded-numeric-types)).
- The check that all items fit in the best known number of bins,
  `sum(size) <= best_bins * capacity`, holds in every file, but the reader
  spec cannot state it: in a triplet file `sum` and `*` reject floats, so
  the check would fail every triplet file with `E-FUNCTION-TYPE`. Float
  arithmetic would not be enough either: summed in binary64, the sizes of
  37 of the 80 triplet problems exceed `best_bins` times the capacity,
  though in decimal they equal it ([exact decimal reads](../../docs/1.0-ideas.md#read-decimal-fractions-exactly)).
- The file states its problem count, but an `instances` block reads
  instances until the end of the input, so the reader spec reads the count
  and cannot check it against the problems that follow
  ([instances as an array of records](../../docs/1.0-ideas.md#type-parameters-and-make-instances-an-array-of-records)).

With those proposals, the reader spec could read like this sketch, which is
not Iris 0.1:

```text
line "{problems: int 1..}"
instances count problems key name: array of {
  line "{name: word}"
  line "{capacity: decimal 0<..} {n_items: int 1..} {best_bins: int 1..n_items}"
  size[n_items]: decimal 0<..capacity per line
  check sum(size) <= best_bins * capacity "the items do not fit in the best known number of bins"
}
```

The count then bounds the instances, an identifier is a declared key, a
size reads as an exact decimal whose range is its type, and the sum is
exact in both classes.
