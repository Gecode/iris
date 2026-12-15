# Thirteen formats in the proposed language

These are design examples. The [format library](../../formats/README.md)
still contains the executable Iris 0.1 reader specs. Each heading links to
its source, scope and sample files. Each block below stands alone. The
checks describe the format. A solver with smaller limits can add bounds
from its own library.

## [QAPLIB](../../formats/qaplib/)

```iris
n: int >= 1
a: matrix[n, n] int wrapped
b: matrix[n, n] int wrapped
```

Compare [wrapped rows](../../formats/qaplib/cases/wrapped-rows/input.txt)
and [a short row](../../formats/qaplib/cases/short-row/input.txt).
In the latter, row 2 takes `7` from the next line. The first detectable
error is the extra `2` on that line. No reader can infer the missing
cell's intended position from whitespace alone.

## [DIMACS CNF](../../formats/dimacs-cnf/)

```iris
comment "c"
stop "%"
type Count = int >= 0
line "p cnf {vars:Count} {n:Count}"
clauses: [n] [until 0] int in -vars..vars
```

For `p cnf 3 3\n1 -3\n2 0 0 3 0`, the clauses are `[[1,-3,2],[],[3]]`.
The first crosses a line. The second ends immediately. A missing zero
at end of input is an error even if every literal is in range.

## [TSP with time windows](../../formats/tsptw/)

```iris
comment "#"
n: int in 2..1000
dist: matrix[n, n] int >= 0
type Time = int >= 0
nodes: [n] line {
  ready: Time
  due: Time
  check ready <= due at due "window closes before it opens"
}
check nodes[0].ready == 0 "depot must open at zero"
```

[The reversed window](../../formats/tsptw/cases/reversed-window/input.txt)
fails at `nodes[1].due`, the `2` on line 6. The line boundary is a
deliberate restriction for this profile.

## [Job shop](../../formats/jobshop/)

```iris
comment "#" "+++"
type Count = int >= 1
instances key name {
  sections until "{n_jobs:Count} {n_machines:Count}" skip other {
    optional name: "instance" word
  }
  jobs: [n_jobs] line {
    steps: [n_machines] {
      machine: int in 0..<n_machines
      duration: int >= 0
    }
    check distinct(steps.machine) "a job uses a machine twice"
  }
}
```

The description and separators in the [OR-Library sample](../../formats/jobshop/cases/or-library/input.txt)
precede the two counts. A line starting with an integer commits to the
counts. This profile rejects prose that starts with an integer. In the
[JSPLIB sample](../../formats/jobshop/cases/jsplib/input.txt) the instance
has no name. It is still selectable by ordinal.

## [DIMACS graph colouring](../../formats/dimacs-col/)

```iris
comment "c"
type Kind = one of "edge" | "edges"
type Count = int >= 0
line "p {_:Kind} {nodes:Count} {n:Count}"
type Node = int in 1..nodes
sections until eof {
  many edges: "e" { u: Node, v: Node }
  many weights: "n" { node: Node, weight: int >= 1 }
}
check size(edges) == n "wrong number of edges"
check distinct(weights.node) "two weights for one node"
```

Edges and weights may interleave. Both arrays keep their own input order.
The data stays sparse. The consuming model supplies 1 for an unlisted node.
The repeated-node check sees the entire column.

## [Sudoku](../../formats/sudoku/)

```iris
type Size = int in 1..36
instances {
  line "# size={n:Size} box={width:Size}x{height:Size}"
  check width * height == n "wrong box area"
  cells: [n] line chars ".123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0" as indices from 0
  check all(row in cells: size(row) == n) "wrong row width"
  check all(row in cells: all(cell in row: cell <= n)) "digit too large"
}
```

The dot is symbol zero. The final character `0` means 36. A short row
cannot take a digit from its neighbour.

## [Bin packing](../../formats/binpack/)

```iris
type Count = int >= 1
type Tenths = scaled 1 > 0
private problems: line Count
instances problems key name {
  name: line word
  line "{capacity:Tenths} {n:Count} {best_bins:Count}"
  check best_bins <= n "more bins than items"
  sizes: [n] line Tenths
  check all(s in sizes: s <= capacity) "item does not fit"
  check sum(sizes) <= best_bins * capacity "too much for the stated bins"
}
```

The triplet sample gives capacity 1000 and sizes totalling 2000, in
tenths. The uniform files use the same unit. The number of problems now
controls how many instances must be present. The
[oversized item](../../formats/binpack/cases/oversized-item/input.txt)
is a check failure, so a catalog can still list the next problem.

## [Nonogram](../../formats/nonogram/)

```iris
separators ","
type Size = int >= 1
sections until eof skip other {
  width: "width" | "columns" Size
  height: "height" | "rows" Size
  rows: after "rows"
    [height] line [] int >= 0
  cols: after "columns"
    [width] line [] int >= 0
}
check height <= 1000000 / width "board too large"
check all(r in rows: size(r) == 1 || (size(r) > 1 && min(r) > 0)) "bad row clues"
check all(c in cols: size(c) == 1 || (size(c) > 1 && min(c) > 0)) "bad column clues"
check all(r in rows: sum(r) + size(r) - 1 <= width) "row does not fit"
check all(c in cols: sum(c) + size(c) - 1 <= height) "column does not fit"
```

A bare `rows` starts the body. `rows 5` supplies the height. `rows five`
fails as a bad height even with `skip other`. A single zero is valid.
An empty clue line is a rejected row. No subsequent check needs to call
`min` on an empty array.

## [WCNF](../../formats/wcnf/)

```iris
comment "c"
type Weight = bigint in 1n..<9223372036854775808n
formula: choice {
  "p" => legacy {
    expect "wcnf"
    vars: int >= 0
    n: int >= 0
    top: bigint >= 1n
    clauses: [n] {
      weight: Weight
      literals: [until 0] int in -vars..vars
      let hard = weight == top
      check weight <= top "weight above top"
    }
    check sum(c in clauses where !c.hard: c.weight) < top "soft weights reach top"
    check sum(clauses.weight) < 18446744073709551615n "total weight too large"
  }
  otherwise => current {
    clauses: [] {
      cost: choice {
        "h" => hard {}
        otherwise => soft { weight: Weight }
      }
      literals: [until 0] int
    }
    check sum(c in clauses where c.cost is soft: c.cost.weight) < 18446744073709551615n "total weight too large"
  }
}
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

```iris
type Count = int >= 1
instances key shop.seed {
  shop: choice line {
    "number of jobs, number of machines, initial seed, upper bound and lower bound :" => flow {
      line "{jobs:Count} {machines:Count} {seed:int} {upper:int} {lower:int}"
      line "processing times :"
      duration_by_machine: [machines] line [jobs] int >= 0
    }
    "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound" => job {
      line "{jobs:Count} {machines:Count} {seed:int} {machine_seed:int} {upper:int} {lower:int}"
      line "Times"
      duration_by_job: [jobs] line [machines] int >= 0
      line "Machines"
      order: [jobs] line [machines] int in 1..machines subtract 1
      check all(row in order: distinct(row)) "machine repeated"
    }
  }
  check shop.lower <= shop.upper "bounds reversed"
}
```

Use different names for the two axis orders so the host must inspect
the tag to get durations. Both arms share the key and bounds. A seed of 5678 is a key even though it consists of digits.

## [TSPLIB](../../formats/tsplib/)

```iris
type Metric = one of "EXPLICIT" | "EUC_2D" | "CEIL_2D" | "ATT" | "GEO"
type Coord = float in -1e9..1e9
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
  n: "DIMENSION :" int >= 2
  metric: "EDGE_WEIGHT_TYPE :" Metric default "EXPLICIT"
  packing: "EDGE_WEIGHT_FORMAT :" Packing default "FULL_MATRIX"
  optional coord_type: "NODE_COORD_TYPE :" word
  optional display_type: "DISPLAY_DATA_TYPE :" word
  required when metric != "EXPLICIT" nodes: after "NODE_COORD_SECTION"
    keyed n by id from 1 line { id: int, x: Coord, y: Coord }
  required when metric == "EXPLICIT" weights: after "EDGE_WEIGHT_SECTION"
    matrix[n, n] int >= 0 layout packing
  optional display: after "DISPLAY_DATA_SECTION"
    keyed n by id from 1 line { id: int, x: float, y: float }
}
```

`nodes` and `display` can each use `id`, `x` and `y`. A matrix before its
dimension is an order error. A late packing declaration cannot reinterpret
a matrix already read. The dependencies follow directly
from the names used in the body.

## [CVRPLIB](../../formats/cvrplib/)

```iris
type Metric = one of "EXPLICIT" | "EUC_2D"
type Coord = float in -1e9..1e9
type Packing = layouts {
  "FULL_MATRIX" => full
  "LOWER_ROW" => lower by rows
}
sections until "EOF" {
  optional name: "NAME :" rest
  many comments: "COMMENT :" rest
  _: "TYPE :" one of "CVRP"
  n: "DIMENSION :" int >= 2
  capacity: "CAPACITY :" int >= 1
  metric: "EDGE_WEIGHT_TYPE :" Metric
  packing: "EDGE_WEIGHT_FORMAT :" Packing default "FULL_MATRIX"
  optional display_type: "DISPLAY_DATA_TYPE :" word
  required when metric == "EUC_2D" nodes: after "NODE_COORD_SECTION"
    keyed n by id from 1 line { id: int, x: Coord, y: Coord }
  required when metric == "EXPLICIT" weights: after "EDGE_WEIGHT_SECTION"
    matrix[n, n] int >= 0 layout packing
  demands: after "DEMAND_SECTION"
    keyed n by id from 1 line { id: int, amount: int >= 0 }
  depots: after "DEPOT_SECTION"
    [until -1] int in 1..n
}
check all(d in demands: d.amount <= capacity) "demand over capacity"
check size(depots) > 0 && distinct(depots) "need distinct depots"
check all(d in depots: demands[d - 1].amount == 0) "depot has demand"
```

This profile lists the two packings used by the examples. The other
seven TSPLIB entries can be added verbatim. With demand rows in reverse
order, `demands[0]` still has ID 1. The last check can blame that row
even when the depot list came later.

## [PSPLIB](../../formats/psplib/)

```iris
type Count = int >= 0
line of "*"
line "file with basedata : {basedata:word}"
line "initial value random generator : {seed:int}"
line of "*"
line "projects : 1"
line "jobs (incl. supersource/sink ) : {jobs:Count}"
check jobs >= 3 "project needs a job"
line "horizon : {horizon:Count}"
line "RESOURCES"
line "- renewable : {renewable:Count} R"
line "- nonrenewable : {nonrenewable:Count} N"
line "- doubly constrained : {doubly:Count} D"
private let resources = renewable + nonrenewable + doubly
line of "*"
line "PROJECT INFORMATION:"
line "pronr. #jobs rel.date duedate tardcost MPM-Time"
line "1 {actual:Count} {release:Count} {due:Count} {cost:Count} {mpm:Count}"
check actual == jobs - 2 "wrong job count"
line of "*"
line "PRECEDENCE RELATIONS:"
line "jobnr. #modes #successors successors"
precedence: [jobs as i] line {
  id: int
  check id == i + 1 "wrong job number"
  expect "1"
  private n: int in 0..jobs - 1
  successors: [n] int in 2..jobs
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
_: line {
  expect "jobnr."
  expect "mode"
  expect "duration"
  _: ResourceLabels
}
line of "-"
requests: [jobs as i] line {
  id: int
  check id == i + 1 "wrong job number"
  expect "1"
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

For [job 3 with one successor missing](../../formats/psplib/cases/missing-successor/input.txt),
`precedence[2].successors[1]` is missing at the end of line 21. The next
job's number is untouched. The two headings share one reader for the
resource labels. Each use checks its own input. Neither creates a field.
