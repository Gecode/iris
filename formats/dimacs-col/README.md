# DIMACS graph colouring

[dimacs-col.iris](dimacs-col.iris) is the reader of the
[DIMACS graph colouring](../../spec/1.0/formats.md#dimacs-graph-colouring)
section of the Specification. It reads the graph files (`.col`) used for
graph colouring benchmarks. Data contains `nodes` and `n`, the node and edge
counts of the problem line, the `edges` records with endpoints `u` and `v`,
and `weights`, the weight of each node.

The format comes from the Second DIMACS Implementation Challenge
(1992–93), whose description is "Clique and Coloring Problems Graph
Format", last revised May 8, 1993, published as
[ccformat.ps](https://mat.tepper.cmu.edu/COLOR/general/ccformat.ps) on
Michael Trick's [Graph Coloring Instances](https://mat.tepper.cmu.edu/COLOR/instances.html)
page and as [ccformat.dvi](http://archive.dimacs.rutgers.edu/pub/challenge/graph/doc/ccformat.dvi)
in the DIMACS archive. It says:

- "Comment lines can appear anywhere in the file." Each starts with `c`.
- There is one problem line, `p FORMAT NODES EDGES`, and it "must appear
  before any node or arc descriptor lines". FORMAT "should contain the
  word "edge"".
- Each edge line is `e W V`, and "each edge (v,w) appears exactly once in
  the input file and is not repeated as (w,v)". Nodes are numbered from 1
  to n, and files are assumed to be consistent: "node identifier values
  are valid, nodes are defined uniquely, exactly m edges are defined".
- A node line `n ID VALUE` gives a node's weight for the weighted clique
  problem; a node without one has weight 1.
- Optional `d`, `v` and `x` lines describe how a graph was generated.

The [COLOR02/03/04](https://mat.tepper.cmu.edu/COLOR04/) series uses "a
modification of the DIMACS file format": the problem line is `p edges n m`,
an edge line may carry a third number, the minimum color distance for
bandwidth coloring, an `f` line restricts the colors of a node, and a
node line `n n1 c1` states "that c1 colors must be assigned to node n1" in
multicoloring. That page also notes that "some benchmark files include
both edges (i,j) and (j,i)".

## Real files

The layout was checked against the 58 `.col` files of the
[instances.tar](https://mat.tepper.cmu.edu/COLOR/instances/instances.tar)
of the Graph Coloring Instances page, `latin_square_10.col` from the same
page, and the 212 of the 222 `.col` files linked from the COLOR04 page that
it served (ten `qwh` files returned errors). The binary `.col.b` files are
a different encoding and were not read. The Iris 0.1 reader of the saved
revision read 216 of the 271 text files and rejected 55:

- 33 `GEOM` files, which are bandwidth instances with `p band` and a
  third number on every edge line;
- 20 `qwh` files, which end with `f` lines for precoloring;
- `myciel2.col` in the tar, which has no problem line or `e` prefixes and
  is not listed on the page;
- the COLOR04 copy of `DSJC500.9.col`, whose problem line says 224874
  edges for 112437 edge lines. The binary `DSJC500.9.col.b` holds 112437
  edges under the same problem line, and every other DSJ file in COLOR04
  states the number of edge lines, so the count is wrong in that file.

Every other file has as many edge lines as its problem line says. No file
has tabs, carriage returns or a blank line among its edges; 14 COLOR04
files have blank lines between their first comments. Comments start every
file except the four `mug` files, which start with the problem line and
have their only comment right after it, and the eight `wap` files, which
have none. The 18 `R…g` and `R…gb` files have a second block of comments
right after the problem line. No checked file has a comment among its
edge lines, but the description allows one. The problem line's word is
`edge` in 205 files, `edges` in 32 and `band` in 33; no checked file uses
`p col`. In the 1993 description `col` is the solution type of an output
`s` line, not a problem line word, so the reader accepts `edge` and
`edges` only.

Real files break two rules of the description, and the reader accepts
both:

- The 24 Stanford GraphBase files of the tar (`anna`, `david`, `homer`,
  `huck`, `jean`, `games120`, the `miles` and `queen` files) list every
  edge in both directions, and their problem lines count both: `anna.col`
  says 986 edges for the 493 edges that the page lists. The COLOR04 copies
  and their `g` and `gb` variants do the same.
- `homer.col` has two self-loops and one edge given twice in the same
  direction, and the COLOR04 files `abb313GPIA`, `ash331GPIA` and
  `will199GPIA` repeat 12034, 4 and 293 edges.

Node lines occur in the 33 `GEOM` files and in 40 COLOR04 files, the `g`
and `gb` multicoloring variants. In the 40, the node lines follow all edge
lines, give every node from 1 to n once and in order, and have weights from
1 to 20.

Neither page states a licence or terms of use for the instances, so none
was copied: every case is written by hand. The reader was written for this
repository; it does not come from Gecode.

## What the reader reads

`comment "c"` skips comment lines wherever they are, and blank lines are
ignored. The problem line's word must be `edge` or `edges`, and `nodes` and
`n` may be 0. Edge lines and node lines then follow in any order up to the
end of the input. Each edge line has two endpoints in 1..`nodes`, and edges
keep input order; a check requires exactly `n` of them. Self-loops and
repeated edges are kept as read, since real files contain them; a host that
needs a simple graph removes them. Each node line gives a node in
1..`nodes` a weight of at least 1, and node i has weight `weights[i - 1]`,
1 when it has no line. A second line for a node fails at its key. The
reader does not read edge lines with a third number, `f` lines, or `d`,
`v` and `x` lines.

- [five-cycle](cases/five-cycle/) has a five-cycle with a chord, comments
  before the problem line, and a comment among the edge lines: six edges
  and five unit weights.
- [both-directions-weights](cases/both-directions-weights/) has `p
  edges`, a comment after the problem line, every edge listed in both
  directions and counted twice, and node lines for nodes 1, 2 and 4: eight
  edges and the weights `[2,3,1,2]`.
- [node-out-of-range](cases/node-out-of-range/) has four nodes and an edge
  to node 5. It fails with `E-INPUT-BOUNDS` at the 5, as `edges[2].v`.
- [too-few-edges](cases/too-few-edges/) counts four edges and has three.
  It fails the size check with `E-CHECK-FAILED`, blaming the count `n` on
  the problem line.
- [repeated-node-line](cases/repeated-node-line/) has two node lines for
  node 2. It fails with `E-STRUCTURE-KEY` at the second 2.

These are hand-made samples under the repository's MIT license, and their
expectations follow from the Specification, as the
[library README](../README.md) describes.

## From Iris 0.1

The Iris 0.1 reader read all edge lines before all node lines, stored node
lines in input order for the host to place, reported a repeated node at the
end of the input and kept the problem line's word in the data. In Iris 1.0
edge and node lines interleave in a `sections` block, node weights are
keyed rows with a default, a repeated node fails at its key, and the word
is an enumeration that the data omits
([sections, keys and matrices](../../spec/1.0/appendix-a-from-0.1.md#sections-keys-and-matrices)).
The 0.1 reader and its cases are at the saved revision, as the
[library README](../README.md#the-iris-01-library) describes.
