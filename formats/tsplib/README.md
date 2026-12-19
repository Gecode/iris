# TSPLIB

[tsplib.iris](tsplib.iris) is the reader of the
[TSPLIB](../../spec/1.0/formats.md#tsplib) section of the Specification.
It reads explicit edge weights in the nine TSPLIB matrix layouts and
coordinates for `EUC_2D`, `CEIL_2D`, `ATT` and `GEO`. Data contains the
header values `name`, `comments`, `kind`, `n`, `metric`, `packing`,
`coord_type` and `display_type`, the `nodes` records with `id`, `x` and
`y` or the full matrix `weights`, and the optional `display` records.
`EDGE_WEIGHT_TYPE` chooses the required section: `EXPLICIT`, the default,
requires the weights, and the other types the coordinates. A matrix before
its dimension is an order error. The reader accepts only the header keys
and sections listed in it. This is a TSP reader, not the complete family
of TSPLIB problem formats.

The format source is Gerhard Reinelt's [TSPLIB 95 documentation](https://comopt.ifi.uni-heidelberg.de/software/TSPLIB95/tsp/tsp95.pdf),
particularly the specification and data parts. The reader started as the
reader spec of
[Gecode's tsp.cpp](https://github.com/Gecode/gecode/blob/599f977b7855dba2a1a5f67db1892722372067d3/examples/tsp.cpp#L246).

- [explicit-five](cases/explicit-five/) stores a symmetric 5×5
  `FULL_MATRIX` as `weights`.
- [euc-2d-five](cases/euc-2d-five/) stores five node records with float
  coordinates, including `1.5`; distance construction belongs to the
  Gecode example's host code.
- [missing-weights](cases/missing-weights/) declares `EXPLICIT` without
  an `EDGE_WEIGHT_SECTION`. It fails with `E-STRUCTURE-MISSING` at `EOF`,
  as `weights`.

These are hand-made samples under the repository's MIT license, and their
expectations follow from the Specification. See the
[library README](../README.md) for case layout and Gecode notices.

## From Iris 0.1

The Iris 0.1 reader made both sections optional and checked afterwards
that the weight type had its section, so a missing section was a failed
check. It also bounded the weights by Gecode's `int_max`. In Iris 1.0 a
header value makes a section required, and the reader states only the
format's bounds
([sections, keys and matrices](../../spec/1.0/appendix-a-from-0.1.md#sections-keys-and-matrices)).
The 0.1 reader and its cases are at the saved revision, as the
[library README](../README.md#the-iris-01-library) describes.
