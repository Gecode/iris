# Thirteen formats in Iris 1.0

These are design examples. The [format library](../../formats/README.md)
runs each of them as a reader spec with its cases. Each heading links to
its source, scope and sample files. Each block below stands alone. The
checks describe the format. A solver with smaller limits can add bounds
from its own library.

## [QAPLIB](../../formats/qaplib/)

```iris example
id: format-qaplib
operation: read
--- spec
n: 1..
a: matrix[n, n] int wrapped
b: matrix[n, n] int wrapped
--- input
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
--- expected data
{"iris":"1.0","schema":{"record":[["n","int"],["a",{"matrix":"int"}],["b",{"matrix":"int"}]]},"data":{"n":5,"a":{"shape":[5,5],"rows":[[0,2,4,6,8],[2,0,2,4,6],[4,2,0,2,4],[6,4,2,0,2],[8,6,4,2,0]]},"b":{"shape":[5,5],"rows":[[0,5,1,0,3],[5,0,2,7,0],[1,2,0,4,6],[0,7,4,0,1],[3,0,6,1,0]]}}}
```

Compare [wrapped rows](../../formats/qaplib/cases/wrapped-rows/input.txt)
and [a short row](../../formats/qaplib/cases/short-row/input.txt).
In the latter, row 2 takes `7` from the next line. The first detectable
error is the extra `2` on that line. No reader can infer the missing
cell's intended position from whitespace alone.

## [DIMACS CNF](../../formats/dimacs-cnf/)

```iris example
id: format-cnf
operation: read
--- spec
comment "c"
stop "%"
line "p cnf {vars:0..} {n:0..}"
clauses: [n] [until 0] -vars..vars
--- input
p cnf 3 3
1 -3
2 0 0 3 0
--- expected data
{"iris":"1.0","schema":{"record":[["vars","int"],["n","int"],["clauses",{"array":{"array":"int"}}]]},"data":{"vars":3,"n":3,"clauses":[[1,-3,2],[],[3]]}}
```

For `p cnf 3 3\n1 -3\n2 0 0 3 0`, the clauses are `[[1,-3,2],[],[3]]`.
The first crosses a line. The second ends immediately. A missing zero
at end of input is an error even if every literal is in range.

## [TSP with time windows](../../formats/tsptw/)

```iris example
id: format-tsptw
operation: read
--- spec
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
--- input
# Hand-made depot and two customers
3
0 2 4
3 0 2
4 3 0
0 20
2 8
5 12
--- expected data
{"iris":"1.0","schema":{"record":[["n","int"],["dist",{"matrix":"int"}],["nodes",{"array":{"record":[["ready","int"],["due","int"]]}}]]},"data":{"n":3,"dist":{"shape":[3,3],"rows":[[0,2,4],[3,0,2],[4,3,0]]},"nodes":[{"ready":0,"due":20},{"ready":2,"due":8},{"ready":5,"due":12}]}}
```

[The reversed window](../../formats/tsptw/cases/reversed-window/input.txt)
fails at `nodes[1].due`, the `2` on line 6. The line boundary is a
deliberate restriction for this profile.

## [Job shop](../../formats/jobshop/)

```iris example
id: format-jobshop
operation: read
--- spec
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
--- input
# Hand-made JSPLIB style file
# Jobs and machines, then machine-duration pairs
3 3
0 3 2 2 1 4
1 2 0 1 2 3
2 4 1 3 0 2
--- expected data
{"iris":"1.0","schema":{"record":[["name",{"optional":"string"}],["n_jobs","int"],["n_machines","int"],["jobs",{"array":{"record":[["steps",{"array":{"record":[["machine","int"],["duration","int"]]}}]]}}]]},"data":{"n_jobs":3,"n_machines":3,"jobs":[{"steps":[{"machine":0,"duration":3},{"machine":2,"duration":2},{"machine":1,"duration":4}]},{"steps":[{"machine":1,"duration":2},{"machine":0,"duration":1},{"machine":2,"duration":3}]},{"steps":[{"machine":2,"duration":4},{"machine":1,"duration":3},{"machine":0,"duration":2}]}]}}
```

The description and separators in the [OR-Library sample](../../formats/jobshop/cases/or-library/input.txt)
precede the two counts. This profile ignores blank padding even after
the last job. A line starting with an integer commits to the counts,
so a description cannot start with a number. In the
[JSPLIB sample](../../formats/jobshop/cases/jsplib/input.txt) the instance
has no name. It is still selectable by zero-based index.

## [DIMACS graph colouring](../../formats/dimacs-col/)

```iris example
id: format-col
operation: read
--- spec
comment "c"
ignore blank lines
type Kind = one of "edge" | "edges"
line "p {_:Kind} {nodes:0..} {n:0..}"
type Node = 1..nodes
sections until eof {
  many edges: "e" { u: Node, v: Node }
  weights: "n" keyed 1..nodes of 1.. default 1
}
check size(edges) == n "wrong number of edges"
--- input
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
--- expected data
{"iris":"1.0","schema":{"record":[["nodes","int"],["n","int"],["edges",{"array":{"record":[["u","int"],["v","int"]]}}],["weights",{"array":"int"}]]},"data":{"nodes":4,"n":8,"edges":[{"u":1,"v":2},{"u":2,"v":1},{"u":1,"v":3},{"u":3,"v":1},{"u":2,"v":3},{"u":3,"v":2},{"u":3,"v":4},{"u":4,"v":3}],"weights":[2,3,1,2]}}
```

Edges and weights may interleave. Edges keep input order. Node i has
weight `weights[i - 1]`, defaulting to 1. A repeated node fails at the
second key. Use [`many`](reading.md#keyed-rows-and-matrices) for only
the supplied weights.

## [Sudoku](../../formats/sudoku/)

```iris example
id: format-sudoku
operation: read
--- spec
type Size = 1..36
instances {
  line "# size={n:Size} box={width:Size}x{height:Size}"
  check width * height == n "wrong box area"
  cells: [n] line chars ".123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0" as indices from 0
  check all(row in cells: size(row) == n) "wrong row width"
  check all(row in cells: all(cell in row: cell <= n)) "digit too large"
}
--- input
# size=4 box=2x2
1..4
.41.
.14.
4..1
--- expected data
{"iris":"1.0","schema":{"record":[["n","int"],["width","int"],["height","int"],["cells",{"array":{"array":"int"}}]]},"data":{"n":4,"width":2,"height":2,"cells":[[1,0,0,4],[0,4,1,0],[0,1,4,0],[4,0,0,1]]}}
```

The dot is symbol zero. The final character `0` means 36. A short row
cannot take a digit from its neighbour.

## [Bin packing](../../formats/binpack/)

```iris example
id: format-binpack
operation: read
--- spec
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
--- input hex
31 0a 20 74 36 5f 30 30 20 0a 20 31 30 30 2e 30 20 36 20 32 0a 33 36 2e
36 0a 32 35 2e 34 0a 34 39 2e 32 0a 33 37 2e 35 0a 32 35 2e 39 0a 32 35
2e 34 0a
--- expected data
{"iris":"1.0","schema":{"record":[["problems","int"],["name","string"],["capacity",{"type":"int","places":1}],["n","int"],["best_bins","int"],["sizes",{"array":{"type":"int","places":1}}]]},"data":{"problems":1,"name":"t6_00","capacity":1000,"n":6,"best_bins":2,"sizes":[366,254,492,375,259,254]}}
```

The triplet sample gives capacity 1000 and sizes totalling 2000, in
tenths. The schema records `places = 1` for capacity and the elements
of sizes. The uniform files use the same unit. The number of problems now
controls how many instances must be present. The
[oversized item](../../formats/binpack/cases/oversized-item/input.txt)
is a check failure, so a catalog can still list the next problem.

## [Nonogram](../../formats/nonogram/)

```iris example
id: format-nonogram
operation: read
--- spec
separators ","
type Size = 1..
sections until eof skip other {
  width: "width" | "columns" Size
  height: "height" | "rows" Size
  rows: after "rows"
    [height] line [] 0..
  cols: after "columns"
    [width] line [] 0..
}
check height <= 1000000 / width "board too large"
check all(r in rows: size(r) == 1 || (size(r) > 1 && min(r) > 0)) "bad row clues"
check all(c in cols: size(c) == 1 || (size(c) > 1 && min(c) > 0)) "bad column clues"
check all(r in rows: sum(r) + size(r) - 1 <= width) "row does not fit"
check all(c in cols: sum(c) + size(c) - 1 <= height) "column does not fit"
--- input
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
--- expected data
{"iris":"1.0","schema":{"record":[["width","int"],["height","int"],["rows",{"array":{"array":"int"}}],["cols",{"array":{"array":"int"}}]]},"data":{"width":5,"height":5,"rows":[[1,1],[1,1],[1],[1,1],[1,1]],"cols":[[1,1],[1,1],[1],[1,1],[1,1]]}}
```

A bare `rows` starts the body. `rows 5` supplies the height. `rows five`
fails as a bad height even with `skip other`. A single zero is valid.
An empty clue line is a rejected row. No subsequent check needs to call
`min` on an empty array.

## [WCNF](../../formats/wcnf/)

```iris example
id: format-wcnf
operation: read
--- spec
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
--- input
c Soft weights below 2^63 may sum to 2^64 - 2, so top may be 2^64 - 1.
c A hard clause would weigh top, beyond the 2^63 bound on a weight.
p wcnf 2 2 18446744073709551615
9223372036854775807 -1 0
9223372036854775807 -2 0
--- expected data
{"iris":"1.0","schema":{"record":[["formula",{"variant":[["legacy",{"record":[["vars","int"],["n","int"],["top","bigint"],["clauses",{"array":{"record":[["weight","bigint"],["literals",{"array":"int"}],["hard","bool"]]}}]]}],["current",{"record":[["clauses",{"array":{"record":[["cost",{"variant":[["hard",{"record":[]}],["soft",{"record":[["weight","bigint"]]}]]}],["literals",{"array":"int"}]]}}]]}]]}]]},"data":{"formula":{"$tag":"legacy","vars":2,"n":2,"top":"18446744073709551615","clauses":[{"weight":"9223372036854775807","literals":[-1],"hard":false},{"weight":"9223372036854775807","literals":[-2],"hard":false}]}}}
```

This uses token boundaries throughout, including the legacy prefix.
The [2021 rules](https://maxsat-evaluations.github.io/2021/rules.html)
bound every actual weight, including a hard one. A larger `top` can
therefore occur only without such a clause. The
[2022 rules](https://maxsat-evaluations.github.io/2022/rules.html)
use a marker for hard clauses. No numeric sentinel stands for hard in the
data. The [large top](../../formats/wcnf/cases/top-beyond-64-bits/input.txt)
passes with a sum of 18446744073709551614. The
[oversized weight](../../formats/wcnf/cases/weight-beyond-64-bits/input.txt)
fails at the weight token. The former variant parameter is gone.

## [Taillard](../../formats/taillard/)

```iris example
id: format-taillard
operation: read
--- spec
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
--- input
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
--- expected data
{"iris":"1.0","schema":{"record":[["shop",{"variant":[["flow",{"record":[["jobs","int"],["machines","int"],["seed","int"],["upper","int"],["lower","int"],["duration_by_machine",{"matrix":"int"}]]}],["job",{"record":[["jobs","int"],["machines","int"],["seed","int"],["machine_seed","int"],["upper","int"],["lower","int"],["duration_by_job",{"matrix":"int"}],["order",{"matrix":"int"}]]}]]}]]},"data":{"shop":{"$tag":"job","jobs":3,"machines":3,"seed":4321,"machine_seed":8765,"upper":14,"lower":11,"duration_by_job":{"shape":[3,3],"rows":[[3,2,4],[2,5,1],[4,3,2]]},"order":{"shape":[3,3],"rows":[[0,1,2],[1,2,0],[2,0,1]]}}}}
```

Use different names for the two axis orders so the host must inspect
the tag to get durations. Both arms share the key and bounds. A seed
of 5678 is an integer key.

## [TSPLIB](../../formats/tsplib/)

```iris example
id: format-tsplib
operation: read
--- spec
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
  required when metric != "EXPLICIT" nodes: after "NODE_COORD_SECTION"
    keyed n by id from 1 line { id: int, x: Coord, y: Coord }
  required when metric == "EXPLICIT" weights: after "EDGE_WEIGHT_SECTION"
    matrix[n, n] 0.. layout packing
  optional display: after "DISPLAY_DATA_SECTION"
    keyed n by id from 1 line { id: int, x: float, y: float }
}
--- input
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
--- expected data
{"iris":"1.0","schema":{"record":[["name",{"optional":"string"}],["comments",{"array":"string"}],["kind",{"optional":"string"}],["n","int"],["metric","string"],["packing","string"],["coord_type",{"optional":"string"}],["display_type",{"optional":"string"}],["nodes",{"optional":{"array":{"record":[["id","int"],["x","float"],["y","float"]]}}}],["weights",{"optional":{"matrix":"int"}}],["display",{"optional":{"array":{"record":[["id","int"],["x","float"],["y","float"]]}}}]]},"data":{"name":"handmade-euc-2d-five","comments":[],"kind":"TSP","n":5,"metric":"EUC_2D","packing":"FULL_MATRIX","coord_type":"TWOD_COORDS","nodes":[{"id":1,"x":0,"y":0},{"id":2,"x":3,"y":0},{"id":3,"x":3,"y":4},{"id":4,"x":0,"y":4},{"id":5,"x":1.5,"y":2}]}}
```

`nodes` and `display` can each use `id`, `x` and `y`. A matrix before its
dimension is an order error. A late packing declaration cannot reinterpret
a matrix already read. The dependencies follow directly
from the names used in the body.

## [CVRPLIB](../../formats/cvrplib/)

```iris example
id: format-cvrplib
operation: read
--- spec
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
  required when metric == "EUC_2D" nodes: after "NODE_COORD_SECTION"
    keyed n by id from 1 line { id: int, x: Coord, y: Coord }
  required when metric == "EXPLICIT" weights: after "EDGE_WEIGHT_SECTION"
    matrix[n, n] 0.. layout packing
  demands: after "DEMAND_SECTION"
    keyed n by id from 1 line { id: int, amount: 0.. }
  depots: after "DEPOT_SECTION"
    [until -1] 1..n
}
check all(d in demands: d.amount <= capacity) "demand over capacity"
check size(depots) > 0 && distinct(depots) "need distinct depots"
check all(d in depots: demands[d - 1].amount == 0) "depot has demand"
--- input hex
4e 41 4d 45 20 3a 20 68 61 6e 64 6d 61 64 65 2d 6e 34 2d 6b 32 0a 43 4f
4d 4d 45 4e 54 20 3a 20 28 68 61 6e 64 2d 6d 61 64 65 20 73 61 6d 70 6c
65 2c 20 4d 69 6e 20 6e 6f 20 6f 66 20 74 72 75 63 6b 73 3a 20 32 29 0a
54 59 50 45 20 3a 20 43 56 52 50 0a 44 49 4d 45 4e 53 49 4f 4e 20 3a 20
34 0a 45 44 47 45 5f 57 45 49 47 48 54 5f 54 59 50 45 20 3a 20 45 58 50
4c 49 43 49 54 0a 45 44 47 45 5f 57 45 49 47 48 54 5f 46 4f 52 4d 41 54
3a 20 4c 4f 57 45 52 5f 52 4f 57 20 0a 44 49 53 50 4c 41 59 5f 44 41 54
41 5f 54 59 50 45 3a 20 4e 4f 5f 44 49 53 50 4c 41 59 0a 43 41 50 41 43
49 54 59 20 3a 20 31 30 30 0a 45 44 47 45 5f 57 45 49 47 48 54 5f 53 45
43 54 49 4f 4e 0a 20 20 20 20 31 32 20 20 20 20 31 35 20 20 20 20 20 39
20 20 20 20 32 30 20 20 20 20 31 34 20 20 20 20 31 31 0a 44 45 4d 41 4e
44 5f 53 45 43 54 49 4f 4e 0a 31 20 30 0a 32 20 36 30 20 0a 33 20 33 30
20 0a 34 20 35 30 0a 44 45 50 4f 54 5f 53 45 43 54 49 4f 4e 0a 31 0a 2d
31 0a 45 4f 46 0a
--- expected data
{"iris":"1.0","schema":{"record":[["name",{"optional":"string"}],["comments",{"array":"string"}],["n","int"],["capacity","int"],["metric","string"],["packing","string"],["display_type",{"optional":"string"}],["nodes",{"optional":{"array":{"record":[["id","int"],["x","float"],["y","float"]]}}}],["weights",{"optional":{"matrix":"int"}}],["demands",{"array":{"record":[["id","int"],["amount","int"]]}}],["depots",{"array":"int"}]]},"data":{"name":"handmade-n4-k2","comments":["(hand-made sample, Min no of trucks: 2)"],"n":4,"capacity":100,"metric":"EXPLICIT","packing":"LOWER_ROW","display_type":"NO_DISPLAY","weights":{"shape":[4,4],"rows":[[0,12,15,20],[12,0,9,14],[15,9,0,11],[20,14,11,0]]},"demands":[{"id":1,"amount":0},{"id":2,"amount":60},{"id":3,"amount":30},{"id":4,"amount":50}],"depots":[1]}}
```

This profile lists the two packings used by the examples. The other
seven TSPLIB entries can be added verbatim. With demand rows in reverse
order, `demands[0]` still has ID 1. The last check can blame that row
even when the depot list came later.

## [PSPLIB](../../formats/psplib/)

```iris example
id: format-psplib
operation: read
--- spec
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
  _: [renewable as i] { expect "R", k: int, check k == i + 1 "wrong R" }
  _: [nonrenewable as i] { expect "N", k: int, check k == i + 1 "wrong N" }
  _: [doubly as i] { expect "D", k: int, check k == i + 1 "wrong D" }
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
--- input hex
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
0a 66 69 6c 65 20 77 69 74 68 20 62 61 73 65 64 61 74 61 20 20 20 20 20
20 20 20 20 20 20 20 3a 20 68 61 6e 64 6d 61 64 65 31 2e 62 61 73 0a 69
6e 69 74 69 61 6c 20 76 61 6c 75 65 20 72 61 6e 64 6f 6d 20 67 65 6e 65
72 61 74 6f 72 3a 20 34 37 31 31 0a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 0a 70 72 6f 6a 65 63 74 73 20 20 20
20 20 20 20 20 20 20 20 20 20 20 20 20 20 20 20 20 20 20 3a 20 20 31 0a
6a 6f 62 73 20 28 69 6e 63 6c 2e 20 73 75 70 65 72 73 6f 75 72 63 65 2f
73 69 6e 6b 20 29 3a 20 20 36 0a 68 6f 72 69 7a 6f 6e 20 20 20 20 20 20
20 20 20 20 20 20 20 20 20 20 20 20 20 20 20 20 20 3a 20 20 31 30 0a 52
45 53 4f 55 52 43 45 53 0a 20 20 2d 20 72 65 6e 65 77 61 62 6c 65 20 20
20 20 20 20 20 20 20 20 20 20 20 20 20 20 20 3a 20 20 32 20 20 20 52 0a
20 20 2d 20 6e 6f 6e 72 65 6e 65 77 61 62 6c 65 20 20 20 20 20 20 20 20
20 20 20 20 20 20 3a 20 20 30 20 20 20 4e 0a 20 20 2d 20 64 6f 75 62 6c
79 20 63 6f 6e 73 74 72 61 69 6e 65 64 20 20 20 20 20 20 20 20 3a 20 20
30 20 20 20 44 0a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 0a 50 52 4f 4a 45 43 54 20 49 4e 46 4f 52 4d 41 54 49
4f 4e 3a 0a 70 72 6f 6e 72 2e 20 20 23 6a 6f 62 73 20 72 65 6c 2e 64 61
74 65 20 64 75 65 64 61 74 65 20 74 61 72 64 63 6f 73 74 20 20 4d 50 4d
2d 54 69 6d 65 0a 20 20 20 20 31 20 20 20 20 20 20 34 20 20 20 20 20 20
30 20 20 20 20 20 20 20 20 37 20 20 20 20 20 20 20 20 33 20 20 20 20 20
20 20 20 37 0a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 0a 50 52 45 43 45 44 45 4e 43 45 20 52 45 4c 41 54 49 4f
4e 53 3a 0a 6a 6f 62 6e 72 2e 20 20 20 20 23 6d 6f 64 65 73 20 20 23 73
75 63 63 65 73 73 6f 72 73 20 20 20 73 75 63 63 65 73 73 6f 72 73 0a 20
20 20 31 20 20 20 20 20 20 20 20 31 20 20 20 20 20 20 20 20 20 20 32 20
20 20 20 20 20 20 20 20 20 20 32 20 20 20 33 0a 20 20 20 32 20 20 20 20
20 20 20 20 31 20 20 20 20 20 20 20 20 20 20 31 20 20 20 20 20 20 20 20
20 20 20 34 0a 20 20 20 33 20 20 20 20 20 20 20 20 31 20 20 20 20 20 20
20 20 20 20 32 20 20 20 20 20 20 20 20 20 20 20 34 20 20 20 35 0a 20 20
20 34 20 20 20 20 20 20 20 20 31 20 20 20 20 20 20 20 20 20 20 31 20 20
20 20 20 20 20 20 20 20 20 36 0a 20 20 20 35 20 20 20 20 20 20 20 20 31
20 20 20 20 20 20 20 20 20 20 31 20 20 20 20 20 20 20 20 20 20 20 36 0a
20 20 20 36 20 20 20 20 20 20 20 20 31 20 20 20 20 20 20 20 20 20 20 30
20 20 20 20 20 20 20 20 0a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 0a 52 45 51 55 45 53 54 53 2f 44 55 52 41 54
49 4f 4e 53 3a 0a 6a 6f 62 6e 72 2e 20 6d 6f 64 65 20 64 75 72 61 74 69
6f 6e 20 20 52 20 31 20 20 52 20 32 0a 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d
2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d
2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d
2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 0a 20 20 31 20 20 20 20 20 20 31
20 20 20 20 20 30 20 20 20 20 20 20 20 30 20 20 20 20 30 0a 20 20 32 20
20 20 20 20 20 31 20 20 20 20 20 33 20 20 20 20 20 20 20 32 20 20 20 20
31 0a 20 20 33 20 20 20 20 20 20 31 20 20 20 20 20 32 20 20 20 20 20 20
20 31 20 20 20 20 33 0a 20 20 34 20 20 20 20 20 20 31 20 20 20 20 20 34
20 20 20 20 20 20 20 33 20 20 20 20 30 0a 20 20 35 20 20 20 20 20 20 31
20 20 20 20 20 31 20 20 20 20 20 20 20 32 20 20 20 20 32 0a 20 20 36 20
20 20 20 20 20 31 20 20 20 20 20 30 20 20 20 20 20 20 20 30 20 20 20 20
30 0a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 0a 52 45 53 4f 55 52 43 45 41 56 41 49 4c 41 42 49 4c 49 54 49 45
53 3a 0a 20 20 52 20 31 20 20 52 20 32 0a 20 20 20 20 34 20 20 20 20 34
0a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 0a
--- expected data
{"iris":"1.0","schema":{"record":[["basedata","string"],["seed","int"],["jobs","int"],["horizon","int"],["renewable","int"],["nonrenewable","int"],["doubly","int"],["actual","int"],["release","int"],["due","int"],["cost","int"],["mpm","int"],["precedence",{"array":{"record":[["id","int"],["successors",{"array":"int"}]]}}],["requests",{"array":{"record":[["id","int"],["duration","int"],["demand",{"array":"int"}]]}}],["capacity",{"array":"int"}]]},"data":{"basedata":"handmade1.bas","seed":4711,"jobs":6,"horizon":10,"renewable":2,"nonrenewable":0,"doubly":0,"actual":4,"release":0,"due":7,"cost":3,"mpm":7,"precedence":[{"id":1,"successors":[2,3]},{"id":2,"successors":[4]},{"id":3,"successors":[4,5]},{"id":4,"successors":[6]},{"id":5,"successors":[6]},{"id":6,"successors":[]}],"requests":[{"id":1,"duration":0,"demand":[0,0]},{"id":2,"duration":3,"demand":[2,1]},{"id":3,"duration":2,"demand":[1,3]},{"id":4,"duration":4,"demand":[3,0]},{"id":5,"duration":1,"demand":[2,2]},{"id":6,"duration":0,"demand":[0,0]}],"capacity":[4,4]}}
```

For [job 3 with one successor missing](../../formats/psplib/cases/missing-successor/input.txt),
`precedence[2].successors[1]` is missing at the end of line 21. The next
job's number is untouched. The two headings share one reader for the
resource labels. Each use checks its own input. Neither creates a field.
