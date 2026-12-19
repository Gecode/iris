# CVRPLIB

[cvrplib.iris](cvrplib.iris) is the reader of the
[CVRPLIB](../../spec/1.0/formats.md#cvrplib) section of the Specification.
It reads instance files (`.vrp`) of the capacitated vehicle routing problem
(CVRP) in CVRPLIB: the TSPLIB-style keyword header, node coordinates for
`EUC_2D` or an edge weight matrix for `EXPLICIT`, one demand per node and
the depot list. Data contains the header values `name`, `comments`, `n`,
`capacity`, `metric`, `packing` and `display_type`, the `nodes` records with
`id`, `x` and `y` or the full matrix `weights`, the `demands` records with
`id` and `amount`, and `depots`, the node numbers of the depots.

The keywords and sections are those of the CVRP in Gerhard Reinelt's
[TSPLIB 95 documentation](https://comopt.ifi.uni-heidelberg.de/software/TSPLIB95/tsp/tsp95.pdf):
`DIMENSION` counts the nodes and depots (§1.1.4), `CAPACITY` is the truck
capacity (§1.1.5), `DEPOT_SECTION` lists the depots and ends with `-1`
(§1.2.2), and `DEMAND_SECTION` has one `node demand` line per node, with
demand 0 for a depot (§1.2.3). The instances are on
[CVRPLIB](https://galgos.inf.puc-rio.br/cvrplib/), which has no description
of the file format. Its
[terms of use](https://galgos.inf.puc-rio.br/cvrplib/en/register/terms)
provide the instances "for research use" and say that redistribution "may
be subject to additional terms", so none was copied; the samples follow the
layout of the distributed files, such as A-n32-k5 (`EUC_2D`) and E-n13-k4
(`EXPLICIT` with `LOWER_ROW`). The reader spec was written for this
repository; it does not come from Gecode.

The header lines and sections may come in any order, but a section that
uses `DIMENSION` or `EDGE_WEIGHT_FORMAT` must follow it. `TYPE` must be
`CVRP`. `EDGE_WEIGHT_TYPE` must be `EUC_2D`, which requires a
`NODE_COORD_SECTION`, or `EXPLICIT`, which requires an
`EDGE_WEIGHT_SECTION` in one of the packings `FULL_MATRIX`, the default,
or `LOWER_ROW`; the [TSPLIB reader](../tsplib/) lists the other seven. The
other distance functions of TSPLIB 95 and the `DISPLAY_DATA_SECTION` are
not read. The coordinate and demand rows are keyed by their node number from
1, so they are placed by number in any order, and each is confined to its
line. The depot list ends with `-1`. The checks reject a demand above
`CAPACITY`, an empty or repeated depot list, and a depot with a demand.
CVRPLIB states the number of trucks only inside `COMMENT`, as
`No of trucks: 5`, so the reader keeps the comments as strings and leaves
that number to the host.

- [six-nodes](cases/six-nodes/) has a depot and five customers with
  `EUC_2D` coordinates, one of them `40.5`.
- [explicit-four](cases/explicit-four/) has four nodes and a `LOWER_ROW`
  weight matrix, which the data holds as the full symmetric matrix.
- [over-capacity](cases/over-capacity/) gives node 5 a demand of 12 with
  capacity 10. It fails with `E-CHECK-FAILED` at
  `demands[4].amount`, in that row.
- [unterminated-depots](cases/unterminated-depots/) leaves out the `-1`
  after the depot. The depot list reads on and fails with `E-INPUT-TOKEN`
  at `EOF`, as `depots[1]`.
- [depot-demand](cases/depot-demand/) gives the depot a demand of 2. It
  fails with `E-CHECK-FAILED` at `demands[0].amount`, the `2` on line 12,
  with the depot list's entry as context.

These are hand-made samples under the repository's MIT license, and their
expectations follow from the Specification, as the
[library README](../README.md) describes.

## From Iris 0.1

The Iris 0.1 reader could not let `EDGE_WEIGHT_TYPE` choose the required
section, placed rows only in order, let a demand row run past its line,
required `DIMENSION` before the sections that use it, and reported a
depot's demand at the end of the file. In Iris 1.0 a header value makes a
section required, keyed rows are placed by their number on their own line,
and a check through an index blames the row it selects
([sections, keys and matrices](../../spec/1.0/appendix-a-from-0.1.md#sections-keys-and-matrices),
[checks](../../spec/1.0/appendix-a-from-0.1.md#checks-use-ordinary-values-and-explicit-quantifiers)).
The 0.1 reader and its cases are at the saved revision, as the
[library README](../README.md#the-iris-01-library) describes.
