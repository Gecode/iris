# Candidate cases for the draft

These are hand-derived expectations for review against the draft.
Each group names the reader spec, input and observable result. A
failure location below uses one-based line and byte column for display.
The machine span uses zero-based offsets. The [versioned suite](../../docs/adr/0020-conformance-cases-and-error-codes-across-versions.md)
will need registered codes and independent review before taking them.
The 0.1 runner cannot run these cases.

## One boundary changes the answer

```iris
rows: [] line [] int
```

| Input, with escapes | Expected rows |
|---|---|
| empty file | `[]` |
| `\n` | `[[]]` |
| `4 8\r\n\r\n15` | `[[4,8],[],[15]]` |
| `4 8\n\n15\n` | `[[4,8],[],[15]]` |
| `4 8\n?\n15` | Malformed integer at `rows[1][0]`, line 2 column 1, bytes [4,5) |

```iris
n: line 0..
rows: [n] line {
  k: 0..
  ids: [k] 1..n
}
```

For `3\n2 1 3\n0\n1 2\n` require

```json
{"n":3,"rows":[{"k":2,"ids":[1,3]},{"k":0,"ids":[]},{"k":1,"ids":[2]}]}
```

For `3\n2 1\n0\n1 2\n` require a missing integer at `rows[0].ids[1]`,
line 2 column 4, bytes [5,5). For `1\n0 4\n` require extra content
at line 2 column 3. No row consumes part of another.

## A count on the wire

```iris
rows: [] [0..] int
```

Input `2 5 7 0 1 9` yields `{"rows":[[5,7],[],[9]]}`. The zero
advances the cursor even though it produces no elements. Empty input
gives no rows. Input `2 5` fails at `rows[0][1]` and `-1` fails at
`rows[0]` before any element is read.

Use the [job reader](README.md#read-the-result-straight-from-the-reader-spec).
Input `1\n2 0 4 2 3` fails at `jobs[0].steps[1].machine`. Removing
`m: 0..` and changing `[m]` to `[0..]` leaves m in `0..<m` unbound,
a source error even for a job with no steps.

## Distinguish the wire order from the data order

```iris
points: keyed 2 by id from 1 line { id: int, x: int }
check points[0].x >= 0 "negative x"
```

Input `2 9\n1 4` yields `{"points":[{"id":1,"x":4},{"id":2,"x":9}]}`.
Changing 4 to −4 selects `points[0].x` on **line 2**. Input
`2 9\n2 bad` fails on the duplicate key at line 2 column 1 before
conversion of `bad`.

```iris
type Order = layouts { "L" => lower by rows }
order: Order
cost: matrix[3, 3] 1.. subtract 1 layout order
```

`L 5 8 10` yields `[[0,4,7],[4,0,9],[7,9,0]]` for cost. The
diagonal is zero even though a file value of zero is invalid.

## No widened values, no guesses

```iris
values: [until -1] 1..3 subtract 1
```

`1 3 -01` yields `[0,2]`. `-1` yields `[]`. `0 -1` fails on a
bound and `1 3` fails on a missing sentinel. A following token in
`1 -1 3` is trailing input.

```iris
param divisor: int = 0
param count: 0.. = 6 / divisor
values: [count] int
```

Passing count 1 with input `8` succeeds. Omitting both arguments
fails on division before input. A negative supplied count fails as an
argument, without evaluating its default.

```iris
flag: 0..1
point: if flag == 1 then { x: int } else { let x = 0 }
```

Input `0` yields `{"flag":0,"point":{"x":0}}`. Input `1` fails for missing x.
Changing the second x to y is a schema error even on input `1 5`.
An unbound name or a call to `min` on an array of records in an
unselected arm is likewise a source error.

## Labels commit

Use the [points example](reading.md#sections). A title may occur after
the points. On `Points\n3 4\nCount: 1\nEND` require an order failure
at Points referring to Count. On `Count: 0\nEND` report the missing
Points arm at END. On `Count: 0\nPoints\nEND`, points is present
and empty. A second Count is a duplicate even when its value is
identical. A malformed Count is never an unknown line.

Use [the moves example](reading.md#alternatives). On `go -2` the
matched walk branch fails at distance. On `jump 2` no tag matches.
With the [WCNF reader](formats.md#wcnf), `p bad 1 1 2` fails on
`bad` in the legacy prefix. It never retries `p` as a weight.

## Reuse and boundaries

```iris
type Point = { x: int, y: int }
type Path = [0..] Point
paths: [] line Path
```

On `1 4 5\n0\n` expect `{"paths":[[{"x":4,"y":5}],[]]}`.
Given `type Count = 0..` reject `xs: [Count] int` before input.
Given `n: 0..` and `type Row = line [n] int` accept `row: Row`
and reject `row: line Row`, even when n will be zero.

```iris
skip blank lines
n: 1..
rows: [n] line [] int
```

On `\n \t\n2\n\n7\n` expect `[[],[7]]` for rows. Replacing the
local skip with `ignore blank lines` gives a missing second row.
With `ignore blank lines` and `title: line raw`, input `\n  x \n`
gives `"  x "`. Reject that setting with `[until blank] line raw`.
Both [DIMACS headers](reading.md#patterns) give `{"vars":3,"n":2}`
on `p cnf 3 2`. Naming either header adds exactly one record level.

| Reader | Input | Result |
|---|---|---|
| `matrix[1, 2] int strict` | `1\n2` | Short row after 1 |
| `matrix[1, 2] int wrapped` | `1\n2` | One row `[1,2]` |
| `matrix[2, 1] int wrapped` | `1 2` | Extra 2 on first row |
| `matrix[2, 1] int` | `1 2` | Two rows |
| `matrix[0, 3] int strict` | Empty | Shape `[0,3]` |
| `matrix[2, 0] int strict` | `\n\n` | Shape `[2,0]` |

## Ordered choice and settled defaults

Use the [label and interval readers](reading.md#alternatives).
`instance 007` gives numbered ID 7. `instance A7` gives the name A7.
`instance 9223372036854775808` overflows in the numbered arm.
Changing `{id:int}` to `{id:1..}` makes `instance 0` a bound error.
With `7 3-9` expect a single followed by an interval. `9-3` fails the
interval check.

Put a literal `"instance 007" => special {}` before those label patterns
and expect tag special. Put it after them and expect numbered ID 7.
Reject otherwise-identical patterns using int and bigint captures, or
two differently bounded int captures. Their spelling rules are identical.
Keep the broader integer-before-word overlap legal. Empty input for a
required choice is a missing item, even with `otherwise`.

With [WCNF](formats.md#wcnf), input `7 1 0` selects current, then soft
with weight 7 and literals `[1]`. Both fallbacks leave the first weight
untouched. Input `h 1 0` selects hard and has no weight field.

In [TSPLIB](formats.md#tsplib), take `DIMENSION: 2\nEDGE_WEIGHT_SECTION\n0 1 1 0\nEOF`.
The absent packing settles to `FULL_MATRIX` at the section header.
Inserting `COMMENT: late` before EOF succeeds. Inserting
`EDGE_WEIGHT_FORMAT: FULL_MATRIX` there fails at that header. Move
the dimension below the matrix and the failure moves up to
`EDGE_WEIGHT_SECTION`, naming `DIMENSION` as its prerequisite.

## Variant composition and exports

```iris
type Item = choice {
  "pair" => pair {
    point: { x: int, y: int }
    extra: choice {
      "yes" => some { n: int }
      "no" => none {}
    }
  }
  "value" => single { n: int }
}
groups: [2] { items: [0..] Item }
```

Input `2 pair 3 4 yes 5 value 6 0` gives the following plain JSON.

```json
{"groups":[{"items":[{"$tag":"pair","point":{"x":3,"y":4},"extra":{"$tag":"some","n":5}},{"$tag":"single","n":6}]},{"items":[]}]}
```

The named choice composes with records, arrays and a nested choice.
Canonical JSON retains both Item arms in declaration order and both
extra arms, including the empty none record. The empty second items
array has that same element schema. Reading `groups[0].items[0].n`
without establishing tag single is a source error. In
[Taillard](formats.md#taillard), `shop.seed` is common and either duration
field needs the appropriate tag. Reject a choice used as a pattern
capture or a named line choice inside `line`, including in a zero-count
array. Reject a reader that refers to itself.

```iris
items: [0] choice {
  "n" => number { x: int }
  "s" => text { name: word }
}
```

Empty input gives `{"items":[]}`. Its canonical schema keeps number
with x and text with name in that order. dzn fails at the variant element
schema of items. With count 1 and input `n 3`, dzn fails at the same
schema path even though the selected record contains only an int.

## Missing positions and original tokens

```iris
sections until eof {
  weights: "n" keyed 1..4 of 1..
}
let known = flatten(weights)
check all(w in known: w <= 3) "too heavy"
```

On `n 4 2\nn 1 2\nn 2 3` expect the following plain JSON.

```json
{"weights":[2,3,null,2],"known":[2,3,2]}
```

- Change the first line to `n 4 9`. Report the 9 at line 1 column 5,
  bytes [4,5), path `weights[3]`, even though w is `known[2]`.
- Append `\nn 2 bad` or `\nn 5 bad`. Report the key before the payload.
- Add `let total = sum(weights)`. Reading fails on the missing third
  value. Use `sum(known)` for 7. With `default 1`, omit the flattening
  and sum the complete array for 8. Flattening plain integers is a
  source error.

```iris
stations: [3] {
  sections until "END" {
    optional elevation: "E" int
    optional samples: "S" { row: [] int }
  }
}
let elevations = stations.elevation
let rows = flatten(stations.samples.row)
let samples = flatten(rows)
```

On `E 12\nS 1 2\nEND\nEND\nE 0\nS\nEND`, elevations are `[12,null,0]`,
rows are `[[1,2],[]]` and samples are `[1,2]`. The second station is
`{}`. Zero and an empty array both survive.

## Checks and the iterator

```iris
instances key id {
  id: line word
  xs: line [] int
  check size(xs) > 0 "empty"
  check min(xs) >= 0 "negative"
  tail: line { x: int, check x > 0 "zero" }
}
```

| Input | Observation |
|---|---|
| `A\n\n0\nB\n-1\n1` | A rejects as empty. Skip both later checks, read 0, then reject B as negative. |
| `A\n\nbad` | Conversion of tail.x aborts even after rejection. |
| `A\n1\n1\nB\n2` | The iterator yields A, then fails. Ordinary selection of A fails too. |
| `A\n1\n1\nA\n2\n1` | First item has key A. Full selection by A is ambiguous. |
| `A\n1\n1\nB\n\n0` | Read A successfully. Catalog and iterator report B's rejection. |

Remove the first check. On `A\n\n1` evaluating `min([])` aborts the
file. Keeping the guard and changing the second check to `let lo = min(xs)`
also aborts. With the [counted reader](operations.md#one-file-several-instances)
on `1\nA\n1\nextra` the first iterator item succeeds and advancing
again reports trailing input.

For the [complete header](values.md#what-a-successful-check-establishes),
`Title: X\nCount: 0\nDATA` yields required title and count, and an
empty array. Omitting Count fails the check. Move the body inside
`instances` and the missing count aborts at `[n]` after rejection.
Replace the array with `check n > 0 "zero"` there and a missing count
rejects just this instance. Removing the completeness check instead
makes the absent operand in `n > 0` fatal. A check inside a possibly
empty loop cannot make a surrounding optional field required.

The optional name in [job shop](formats.md#job-shop) remains a valid
key when an unnamed job fails a check. A key path into just one
variant arm is a source error even if the body checks for that tag.
The iterator needs the key for rejected arms too.

Use [the stations reader](#missing-positions-and-original-tokens).
Adding `check present(stations[0].elevation) "missing"` leaves the
element field optional. Put `check present(elevation) "missing"` inside
the station instead and it becomes required on success. The second
station now fails. On valid input `flatten(stations.elevation)` still
removes the declared optional layer.

## Numbers and vocabulary

```iris
type Tenths = decimal places 1
xs: [3] Tenths
let total = sum(xs)
x: float
let nearest = round(x)
let down = floor(x)
let up = ceil(x)
```

Input `36.6 36.60 36 -2.5` yields `xs = [366,366,360]`, total 1092
and conversions −3, −3, −2. Only the element schema of xs has
`places = 1`. Reject `36.65` and `922337203685477580.8` in the first
position. Replacing −2.5 with 2.5 gives 3, 2, 3. With `1e30` fail
at `round`. Reject the reader `0..1.0` for mixed endpoints.

Summing `1e16 1.0 -1e16` with `[3] float` yields zero. Evaluating
`1e308 * 2.0` is fatal. For the [WCNF reader](formats.md#wcnf) the
two maximum weights sum to 18446744073709551614. Multiplication of
those weights is a source error.

For `obbvb` the [colour reader](reading.md#scalar-readers) returns
`[1,4,4,5,4]`. Drop `as indices from 0` and expect
`["o","b","b","v","b"]`. On `high`, `one of "low" | "high"` returns
`"high"` and adding `as indices from 1` gives 2.

## Bigint values and exports

```iris
numbers: [3] bigint
terms: [0..] bigint
let total = sum(terms)
```

Input `+000 -0 -007 0` gives the following plain JSON.

```json
{"numbers":["0","0","-7"],"terms":[],"total":"0"}
```

The canonical schema marks both array element types and total as bigint.
The empty sum has bigint zero. Replacing either zero spelling with
`000` preserves the value. Replacing `-007` with `+007` gives `"7"`.
An input token `7n` is malformed. Reuse the WCNF sum above for large values.
Adding `let product = total * 2n` is a source error even for empty terms.
Mixed bounds `1n..2`, mixed addition `total + 1` and a bigint array count
are source errors. Sign, comparisons, addition and subtraction use bigint
operands, so `-total + 1n - 2n` is `-1n` when terms is empty.

For `weights: [until 0n] 1n..`, input `1 +00` gives `["1"]`.
Input `0` gives `[]`, `-1 0` fails the lower bound and `1` fails for
a missing sentinel. Conversion still rejects `bad 0` at bad.

dzn rejects `value: bigint` on input `0` at value, regardless of magnitude.
It also rejects `values: [0] bigint` on empty input at the element schema
of values. A successful read and its exact JSON remain available when
export fails. See [the schema-based subset](data.md#dzn).

## Library resolution

```iris
use Gecode
n: 0..Gecode.max_int
values: [n] int
```

Supply the following portable declaration to preparation.

```text
library Gecode
const max_int: int = 2
```

With input `2 5 7`, every host returns `{"n":2,"values":[5,7]}`.
Use the identical declaration in checking tools, generators and drivers.
The constant adds no field. Input `3 5 7 9` fails the declared bound at n.
Without that bound, a host conversion to a target range ending at 2
fails after reading n = 3 successfully. A resource stop under a small
host policy establishes neither result.

| Preparation change | Expected failure before input |
|---|---|
| Omit the registered Gecode library | Missing library at `use Gecode` |
| Omit `use Gecode` but register the table | Namespace is not imported at `Gecode.max_int` |
| Replace the member reference with `Gecode.absent` | Unknown member |
| Register Gecode twice or register `iris` | Duplicate or reserved namespace |
| Repeat max_int in the library or repeat `use Gecode` | Duplicate constant or use |
| Declare `const max_int: int = 2n` | Literal type mismatch |
| Declare `const max_int: int = 9223372036854775808` | Int literal out of range |
| Add `const scale: float = 1e309` | Nonfinite float |
| Replace 2 with `iris.max_int` or an arithmetic expression | Declaration requires a literal |

Add `const max_total: bigint = 18446744073709551615n` and
`const scale: float = 1.5` to the table. Both are legal in every host.
Direct typed registration and this text must resolve to the same types
and values. The intrinsic `iris.min_int`, `iris.max_int`, `iris.min_float`
and `iris.max_float` need no use or supplied file. Libraries cannot
execute callbacks, import another file or search for a missing namespace.
These library declarations are hand-derived preparation expectations.
The draft grammar check parses reader specs and decodes JSON only.

## Progress and large counts

`rows: [1000000000] [0] int` on empty input describes a billion empty
rows. A host may stop for resources. If it finishes, `size(rows)` is
1000000000. With `rows: [1000000000] int` on `1 bad` a reader that
finishes must report the malformed second token. It cannot infer an
earlier missing item from the file length.

```iris
enabled: 0..1
rows: [] [enabled] int
```

On `0 7` lookahead
sees 7 and the first row consumes nothing. Report no progress. On
`1 7` the result is `[[7]]`.

## MiniZinc consumers

Use the [job shop model](data.md#job-shop) on the two library inputs.
Expect `"handmade-or"` and `<>` respectively for OR-Library and JSPLIB.
Each pair must match the input in order. With three jobs, offsets
`[0,2,2,3]`, machines `[0,1,1]` and durations `[4,3,9]` expect rows
`[(0,4),(1,3)]`, `[]` and `[(1,9)]`. Adding a top-level
`jobs_steps_offsets` field to the reader makes export fail before
writing. A separate array of point records stays native.

## Check the proposed changes against the library

The links go to the original case directories. These are predictions
for [the proposed readers](formats.md), using typed selectors where
the old cases passed a string parameter. They are independent of any
current implementation's error wording.

| Cases | What to keep or change |
|---|---|
| [binpack](../../formats/binpack/cases/) | `triplets` sums to 2000 tenths. `uniform-by-name` selects u8_01. `catalog` lists three with only the second rejected. `oversized-item` selects that rejection. `missing-item` encounters the next identifier as an invalid size and aborts. |
| [cvrplib](../../formats/cvrplib/cases/) | `explicit-four` mirrors the six lower entries. `six-nodes` has six coordinates. `over-capacity` selects node 5. `depot-demand` points to line 12 column 3. `unterminated-depots` sees EOF as an invalid integer while waiting for −1. |
| [dimacs-cnf](../../formats/dimacs-cnf/cases/) | `three-variables` yields three arrays. `literal-out-of-range` fails at `clauses[0][1]`. Also require `p cnf 3 3\n1 -3\n2 0 0 3 0` to give `[[1,-3,2],[],[3]]`. |
| [dimacs-col](../../formats/dimacs-col/cases/) | `five-cycle` has six edges and five unit weights. `both-directions-weights` keeps eight edges and gives `[2,3,1,2]`. `node-out-of-range` fails on 5. `repeated-node-line` selects the second 2. `too-few-edges` fails the size check. |
| [jobshop](../../formats/jobshop/cases/) | `jsplib` has no name. `or-library` selects handmade-or. `duplicate-machine` selects `jobs[0].steps[1].machine`. |
| [nonogram](../../formats/nonogram/cases/) | `five-by-five` has five rows. `row-too-wide` points to row 0 on line 5, with the clue 6. Replace width with columns and require the same result. Adding the alias alongside width must fail. |
| [psplib](../../formats/psplib/cases/) | `four-jobs` includes the source and sink for six records. `nonrenewable` checks both R and N. `missing-successor` fails at line 21 column 37. `unknown-successor` fails on 7. `wrong-job-count` fails before precedence. |
| [qaplib](../../formats/qaplib/cases/) | `one-row-per-line` and `wrapped-rows` both succeed. `short-row` fails at the 2 on line 5 and `size-too-small` at the 7 on line 3. |
| [sudoku](../../formats/sudoku/cases/) | `four-by-four` gives first row `[1,0,0,4]`. `bad-box-size` rejects 3×2 for size 4. |
| [taillard](../../formats/taillard/cases/) | `flow-shop-second` and `seed-selector` agree on seed 5678. `job-shop` subtracts 1. `job-shop-catalog` lists two rejections after a success. `repeated-machine` selects the second instance's failure. |
| [tsplib](../../formats/tsplib/cases/) | `explicit-five` gives a full matrix. `euc-2d-five` retains 1.5. `missing-weights` fails at EOF for a missing conditional arm. |
| [tsptw](../../formats/tsptw/cases/) | `three-nodes` has three records. `reversed-window` points to line 6 column 3. |
| [wcnf](../../formats/wcnf/cases/) | `hard-and-soft` has three soft weights totalling 11. `p-line-top` has soft total 9. `soft-weights-reach-top` fails at 8. `top-beyond-64-bits` now passes and `weight-beyond-64-bits` fails. `unknown-variant` becomes an unknown argument if supplied. |
