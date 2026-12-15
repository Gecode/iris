# 0015. Line blocks for reads confined to one line

## Status

Proposed, 2026-11-03. Revised proposal, 2026-12-15, for
[Iris 1.0](../../PLAN.md#10-toward-iris-10). Review together with
[ADR 0013](0013-raw-lines-and-character-matrices.md).

## Points for maintainer review

The brief settles that blank physical rows count, local and global blank
handling are distinct, named readers preserve input requirements, bare
line patterns and blocks expose the same fields, and open iterations must
advance. Iris 1.0 has no compatibility requirement with 0.1
([ADR 0018](0018-no-compatibility-requirement-for-1-0.md)).

Approve the remaining details proposed in the [draft](../../spec/1.0/reading.md):

- Finish only a partially used line before selecting the next physical
  line, rejecting its first extra token. Require the selected line to be
  exhausted except for separators.
- Infer an open repetition's starting mode locally from its first input
  operation. Reject ambiguous starts and nested line operations through
  aliases, even under a zero count.
- Require a blank delimiter for `[until blank]`. Apply comment and stop
  prefixes before every unbounded line selection, including raw text.
- Use strict rows for the profiles below where a row has a fixed physical
  boundary. Keep explicit wrapped and free-token readers for other layouts.

This proposal and ADR 0013 replace their earlier bodies. They add no 1.0
runtime work. The rules below follow proposed ADRs
[0021](0021-resource-limits.md), [0022](0022-readers-and-data.md) and
[0023](0023-format-decisions.md), and the [triage](../1.0-triage.md).

## Context

A missing PSPLIB successor must fail on its own row. QAPLIB rows may wrap,
so a physical break cannot always end a row. DIMACS clauses end at zero,
and nonogram clue lines may be empty. One cursor model must express each
boundary without using a failed element read to guess where to stop.

This ADR owns line selection, bounded reading, repetition and their
interaction with sections and host limits. ADR 0013 owns raw text and
character rows. The [format library](../../formats/README.md) supplies the
input evidence. Its executable reader specs still use Iris 0.1.

## Proposal

### Physical lines and the cursor

Input is valid UTF-8. Remove one initial BOM while retaining original byte
positions. LF ends a physical line. A CR immediately before LF belongs to
the break. A lone CR is data, including at the end of the file. A nonempty
final suffix is one line. Empty input has no lines, `x\n` has one and
`x\n\n` has two. There is no phantom line after a final LF. Validate each
physical line before using it, including ignored comments. A stop line
ends logical input, but its physical tail must still be valid UTF-8.

A token is a maximal run excluding spaces, tabs, line breaks and any
additional scalars in `separators`. Token readers skip separators and can
cross lines. No conversion splits a token to make it fit.
After the last reader, accept trailing separators, breaks and comment
lines, or fail on the first extra token. A successful read exhausts the file.

Every switch to line mode starts at a physical line boundary. If a token
reader partly consumed the current line, accept only its remaining
separators and break, or fail on its first extra token. Finish only that
line. At the start of input or immediately after a break, select the line
there, even if blank. The same rule governs `line`, section dispatch,
`choice line` and lookahead for a line repetition.

At unbounded physical line boundaries, recognize `comment` and `stop`
prefixes after horizontal padding. Comments consume whole lines. A stop
prefix ends logical input. Empty prefixes and overlapping comment and stop
prefixes are source errors. There are no inline comments. These settings
apply before raw reads too. Within a bounded line they do not apply.

A blank line is empty or contains only spaces and tabs. Additional token
separators do not make a physical line blank. By default a blank line
counts. `skip blank lines` finishes a partly used line as above, then
consumes only the blank run at this boundary, leaving the next data line
untouched. It does not change later row handling. `ignore blank lines`
applies at every boundary, including before lookahead, dispatch and
`line raw`. Original line numbers never change. Reject its combination
with `[until blank]`, including through a named reader.

### Reader forms and placement

The [recognition grammar](../../spec/1.0/grammar.lark) supplies the complete
syntax. R below is a reader and T is a token scalar reader.

| Form | Consumption and result |
|---|---|
| `line R` | Select one physical line, confine R to it, require exhaustion except for separators and consume its break if present. Return R's value. A required line at logical end is missing input. |
| `line "pattern"`, `line { ... }` | Bare statements add their captures or fields directly to the enclosing record after success. `header: line ...` adds one record level. Local type names stay local. |
| `line of "*"` | After trimming spaces and tabs, require one or more copies of exactly one specified Unicode scalar. `* note` fails. No field is added. |
| `[n] R`, `[n as i] R` | Evaluate a nonnegative int count once, then read exactly n values. i is a local zero-based index. Zero yields an empty array without evaluating R's bounds. |
| `[0..] R` | Read and validate an anonymous int count, then read that many values. A bare name in brackets always refers to a value, so `[Count] R` cannot invoke `type Count = 0..`. |
| `[] R` | Test for a next item before each element. Stop at logical end, or at the bounded line end inside `line`. An invalid element fails. |
| `[until blank] R` | R must read whole lines. Before each element, test the next physical line. Consume one blank delimiter and stop. Missing delimiter at logical end fails. |
| `[until s] T` | Convert one token using T's base conversion, test equality before bounds or adjustment, and consume and omit a matching sentinel. A missing sentinel fails, including at a bounded line end. |
| `matrix[r, c] T` | Read r rows of c numeric values as free tokens. Retain both dimensions, including c when r is zero. |
| `matrix[r, c] T strict` | Read exactly one physical line per row. With zero columns, require an empty row for each of the r lines. |
| `matrix[r, c] T wrapped` | Start each nonempty row on a fresh nonblank line, skipping blank lines. Read c tokens across lines, then exhaust the last line used except for separators. Zero columns consume nothing. |

Token sentinels are int, bigint or string literals. T must expand to int,
bigint or word, possibly bounded. There is no floating sentinel or raw-line
string sentinel. Numeric equality means `+00` terminates `[until 0] int`.
A sentinel such as −1 can be outside the element range. A missing sentinel
never becomes successful exhaustion.

Inside `line`, token reads, blocks, checks, expressions, conditionals,
counted arrays, token choices and token sentinel arrays share that line's
end. `[] T` may return empty there. `rest` reads the remaining suffix,
trimming outer spaces and tabs. `raw` and `chars` require the start of the
bounded line, as defined in ADR 0013.

Reject operations that select another physical line inside a bounded line:
nested `line`, patterns, `line of`, sections, `choice line`, keyed line
rows, strict or wrapped matrices and blank-line skips or delimiters.
Check placement through every named reader, conditional arm and zero-count
use before input. Given `type Row = line [n] int`, `row: Row` is legal
outside a bounded line and `row: line Row` is not, even for n = 0.
Settings and `instances` belong at top level. Inside a bounded line,
`[]` ranges over tokens only, so reject `[] raw` and `[] chars`.

For example, both headers expose `vars` and n at the same paths.
Naming either `header` changes those paths to `header.vars` and `header.n`.

```iris
line "p cnf {vars:0..} {n:0..}"
```

```iris
line { expect "p", expect "cnf", vars: 0.., n: 0.. }
```

### Local termination and progress

Classify the first input operation of an open repetition before reading:

| Starts with a token | Starts at a physical line boundary |
|---|---|
| Scalar token, free-token matrix, token choice, token sentinel array | Line reader or pattern, keyed row, sections header, line choice, blank-line skip or delimiter, strict or wrapped matrix |

Follow named readers and block statements past nonreading declarations,
`let` and checks. A count expression inherits its element's starting mode.
An inline count range starts with its count token. Both conditional arms
must agree. Reject a missing or ambiguous start and require an explicit
count or line wrapper. This classification depends only on the reader at
this use. It never searches the program for bindings named `eof` or
`blank`. Those terminator spellings have their grammatical meanings.

A token eof test looks past separators. A line eof test keeps blank lines
unless the global setting removes them. Lookahead leaves the next item
untouched. Once an element starts, all its failures remain failures.

Progress is a separate rule. Every successful open body must advance
beyond its entry cursor before the next iteration starts. Boundary
lookahead contributes no progress. Neither does reaching end of input.
Consuming an empty physical line advances. A zero-count reader may produce
no progress inside an open repetition. Counted readers may produce empty values. The same
rules apply to uncounted `instances` and to discarded reads.

```iris
enabled: 0..1
rows: [] [enabled] int
```

On `0 7`, the lookahead sees 7 but the first row consumes nothing, so
reading fails for no progress. On `1 7`, rows is `[[7]]`. In contrast,
`rows: [] [0..] int` on `0` yields `[[]]` because the count token advances.

### Section and choice boundaries

Follow ADR 0023 and the [draft section rules](../../spec/1.0/reading.md#sections).
An inline payload is bounded to the remainder of its header line. An
`after` arm starts after the complete header and its break. When its token
body ends, finish only that partially consumed line before dispatching
another header. Extra content on it fails before the next header is read.

Test a section terminator before dispatch. Commit to its literal first
word or initial integer spelling, then validate the remaining captures.
`skip other` consumes one unknown line and retries dispatch. It cannot
hide a malformed recognized arm or terminator. An `after` label must match
the whole line and wins over an equal inline label on a bare line.

Check inferred prerequisites at the selected header before its payload,
including references in aliases, conditional arms and zero-count readers.
Name both sections on an order failure. Settle unseen defaults at the
first dependent header or at close. A later declaration is a duplicate,
even with the same value. Check duplicates before payloads. At close,
settle defaults and obligations in source order. A missing terminator
precedes missing-arm failures.

Token and line choices test spelling in source order. The first match
commits before conversion, bounds and body checks. A fallback starts at
the untouched item. A short chosen row cannot retry another arm or become
an unknown line.

### Failures and host limits

Use the existing [failure classes](../../spec/1.0/operations.md#failures-and-locations).
Leave code spellings and registration to
[ADR 0020](0020-conformance-cases-and-error-codes-across-versions.md).

| Class | First responsible position |
|---|---|
| Source | Invalid line placement, alias use or ambiguous start in the reader spec, before input |
| Input | Missing value or sentinel at the zero-width line-end or logical-end gap. Extra line content at its first token. Bad scalar at its original bytes. |
| Structure | Unknown, missing, duplicate or out-of-order section at its header or closing boundary. No progress at the iteration that failed to advance. |
| Evaluation | Invalid count, dimension or expression where evaluated |
| Check | First false check, using its explicit path or the draft's witness rule |

Retain original half-open byte spans, one-based display line and byte column,
field path and instance ordinal where applicable. A rejected instance still
finishes reads and calculations, with later checks suppressed. A later input,
structure or evaluation failure aborts the file. Ordinary selection and
catalog validate the whole file. Only an explicit host iterator can stop
at a completed prefix without validating the tail.

Follow ADR 0021. Retire the fixed parser counters, product caps and old
idle/effort formulas. Use nonnegative int lengths. Validate native sizes
and grow storage as values arrive, or reserve a checked bounded amount.
A declared count alone cannot justify allocation or an early missing-item
error that hides a malformed token.

Operation-wide host limits cover long lines and tokens, scanned comments,
unknown lines consumed by `skip other`, discarded instances, repeated
lookahead, checks and output. Large arrays of empty rows still cost result
size and traversal work. A new line, arm or instance never resets a limit.
Bound buffering before growth and check cancellation or deadlines within
long scans. A resource stop reports its reason separately from input errors
and check rejections. It yields no successful whole-file result. An iterator's
earlier completed instances remain individually valid, without successful
exhaustion. No fixed charge or implementation algorithm defines the language.

## Format evidence

Each proposed reader below stands alone and follows
[the draft rewrites](../../spec/1.0/formats.md). The source reader, README
and cases remain unchanged. The consumption, shapes and first failures
are hand-derived against their actual inputs and
[candidate predictions](../../spec/1.0/cases.md#check-the-proposed-changes-against-the-library).
Grammar recognition checks syntax only. Neither those checks nor current
0.1 results establish working 1.0 semantics.

### QAPLIB

[Source reader](../../formats/qaplib/qaplib.iris),
[README](../../formats/qaplib/README.md),
[cases](../../formats/qaplib/cases/).

```iris
n: 1..
a: matrix[n, n] int wrapped
b: matrix[n, n] int wrapped
```

The wrapped suffix preserves the observed row starts while allowing physical
wraps. Both matrices retain shape `[n,n]`. `one-row-per-line` consumes A
on lines 3–6 and B on 8–11. `wrapped-rows` consumes A on 2–11 and B on
13–22, with n = 5 and two trailing blank lines. Both succeed.

In `short-row`, A's second row consumes `4 0` on line 4 and the first 7
on line 5. Completing that row exposes extra 2 at line 5 column 3 before
B starts. `size-too-small` completes its first two-cell row with `0 4`
and exposes extra 7 at line 3 column 5. No reader can infer the intended
missing cell from whitespace alone. Free-token matrices remain available
when a format imposes no row starts.

### DIMACS CNF

[Source reader](../../formats/dimacs-cnf/dimacs-cnf.iris),
[README](../../formats/dimacs-cnf/README.md),
[cases](../../formats/dimacs-cnf/cases/).

```iris
comment "c"
stop "%"
line "p cnf {vars:0..} {n:0..}"
clauses: [n] [until 0] -vars..vars
```

Only the problem header is line-bounded. Clauses are arrays of integer
arrays. `three-variables` consumes its comment, header and three zeros,
yielding `[[1,-2],[2,3,-1],[-3]]`. `literal-out-of-range` fails at
`clauses[0][1]`, the 4 on line 2 column 3.

For `p cnf 3 3\n1 -3\n2 0 0 3 0`, require `[[1,-3,2],[],[3]]`.
A c-prefixed line between the wrapped pieces is skipped. A `%` line ends
logical input, so it cannot supply a missing zero. A clause without zero
fails for a missing sentinel. Comments apply only at physical line starts,
so `1 c note` is malformed clause input.

### TSP with time windows

[Source reader](../../formats/tsptw/tsptw.iris),
[README](../../formats/tsptw/README.md),
[cases](../../formats/tsptw/cases/).

```iris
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

The travel matrix uses free tokens and retains shape `[n,n]`. Time windows
are n records with ready and due fields. One physical line per window is
a deliberate profile restriction. `three-nodes` consumes the matrix on
lines 3–5 and three windows on 6–8. `reversed-window` fails at
`nodes[1].due`, the 2 on line 6 column 3, before the third window.

### Job shop

[Source reader](../../formats/jobshop/jobshop.iris),
[README](../../formats/jobshop/README.md),
[cases](../../formats/jobshop/cases/).

```iris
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

Each instance yields counts, an optional name and jobs containing arrays
of machine-duration records. `or-library` skips descriptions and separator
lines, reads counts on line 6 and jobs on 7–9, with key `handmade-or`.
`jsplib` reads counts on line 3 and jobs on 4–6 without a name.
`duplicate-machine` rejects at `jobs[0].steps[1].machine`, the second 0
on line 3. It still finishes that instance's reads.

One line per job is a deliberate restriction. Global blank ignoring
accepts padding before and between instances and after the last job.
A description starting with an integer commits to the counts terminator.
For example, `3 jobs` fails conversion of the second count and cannot be
skipped as description. Extra job tokens fail on that job's line.

### DIMACS graph colouring

[Source reader](../../formats/dimacs-col/dimacs-col.iris),
[README](../../formats/dimacs-col/README.md),
[cases](../../formats/dimacs-col/cases/).

```iris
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
```

Each e or n payload is bounded to its header line. Edges remain records
in input order, including repeated edges and both directions. Weights is
an array indexed by node minus one. Interleaving is allowed.
`five-cycle` consumes six edge lines and interspersed comments, giving
five unit weights. `both-directions-weights` consumes eight edges and
three weight lines, giving `[2,3,1,2]`.

`node-out-of-range` fails on 5 at line 5 column 5.
`repeated-node-line` fails on the second key 2 at line 5 column 3,
before its weight. `too-few-edges` fails the final size check with three
edges instead of four. The profile accepts `edge` and `edges`, ignores
blank padding, and excludes bandwidth third fields and f, d, v and x lines.

### Sudoku

[Source reader](../../formats/sudoku/sudoku.iris),
[README](../../formats/sudoku/README.md),
[cases](../../formats/sudoku/cases/).

```iris
type Size = 1..36
instances {
  line "# size={n:Size} box={width:Size}x{height:Size}"
  check width * height == n "wrong box area"
  cells: [n] line chars ".123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0" as indices from 0
  check all(row in cells: size(row) == n) "wrong row width"
  check all(row in cells: all(cell in row: cell <= n)) "digit too large"
}
```

Each instance yields n, width, height and n arrays of scalar indices.
The header's # is literal input, with no comment setting. `four-by-four`
consumes four physical rows after its header and gives `[1,0,0,4]` first.
`bad-box-size` rejects the box-area check at the header, then finishes
the rows under the instance rules.

Width is checked without padding. A short physical row remains short and
cannot borrow a digit from its neighbour. A legal extra digit makes the
width check fail. An unlisted character fails at its own original bytes.
This profile restricts sizes to 1–36 and excludes spaces in the grid.

### Bin packing

[Source reader](../../formats/binpack/binpack.iris),
[README](../../formats/binpack/README.md),
[cases](../../formats/binpack/cases/).

```iris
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

Each selected record contains problems, name, capacity, n, best_bins and
an array sizes, with every quantity in tenths where declared. `triplets`
consumes its final item `25.4` without LF, yielding capacity 1000 and sizes
`[366,254,492,375,259,254]`, sum 2000. Direct input fields retain
`places = 1`. A computed sum is int without inferred places.
`uniform-by-name` selects `u8_01` with capacity 1500 and eight sizes.

`catalog` and `oversized-item` encounter size 1600 on line 12 at
`sizes[1]` in the second instance. Only that instance rejects, and the
catalog still lists all three. `missing-item` tries `u4_01` as the fourth
size on line 7 and aborts on conversion. The count now requires exactly
problems instances. The profile requires one size per physical line.

### Nonogram

[Source reader](../../formats/nonogram/nonogram.iris),
[README](../../formats/nonogram/README.md),
[cases](../../formats/nonogram/cases/).

```iris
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
```

Inline dimensions stay on their lines. Bare rows and columns headers
start counted arrays of clue arrays. `five-by-five` skips its title,
consumes five rows on 5–9 and five columns on 11–15, each as an array.
Commas separate tokens, so `1,1` gives `[1,1]`. `row-too-wide` first
fails the fit check at `rows[0]`, the 6 on line 5 column 1.

A blank clue line consumes one row and yields `[]`, which the nonempty
clue check rejects. A single zero stays `[0]` and is valid. An internal
zero in a longer row fails. No check calls min on an empty row. Replacing
width with `columns 5` keeps the result. Supplying both aliases is a
duplicate. `rows five` is a malformed height even with `skip other`.
This profile intentionally rejects empty clue lines instead of treating
them as a single zero.

### WCNF

[Source reader](../../formats/wcnf/wcnf.iris),
[README](../../formats/wcnf/README.md),
[cases](../../formats/wcnf/cases/).

```iris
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

This is the token-reading control. Neither dialect's header nor its clauses
require physical rows. The formula field is a tagged record. Legacy
clauses contain weight, literals and hard. Current clauses contain a
cost tag and literals, with weight in soft costs. A fallback sees the
untouched first weight. `p bad 1 1 2` commits to legacy and fails at bad.

`hard-and-soft` consumes five clauses and comments, with three soft
weights totalling 11. `p-line-top` consumes four legacy clauses with soft
total 9. `soft-weights-reach-top` fails the soft-sum check against top 8.
`top-beyond-64-bits` succeeds with total 18446744073709551614.
`weight-beyond-64-bits` fails the Weight bound on line 3 at
`formula.clauses[1].cost.weight`. The old `unknown-variant` argument is
now a caller error before input. As in the library, clauses may wrap and
may be empty. Actual weights remain below 2^63 even when top is larger.

### Taillard

[Source reader](../../formats/taillard/taillard.iris),
[README](../../formats/taillard/README.md),
[cases](../../formats/taillard/cases/).

```iris
type Count = 1..
instances key shop.seed {
  shop: choice line {
    "number of jobs, number of machines, initial seed, upper bound and lower bound :" => flow {
      line "{jobs:Count} {machines:Count} {seed:int} {upper:int} {lower:int}"
      line "processing times :"
      duration_by_machine: matrix[machines, jobs] 0.. strict
    }
    "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound" => job {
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

A whole label line commits to one shop tag, and its body begins on the
next line. Each instance returns a tagged shop record. Flow duration
matrices have shape `[machines,jobs]`. Job duration and order matrices
have shape `[jobs,machines]`, with order adjusted to zero-based indices.
Strict rows deliberately reject wraps, blank rows and extra tokens.

`flow-shop-second` consumes lines 1–5 then 6–10 and selects seed 5678,
as does the typed key in `seed-selector`. `job-shop` consumes three time
and three machine rows. In `job-shop-catalog`, the first instance succeeds,
the second rejects at `shop.order[0][1]` on line 15 and the third rejects
reversed bounds. `repeated-machine` selects the second rejection. Reads
continue after checks fail, so malformed later rows still abort the file.

### TSPLIB

[Source reader](../../formats/tsplib/tsplib.iris),
[README](../../formats/tsplib/README.md),
[cases](../../formats/tsplib/cases/).

```iris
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
```

Inline metadata is line-bounded. Coordinates and display points are keyed
line records. Weights retain shape `[n,n]` and use free tokens in the
selected packing. `explicit-five` consumes 25 cells on lines 8–12, then
resumes section dispatch at EOF on line 13. `euc-2d-five` consumes five
coordinate lines and retains x = 1.5 for node 5. `missing-weights` fails
for the conditional weights arm at EOF on line 5.

A matrix header before DIMENSION is an order failure there. An absent
packing settles to FULL_MATRIX at the matrix header. A later COMMENT
is allowed, but a later EDGE_WEIGHT_FORMAT is a duplicate even if equal.
After the last matrix cell, extra tokens on its line fail before section
dispatch. This TSP profile excludes other TSPLIB problem families and
lists its supported metrics and nine packings explicitly.

### CVRPLIB

[Source reader](../../formats/cvrplib/cvrplib.iris),
[README](../../formats/cvrplib/README.md),
[cases](../../formats/cvrplib/cases/).

```iris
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
```

Coordinates and demands are keyed line records. Weights is a matrix and
depots is an array of external node labels. `explicit-four` consumes six
LOWER_ROW entries on line 10 and mirrors them into shape `[4,4]`.
`six-nodes` reads six coordinate and demand records, retaining 40.5.
Reordering demand rows still places ID 1 at `demands[0]`.

`over-capacity` fails at `demands[4].amount`, the 12 on line 19.
`depot-demand` fails at `demands[0].amount`, line 12 column 3, with
`depots[0]` as selecting context. `unterminated-depots` sees EOF on
line 23 as a malformed integer while waiting for −1. It never dispatches
that line as the sections terminator.

After −1 on its own line, dispatch resumes at the following header.
Putting `-1 EOF` on one line fails on extra EOF during that switch.
This profile restricts metrics to EXPLICIT and EUC_2D and packings to
FULL_MATRIX and LOWER_ROW. It permits keyed rows in any order.

### PSPLIB

[Source reader](../../formats/psplib/psplib.iris),
[README](../../formats/psplib/README.md),
[cases](../../formats/psplib/cases/).

```iris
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
```

Rule lines are checked as repeated scalars. Each precedence and request
record is confined to its line. Successor counts are anonymous input
counts, so successors remains an array field without a count field.
`four-jobs` consumes six precedence rows on 19–24 and six request rows on
29–34. Capacity has two elements. `nonrenewable` consumes five of each
record, and checks R and N column labels through ResourceLabels.

`missing-successor` reads count 2 and successor 4 in precedence row 3.
The next successor is missing at `precedence[2].successors[1]`, line 21
column 37, a zero-width gap before LF. The next job's 4 on line 22 is
untouched. `unknown-successor` fails at the 7 on line 21 in that same
field. `wrong-job-count` fails the actual count check on line 15, before
precedence. This profile requires one project, one mode per job, ordered
job IDs and exact physical table rows. ResourceLabels is a token block
that can be reused inside a line. Neither discarded use adds a field.

## Boundary predictions

These small hand traces isolate the cursor rules. Reader fragments in the
table are independent. ADR 0013 covers raw spaces, Unicode and blank groups.

| Reader or change | Input, with escapes | Expected result or first failure |
|---|---|---|
| `rows: [] line [] int` | Empty | `rows = []` |
| Same | `\n \t\n` | `[[],[]]`, two consumed physical rows |
| Same | `4 8\r\n\r\n15` | `[[4,8],[],[15]]`, final suffix counts |
| Same | `4 8\n\n15\n` | Same result, no fourth row |
| Same | `4\r5\n` | Malformed integer token at `rows[0][0]`, lone CR is data |
| Same | `4 8\n?\n15` | Malformed integer at `rows[1][0]`, line 2 column 1, bytes [4,5) |
| `n: int` then `row: line [] int` | `2 9\n7\n` | Extra 9 on line 1 column 3 before row selection |
| `n: int` then `rows: [2] line [] int` | `2\n\n7` | `[[],[7]]` |
| `n: int` then `rows: [1] line [] int` | `1 \t\n7` | `[[7]]`, only the partly used line is finished |
| `row: line [2] int` | `1\n2` | Missing `row[1]` at line 1 column 2, next line untouched |
| Same | `1 2 3\n` | Extra 3 at line 1 column 5 |
| `row: line [until 0] int` | `1\n0` | Missing sentinel at line 1 end, next line untouched |
| `matrix[1,2] int strict` | `1\n2` | Missing second cell on line 1 |
| `matrix[1,2] int wrapped` | `1\n2` | Row `[1,2]` |
| `matrix[2,1] int wrapped` | `1 2` | Extra 2 on the first row |
| `matrix[2,1] int` | `1 2` | Two rows |
| `matrix[0,3] int strict` | Empty | Shape `[0,3]` |
| `matrix[2,0] int strict` | `\n\n` | Shape `[2,0]`, both empty lines consumed |
| `skip blank lines`, `n: 1..`, `rows: [n] line [] int` | `\n \t\n2\n\n7\n` | `[[],[7]]`, the local skip affects only the initial run |
| Replace local skip with `ignore blank lines` | Same | Missing second row at logical end |
| `line of "*"` | ` *** \n` | Consumes one rule line |
| Same | `* note\n` | Unexpected content on that line |

Placement predictions include `type Row = line [n] int` under another
`line`, even when n = 0, and a named strict matrix inside `line`. Both
are source errors. `[]` over a conditional whose arms start respectively
with a token and a line is ambiguous before input. A body with no input
operation also needs an explicit count or line wrapper. Changing a
zero-count repeat into an open one does not make it safe from no progress.

## Alternatives and consequences

Free tokens alone lose short-row boundaries. Making every read line-bound
would reject QAPLIB wraps and DIMACS clauses. Inferring wrapping only after
a short row would hide a missing value. The three explicit matrix choices
keep those decisions in the reader spec.

An implicit remainder marker or `more()` adds another way to escape a row's
contract. Use the existing choice patterns or an explicit rest field when
the format needs one. No ellipsis discards extra content. Unconditional
blank skipping would erase nonogram rows and blank delimiters. A separate
scanner for raw text would duplicate line selection and error rules.

The shared cursor keeps row failures local and lets token formats remain
compact. Authors must choose physical boundaries deliberately. The format
rewrites expose the resulting field paths and profile restrictions for
review. Their predictions need independent conformance cases and M9
implementation results before they can establish 1.0 behavior.
