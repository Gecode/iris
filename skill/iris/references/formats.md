# Format library index

The Iris repository's `formats/` directory holds ready-made Iris 0.1 reader
specs for thirteen benchmark formats, six of them copied from Gecode 6.5.0's
examples and PSPLIB, CVRPLIB, WCNF, Taillard, QAPLIB, DIMACS graph coloring and OR-Library bin packing written for the repository, each with a README and test cases (`formats/<name>/<name>.iris` and
`formats/<name>/cases/*/input.txt`). Before writing a spec, look here for a
format with a similar shape and adapt its spec. The specs below are shown
as `iris fmt` formats them, each with a sample input and the data read.

| Format | Shape | Constructs worth copying |
|---|---|---|
| [DIMACS CNF](#dimacs-cnf) | Comment lines, a `p cnf` header, zero-terminated clauses | `comment`, `stop`, header `line`, sentinel `list` in a counted repeat |
| [TSPLIB](#tsplib) | `KEY : VALUE` header lines in any order, then data sections, `EOF` | `sections` with `optional` arms, layouts, `defined`, defaults with `let` |
| [TSPTW](#tsptw) | Count, square matrix, one record per node | `type` for a shared range, `as`/`each`, record checks |
| [Job shop](#job-shop) | Free text, a counts line, nested records; several instances | `instances`, `sections skip other` with a `last` arm to skip prose, nested repeats, `distinct` per record |
| [Sudoku](#sudoku) | `# size=N box=WxH` header, character grid; several puzzles | header pattern, `alphabet` with `blank`, `instances` |
| [Nonogram](#nonogram) | Keyword lines, comma-separated clue rows | `separators ","`, `list ... until eol`, ragged rows, row checks |
| [PSPLIB](#psplib) | Labelled header lines, fixed-order parts closed by asterisk lines, rows of counted width | `line` patterns with padding and `...`, `index`, a counted array per record, checks on one record through `as` |
| [CVRPLIB](#cvrplib) | TSPLIB-style `KEY : value` header, numbered rows per section, a depot list ended by `-1` | `sections until "EOF"`, optional arms with checks for the weight type, `index 1`, `list ... until -1`, `all(...)` over a list |
| [WCNF](#wcnf) | Weighted clauses ended by `0`, in two variants: a `p wcnf` header and a weight per clause, or `h` or a weight per clause and no header | `param` to choose a variant, `repeat until eof`, `let` per record, a `sum` comprehension that multiplies by a comparison |
| [Taillard](#taillard) | Several flow shop or job shop instances per file, each a label line, a numbers line, and labelled matrices | `instances` with a `sections` choice of `optional last` arms, `line` for label lines, `offset -1` for machines numbered from 1, `let name` for the catalog |
| [QAPLIB](#qaplib) | A size, then two square matrices of numbers separated by any white space, rows wrapped and blank lines between parts | Plain declarations `a[n][n]: int`, which read tokens across lines and blank lines |
| [DIMACS graph coloring](#dimacs-graph-coloring) | Comment lines anywhere, a `p edge` line, one `e u v` line per edge, optional `n node weight` lines after the edges | `comment`, a word capture checked against its spellings, a counted repeat of `line` patterns, `repeat until eof` of lines, `distinct` of a whole column in an `if` |
| [Bin packing](#bin-packing) | A problem count, then problems one after another, each an identifier line, a header line and one size per line, integers in some files and one-decimal numbers in others | a `line` before `instances`, a word capture as the instance's `name`, `num` for numbers that are integers or decimals, a check per record inside a counted repeat of lines |

The data from a spec copied from Gecode is what the corresponding Gecode
example reads, so a spec that replaces one must define the same names.

## DIMACS CNF

Reads the header and the declared number of clauses. Each clause is a list
ended by `0`, which is not stored. `stop "%"` ends the input at a SATLIB-style
`%` line, and `c` lines are comments.

```iris
format dimacs-cnf

comment "c"
stop "%" # SATLIB files end with "%" and "0"
line "p cnf {vars:0..gecode.int_max} {clauses:0..}"
repeat clauses {
  list clause: -vars..vars until 0 # the terminating 0 is not stored
}
```

```input
c Hand-made three-variable formula
p cnf 3 3
1 -2 0
2 3 -1 0
-3 0
```

```data
vars = 3
clauses = 3
clause = [[1, -2], [2, 3, -1], [-3]]
```

## TSPLIB

A TSP reader for explicit weight matrices in any TSPLIB layout and for
coordinates. The header keys may come in any order; each data section reads
the following lines. The `EOF` terminator is optional. `COMMENT` lines are
skipped by the `comment` setting. Note how `let` supplies a default for an
optional key and how `layout` takes the layout name from the input.

```iris
format tsplib

comment "COMMENT"
sections until "EOF" {
  "NAME : {name:rest}" optional
  "TYPE : {type:word}" optional
  "DIMENSION : {n:2..46340}"
  "EDGE_WEIGHT_TYPE : {edge_weight_type:word}" optional
  "EDGE_WEIGHT_FORMAT : {edge_weight_format:word}" optional
  "NODE_COORD_TYPE : {node_coord_type:word}" optional
  "DISPLAY_DATA_TYPE : {display_data_type:word}" optional
  "NODE_COORD_SECTION" optional {
    repeat n as nodes {
      node: int
      x: float
      y: float
    }
  }
  "EDGE_WEIGHT_SECTION" optional {
    if !defined(edge_weight_format) {
      let edge_weight_format = "FULL_MATRIX"
    }
    weight[n][n]: 0..gecode.int_max / n layout edge_weight_format
  }
  "DISPLAY_DATA_SECTION" optional {
    repeat n {
      display_node: int
      display_x: float
      display_y: float
    }
  }
}
if !defined(edge_weight_type) {
  let edge_weight_type = "EXPLICIT"
}

if edge_weight_type == "EXPLICIT" {
  check defined(weight) "no EDGE_WEIGHT_SECTION"
  check size(weight) == n "edge weights do not match DIMENSION"
} else {
  check edge_weight_type == "EUC_2D" ||
    edge_weight_type == "CEIL_2D" ||
    edge_weight_type == "ATT" ||
    edge_weight_type == "GEO"
    "EDGE_WEIGHT_TYPE must be EXPLICIT, EUC_2D, CEIL_2D, ATT, or GEO"
  check defined(x) "no NODE_COORD_SECTION"
  check size(nodes) == n "coordinates do not match DIMENSION"
  check x >= -1e9 && x <= 1e9 && y >= -1e9 && y <= 1e9 "coordinates must be between -1e9 and 1e9"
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
name = "handmade-euc-2d-five"
type = "TSP"
n = 5
edge_weight_type = "EUC_2D"
node_coord_type = "TWOD_COORDS"
node = [1, 2, 3, 4, 5]
x = [0.0, 3.0, 3.0, 0.0, 1.5]
y = [0.0, 0.0, 4.0, 4.0, 2.0]
```

## TSPTW

A count, an `n` by `n` travel-time matrix, then a time window per node. The
named type `time` bounds both fields; the record checks name the failing
node.

```iris
format tsptw

comment "#"
n: 2..1000
dist[n][n]: 0..gecode.int_max / 2 / n

type time = 0..gecode.int_max / 2
repeat n as nodes {
  each node
  ready: time
  due: time
}

check node.ready <= node.due "the time window of a node is invalid"
check nodes[0].ready == 0 "the depot (node 0) must open at time 0"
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
n = 3
dist = [[0, 2, 4], [3, 0, 2], [4, 3, 0]]
ready = [0, 2, 5]
due = [20, 8, 12]
```

## Job shop

OR-Library and JSPLIB job shop files. `sections skip other` skips free text
until the line with the two counts; that arm is `last`, and its body reads
the jobs. `instances` lets one file hold several instances, selected by
number or by the `instance NAME` line. `check distinct(job.machine)` runs
once per job.

```iris
format jobshop

comment "#" "+++"
instances {
  sections skip other {
    "instance {name:word}" optional
    "{n_jobs:1..} {n_machines:1..}" last {
      check n_jobs <= (gecode.int_max - 2) / 2 / n_machines "there are too many jobs and machines"

      repeat n_jobs as jobs {
        each job
        repeat n_machines as steps {
          each step
          machine: 0..<n_machines
          duration: 0..
        }
      }
    }
  }

  check distinct(job.machine) "a job uses a machine twice; each job must use every machine once"
  check sum(j in jobs: sum(j.duration)) <= gecode.int_max "the total duration is too large"
}
```

```input instance=handmade-or
Hand-made OR-Library style file
+++++++++++++++++++++++++++++
instance handmade-or
+++++++++++++++++++++++++++++
Three jobs on three machines
3 3
0 2 1 3 2 1
1 1 2 4 0 2
2 3 0 1 1 2
```

```data
name = "handmade-or"
n_jobs = 3
n_machines = 3
machine = [[0, 1, 2], [1, 2, 0], [2, 0, 1]]
duration = [[2, 3, 1], [1, 4, 2], [3, 1, 2]]
```

## Sudoku

A header line with the size and box shape, then an `n` by `n` grid. The
alphabet maps `1`–`9` and `A`–`Z` to 1–35 (and `0` to 36), and `.` to 0.

```iris
format sudoku

instances {
  line "# size={n:1..} box={box_width:1..}x{box_height:1..}"
  cells[n][n]: alphabet "123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0" blank "."

  check box_width * box_height == n "boxes must tile the grid"
  check max(cells) <= n "a value is larger than the size of the grid"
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
n = 4
box_width = 2
box_height = 2
cells = [[1, 0, 0, 4], [0, 4, 1, 0], [0, 1, 4, 0], [4, 0, 0, 1]]
```

## Nonogram

Keyword lines in any order. Clues are comma-separated, one row or column per
line, so `separators ","` plus `list ... until eol` gives ragged rows. A row
with no filled cells is written `0`, which keeps the line nonempty. The row
checks use `sum(row)` and `count(row)`, which in a check mean one row at a
time.

```iris
format nonogram

separators ","
sections skip other {
  "width {width:1..}"
  "height {height:1..}"
  "rows" {
    repeat height as rows {
      list row: 0.. until eol
    }
  }
  "columns" {
    repeat width as cols {
      list col: 0.. until eol
    }
  }
}

check height <= 1000000 / width "the board must have at most a million fields"
check size(rows) == height && size(cols) == width
  "the numbers of rows and columns differ from the board size"
check count(row) <= 1 || min(row) > 0 "a 0 must be the only clue of its row"
check count(col) <= 1 || min(col) > 0 "a 0 must be the only clue of its column"
check sum(row) + count(row) - 1 <= width "the clues of a row do not fit into the width of the board"
check sum(col) + count(col) - 1 <= height
  "the clues of a column do not fit into the height of the board"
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
width = 5
height = 5
row = [[1, 1], [1, 1], [1], [1, 1], [1, 1]]
col = [[1, 1], [1, 1], [1], [1, 1], [1, 1]]
```

## PSPLIB

The single-mode RCPSP files of PSPLIB (`.sm`). The parts come in a fixed
order, so the spec is a sequence of `line` statements; pattern blanks absorb
the padding before each colon, and `"*..."` matches the asterisk lines.
Each precedence row counts its successors, so a counted array in the repeat
gives a ragged `successor`. `index 1` checks the job numbers. A check on
one record, such as the supersink, goes through the record list:
`jobs[n_jobs - 1].n_successors`. A total over a field in a check needs a
comprehension, `sum(d in duration: d)`, because `sum(duration)` would lift
to one record.

```iris
format psplib

line "*..."
line "file with basedata : {basedata:word}"
line "initial value random generator : {seed:int}"
line "*..."
line "projects : {:1..1}"
line "jobs (incl. supersource/sink ) : {n_jobs:3..}"
line "horizon : {horizon:0..}"
line "RESOURCES"
line "- renewable : {n_renewable:0..} R"
line "- nonrenewable : {n_nonrenewable:0..} N"
line "- doubly constrained : {n_doubly:0..} D"
line "*..."
line "PROJECT INFORMATION:"
line "pronr. #jobs rel.date duedate tardcost MPM-Time"
line "{:1..1} {n_project_jobs:int} {release_date:0..} {due_date:0..} {tardiness_cost:0..} {mpm_time:0..}"
check n_project_jobs == n_jobs - 2
  "#jobs must be the number of jobs without the supersource and the supersink"

line "*..."
line "PRECEDENCE RELATIONS:"
line "jobnr. #modes #successors successors"
repeat n_jobs as jobs {
  each job
  index 1
  _: 1..1
  n_successors: 0..n_jobs - 1
  successor[n_successors]: 2..n_jobs
}
check distinct(job.successor) "a job lists a successor twice"
check jobs[n_jobs - 1].n_successors == 0 "the supersink must have no successors"

line "*..."
line "REQUESTS/DURATIONS:"
line "jobnr. mode duration ..."
line "-..."
let n_resources = n_renewable + n_nonrenewable + n_doubly
repeat n_jobs as requests {
  index 1
  _: 1..1
  duration: 0..
  request[n_resources]: 0..
}
check requests[0].duration == 0 && requests[n_jobs - 1].duration == 0
  "the supersource and the supersink must have duration 0"
check sum(d in duration: d) <= gecode.int_max "the total duration is too large"

line "*..."
line "RESOURCEAVAILABILITIES:"
line "..."
capacity[n_resources]: 0..
line "*..."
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
basedata = "handmade1.bas"
seed = 4711
n_jobs = 6
horizon = 10
n_renewable = 2
n_nonrenewable = 0
n_doubly = 0
n_project_jobs = 4
release_date = 0
due_date = 7
tardiness_cost = 3
mpm_time = 7
n_successors = [2, 1, 2, 1, 1, 0]
successor = [[2, 3], [4], [4, 5], [6], [6], []]
n_resources = 2
duration = [0, 3, 2, 4, 1, 0]
request = [[0, 0], [2, 1], [1, 3], [3, 0], [2, 2], [0, 0]]
capacity = [4, 4]
```

## CVRPLIB

The capacitated vehicle routing files of CVRPLIB (`.vrp`), in TSPLIB's
keyword layout. The header is a `sections` statement, as in TSPLIB; pattern
blanks also match no space, so `EDGE_WEIGHT_FORMAT: LOWER_ROW` matches.
`EDGE_WEIGHT_TYPE` decides which section the file needs, so both are
optional arms and checks after the statement require the right one. Rows
start with their node number, which `index 1` checks. `list depot: 1..n
until -1` reads the depot list and drops the `-1`. A check on the demand of
each depot looks it up through the record list: `demands[d - 1].demand`.
Name a repeat whose fields a check lifts over (`as nodes`), so a failure
names the record list.

```iris
format cvrplib

sections until "EOF" {
  "NAME : {name:rest}" optional
  "COMMENT : {comment:rest}" optional
  "TYPE : CVRP"
  "DIMENSION : {n:2..46340}"
  "CAPACITY : {capacity:1..}"
  "EDGE_WEIGHT_TYPE : {edge_weight_type:word}"
  "EDGE_WEIGHT_FORMAT : {edge_weight_format:word}" optional
  "DISPLAY_DATA_TYPE : {display_data_type:word}" optional
  "NODE_COORD_SECTION" optional {
    repeat n as nodes {
      index 1
      x: float
      y: float
    }
  }
  "EDGE_WEIGHT_SECTION" optional {
    if !defined(edge_weight_format) {
      let edge_weight_format = "FULL_MATRIX"
    }
    weight[n][n]: 0..gecode.int_max / n layout edge_weight_format
  }
  "DEMAND_SECTION" {
    repeat n as demands {
      index 1
      demand: 0..
    }
  }
  "DEPOT_SECTION" {
    list depot: 1..n until -1
  }
}

if edge_weight_type == "EXPLICIT" {
  check defined(weight) "EXPLICIT needs an EDGE_WEIGHT_SECTION"
} else {
  check edge_weight_type == "EUC_2D" "EDGE_WEIGHT_TYPE must be EXPLICIT or EUC_2D"
  check defined(x) "EUC_2D needs a NODE_COORD_SECTION"
  check x >= -1e9 && x <= 1e9 && y >= -1e9 && y <= 1e9 "coordinates must be between -1e9 and 1e9"
}
check demand <= capacity "a demand exceeds CAPACITY"
check size(depot) >= 1 "DEPOT_SECTION lists no depot"
check distinct(depot) "DEPOT_SECTION lists a depot twice"
check all(d in depot: demands[d - 1].demand == 0) "a depot must have demand 0"
```

```input
NAME : handmade-n6-k2
COMMENT : (hand-made sample, No of trucks: 2)
TYPE : CVRP
DIMENSION : 6
EDGE_WEIGHT_TYPE : EUC_2D 
CAPACITY : 10
NODE_COORD_SECTION 
 1 50 50
 2 20 70
 3 35 85
 4 80 60
 5 75 20
 6 40.5 15
DEMAND_SECTION 
1 0
2 4
3 5
4 6
5 3
6 2
DEPOT_SECTION 
 1  
 -1  
EOF 
```

```data
name = "handmade-n6-k2"
comment = "(hand-made sample, No of trucks: 2)"
n = 6
edge_weight_type = "EUC_2D"
capacity = 10
x = [50.0, 20.0, 35.0, 80.0, 75.0, 40.5]
y = [50.0, 70.0, 85.0, 60.0, 20.0, 15.0]
demand = [0, 4, 5, 6, 3, 2]
depot = [1]
```

## WCNF

Weighted MaxSAT instances of the MaxSAT Evaluations, in DIMACS CNF's
clause layout with a weight before each clause. The 2021 variant starts
with `p wcnf vars clauses top` and gives a hard clause the weight `top`;
the 2022 variant has no p line and starts a hard clause with `h`. A spec
cannot test whether the first line is a p line without consuming it, so
the parameter `variant` chooses; `--param variant=2021` selects the old
one. The first token of a 2022 clause is `h` or a number, so only `word`
reads it, and the weight stays text. `let hard = ...` in the repeat gives
a flag column in both variants. A comprehension has no filter, so the sum
of the soft weights multiplies each weight by a comparison.

```iris
format wcnf

comment "c"
# The MaxSAT Evaluations use two variants: since 2022 a hard clause starts
# with "h" and there is no p line; until 2021 a "p wcnf" line gives top, the
# weight of a hard clause.
param variant = "2022"
if variant == "2022" {
  repeat until eof {
    weight_text: word # "h" or a soft clause's weight, which 0.1 cannot check
    list clause: -gecode.int_max..gecode.int_max until 0
    let hard = weight_text == "h"
  }
} else {
  check variant == "2021" "variant must be 2022 or 2021"
  line "p wcnf {vars:0..gecode.int_max} {clauses:0..} {top:1..}"
  repeat clauses {
    weight: 1..top
    list clause: -vars..vars until 0
    let hard = weight == top
  }
  check sum(w in weight: (w < top) * w) < top "top must exceed the sum of the soft weights"
}
```

```input variant=2021
c Hand-made sample in the 2021 variant
p wcnf 3 4 10
10 1 2 -3 0
5 -1 0
10 -2 3 0
4 2 0
```

```data
variant = "2021"
vars = 3
clauses = 4
top = 10
weight = [10, 5, 10, 4]
clause = [[1, 2, -3], [-1], [-2, 3], [2]]
hard = [1, 0, 1, 0]
```

## Taillard

Taillard's flow shop and job shop benchmarks, several instances per file.
Each instance starts with a label line that names the problem, then a line
of counts, seeds and bounds, then a labelled matrix (flow shop: one row
per machine) or two (job shop: `Times` and `Machines`, one row per job,
machines numbered from 1). Two `optional last` arms of a `sections`
statement inside `instances` choose the problem by its label line, and the
remaining label lines are plain `line` statements. A check over the job
shop records sits inside that arm, as `job` is undefined after the
statement in a flow shop instance. `name` is the seed, so the catalog
lists seeds; an integer selector is an ordinal, so select by position.

```iris
format taillard

# Taillard's files hold several instances. The label line before the counts
# tells a flow shop instance from a job shop one.
instances {
  sections {
    "number of jobs, number of machines, initial seed, upper bound and lower bound :" optional last {
      line "{n_jobs:1..} {n_machines:1..} {seed:int} {upper_bound:int} {lower_bound:int}"
      let name = seed
      line "processing times :"
      # One row per machine, one column per job
      duration[n_machines][n_jobs]: 0..
    }
    "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound" optional last {
      line "{n_jobs:1..} {n_machines:1..} {time_seed:int} {machine_seed:int} {upper_bound:int} {lower_bound:int}"
      let name = time_seed
      line "Times"
      duration[n_jobs][n_machines]: 0..
      line "Machines"
      repeat n_jobs as jobs {
        each job
        machine[n_machines]: 1..n_machines offset -1
      }
      check distinct(job.machine) "a job uses a machine twice; each job must use every machine once"
    }
  }

  check lower_bound <= upper_bound "the lower bound exceeds the upper bound"
  check sum(duration) <= gecode.int_max "the total duration is too large"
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
n_jobs = 3
n_machines = 3
time_seed = 4321
machine_seed = 8765
upper_bound = 14
lower_bound = 11
name = 4321
duration = [[3, 2, 4], [2, 5, 1], [4, 3, 2]]
machine = [[0, 1, 2], [1, 2, 0], [2, 0, 1]]
```

## QAPLIB

Quadratic assignment instances: the size `n`, then the n×n matrices A and
B. Numbers are separated by any white space; some files wrap each matrix
row over several lines and put blank lines between the parts, others put
one row per line with no blank lines. Declarations read tokens across line
ends and blank lines, so three statements read every layout, and the
trailing-input check rejects a size smaller than the matrices.

```iris
format qaplib

# A QAPLIB instance is the size n, then the n x n matrices A and B; QAPLIB
# says only that one is the flow matrix and the other the distance matrix.
# Numbers are separated by any white space, so a matrix row may span lines.
n: 1..
a[n][n]: int
b[n][n]: int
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
n = 5
a = [[0, 2, 4, 6, 8], [2, 0, 2, 4, 6], [4, 2, 0, 2, 4], [6, 4, 2, 0, 2], [8, 6, 4, 2, 0]]
b = [[0, 5, 1, 0, 3], [5, 0, 2, 7, 0], [1, 2, 0, 4, 6], [0, 7, 4, 0, 1], [3, 0, 6, 1, 0]]
```

## DIMACS graph coloring

Graph coloring instances in the format of the Second DIMACS Challenge, as
in the COLOR benchmarks: comment lines anywhere, a problem line
`p edge nodes edges` (COLOR04 writes `p edges`), one `e u v` line per edge,
and, in multicoloring files, `n node weight` lines after the edges. The
counted repeat of `line` patterns rejects a missing or extra edge line
where the count goes wrong. Some files list every edge in both directions
and count both; the spec keeps edges as read. In a check `node` would lift
to one record, so `distinct(node)` is tested in an `if`, where the name is
the whole column. A node without an `n` line has weight 1; the host fills
that in.

```iris
format dimacs-col

comment "c" # comment lines may come anywhere, also among the edges
line "p {format} {nodes:0..} {edges:0..}"
check format == "edge" || format == "edges" "the problem line must be p edge or p edges"
# One line per edge; files that list each edge in both directions count
# both lines, and self-loops and repeated edges are kept as read.
repeat edges {
  line "e {u:1..nodes} {v:1..nodes}"
}
# Multicoloring files end with node lines: node needs weight colors, and a
# node without a line needs one.
repeat until eof {
  line "n {node:1..nodes} {weight:1..}"
}
# A check would lift node to one record, where distinct always holds, so the
# whole column is tested outside the check.
if !distinct(node) {
  check 0 "a node has two n lines"
}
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
format = "edges"
nodes = 4
edges = 8
u = [1, 2, 1, 3, 2, 3, 3, 4]
v = [2, 1, 3, 1, 3, 2, 4, 3]
node = [1, 2, 4]
weight = [2, 3, 2]
```

## Bin packing

One-dimensional bin packing problems from OR-Library (binpack1 to
binpack8): the number of problems, then for each problem an identifier
line such as ` u120_00 `, a line with the bin capacity, the number of items
and the number of bins in the best known solution, and one item size per
line. The identifier is `name`, so a caller selects a problem by it and the
catalog lists it; identifiers start with a letter, so they never read as
ordinals. The uniform files write integers and the triplet files one
decimal, such as `36.6`, so `capacity` and `size` are `num`: `int` from one
class and `float` from the other. `sum` and `*` take integers only, so the
spec cannot check that the items fit in the best known number of bins, and
an `instances` block reads to the end of the input, so the problem count is
read but not checked.

```iris
format binpack

# A file starts with the number of problems; each problem is an instance.
line "{problems:1..}"
instances {
  # The identifier, such as u120_00, is the instance's name.
  line "{name}"
  # The triplet files write the capacity and the sizes with one decimal, so
  # both are num: int in the uniform files and float in the triplet files.
  line "{capacity:num} {n_items:1..} {best_bins:1..n_items}"
  repeat n_items {
    line "{size:num}"
    check size > 0 && size <= capacity "an item must be larger than 0 and fit in a bin"
  }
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
problems = 1
name = "t6_00"
capacity = 100.0
n_items = 6
best_bins = 2
size = [36.6, 25.4, 49.2, 37.5, 25.9, 25.4]
```
