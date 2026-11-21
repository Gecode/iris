# DIMACS graph coloring

[dimacs-col.iris](dimacs-col.iris) reads the graph files (`.col`) used for
graph coloring benchmarks. Data contains the word `format` and the counts
`nodes` and `edges` from the problem line, the endpoints `u` and `v` of
each edge line, and the `node` and `weight` of each node line.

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
a different encoding and were not read. The reader spec reads 216 of the
271 text files; it rejects 55:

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
`s` line, not a problem line word, so the reader spec accepts `edge` and
`edges` only.

Real files break two rules of the description, and the reader spec accepts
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
was copied: every case is written by hand. The reader spec was written for
this repository; it does not come from Gecode.

## What the reader spec reads

`comment "c"` skips comment lines wherever they are, as in
[dimacs-cnf](../dimacs-cnf/). The problem line's word must be `edge` or
`edges`, and `nodes` and `edges` may be 0. Then exactly `edges` edge lines
follow, each with two endpoints in 1..`nodes`; a missing or extra edge line
is rejected at the line where the count goes wrong. Self-loops and
repeated edges are kept as read, since real files contain them; a host
that needs a simple graph removes them. Node lines may follow the edges,
each with a node in 1..`nodes` and a weight of at least 1, and no node may
have two. The reader spec does not read edge lines with a third number,
`f` lines, or `d`, `v` and `x` lines, and expects node lines only after
the edges, as every checked file has them.

- [five-cycle](cases/five-cycle/) has a five-cycle with a chord, comments
  before the problem line, and a comment among the edge lines.
- [both-directions-weights](cases/both-directions-weights/) has `p
  edges`, a comment after the problem line, every edge listed in both
  directions and counted twice, and node lines for nodes 1, 2 and 4.
- [node-out-of-range](cases/node-out-of-range/) has four nodes and an edge
  to node 5. The reference reports `E-EXPECTED-VALUE` at the 5, in the
  third edge line.
- [too-few-edges](cases/too-few-edges/) counts four edges and has three.
  The reference reports `E-LINE-MATCH` at the end of the input.
- [repeated-node-line](cases/repeated-node-line/) has two node lines for
  node 2. The reference reports `E-CHECK-FAILED` at the end of the input,
  with an empty record path.

These are hand-made samples under the repository's MIT license. Their
expected results come from the Rust implementation and agree with the pinned
Gecode reference, as the [library README](../README.md) describes.

## What Iris 0.1 makes awkward

Comment lines are a lexical setting, so they may come anywhere; other kinds
of line have a fixed order. The rest is recorded in
[Iris 1.0 ideas](../../docs/1.0-ideas.md):

- The description puts edge and node lines in no order, but 0.1 cannot
  read lines of several kinds in any order into arrays of their own. A
  repeat of a `sections` statement with one `optional last` arm per kind
  fails with `E-REPEAT-MISSING`, since an edge line defines no `node` and
  a node line no `u`. The reader spec therefore reads all edge lines and
  then all node lines
  ([sections arms](../../docs/1.0-ideas.md#give-sections-arms-multiplicities-defaults-and-alternatives)).
- `check distinct(node)` would pass every file: in a check, `node` lifts
  to one record, and one value is always distinct. Outside a check a name
  is its whole column, so the reader spec tests `distinct(node)` in an
  `if` and fails with `check 0`. The error is reported at the end of the
  input, without the second node line or a record path
  ([check quantifiers](../../docs/1.0-ideas.md#make-check-quantifiers-explicit-and-rules-reusable)).
- A node line sets the weight of the node it names, and a node without one
  has weight 1, but 0.1 stores node lines in the order read. A host builds
  the weight of every node from `node` and `weight` itself
  ([keyed rows](../../docs/1.0-ideas.md#place-keyed-rows-by-their-key)).
- The problem line's word is a word capture and a check, so `p edgy`
  fails with `E-CHECK-FAILED` at the end of the line, and the data holds
  the word
  ([enumerations](../../docs/1.0-ideas.md#add-enumerations-and-bounded-numeric-types)).

With those proposals, the reader spec could read like this sketch, which is
not Iris 0.1:

```text
comment "c"
line "p {format: edge | edges} {nodes:0..} {edges:0..}"
lines until eof {
  "e {u:1..nodes} {v:1..nodes}" exactly edges as edge_lines
  "n {node:1..nodes} {weight:1..}" any as node_lines keyed by node
}
weight[nodes] = node_lines.weight default 1
```

Edge and node lines could then come in any order, and a second node line
for a node would fail at that line as a repeated key.
