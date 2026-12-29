# The format library

The Iris repository's `formats/` directory holds Iris 1.0 reader specs for
thirteen benchmark formats, each with test cases. Before writing a spec,
look here for a format with a similar shape and adapt its reader. Each
reader below is the library's file, byte for byte, followed by one sample
input and the data `iris read --json` prints for it (keys sorted). The
files are shown as written; `iris fmt` may lay out a copy differently,
so format your copy before `iris fmt --check`.

| Format | Shape | Constructs worth copying |
|---|---|---|
| [QAPLIB](#qaplib) | A size, two square matrices with wrapped rows | `matrix[n, n] int wrapped`: each row starts on a new line and may span lines |
| [DIMACS CNF](#dimacs-cnf) | Comment lines, a header line, zero-terminated clauses | `comment`, `stop`, a header pattern, `[n] [until 0]` with a range on the literals |
| [TSP with time windows](#tsp-with-time-windows) | A count, a square matrix, one record per line | `matrix[n, n]`, `type` for a shared range, `check ... at due` inside the record |
| [Job shop](#job-shop) | Free text, a counts line, one line of pairs per job; several instances | `instances key`, `sections until` a pattern with `skip other`, `distinct` per record |
| [DIMACS graph colouring](#dimacs-graph-colouring) | Comment lines, a header, labelled edge lines, optional weight lines | `ignore blank lines`, a `one of` capture, `sections until eof` with `many` and a sparse `keyed` arm with a default |
| [Sudoku](#sudoku) | A header pattern, a character grid; several instances | `line chars "..." as indices from 0`, `instances` without a count, nested `all` |
| [Bin packing](#bin-packing) | A problem count, then problems one after another | a shared count before `instances`, `key name`, `decimal places 1` for exact tenths |
| [Nonogram](#nonogram) | Keyword lines in any order, comma-separated clue rows | `separators ","`, label aliases `"width" \| "columns"`, `after` arms, checks per row |
| [WCNF](#wcnf) | Two layouts told apart by the first token; weights beyond 64 bits | a `choice` with `otherwise`, nested variants, `bigint` ranges and sums, a computed `hard` field, `sum(... where ...)`, `is` |
| [Taillard](#taillard) | Several instances, each chosen by its label line | a `line` pattern `choice`, `matrix ... strict`, `subtract 1` in a matrix, `key shop.seed` |
| [TSPLIB](#tsplib) | `KEY : VALUE` headers, data sections, `EOF` | `sections` with `optional`, `many`, defaults and `required when`, `layouts`, `keyed` |
| [CVRPLIB](#cvrplib) | TSPLIB-style headers, numbered rows per section, a list ended by -1 | `[until -1]` in an `after` arm, `keyed`, checks over the sections' fields |
| [PSPLIB](#psplib) | Labelled header lines in a fixed order, tables with numbered rows | patterns with padding, `line of`, `[jobs as i]` with a numbering check, `[0..<jobs]`, a named reader for label rows |

## QAPLIB

Quadratic assignment instances of QAPLIB: the size n, then the n x n
matrices A and B. Numbers are separated by any white space, so rows may
wrap and blank lines may come between the parts.

```iris format=qaplib
n: 1..
a: matrix[n, n] int wrapped
b: matrix[n, n] int wrapped
```

```input
   5
    0    2    4
    6    8
    2    0    2
    4    6
    4    2    0
    2    4
    6    4    2
    0    2
    8    6    4
    2    0

  0  5  1  0
  3
  5  0  2  7
  0
  1  2  0  4
  6
  0  7  4  0
  1
  3  0  6  1
  0


```

```data
{
  "a": [
    [0, 2, 4, 6, 8],
    [2, 0, 2, 4, 6],
    [4, 2, 0, 2, 4],
    [6, 4, 2, 0, 2],
    [8, 6, 4, 2, 0]
  ],
  "b": [
    [0, 5, 1, 0, 3],
    [5, 0, 2, 7, 0],
    [1, 2, 0, 4, 6],
    [0, 7, 4, 0, 1],
    [3, 0, 6, 1, 0]
  ],
  "n": 5
}
```

## DIMACS CNF

SAT instances: `c` comment lines, a `p cnf VARS CLAUSES` line, then
clauses of nonzero literals, each ended by 0 and free to cross lines. A
`%` line ends some files.

```iris format=dimacs-cnf
comment "c"
stop "%"
line "p cnf {vars:0..} {n:0..}"
clauses: [n] [until 0] -vars..vars
```

```input
p cnf 3 3
1 -3
2 0 0 3 0
```

```data
{"clauses": [[1, -3, 2], [], [3]], "n": 3, "vars": 3}
```

## TSP with time windows

TSP with time windows: the number of nodes, the distance matrix, then one
line per node with its ready time and due date. Node 0 is the depot.

```iris format=tsptw
comment "#"
n: 2..1000
dist: matrix[n, n] 0..
type Time = 0..
nodes: [n] line {
  ready: Time
  due: Time
  check ready <= due at due "window closes before it opens"
}
check nodes[0].ready == 0 "depot must open at zero"
```

```input
# Hand-made depot and two customers
3
0 2 4
3 0 2
4 3 0
0 20
2 8
5 12
```

```data
{
  "dist": [[0, 2, 4], [3, 0, 2], [4, 3, 0]],
  "n": 3,
  "nodes": [
    {"due": 20, "ready": 0},
    {"due": 8, "ready": 2},
    {"due": 12, "ready": 5}
  ]
}
```

## Job shop

Job shop instances in the JSPLIB and OR-Library layouts: free text, a line
with the numbers of jobs and machines, then one line per job of machine-
duration pairs. Several instances can share one file.

```iris format=jobshop
comment "#" "+++"
ignore blank lines
instances key name {
  sections until "{n_jobs:1..} {n_machines:1..}" skip other {
    optional name: "instance" word
  }
  jobs: [n_jobs] line {
    steps: [n_machines] {
      machine: 0..<n_machines
      duration: 0..
    }
    check distinct(steps.machine) "a job uses a machine twice"
  }
}
```

```input
# Hand-made JSPLIB style file
# Jobs and machines, then machine-duration pairs
3 3
0 3 2 2 1 4
1 2 0 1 2 3
2 4 1 3 0 2
```

```data
{
  "jobs": [
    {
      "steps": [
        {"duration": 3, "machine": 0},
        {"duration": 2, "machine": 2},
        {"duration": 4, "machine": 1}
      ]
    },
    {
      "steps": [
        {"duration": 2, "machine": 1},
        {"duration": 1, "machine": 0},
        {"duration": 3, "machine": 2}
      ]
    },
    {
      "steps": [
        {"duration": 4, "machine": 2},
        {"duration": 3, "machine": 1},
        {"duration": 2, "machine": 0}
      ]
    }
  ],
  "n_jobs": 3,
  "n_machines": 3
}
```

## DIMACS graph colouring

Graph colouring instances: `c` comment lines anywhere, `p edge NODES
EDGES`, one `e U V` line per edge, and optional `n NODE WEIGHT` lines for
multicolouring.

```iris format=dimacs-col
comment "c"
ignore blank lines
type Kind = one of "edge" | "edges"
line "p {_:Kind} {nodes:0..} {n:0..}"
type Node = 1..nodes
sections until eof {
  many edges: "e" {
    u: Node,
    v: Node
  }
  weights: "n" keyed 1..nodes of 1.. default 1
}
check size(edges) == n "wrong number of edges"
```

```input
p edges 4 8
c Each edge is listed in both directions, and the count includes both.
e 1 2
e 2 1
e 1 3
e 3 1
e 2 3
e 3 2
e 3 4
e 4 3
n 1 2
n 2 3
n 4 2
```

```data
{
  "edges": [
    {"u": 1, "v": 2},
    {"u": 2, "v": 1},
    {"u": 1, "v": 3},
    {"u": 3, "v": 1},
    {"u": 2, "v": 3},
    {"u": 3, "v": 2},
    {"u": 3, "v": 4},
    {"u": 4, "v": 3}
  ],
  "n": 8,
  "nodes": 4,
  "weights": [2, 3, 1, 2]
}
```

## Sudoku

Sudoku puzzles: a `# size=N box=WxH` header line, then N rows of
characters with `.` for an empty cell. A file can hold several puzzles.

```iris format=sudoku
type Size = 1..36
instances {
  line "# size={n:Size} box={width:Size}x{height:Size}"
  check width * height == n "wrong box area"
  cells: [n] line chars ".123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0" as indices from 0
  check all(row in cells: size(row) == n) "wrong row width"
  check all(row in cells: all(cell in row: cell <= n)) "digit too large"
}
```

```input
# size=4 box=2x2
1..4
.41.
.14.
4..1
```

```data
{
  "cells": [[1, 0, 0, 4], [0, 4, 1, 0], [0, 1, 4, 0], [4, 0, 0, 1]],
  "height": 2,
  "n": 4,
  "width": 2
}
```

## Bin packing

OR-Library bin packing: the number of problems, then per problem an
identifier line, a line with the capacity, the number of items and the
best known number of bins, and one item size per line, with one decimal in
some files.

```iris format=binpack
type Count = 1..
type Tenths = decimal places 1 > 0
problems: line Count
instances problems key name {
  name: line word
  line "{capacity:Tenths} {n:Count} {best_bins:Count}"
  check best_bins <= n "more bins than items"
  sizes: [n] line Tenths
  check all(s in sizes: s <= capacity) "item does not fit"
  check sum(sizes) <= best_bins * capacity "too much for the stated bins"
}
```

```input
1
 t6_00 
 100.0 6 2
36.6
25.4
49.2
37.5
25.9
25.4
```

```data
{
  "best_bins": 2,
  "capacity": 1000,
  "n": 6,
  "name": "t6_00",
  "problems": 1,
  "sizes": [366, 254, 492, 375, 259, 254]
}
```

## Nonogram

Nonogram puzzles: keyword lines for the width and height, then `rows` and
`columns` blocks with one comma-separated clue line per row or column.
Other lines are ignored.

```iris format=nonogram
separators ","
type Size = 1..
sections until eof skip other {
  width: "width" | "columns" Size
  height: "height" | "rows" Size
  rows: after "rows" [height] line [] 0..
  cols: after "columns" [width] line [] 0..
}
check height <= 1000000 / width "board too large"
check all(r in rows: size(r) == 1 || (size(r) > 1 && min(r) > 0)) "bad row clues"
check all(c in cols: size(c) == 1 || (size(c) > 1 && min(c) > 0)) "bad column clues"
check all(r in rows: sum(r) + size(r) - 1 <= width) "row does not fit"
check all(c in cols: sum(c) + size(c) - 1 <= height) "column does not fit"
```

```input
title "Hand-made X"
width 5
height 5
rows
1,1
1,1
1
1,1
1,1
columns
1,1
1,1
1
1,1
1,1
```

```data
{
  "cols": [[1, 1], [1, 1], [1], [1, 1], [1, 1]],
  "height": 5,
  "rows": [[1, 1], [1, 1], [1], [1, 1], [1, 1]],
  "width": 5
}
```

## WCNF

Weighted MaxSAT instances of the MaxSAT Evaluations in both layouts: since
2022 a hard clause starts with `h` and a soft clause with its weight;
until 2021 a `p wcnf VARS CLAUSES TOP` line comes first and a clause
weighing TOP is hard.

```iris format=wcnf
comment "c"
type Weight = 1n..<9223372036854775808n
formula: choice {
  "p" => legacy {
    expect "wcnf"
    vars: 0..
    n: 0..
    top: 1n..
    clauses: [n] {
      weight: Weight
      literals: [until 0] -vars..vars
      hard = weight == top
      check weight <= top "weight above top"
    }
    check sum(c in clauses where !c.hard: c.weight) < top "soft weights reach top"
    check sum(clauses.weight) < 18446744073709551615n "total weight too large"
  }
  otherwise => current {
    clauses: [] {
      cost: choice {
        "h" => hard {}
        otherwise => soft {
          weight: Weight
        }
      }
      literals: [until 0] int
    }
    check sum(c in clauses where c.cost is soft: c.cost.weight) < 18446744073709551615n
      "total weight too large"
  }
}
```

```input
c Hand-made sample in the 2022 variant
c two hard clauses and three soft clauses
h 1 2 -3 0
5 -1 0
h -2 3 0
3 2 0
c a weight may repeat
3 -3 1 0
```

```data
{
  "formula": {
    "$tag": "current",
    "clauses": [
      {"cost": {"$tag": "hard"}, "literals": [1, 2, -3]},
      {"cost": {"$tag": "soft", "weight": "5"}, "literals": [-1]},
      {"cost": {"$tag": "hard"}, "literals": [-2, 3]},
      {"cost": {"$tag": "soft", "weight": "3"}, "literals": [2]},
      {"cost": {"$tag": "soft", "weight": "3"}, "literals": [-3, 1]}
    ]
  }
}
```

## Taillard

Taillard's flow shop and job shop benchmarks: per instance a label line, a
line of counts, seeds and bounds, and labelled matrices of processing
times (and machine orders, for job shops). A file holds several instances.

```iris format=taillard
type Count = 1..
instances key shop.seed {
  shop: choice {
    line "number of jobs, number of machines, initial seed, upper bound and lower bound :" => flow {
      line "{jobs:Count} {machines:Count} {seed:int} {upper:int} {lower:int}"
      line "processing times :"
      duration_by_machine: matrix[machines, jobs] 0.. strict
    }
    line "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound" => job {
      line "{jobs:Count} {machines:Count} {seed:int} {machine_seed:int} {upper:int} {lower:int}"
      line "Times"
      duration_by_job: matrix[jobs, machines] 0.. strict
      line "Machines"
      order: matrix[jobs, machines] 1..machines subtract 1 strict
      check all(row in order: distinct(row)) "machine repeated"
    }
  }
  check shop.lower <= shop.upper "bounds reversed"
}
```

```input
Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound
          3           3        4321        8765          14          11
Times
  3  2  4
  2  5  1
  4  3  2
Machines
  1  2  3
  2  3  1
  3  1  2
```

```data
{
  "shop": {
    "$tag": "job",
    "duration_by_job": [[3, 2, 4], [2, 5, 1], [4, 3, 2]],
    "jobs": 3,
    "lower": 11,
    "machine_seed": 8765,
    "machines": 3,
    "order": [[0, 1, 2], [1, 2, 0], [2, 0, 1]],
    "seed": 4321,
    "upper": 14
  }
}
```

## TSPLIB

TSPLIB instances: `KEY : VALUE` header lines in any order, then data
sections, ended by `EOF`. The edge weight type decides whether node
coordinates or an explicit matrix in one of nine layouts follows.

```iris format=tsplib
type Metric = one of "EXPLICIT" | "EUC_2D" | "CEIL_2D" | "ATT" | "GEO"
type Coord = -1e9..1e9
type Packing = layouts {
  "FULL_MATRIX" => full
  "LOWER_ROW" => lower by rows
  "UPPER_ROW" => upper by rows
  "LOWER_COL" => lower by columns
  "UPPER_COL" => upper by columns
  "LOWER_DIAG_ROW" => lower diagonal by rows
  "UPPER_DIAG_ROW" => upper diagonal by rows
  "LOWER_DIAG_COL" => lower diagonal by columns
  "UPPER_DIAG_COL" => upper diagonal by columns
}
sections until "EOF" {
  optional name: "NAME :" rest
  many comments: "COMMENT :" rest
  optional kind: "TYPE :" word
  n: "DIMENSION :" 2..
  metric: "EDGE_WEIGHT_TYPE :" Metric default "EXPLICIT"
  packing: "EDGE_WEIGHT_FORMAT :" Packing default "FULL_MATRIX"
  optional coord_type: "NODE_COORD_TYPE :" word
  optional display_type: "DISPLAY_DATA_TYPE :" word
  required when metric != "EXPLICIT" nodes: after "NODE_COORD_SECTION" keyed n by id from 1 line {
    id: int,
    x: Coord,
    y: Coord
  }
  required when metric == "EXPLICIT" weights: after "EDGE_WEIGHT_SECTION"
    matrix[n, n] 0.. layout packing
  optional display: after "DISPLAY_DATA_SECTION" keyed n by id from 1 line {
    id: int,
    x: float,
    y: float
  }
}
```

```input
NAME : handmade-euc-2d-five
TYPE : TSP
DIMENSION : 5
EDGE_WEIGHT_TYPE : EUC_2D
NODE_COORD_TYPE : TWOD_COORDS
NODE_COORD_SECTION
1 0 0
2 3 0
3 3 4
4 0 4
5 1.5 2
EOF
```

```data
{
  "comments": [],
  "coord_type": "TWOD_COORDS",
  "kind": "TSP",
  "metric": "EUC_2D",
  "n": 5,
  "name": "handmade-euc-2d-five",
  "nodes": [
    {"id": 1, "x": 0.0, "y": 0.0},
    {"id": 2, "x": 3.0, "y": 0.0},
    {"id": 3, "x": 3.0, "y": 4.0},
    {"id": 4, "x": 0.0, "y": 4.0},
    {"id": 5, "x": 1.5, "y": 2.0}
  ],
  "packing": "FULL_MATRIX"
}
```

## CVRPLIB

Capacitated vehicle routing instances in the TSPLIB style, with a
capacity, a demand section and a depot list ended by -1.

```iris format=cvrplib
type Metric = one of "EXPLICIT" | "EUC_2D"
type Coord = -1e9..1e9
type Packing = layouts {
  "FULL_MATRIX" => full
  "LOWER_ROW" => lower by rows
}
sections until "EOF" {
  optional name: "NAME :" rest
  many comments: "COMMENT :" rest
  _: "TYPE :" one of "CVRP"
  n: "DIMENSION :" 2..
  capacity: "CAPACITY :" 1..
  metric: "EDGE_WEIGHT_TYPE :" Metric
  packing: "EDGE_WEIGHT_FORMAT :" Packing default "FULL_MATRIX"
  optional display_type: "DISPLAY_DATA_TYPE :" word
  required when metric == "EUC_2D" nodes: after "NODE_COORD_SECTION" keyed n by id from 1 line {
    id: int,
    x: Coord,
    y: Coord
  }
  required when metric == "EXPLICIT" weights: after "EDGE_WEIGHT_SECTION"
    matrix[n, n] 0.. layout packing
  demands: after "DEMAND_SECTION" keyed n by id from 1 line {
    id: int,
    amount: 0..
  }
  depots: after "DEPOT_SECTION" [until -1] 1..n
}
check all(d in demands: d.amount <= capacity) "demand over capacity"
check size(depots) > 0 && distinct(depots) "need distinct depots"
check all(d in depots: demands[d - 1].amount == 0) "depot has demand"
```

```input
NAME : handmade-n4-k2
COMMENT : (hand-made sample, Min no of trucks: 2)
TYPE : CVRP
DIMENSION : 4
EDGE_WEIGHT_TYPE : EXPLICIT
EDGE_WEIGHT_FORMAT: LOWER_ROW 
DISPLAY_DATA_TYPE: NO_DISPLAY
CAPACITY : 100
EDGE_WEIGHT_SECTION
    12    15     9    20    14    11
DEMAND_SECTION
1 0
2 60 
3 30 
4 50
DEPOT_SECTION
1
-1
EOF
```

```data
{
  "capacity": 100,
  "comments": ["(hand-made sample, Min no of trucks: 2)"],
  "demands": [
    {"amount": 0, "id": 1},
    {"amount": 60, "id": 2},
    {"amount": 30, "id": 3},
    {"amount": 50, "id": 4}
  ],
  "depots": [1],
  "display_type": "NO_DISPLAY",
  "metric": "EXPLICIT",
  "n": 4,
  "name": "handmade-n4-k2",
  "packing": "LOWER_ROW",
  "weights": [
    [0, 12, 15, 20],
    [12, 0, 9, 14],
    [15, 9, 0, 11],
    [20, 14, 11, 0]
  ]
}
```

## PSPLIB

Single-mode project scheduling instances of PSPLIB (`.sm`): labelled
header lines, parts closed by lines of asterisks, a precedence table and a
request table with one row per job, and the resource availabilities.

```iris format=psplib
type Count = 0..
line of "*"
line "file with basedata : {basedata:word}"
line "initial value random generator : {seed:int}"
line of "*"
line "projects : {_:1..1}"
line "jobs (incl. supersource/sink ) : {jobs:Count}"
check jobs >= 3 "project needs a job"
line "horizon : {horizon:Count}"
line "RESOURCES"
line "- renewable : {renewable:Count} R"
line "- nonrenewable : {nonrenewable:Count} N"
line "- doubly constrained : {doubly:Count} D"
let resources = renewable + nonrenewable + doubly
line of "*"
line "PROJECT INFORMATION:"
line "pronr. #jobs rel.date duedate tardcost MPM-Time"
line "{_:1..1} {actual:Count} {release:Count} {due:Count} {cost:Count} {mpm:Count}"
check actual == jobs - 2 "wrong job count"
line of "*"
line "PRECEDENCE RELATIONS:"
line "jobnr. #modes #successors successors"
precedence: [jobs as i] line {
  id: int
  check id == i + 1 "wrong job number"
  _: 1..1
  successors: [0..<jobs] 2..jobs
  check distinct(successors) "duplicate successor"
}
check size(precedence[jobs - 1].successors) == 0 "sink has successors"
line of "*"
type ResourceLabels = {
  _: [renewable as i] {
    expect "R",
    k: int,
    check k == i + 1 "wrong R"
  }
  _: [nonrenewable as i] {
    expect "N",
    k: int,
    check k == i + 1 "wrong N"
  }
  _: [doubly as i] {
    expect "D",
    k: int,
    check k == i + 1 "wrong D"
  }
}
line "REQUESTS/DURATIONS:"
line {
  expect "jobnr."
  expect "mode"
  expect "duration"
  _: ResourceLabels
}
line of "-"
requests: [jobs as i] line {
  id: int
  check id == i + 1 "wrong job number"
  _: 1..1
  duration: Count
  demand: [resources] Count
}
check requests[0].duration == 0 && requests[jobs - 1].duration == 0 "nonzero endpoint"
line of "*"
line "RESOURCEAVAILABILITIES:"
_: line ResourceLabels
capacity: line [resources] Count
line of "*"
```

```input
************************************************************************
file with basedata            : handmade1.bas
initial value random generator: 4711
************************************************************************
projects                      :  1
jobs (incl. supersource/sink ):  6
horizon                       :  10
RESOURCES
  - renewable                 :  2   R
  - nonrenewable              :  0   N
  - doubly constrained        :  0   D
************************************************************************
PROJECT INFORMATION:
pronr.  #jobs rel.date duedate tardcost  MPM-Time
    1      4      0        7        3        7
************************************************************************
PRECEDENCE RELATIONS:
jobnr.    #modes  #successors   successors
   1        1          2           2   3
   2        1          1           4
   3        1          2           4   5
   4        1          1           6
   5        1          1           6
   6        1          0        
************************************************************************
REQUESTS/DURATIONS:
jobnr. mode duration  R 1  R 2
------------------------------------------------------------------------
  1      1     0       0    0
  2      1     3       2    1
  3      1     2       1    3
  4      1     4       3    0
  5      1     1       2    2
  6      1     0       0    0
************************************************************************
RESOURCEAVAILABILITIES:
  R 1  R 2
    4    4
************************************************************************
```

```data
{
  "actual": 4,
  "basedata": "handmade1.bas",
  "capacity": [4, 4],
  "cost": 3,
  "doubly": 0,
  "due": 7,
  "horizon": 10,
  "jobs": 6,
  "mpm": 7,
  "nonrenewable": 0,
  "precedence": [
    {"id": 1, "successors": [2, 3]},
    {"id": 2, "successors": [4]},
    {"id": 3, "successors": [4, 5]},
    {"id": 4, "successors": [6]},
    {"id": 5, "successors": [6]},
    {"id": 6, "successors": []}
  ],
  "release": 0,
  "renewable": 2,
  "requests": [
    {"demand": [0, 0], "duration": 0, "id": 1},
    {"demand": [2, 1], "duration": 3, "id": 2},
    {"demand": [1, 3], "duration": 2, "id": 3},
    {"demand": [3, 0], "duration": 4, "id": 4},
    {"demand": [2, 2], "duration": 1, "id": 5},
    {"demand": [0, 0], "duration": 0, "id": 6}
  ],
  "seed": 4711
}
```
