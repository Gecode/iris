# CVRPLIB

[cvrplib.iris](cvrplib.iris) reads instance files (`.vrp`) of the
capacitated vehicle routing problem (CVRP) in CVRPLIB. It reads the
TSPLIB-style keyword header, node coordinates for `EUC_2D` or an edge weight
matrix for `EXPLICIT`, one demand per node and the depot list. Data contains
the header values, the float arrays `x` and `y` or the matrix `weight`,
`demand`, and `depot`, the node numbers of the depots.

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

The header lines may come in any order, but `DIMENSION` must precede the
sections and `EDGE_WEIGHT_FORMAT` the weight section, as TSPLIB 95 requires
of every keyword (§1.1). Pattern blanks also match no space, so the
distributed spelling `EDGE_WEIGHT_FORMAT: LOWER_ROW` matches. `TYPE` must
be `CVRP`. `EDGE_WEIGHT_TYPE` must be `EUC_2D`, with a
`NODE_COORD_SECTION`, or `EXPLICIT`, with an `EDGE_WEIGHT_SECTION` in one
of TSPLIB's matrix layouts, `FULL_MATRIX` when no format is given. The
other distance functions of TSPLIB 95 and the `DISPLAY_DATA_SECTION` are
not read. The coordinate and demand rows must be numbered from 1 in order;
the distributed files are. The checks reject a demand above `CAPACITY`, an
empty or repeated depot list, and a depot with a demand. CVRPLIB states the
number of trucks only inside `COMMENT`, as `No of trucks: 5`, so the reader
keeps the comment as a string and leaves that number to the host.

- [six-nodes](cases/six-nodes/) has a depot and five customers with
  `EUC_2D` coordinates, one of them `40.5`.
- [explicit-four](cases/explicit-four/) has four nodes and a
  `LOWER_ROW` weight matrix, which the data holds as the full symmetric
  matrix.
- [over-capacity](cases/over-capacity/) gives node 5 a demand of 12 with
  capacity 10. The reference reports `E-CHECK-FAILED` at that row, with
  record path `[4]`.
- [unterminated-depots](cases/unterminated-depots/) leaves out the `-1`
  after the depot. The depot list reads on, and the reference reports
  `E-EXPECTED-VALUE` at `EOF`.
- [depot-demand](cases/depot-demand/) gives the depot a demand of 2. The
  reference reports `E-CHECK-FAILED` for element 1 of `depot`, at the end of
  the file rather than at the demand row.

These are hand-made samples under the repository's MIT license. Their
expected results come from the Rust implementation and agree with the pinned
Gecode reference, as the [library README](../README.md) describes.

## What Iris 0.1 makes awkward

The header reads well as a `sections` statement, as in the
[tsplib reader spec](../tsplib/tsplib.iris), and `list depot: 1..n until
-1` reads the depot list exactly. The rest is recorded in
[Iris 1.0 ideas](../../docs/1.0-ideas.md):

- `EDGE_WEIGHT_TYPE` decides which section the file must have, but both
  sections are optional arms, and checks after the `sections` statement
  require the right one. A missing section, or an unknown weight type, is
  reported at the end of the file as a failed check
  ([sections chosen by a header value](../../docs/1.0-ideas.md#let-a-header-value-choose-the-sections-a-file-needs)).
- The depot check finds a demand through the depot's node number,
  `demands[d - 1].demand`, and its failure points at the end of the file and
  names the element of `depot`, not the demand row
  ([records reached through an index](../../docs/1.0-ideas.md#locate-a-check-failure-at-the-record-an-index-selects)).
- Each coordinate and demand row starts with its node number, but `index 1`
  only checks that the rows come in order; a reader spec cannot place a row
  by its number
  ([keyed rows](../../docs/1.0-ideas.md#place-keyed-rows-by-their-key)).
- A demand row is not confined to its line, so a missing demand shifts the
  rest of the section and fails on a later row
  ([lines in the reading model](../../docs/1.0-ideas.md#make-lines-part-of-the-reading-model)).
- `DIMENSION` must come before the sections that use it, and a file that
  puts it later fails with `'n' is not defined yet`, a fault of the reader
  spec, though the order is the file's
  ([sections arms](../../docs/1.0-ideas.md#give-sections-arms-multiplicities-defaults-and-alternatives)).

With those proposals, the data part could read like this sketch, which is
not Iris 0.1:

```text
enum weight_type { EXPLICIT, EUC_2D }
sections until "EOF" {
  "DIMENSION : {n:2..46340}"
  "CAPACITY : {capacity:1..}"
  "EDGE_WEIGHT_TYPE : {edge_weight_type:weight_type}"
  "EDGE_WEIGHT_FORMAT : {edge_weight_format:word}" default "FULL_MATRIX"
  "NODE_COORD_SECTION" required when edge_weight_type == EUC_2D {
    coords: array n of line keyed 1..n { x: float  y: float }
  }
  "EDGE_WEIGHT_SECTION" required when edge_weight_type == EXPLICIT {
    weight: matrix n by n layout edge_weight_format
  }
  "DEMAND_SECTION" {
    demand: array n of line keyed 1..n { 0..capacity }
  }
  "DEPOT_SECTION" {
    depot: list 1..n until -1
  }
}
check all d in depot: demand[d] == 0 "a depot must have demand 0"
```

A missing section is then a structural error where the file ends, each row
is placed and checked on its own line, and a depot's demand is found and
reported by its node number.
