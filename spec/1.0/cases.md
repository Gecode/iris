# Conformance examples for the draft

These are hand-derived expectations for review against the draft.
Each group names the reader spec, input and observable result. A
failure location below uses one-based line and byte column for display.
The machine span uses zero-based offsets. The [versioned suite](../../conformance/cases/1.0/) holds the extracted forms.
The shared tools validate their documents and grammar. No 1.0 implementation
executes them yet.

## One boundary changes the answer

```iris example
id: blank-row
operation: read
--- spec
rows: [] line [] int
--- input
1 2

3
--- expected data
{"iris":"1.0","schema":{"record":[["rows",{"array":{"array":"int"}}]]},"data":{"rows":[[1,2],[],[3]]}}
```

| Input, with escapes | Expected rows |
|---|---|
| empty file | `[]` |
| `\n` | `[[]]` |
| `4 8\r\n\r\n15` | `[[4,8],[],[15]]` |
| `4 8\n\n15\n` | `[[4,8],[],[15]]` |
| `4 8\n?\n15` | Malformed integer at `rows[1][0]`, line 2 column 1, bytes [4,5) |

```iris example
id: counted-lines
operation: read
--- spec
n: line 0..
rows: [n] line {
  k: 0..
  ids: [k] 1..n
}
--- input
3
2 1 3
0
1 2
--- expected data
{"iris":"1.0","schema":{"record":[["n","int"],["rows",{"array":{"record":[["k","int"],["ids",{"array":"int"}]]}}]]},"data":{"n":3,"rows":[{"k":2,"ids":[1,3]},{"k":0,"ids":[]},{"k":1,"ids":[2]}]}}
```

For `3\n2 1 3\n0\n1 2\n` require

```json
{"n":3,"rows":[{"k":2,"ids":[1,3]},{"k":0,"ids":[]},{"k":1,"ids":[2]}]}
```

For `3\n2 1\n0\n1 2\n` require a missing integer at `rows[0].ids[1]`,
line 2 column 4, bytes [5,5). For `1\n0 4\n` require extra content
at line 2 column 3. No row consumes part of another.

With `n: 1..` followed by `rows: [n] line [2] int`, input
`2 9\n1 2 3\n` fails at 9. Replace the row reader with `[n] [2] int`
and the rows are `[[9,1],[2,3]]`.

```iris example
id: blank-groups
operation: read
--- spec
groups: [] {
  rows: [until blank or eof] line raw
}
--- input
A

B
--- expected data
{"iris":"1.0","schema":{"record":[["groups",{"array":{"record":[["rows",{"array":"string"}]]}}]]},"data":{"groups":[{"rows":["A"]},{"rows":["B"]}]}}
```

On `A\n\nB\n` the result is `{"groups":[{"rows":["A"]},{"rows":["B"]}]}`.
With `[until blank]` the same input lacks a final blank line. Adding
another LF makes both forms succeed with the same two groups.

## A count on the wire

```iris example
id: wire-counts
operation: read
--- spec
rows: [] [0..] int
--- input
2 5 7 0 1 9
--- expected data
{"iris":"1.0","schema":{"record":[["rows",{"array":{"array":"int"}}]]},"data":{"rows":[[5,7],[],[9]]}}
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

```iris example
id: keyed-order
operation: read
--- spec
points: keyed 2 by id from 1 line { id: int, x: int }
check points[0].x >= 0 "negative x"
--- input
2 9
1 4
--- expected data
{"iris":"1.0","schema":{"record":[["points",{"array":{"record":[["id","int"],["x","int"]]}}]]},"data":{"points":[{"id":1,"x":4},{"id":2,"x":9}]}}
```

Input `2 9\n1 4` yields `{"points":[{"id":1,"x":4},{"id":2,"x":9}]}`.
Changing 4 to −4 selects `points[0].x` on **line 2**. Input
`2 9\n2 bad` fails on the duplicate key at line 2 column 1 before
conversion of `bad`.

```iris example
id: packed-matrix
operation: read
--- spec
type Order = layouts { "L" => lower by rows }
order: Order
cost: matrix[3, 3] 1.. subtract 1 layout order
--- input
L 5 8 10
--- expected data
{"iris":"1.0","schema":{"record":[["order","string"],["cost",{"matrix":"int"}]]},"data":{"order":"L","cost":{"shape":[3,3],"rows":[[0,4,7],[4,0,9],[7,9,0]]}}}
```

`L 5 8 10` yields `[[0,4,7],[4,0,9],[7,9,0]]` for cost. The
diagonal is zero even though a file value of zero is invalid.

## No widened values, no guesses

```iris example
id: adjusted-sentinel
operation: read
--- spec
values: [until -1] 1..3 subtract 1
--- input
1 3 -01
--- expected data
{"iris":"1.0","schema":{"record":[["values",{"array":"int"}]]},"data":{"values":[0,2]}}
```

`1 3 -01` yields `[0,2]`. `-1` yields `[]`. `0 -1` fails on a
bound and `1 3` fails on a missing sentinel. A following token in
`1 -1 3` is trailing input.

```iris example
id: lazy-default
operation: read
--- spec
param divisor: int = 0
param count: 0.. = 6 / divisor
values: [count] int
--- input
8
--- params
{"count": "1"}
--- expected data
{"iris":"1.0","schema":{"record":[["values",{"array":"int"}]]},"data":{"values":[8]}}
```

Passing count 1 with input `8` succeeds. Omitting both arguments
fails on division before input. A negative supplied count fails as an
argument, without evaluating its default.

```iris example
id: conditional-record
operation: read
--- spec
flag: 0..1
point: if flag == 1 then { x: int } else { x = 0 }
--- input
0
--- expected data
{"iris":"1.0","schema":{"record":[["flag","int"],["point",{"record":[["x","int"]]}]]},"data":{"flag":0,"point":{"x":0}}}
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

```iris example
id: named-path
operation: read
--- spec
type Point = { x: int, y: int }
type Path = [0..] Point
paths: [] line Path
--- input
1 4 5
0
--- expected data
{"iris":"1.0","schema":{"record":[["paths",{"array":{"array":{"record":[["x","int"],["y","int"]]}}}]]},"data":{"paths":[[{"x":4,"y":5}],[]]}}
```

On `1 4 5\n0\n` expect `{"paths":[[{"x":4,"y":5}],[]]}`.
Given `type Count = 0..` reject `xs: [Count] int` before input.
Given `n: 0..` and `type Row = line [n] int` accept `row: Row`
and reject `row: line Row`, even when n will be zero.

```iris example
id: skip-blanks
operation: read
--- spec
skip blank lines
n: 1..
rows: [n] line [] int
--- input hex
0a 20 09 0a 32 0a 0a 37 0a
--- expected data
{"iris":"1.0","schema":{"record":[["n","int"],["rows",{"array":{"array":"int"}}]]},"data":{"n":2,"rows":[[],[7]]}}
```

On `\n \t\n2\n\n7\n` expect `[[],[7]]` for rows. Replacing the
local skip with `ignore blank lines` gives a missing second row.
With `ignore blank lines` and `title: line raw`, input `\n  x \n`
gives `"  x "`. Reject that setting with either blank-delimited repetition.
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

Put a literal `line "instance 007" => special {}` before those label patterns
and expect tag special. Put it after them and expect numbered ID 7.
Reject otherwise-identical patterns using int and bigint captures, or
two differently bounded int captures. Their spelling rules are identical.
Keep the broader integer-before-word overlap legal. Empty input for a
required choice is a missing item, even with `otherwise`.

With [WCNF](formats.md#wcnf), input `7 1 0` selects current, then soft
with weight 7 and literals `[1]`. Both fallbacks leave the first weight
untouched. Input `h 1 0` selects hard and has no weight field.
On `7 1 0 h 2 0 2 3 0`, the current arm's `clauses.cost.weight`
projects to `[7, absent, 2]`. The expression
`sum(flatten(clauses.cost.weight))` gives 9. An unfiltered
`sum(clauses.cost.weight)` fails at the missing weight.

In [TSPLIB](formats.md#tsplib), take `DIMENSION: 2\nEDGE_WEIGHT_SECTION\n0 1 1 0\nEOF`.
The absent packing settles to `FULL_MATRIX` at the section header.
Inserting `COMMENT: late` before EOF succeeds. Inserting
`EDGE_WEIGHT_FORMAT: FULL_MATRIX` there fails at that header. Move
the dimension below the matrix and the failure moves up to
`EDGE_WEIGHT_SECTION`, naming `DIMENSION` as its prerequisite.

## Variant composition and exports

```iris example
id: nested-variant
operation: read
--- spec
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
--- input
2 pair 3 4 yes 5 value 6 0
--- expected data
{"iris":"1.0","schema":{"record":[["groups",{"array":{"record":[["items",{"array":{"variant":[["pair",{"record":[["point",{"record":[["x","int"],["y","int"]]}],["extra",{"variant":[["some",{"record":[["n","int"]]}],["none",{"record":[]}]]}]]}],["single",{"record":[["n","int"]]}]]}}]]}}]]},"data":{"groups":[{"items":[{"$tag":"pair","point":{"x":3,"y":4},"extra":{"$tag":"some","n":5}},{"$tag":"single","n":6}]},{"items":[]}]}}
```

Input `2 pair 3 4 yes 5 value 6 0` gives the following plain JSON.

```json
{"groups":[{"items":[{"$tag":"pair","point":{"x":3,"y":4},"extra":{"$tag":"some","n":5}},{"$tag":"single","n":6}]},{"items":[]}]}
```

The named choice composes with records, arrays and a nested choice.
Canonical JSON retains both Item arms in declaration order and both
extra arms, including the empty none record. The empty second items
array has that same element schema. The path `groups[0].items[0].n`
is absent. The projection `groups.items.n` gives `[[absent, 6], []]`.
In [Taillard](formats.md#taillard), `shop.seed` is common and each
arm's duration matrix is optional without a tag test. Reject a choice used as a pattern
capture or a named line choice inside `line`, including in a zero-count
array. Reject a reader that refers to itself.

```iris example
id: empty-variant
operation: read
--- spec
items: [0] choice {
  "n" => number { x: int }
  "s" => text { name: word }
}
--- input

--- expected data
{"iris":"1.0","schema":{"record":[["items",{"array":{"variant":[["number",{"record":[["x","int"]]}],["text",{"record":[["name","string"]]}]]}}]]},"data":{"items":[]}}
```

Empty input gives `{"items":[]}`. Its canonical schema keeps number
with x and text with name in that order. The dzn element type is
`record(string: tag, opt int: x, opt string: name)`. With count 1 and
input `n 3`, export `items = [(tag: "number", x: 3, name: <>)];`.
Renaming x to tag makes export fail even with count zero. The nested
choice in groups is also outside the simple dzn subset.

## Missing positions and original tokens

```iris example
id: sparse-flatten
operation: read
--- spec
sections until eof {
  weights: "n" keyed 1..4 of 1..
}
known = flatten(weights)
check all(w in known: w <= 3) "too heavy"
--- input
n 4 2
n 1 2
n 2 3
--- expected data
{"iris":"1.0","schema":{"record":[["weights",{"array":{"optional":"int"}}],["known",{"array":"int"}]]},"data":{"weights":[2,3,null,2],"known":[2,3,2]}}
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

```iris example
id: optional-rows
operation: read
--- spec
stations: [3] {
  sections until "END" {
    optional elevation: "E" int
    optional samples: "S" { row: [] int }
  }
}
elevations = stations.elevation
rows = flatten(stations.samples.row)
samples = flatten(rows)
--- input
E 12
S 1 2
END
END
E 0
S
END
--- expected data
{"iris":"1.0","schema":{"record":[["stations",{"array":{"record":[["elevation",{"optional":"int"}],["samples",{"optional":{"record":[["row",{"array":"int"}]]}}]]}}],["elevations",{"array":{"optional":"int"}}],["rows",{"array":{"array":"int"}}],["samples",{"array":"int"}]]},"data":{"stations":[{"elevation":12,"samples":{"row":[1,2]}},{},{"elevation":0,"samples":{"row":[]}}],"elevations":[12,null,0],"rows":[[1,2],[]],"samples":[1,2]}}
```

On `E 12\nS 1 2\nEND\nEND\nE 0\nS\nEND`, elevations are `[12,null,0]`,
rows are `[[1,2],[]]` and samples are `[1,2]`. The second station is
`{}`. Zero and an empty array both survive.

## Checks and complete files

```iris example
id: guarded-instance
operation: read
--- spec
instances key id {
  id: line word
  xs: line [] int
  check size(xs) > 0 "empty"
  check min(xs) >= 0 "negative"
  tail: line { x: int, check x > 0 "zero" }
}
--- input
A
1
1
--- expected data
{"iris":"1.0","schema":{"record":[["id","string"],["xs",{"array":"int"}],["tail",{"record":[["x","int"]]}]]},"data":{"id":"A","xs":[1],"tail":{"x":1}}}
```

| Input | Observation |
|---|---|
| `A\n\n0\nB\n-1\n1` | A rejects as empty. Skip both later checks, read 0, then reject B as negative. |
| `A\n\nbad` | Conversion of tail.x aborts even after rejection. |
| `A\n1\n1\nB\n2` | All operations fail on the missing tail of B, even selection of A. |
| `A\n1\n1\nA\n2\n1` | First item has key A. Full selection by A is ambiguous. |
| `A\n1\n1\nB\n\n0` | Read A successfully. Catalog lists both. Read-all reports B's rejection. |

Remove the first check. On `A\n\n1` evaluating `min([])` aborts the
file. Keeping the guard and changing the second check to `let lo = min(xs)`
also aborts. With the [counted reader](operations.md#one-file-several-instances)
on `1\nA\n1\nextra` all operations report trailing input.

For the [complete header](values.md#what-a-successful-check-establishes),
`Title: X\nCount: 0\nDATA` yields required title and count, and an
empty array. Omitting Count fails the check. Move the body inside
`instances` and the missing count aborts at `[n]` after rejection.
Replace the array with `check n > 0 "zero"` there and a missing count
rejects just this instance. Removing the completeness check instead
makes the absent operand in `n > 0` fatal. A check inside a possibly
empty loop cannot make a surrounding optional field required.

A missing optional key in [job shop](formats.md#job-shop) leaves an
entry selectable by index. The same applies to a key present only in
one choice arm. Resolve the key even when a check rejected the instance.

```iris example
id: all-shared-fields
operation: read_all
--- spec
count: line 0..
instances count key name {
  name: line word
  value: line int
  check value >= 0 "negative"
}
--- input
3
A
1
B
2
C
3
--- expected data
{"iris":"1.0","schema":{"array":{"record":[["count","int"],["name","string"],["value","int"]]}},"data":[{"count":3,"name":"A","value":1},{"count":3,"name":"B","value":2},{"count":3,"name":"C","value":3}]}
```

For `3\nA\n1\nB\n2\nC\n3\n`, read-all returns

```json
[{"count":3,"name":"A","value":1},{"count":3,"name":"B","value":2},{"count":3,"name":"C","value":3}]
```

Selecting index 1 or key `"B"` gives the second record. Change B's
value to −2. Reading A still succeeds, catalog lists the rejection at
index 1 and read-all fails there. Also remove C's value and all three
operations report the missing integer.

Use [the stations reader](#missing-positions-and-original-tokens).
Adding `check present(stations[0].elevation) "missing"` leaves the
element field optional. Put `check present(elevation) "missing"` inside
the station instead and it becomes required on success. The second
station now fails. On valid input `flatten(stations.elevation)` still
removes the declared optional layer. A direct unfiltered
`check all(s in stations: present(s.elevation)) "missing"` also makes
elevation required on every successful record. Filtering to a subset
does not. No row is required to exist.

## Numbers and vocabulary

```iris example
id: decimal-rounding
operation: read
--- spec
type Tenths = decimal places 1
xs: [3] Tenths
total = sum(xs)
x: float
nearest = round(x)
down = floor(x)
up = ceil(x)
--- input
36.6 36.60 36 -2.5
--- expected data
{"iris":"1.0","schema":{"record":[["xs",{"array":{"type":"int","places":1}}],["total","int"],["x","float"],["nearest","int"],["down","int"],["up","int"]]},"data":{"xs":[366,366,360],"total":1092,"x":-2.5,"nearest":-3,"down":-3,"up":-2}}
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

```iris example
id: bigint-zero
operation: read
--- spec
numbers: [3] bigint
terms: [0..] bigint
total = sum(terms)
--- input
+000 -0 -007 0
--- expected data
{"iris":"1.0","schema":{"record":[["numbers",{"array":"bigint"}],["terms",{"array":"bigint"}],["total","bigint"]]},"data":{"numbers":["0","0","-7"],"terms":[],"total":"0"}}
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

The dzn assignments are `numbers = ["0", "0", "-7"];`, `terms = [];`
and `total = "0";`. See [exact weights](data.md#choices-and-exact-weights)
for values outside the signed 64-bit range.

## Library resolution

```iris example
id: portable-library
operation: read
--- spec
n: 0..Gecode.max_int
values: [n] int
--- input
2 5 7
--- options
{"libraries": ["library Gecode\nlet max_int = 2\n"]}
--- expected data
{"iris":"1.0","schema":{"record":[["n","int"],["values",{"array":"int"}]]},"data":{"n":2,"values":[5,7]}}
```

Supply the following portable declaration to preparation.

```text
library Gecode
let max_int = 2
```

With input `2 5 7`, every host returns `{"n":2,"values":[5,7]}`.
Use the identical declaration in checking tools, generators and drivers.
The constant adds no field. Input `3 5 7 9` fails the declared bound at n.
Without that bound, a host conversion to a target range ending at 2
fails after reading n = 3 successfully. A resource stop under a small
host policy establishes neither result.

| Preparation change | Expected failure before input |
|---|---|
| Omit the registered Gecode library | Unresolved name at `Gecode.max_int` |
| Replace the member reference with `Gecode.absent` | Unknown member |
| Register Gecode twice or register `iris` | Duplicate or reserved namespace |
| Repeat max_int in the library | Duplicate constant |
| Declare `let max_int = 2n` | Mixed int and bigint bounds in `0..Gecode.max_int` |
| Declare `let max_int = 9223372036854775808` | Int literal out of range |
| Add `let scale = 1e309` | Nonfinite float |
| Replace 2 with `iris.max_int` or an arithmetic expression | Declaration requires a literal |

Add `let max_total = 18446744073709551615n` and
`let scale = 1.5` to the table. Both are legal in every host.
Direct typed registration and this text must resolve to the same types
and values. The intrinsic `iris.min_int`, `iris.max_int`, `iris.min_float`
and `iris.max_float` need no supplied file. Libraries cannot
execute callbacks, import another file or search for a missing namespace.
These library declarations are hand-derived preparation expectations.
The shared checks recognize reader specs and portable library declarations,
and validate the versioned expected documents. They do not resolve names or
evaluate reader specs.

## Progress and large counts

`rows: [1000000000] [0] int` on empty input describes a billion empty
rows. A host may stop for resources. If it finishes, `size(rows)` is
1000000000. With `rows: [1000000000] int` on `1 bad` a reader that
finishes must report the malformed second token. It cannot infer an
earlier missing item from the file length.

```iris example
id: progress-row
operation: read
--- spec
enabled: 0..1
rows: [] [enabled] int
--- input
1 7
--- expected data
{"iris":"1.0","schema":{"record":[["enabled","int"],["rows",{"array":{"array":"int"}}]]},"data":{"enabled":1,"rows":[[7]]}}
```

On `0 7` lookahead
sees 7 and the first row consumes nothing. Report no progress. On
`1 7` the result is `{"enabled":1,"rows":[[7]]}`.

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
for [the draft readers](formats.md), using typed selectors where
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

## Executable boundary and failure cases

These complete forms give the observations above machine-readable expectations.
All expected values and byte locations are derived from the declared rules.

```iris example
id: intro-free
operation: read
--- spec
values: [3] int
--- input
4 8
15
--- expected data
{"iris":"1.0","schema":{"record":[["values",{"array":"int"}]]},"data":{"values":[4,8,15]}}
```

```iris example
id: intro-wire
operation: read
--- spec
values: [0..] int
--- input
3 4 8 15
--- expected data
{"iris":"1.0","schema":{"record":[["values",{"array":"int"}]]},"data":{"values":[4,8,15]}}
```

```iris example
id: intro-bounded
operation: read
--- spec
values: line [3] int
--- input
4 8 15
--- expected data
{"iris":"1.0","schema":{"record":[["values",{"array":"int"}]]},"data":{"values":[4,8,15]}}
```

```iris example
id: intro-separate
operation: read
--- spec
values: [3] line int
--- input
4
8
15
--- expected data
{"iris":"1.0","schema":{"record":[["values",{"array":"int"}]]},"data":{"values":[4,8,15]}}
```

```iris example
id: intro-sentinel
operation: read
--- spec
values: [3] [until 0] int
--- input
4 8 0 0 15 0
--- expected data
{"iris":"1.0","schema":{"record":[["values",{"array":{"array":"int"}}]]},"data":{"values":[[4,8],[],[15]]}}
```

```iris example
id: rows-empty
operation: read
--- spec
rows: [] line [] int
--- input hex

--- expected data
{"iris":"1.0","schema":{"record":[["rows",{"array":{"array":"int"}}]]},"data":{"rows":[]}}
```

```iris example
id: rows-one-blank
operation: read
--- spec
rows: [] line [] int
--- input hex
0a
--- expected data
{"iris":"1.0","schema":{"record":[["rows",{"array":{"array":"int"}}]]},"data":{"rows":[[]]}}
```

```iris example
id: rows-crlf
operation: read
--- spec
rows: [] line [] int
--- input hex
34 20 38 0d 0a 0d 0a 31 35
--- expected data
{"iris":"1.0","schema":{"record":[["rows",{"array":{"array":"int"}}]]},"data":{"rows":[[4,8],[],[15]]}}
```

```iris example
id: rows-final-lf
operation: read
--- spec
rows: [] line [] int
--- input hex
34 20 38 0a 0a 31 35 0a
--- expected data
{"iris":"1.0","schema":{"record":[["rows",{"array":{"array":"int"}}]]},"data":{"rows":[[4,8],[],[15]]}}
```

```iris example
id: row-token-location
operation: read
--- spec
rows: [] line [] int
--- input
4 8
?
15
--- expected error
{"iris":"1.0","code":"E-INPUT-TOKEN","class":"input","message":"","spec_span":{"origin":null,"start":17,"end":20,"line":1,"column":18},"input_span":{"origin":null,"start":4,"end":5,"line":2,"column":1},"path":["rows",1,0],"instance":null,"context":[]}
```

```iris example
id: short-counted-row
operation: read
--- spec
n: line 0..
rows: [n] line {
  k: 0..
  ids: [k] 1..n
}
--- input
3
2 1
0
1 2
--- expected error
{"iris":"1.0","code":"E-INPUT-MISSING","class":"input","message":"","spec_span":{"origin":null,"start":49,"end":53,"line":4,"column":12},"input_span":{"origin":null,"start":5,"end":5,"line":2,"column":4},"path":["rows",0,"ids",1],"instance":null,"context":[]}
```

```iris example
id: extra-counted-row
operation: read
--- spec
n: line 0..
rows: [n] line {
  k: 0..
  ids: [k] 1..n
}
--- input
1
0 4
--- expected error
{"iris":"1.0","code":"E-INPUT-LINE-EXTRA","class":"input","message":"","spec_span":{"origin":null,"start":22,"end":26,"line":2,"column":11},"input_span":{"origin":null,"start":4,"end":5,"line":2,"column":3},"path":["rows",0],"instance":null,"context":[]}
```

```iris example
id: token-to-line
operation: read
--- spec
n: 1..
rows: [n] line [2] int
--- input
2 9
1 2 3
--- expected error
{"iris":"1.0","code":"E-INPUT-LINE-EXTRA","class":"input","message":"","spec_span":{"origin":null,"start":17,"end":21,"line":2,"column":11},"input_span":{"origin":null,"start":2,"end":3,"line":1,"column":3},"path":["rows",0],"instance":null,"context":[]}
```

```iris example
id: token-rows
operation: read
--- spec
n: 1..
rows: [n] [2] int
--- input
2 9
1 2 3
--- expected data
{"iris":"1.0","schema":{"record":[["n","int"],["rows",{"array":{"array":"int"}}]]},"data":{"n":2,"rows":[[9,1],[2,3]]}}
```

```iris example
id: groups-required-last
operation: read
--- spec
groups: [] {
  rows: [until blank] line raw
}
--- input hex
41 0a 0a 42 0a
--- expected error
{"iris":"1.0","code":"E-STRUCTURE-TERMINATOR","class":"structure","message":"","spec_span":{"origin":null,"start":22,"end":27,"line":2,"column":10},"input_span":{"origin":null,"start":5,"end":5,"line":4,"column":1},"path":["groups",1,"rows"],"instance":null,"context":[]}
```

```iris example
id: groups-required-final-blank
operation: read
--- spec
groups: [] {
  rows: [until blank] line raw
}
--- input hex
41 0a 0a 42 0a 0a
--- expected data
{"iris":"1.0","schema":{"record":[["groups",{"array":{"record":[["rows",{"array":"string"}]]}}]]},"data":{"groups":[{"rows":["A"]},{"rows":["B"]}]}}
```

```iris example
id: groups-eof-last
operation: read
--- spec
groups: [] {
  rows: [until blank or eof] line raw
}
--- input hex
41 0a 0a 42 0a
--- expected data
{"iris":"1.0","schema":{"record":[["groups",{"array":{"record":[["rows",{"array":"string"}]]}}]]},"data":{"groups":[{"rows":["A"]},{"rows":["B"]}]}}
```

```iris example
id: counts-empty
operation: read
--- spec
rows: [] [0..] int
--- input hex

--- expected data
{"iris":"1.0","schema":{"record":[["rows",{"array":{"array":"int"}}]]},"data":{"rows":[]}}
```

```iris example
id: counts-short
operation: read
--- spec
rows: [] [0..] int
--- input
2 5
--- expected error
{"iris":"1.0","code":"E-INPUT-MISSING","class":"input","message":"","spec_span":{"origin":null,"start":15,"end":18,"line":1,"column":16},"input_span":{"origin":null,"start":4,"end":4,"line":2,"column":1},"path":["rows",0,1],"instance":null,"context":[]}
```

```iris example
id: counts-negative
operation: read
--- spec
rows: [] [0..] int
--- input
-1
--- expected error
{"iris":"1.0","code":"E-INPUT-BOUNDS","class":"input","message":"","spec_span":{"origin":null,"start":10,"end":13,"line":1,"column":11},"input_span":{"origin":null,"start":0,"end":2,"line":1,"column":1},"path":["rows",0],"instance":null,"context":[]}
```

```iris example
id: opening-machine
operation: read
--- spec
n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
--- input
1
2 0 4 2 3
--- expected error
{"iris":"1.0","code":"E-INPUT-BOUNDS","class":"input","message":"","spec_span":{"origin":null,"start":61,"end":66,"line":5,"column":14},"input_span":{"origin":null,"start":8,"end":9,"line":2,"column":7},"path":["jobs",0,"steps",1,"machine"],"instance":null,"context":[]}
```

```iris example
id: count-does-not-bind
operation: parse
--- spec
n: 1..
jobs: [n] line {
  steps: [0..] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
--- expected error
{"iris":"1.0","code":"E-SOURCE-NAME","class":"source","message":"","spec_span":{"origin":null,"start":58,"end":59,"line":4,"column":18},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: keyed-duplicate-first
operation: read
--- spec
points: keyed 2 by id from 1 line { id: int, x: int }
check points[0].x >= 0 "negative x"
--- input
2 9
2 bad
--- expected error
{"iris":"1.0","code":"E-STRUCTURE-KEY","class":"structure","message":"","spec_span":{"origin":null,"start":8,"end":13,"line":1,"column":9},"input_span":{"origin":null,"start":4,"end":5,"line":2,"column":1},"path":["points"],"instance":null,"context":[]}
```

```iris example
id: keyed-original-line
operation: read
--- spec
points: keyed 2 by id from 1 line { id: int, x: int }
check points[0].x >= 0 "negative x"
--- input
2 9
1 -4
--- expected error
{"iris":"1.0","code":"E-CHECK-FAILED","class":"check","message":"","spec_span":{"origin":null,"start":54,"end":59,"line":2,"column":1},"input_span":{"origin":null,"start":6,"end":8,"line":2,"column":3},"path":["points",0,"x"],"instance":null,"context":[]}
```

```iris example
id: sentinel-empty
operation: read
--- spec
values: [until -1] 1..3 subtract 1
--- input
-1
--- expected data
{"iris":"1.0","schema":{"record":[["values",{"array":"int"}]]},"data":{"values":[]}}
```

```iris example
id: sentinel-bounded
operation: read
--- spec
values: [until -1] 1..3 subtract 1
--- input
1 3 -01
--- expected data
{"iris":"1.0","schema":{"record":[["values",{"array":"int"}]]},"data":{"values":[0,2]}}
```

```iris example
id: sentinel-bound
operation: read
--- spec
values: [until -1] 1..3 subtract 1
--- input
0 -1
--- expected error
{"iris":"1.0","code":"E-INPUT-BOUNDS","class":"input","message":"","spec_span":{"origin":null,"start":19,"end":23,"line":1,"column":20},"input_span":{"origin":null,"start":0,"end":1,"line":1,"column":1},"path":["values",0],"instance":null,"context":[]}
```

```iris example
id: sentinel-required
operation: read
--- spec
values: [until -1] 1..3 subtract 1
--- input
1 3
--- expected error
{"iris":"1.0","code":"E-INPUT-SENTINEL","class":"input","message":"","spec_span":{"origin":null,"start":9,"end":14,"line":1,"column":10},"input_span":{"origin":null,"start":4,"end":4,"line":2,"column":1},"path":["values"],"instance":null,"context":[]}
```

```iris example
id: sentinel-trailing
operation: read
--- spec
values: [until -1] 1..3 subtract 1
--- input
1 -1 3
--- expected error
{"iris":"1.0","code":"E-TRAILING-INPUT","class":"input","message":"","spec_span":null,"input_span":{"origin":null,"start":5,"end":6,"line":1,"column":6},"path":[],"instance":null,"context":[]}
```

```iris example
id: default-division
operation: read
--- spec
param divisor: int = 0
param count: 0.. = 6 / divisor
values: [count] int
--- input hex

--- expected error
{"iris":"1.0","code":"E-EVAL-DIVISION","class":"evaluation","message":"","spec_span":{"origin":null,"start":44,"end":45,"line":2,"column":22},"input_span":null,"path":["count"],"instance":null,"context":[]}
```

```iris example
id: supplied-negative-count
operation: read
--- spec
param divisor: int = 0
param count: 0.. = 6 / divisor
values: [count] int
--- input hex

--- params
{"count": "-1"}
--- expected error
{"iris":"1.0","code":"E-CALL-PARAMETER","class":"caller","message":"","spec_span":{"origin":null,"start":29,"end":34,"line":2,"column":7},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: conditional-missing
operation: read
--- spec
flag: 0..1
point: if flag == 1 then { x: int } else { x = 0 }
--- input
1
--- expected error
{"iris":"1.0","code":"E-INPUT-MISSING","class":"input","message":"","spec_span":{"origin":null,"start":41,"end":44,"line":2,"column":31},"input_span":{"origin":null,"start":2,"end":2,"line":2,"column":1},"path":["point","x"],"instance":null,"context":[]}
```

```iris example
id: conditional-schema
operation: read
--- spec
flag: 0..1
point: if flag == 1 then { x: int } else { y = 0 }
--- input
1 5
--- expected error
{"iris":"1.0","code":"E-SOURCE-TYPE","class":"source","message":"","spec_span":{"origin":null,"start":18,"end":20,"line":2,"column":8},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: named-count-is-not-value
operation: parse
--- spec
type Count = 0..
xs: [Count] int
--- expected error
{"iris":"1.0","code":"E-SOURCE-TYPE","class":"source","message":"","spec_span":{"origin":null,"start":22,"end":27,"line":2,"column":6},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: named-line
operation: read
--- spec
n: 0..
type Row = line [n] int
row: Row
--- input
0

--- expected data
{"iris":"1.0","schema":{"record":[["n","int"],["row",{"array":"int"}]]},"data":{"n":0,"row":[]}}
```

```iris example
id: nested-named-line
operation: read
--- spec
n: 0..
type Row = line [n] int
row: line Row
--- input
0
--- expected error
{"iris":"1.0","code":"E-SOURCE-CONTEXT","class":"source","message":"","spec_span":{"origin":null,"start":18,"end":22,"line":2,"column":12},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: raw-ignore-blanks
operation: read
--- spec
ignore blank lines
title: line raw
--- input hex
0a 20 20 78 20 0a
--- expected data
{"iris":"1.0","schema":{"record":[["title","string"]]},"data":{"title":"  x "}}
```

```iris example
id: ignore-delimiter-blank
operation: parse
--- spec
ignore blank lines
xs: [until blank] line raw
--- expected error
{"iris":"1.0","code":"E-SOURCE-CONTEXT","class":"source","message":"","spec_span":{"origin":null,"start":24,"end":29,"line":2,"column":6},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: ignore-delimiter-blank-or-eof
operation: parse
--- spec
ignore blank lines
xs: [until blank or eof] line raw
--- expected error
{"iris":"1.0","code":"E-SOURCE-CONTEXT","class":"source","message":"","spec_span":{"origin":null,"start":24,"end":29,"line":2,"column":6},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: matrix-strict
operation: read
--- spec
x: matrix[1,2] int strict
--- input
1 2
--- expected data
{"iris":"1.0","schema":{"record":[["x",{"matrix":"int"}]]},"data":{"x":{"shape":[1,2],"rows":[[1,2]]}}}
```

```iris example
id: matrix-wrapped
operation: read
--- spec
x: matrix[1,2] int wrapped
--- input
1
2
--- expected data
{"iris":"1.0","schema":{"record":[["x",{"matrix":"int"}]]},"data":{"x":{"shape":[1,2],"rows":[[1,2]]}}}
```

```iris example
id: matrix-free
operation: read
--- spec
x: matrix[2,1] int
--- input
1 2
--- expected data
{"iris":"1.0","schema":{"record":[["x",{"matrix":"int"}]]},"data":{"x":{"shape":[2,1],"rows":[[1],[2]]}}}
```

```iris example
id: matrix-zero-rows
operation: read
--- spec
x: matrix[0,3] int strict
--- input hex

--- expected data
{"iris":"1.0","schema":{"record":[["x",{"matrix":"int"}]]},"data":{"x":{"shape":[0,3],"rows":[]}}}
```

```iris example
id: matrix-zero-columns
operation: read
--- spec
x: matrix[2,0] int strict
--- input hex
0a 0a
--- expected data
{"iris":"1.0","schema":{"record":[["x",{"matrix":"int"}]]},"data":{"x":{"shape":[2,0],"rows":[[],[]]}}}
```

```iris example
id: matrix-short
operation: read
--- spec
x: matrix[1,2] int strict
--- input
1
2
--- expected error
{"iris":"1.0","code":"E-INPUT-MISSING","class":"input","message":"","spec_span":{"origin":null,"start":15,"end":18,"line":1,"column":16},"input_span":{"origin":null,"start":1,"end":1,"line":1,"column":2},"path":["x",0,1],"instance":null,"context":[]}
```

```iris example
id: matrix-extra
operation: read
--- spec
x: matrix[2,1] int wrapped
--- input
1 2
--- expected error
{"iris":"1.0","code":"E-INPUT-LINE-EXTRA","class":"input","message":"","spec_span":{"origin":null,"start":19,"end":26,"line":1,"column":20},"input_span":{"origin":null,"start":2,"end":3,"line":1,"column":3},"path":["x",0],"instance":null,"context":[]}
```

```iris example
id: label-word
operation: read
--- spec
label: choice {
  line "instance {id:int}" => numbered {}
  line "instance {name:word}" => named {}
}
--- input
instance A7
--- expected data
{"iris":"1.0","schema":{"record":[["label",{"variant":[["numbered",{"record":[["id","int"]]}],["named",{"record":[["name","string"]]}]]}]]},"data":{"label":{"$tag":"named","name":"A7"}}}
```

```iris example
id: label-overflow
operation: read
--- spec
label: choice {
  line "instance {id:int}" => numbered {}
  line "instance {name:word}" => named {}
}
--- input
instance 9223372036854775808
--- expected error
{"iris":"1.0","code":"E-INPUT-OVERFLOW","class":"input","message":"","spec_span":{"origin":null,"start":37,"end":40,"line":2,"column":22},"input_span":{"origin":null,"start":9,"end":28,"line":1,"column":10},"path":["label","id"],"instance":null,"context":[]}
```

```iris example
id: label-bound
operation: read
--- spec
label: choice {
  line "instance {id:1..}" => numbered {}
  line "instance {name:word}" => named {}
}
--- input
instance 0
--- expected error
{"iris":"1.0","code":"E-INPUT-BOUNDS","class":"input","message":"","spec_span":{"origin":null,"start":37,"end":40,"line":2,"column":22},"input_span":{"origin":null,"start":9,"end":10,"line":1,"column":10},"path":["label","id"],"instance":null,"context":[]}
```

```iris example
id: literal-first
operation: read
--- spec
label: choice {
  line "instance 007" => special {}
  line "instance {id:int}" => numbered {}
  line "instance {name:word}" => named {}
}
--- input
instance 007
--- expected data
{"iris":"1.0","schema":{"record":[["label",{"variant":[["special",{"record":[]}],["numbered",{"record":[["id","int"]]}],["named",{"record":[["name","string"]]}]]}]]},"data":{"label":{"$tag":"special"}}}
```

```iris example
id: literal-last
operation: read
--- spec
label: choice {
  line "instance {id:int}" => numbered {}
  line "instance {name:word}" => named {}
  line "instance 007" => special {}
}
--- input
instance 007
--- expected data
{"iris":"1.0","schema":{"record":[["label",{"variant":[["numbered",{"record":[["id","int"]]}],["named",{"record":[["name","string"]]}],["special",{"record":[]}]]}]]},"data":{"label":{"$tag":"numbered","id":7}}}
```

```iris example
id: empty-choice-fallback
operation: read
--- spec
label: choice {
  line "instance {id:int}" => numbered {}
  otherwise => named {}
}
--- input hex

--- expected error
{"iris":"1.0","code":"E-INPUT-MISSING","class":"input","message":"","spec_span":{"origin":null,"start":7,"end":13,"line":1,"column":8},"input_span":{"origin":null,"start":0,"end":0,"line":1,"column":1},"path":["label"],"instance":null,"context":[]}
```

```iris example
id: move-bound-commits
operation: read
--- spec
moves: [] line choice {
  "left" => turn { degrees: int }
  "go" => walk { distance: 0.. }
}
--- input
go -2
--- expected error
{"iris":"1.0","code":"E-INPUT-BOUNDS","class":"input","message":"","spec_span":{"origin":null,"start":85,"end":88,"line":3,"column":28},"input_span":{"origin":null,"start":3,"end":5,"line":1,"column":4},"path":["moves",0,"distance"],"instance":null,"context":[]}
```

```iris example
id: move-unknown
operation: read
--- spec
moves: [] line choice {
  "left" => turn { degrees: int }
  "go" => walk { distance: 0.. }
}
--- input
jump 2
--- expected error
{"iris":"1.0","code":"E-STRUCTURE-UNKNOWN","class":"structure","message":"","spec_span":{"origin":null,"start":15,"end":21,"line":1,"column":16},"input_span":{"origin":null,"start":0,"end":4,"line":1,"column":1},"path":["moves",0],"instance":null,"context":[]}
```

```iris example
id: interval-reversed
operation: read
--- spec
items: [] choice {
  "{n:0..}" => single {}
  "{lo:0..}-{hi:0..}" => interval { check lo <= hi "reversed interval" }
}
--- input
9-3
--- expected error
{"iris":"1.0","code":"E-CHECK-FAILED","class":"check","message":"","spec_span":{"origin":null,"start":80,"end":85,"line":3,"column":37},"input_span":{"origin":null,"start":0,"end":1,"line":1,"column":1},"path":["items",0,"lo"],"instance":null,"context":[]}
```

```iris example
id: section-empty
operation: read
--- spec
sections until "END" {
  optional title: "Title:" rest
  n: "Count:" int
  points: after "Points"
    [n] line { x: int, y: int }
}
--- input
Count: 0
Points
END
--- expected data
{"iris":"1.0","schema":{"record":[["title",{"optional":"string"}],["n","int"],["points",{"array":{"record":[["x","int"],["y","int"]]}}]]},"data":{"n":0,"points":[]}}
```

```iris example
id: section-missing
operation: read
--- spec
sections until "END" {
  optional title: "Title:" rest
  n: "Count:" int
  points: after "Points"
    [n] line { x: int, y: int }
}
--- input
Count: 0
END
--- expected error
{"iris":"1.0","code":"E-STRUCTURE-MISSING","class":"structure","message":"","spec_span":{"origin":null,"start":89,"end":97,"line":4,"column":17},"input_span":{"origin":null,"start":9,"end":12,"line":2,"column":1},"path":["points"],"instance":null,"context":[]}
```

```iris example
id: section-order
operation: read
--- spec
sections until "END" {
  optional title: "Title:" rest
  n: "Count:" int
  points: after "Points"
    [n] line { x: int, y: int }
}
--- input
Points
3 4
Count: 1
END
--- expected error
{"iris":"1.0","code":"E-STRUCTURE-ORDER","class":"structure","message":"","spec_span":{"origin":null,"start":89,"end":97,"line":4,"column":17},"input_span":{"origin":null,"start":0,"end":6,"line":1,"column":1},"path":["points"],"instance":null,"context":[]}
```

```iris example
id: section-duplicate
operation: read
--- spec
sections until "END" {
  optional title: "Title:" rest
  n: "Count:" int
  points: after "Points"
    [n] line { x: int, y: int }
}
--- input
Count: 0
Count: 0
Points
END
--- expected error
{"iris":"1.0","code":"E-STRUCTURE-REPEATED","class":"structure","message":"","spec_span":{"origin":null,"start":60,"end":68,"line":3,"column":6},"input_span":{"origin":null,"start":9,"end":15,"line":2,"column":1},"path":["n"],"instance":null,"context":[]}
```

```iris example
id: settled-packing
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
DIMENSION: 2
EDGE_WEIGHT_SECTION
0 1 1 0
EOF
--- expected data
{"iris":"1.0","schema":{"record":[["name",{"optional":"string"}],["comments",{"array":"string"}],["kind",{"optional":"string"}],["n","int"],["metric","string"],["packing","string"],["coord_type",{"optional":"string"}],["display_type",{"optional":"string"}],["nodes",{"optional":{"array":{"record":[["id","int"],["x","float"],["y","float"]]}}}],["weights",{"optional":{"matrix":"int"}}],["display",{"optional":{"array":{"record":[["id","int"],["x","float"],["y","float"]]}}}]]},"data":{"comments":[],"n":2,"metric":"EXPLICIT","packing":"FULL_MATRIX","weights":{"shape":[2,2],"rows":[[0,1],[1,0]]}}}
```

```iris example
id: settled-late-comment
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
DIMENSION: 2
EDGE_WEIGHT_SECTION
0 1 1 0
COMMENT: late
EOF
--- expected data
{"iris":"1.0","schema":{"record":[["name",{"optional":"string"}],["comments",{"array":"string"}],["kind",{"optional":"string"}],["n","int"],["metric","string"],["packing","string"],["coord_type",{"optional":"string"}],["display_type",{"optional":"string"}],["nodes",{"optional":{"array":{"record":[["id","int"],["x","float"],["y","float"]]}}}],["weights",{"optional":{"matrix":"int"}}],["display",{"optional":{"array":{"record":[["id","int"],["x","float"],["y","float"]]}}}]]},"data":{"comments":["late"],"n":2,"metric":"EXPLICIT","packing":"FULL_MATRIX","weights":{"shape":[2,2],"rows":[[0,1],[1,0]]}}}
```

```iris example
id: settled-late-default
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
DIMENSION: 2
EDGE_WEIGHT_SECTION
0 1 1 0
EDGE_WEIGHT_FORMAT: FULL_MATRIX
EOF
--- expected error
{"iris":"1.0","code":"E-STRUCTURE-REPEATED","class":"structure","message":"","spec_span":{"origin":null,"start":671,"end":693,"line":20,"column":12},"input_span":{"origin":null,"start":41,"end":60,"line":4,"column":1},"path":["packing"],"instance":null,"context":[]}
```

```iris example
id: matrix-before-dimension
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
EDGE_WEIGHT_SECTION
0 1 1 0
DIMENSION: 2
EOF
--- expected error
{"iris":"1.0","code":"E-STRUCTURE-ORDER","class":"structure","message":"","spec_span":{"origin":null,"start":1009,"end":1030,"line":25,"column":53},"input_span":{"origin":null,"start":0,"end":19,"line":1,"column":1},"path":["weights"],"instance":null,"context":[]}
```

```iris example
id: mixed-range
operation: parse
--- spec
x: 0..1.0
--- expected error
{"iris":"1.0","code":"E-SOURCE-TYPE","class":"source","message":"","spec_span":{"origin":null,"start":3,"end":9,"line":1,"column":4},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: bigint-product
operation: parse
--- spec
x = 1n * 2n
--- expected error
{"iris":"1.0","code":"E-SOURCE-TYPE","class":"source","message":"","spec_span":{"origin":null,"start":7,"end":8,"line":1,"column":8},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: bigint-count
operation: parse
--- spec
xs: [0n] int
--- expected error
{"iris":"1.0","code":"E-SOURCE-TYPE","class":"source","message":"","spec_span":{"origin":null,"start":5,"end":7,"line":1,"column":6},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: mixed-bigint-bound
operation: parse
--- spec
x: 1n..2
--- expected error
{"iris":"1.0","code":"E-SOURCE-TYPE","class":"source","message":"","spec_span":{"origin":null,"start":3,"end":8,"line":1,"column":4},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: mixed-bigint-add
operation: parse
--- spec
x = 1n + 1
--- expected error
{"iris":"1.0","code":"E-SOURCE-TYPE","class":"source","message":"","spec_span":{"origin":null,"start":7,"end":8,"line":1,"column":8},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: empty-string-sum
operation: parse
--- spec
xs: [0] word
x = sum(xs)
--- expected error
{"iris":"1.0","code":"E-SOURCE-TYPE","class":"source","message":"","spec_span":{"origin":null,"start":17,"end":20,"line":2,"column":5},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: flatten-int
operation: parse
--- spec
xs: [0] int
x = flatten(xs)
--- expected error
{"iris":"1.0","code":"E-SOURCE-TYPE","class":"source","message":"","spec_span":{"origin":null,"start":16,"end":23,"line":2,"column":5},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: recursive-reader
operation: parse
--- spec
type R = R
x: R
--- expected error
{"iris":"1.0","code":"E-SOURCE-NAME","class":"source","message":"","spec_span":{"origin":null,"start":9,"end":10,"line":1,"column":10},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: minimum-literal
operation: read
--- spec
x = -9223372036854775808
--- input hex

--- expected data
{"iris":"1.0","schema":{"record":[["x","int"]]},"data":{"x":-9223372036854775808}}
```

```iris example
id: minimum-remainder
operation: read
--- spec
x = -9223372036854775808 % -1
--- input hex

--- expected data
{"iris":"1.0","schema":{"record":[["x","int"]]},"data":{"x":0}}
```

```iris example
id: empty-computed-string
operation: read
--- spec
rows: [0] { c = "s" }
--- input hex

--- expected data
{"iris":"1.0","schema":{"record":[["rows",{"array":{"record":[["c","string"]]}}]]},"data":{"rows":[]}}
```

```iris example
id: empty-bigint-sum
operation: read
--- spec
xs: [0] bigint
total = sum(xs)
--- input hex

--- expected data
{"iris":"1.0","schema":{"record":[["xs",{"array":"bigint"}],["total","bigint"]]},"data":{"xs":[],"total":"0"}}
```

```iris example
id: float-ordered-sum
operation: read
--- spec
xs: [3] float
total = sum(xs)
--- input
1e16 1.0 -1e16
--- expected data
{"iris":"1.0","schema":{"record":[["xs",{"array":"float"}],["total","float"]]},"data":{"xs":[1e+16,1.0,-1e+16],"total":0.0}}
```

```iris example
id: positive-round
operation: read
--- spec
type Tenths = decimal places 1
xs: [3] Tenths
total = sum(xs)
x: float
nearest = round(x)
down = floor(x)
up = ceil(x)
--- input
36.6 36.60 36 2.5
--- expected data
{"iris":"1.0","schema":{"record":[["xs",{"array":{"type":"int","places":1}}],["total","int"],["x","float"],["nearest","int"],["down","int"],["up","int"]]},"data":{"xs":[366,366,360],"total":1092,"x":2.5,"nearest":3,"down":2,"up":3}}
```

```iris example
id: decimal-precision
operation: read
--- spec
type Tenths = decimal places 1
xs: [3] Tenths
total = sum(xs)
x: float
nearest = round(x)
down = floor(x)
up = ceil(x)
--- input
36.65 0 0 0
--- expected error
{"iris":"1.0","code":"E-INPUT-OVERFLOW","class":"input","message":"","spec_span":{"origin":null,"start":14,"end":30,"line":1,"column":15},"input_span":{"origin":null,"start":0,"end":5,"line":1,"column":1},"path":["xs",0],"instance":null,"context":[]}
```

```iris example
id: decimal-overflow
operation: read
--- spec
type Tenths = decimal places 1
xs: [3] Tenths
total = sum(xs)
x: float
nearest = round(x)
down = floor(x)
up = ceil(x)
--- input
922337203685477580.8 0 0 0
--- expected error
{"iris":"1.0","code":"E-INPUT-OVERFLOW","class":"input","message":"","spec_span":{"origin":null,"start":14,"end":30,"line":1,"column":15},"input_span":{"origin":null,"start":0,"end":20,"line":1,"column":1},"path":["xs",0],"instance":null,"context":[]}
```

```iris example
id: round-overflow
operation: read
--- spec
type Tenths = decimal places 1
xs: [3] Tenths
total = sum(xs)
x: float
nearest = round(x)
down = floor(x)
up = ceil(x)
--- input
36 36 36 1e30
--- expected error
{"iris":"1.0","code":"E-EVAL-OVERFLOW","class":"evaluation","message":"","spec_span":{"origin":null,"start":81,"end":86,"line":5,"column":11},"input_span":null,"path":["nearest"],"instance":null,"context":[]}
```

```iris example
id: bigint-sentinel
operation: read
--- spec
weights: [until 0n] 1n..
--- input
1 +00
--- expected data
{"iris":"1.0","schema":{"record":[["weights",{"array":"bigint"}]]},"data":{"weights":["1"]}}
```

```iris example
id: bigint-empty-sentinel
operation: read
--- spec
weights: [until 0n] 1n..
--- input
0
--- expected data
{"iris":"1.0","schema":{"record":[["weights",{"array":"bigint"}]]},"data":{"weights":[]}}
```

```iris example
id: bigint-suffix-input
operation: read
--- spec
x: bigint
--- input
7n
--- expected error
{"iris":"1.0","code":"E-INPUT-TOKEN","class":"input","message":"","spec_span":{"origin":null,"start":3,"end":9,"line":1,"column":4},"input_span":{"origin":null,"start":0,"end":2,"line":1,"column":1},"path":["x"],"instance":null,"context":[]}
```

```iris example
id: bigint-zero-variants
operation: read
--- spec
numbers: [3] bigint
terms: [0..] bigint
total = sum(terms)
--- input
000 -0 +007 0
--- expected data
{"iris":"1.0","schema":{"record":[["numbers",{"array":"bigint"}],["terms",{"array":"bigint"}],["total","bigint"]]},"data":{"numbers":["0","0","7"],"terms":[],"total":"0"}}
```

```iris example
id: bigint-plus
operation: read
--- spec
numbers: [3] bigint
terms: [0..] bigint
total = sum(terms)
--- input
+000 -0 +007 0
--- expected data
{"iris":"1.0","schema":{"record":[["numbers",{"array":"bigint"}],["terms",{"array":"bigint"}],["total","bigint"]]},"data":{"numbers":["0","0","7"],"terms":[],"total":"0"}}
```

```iris example
id: colour-text
operation: read
--- spec
colors: line chars "roygbv"
check size(colors) >= 3 "too short"
--- input
obbvb
--- expected data
{"iris":"1.0","schema":{"record":[["colors",{"array":"string"}]]},"data":{"colors":["o","b","b","v","b"]}}
```

```iris example
id: vocabulary-text
operation: read
--- spec
x: one of "low" | "high"
--- input
high
--- expected data
{"iris":"1.0","schema":{"record":[["x","string"]]},"data":{"x":"high"}}
```

```iris example
id: vocabulary-index
operation: read
--- spec
x: one of "low" | "high" as indices from 1
--- input
high
--- expected data
{"iris":"1.0","schema":{"record":[["x","int"]]},"data":{"x":2}}
```

```iris example
id: simple-choice-dzn
operation: dzn
--- spec
items: [1] choice {
  "n" => number { x: int }
  "s" => text { name: word }
}
--- input
n 3
--- expected dzn
items = [(tag: "number", x: 3, name: <>)];
```

```iris example
id: bigint-dzn
operation: dzn
--- spec
numbers: [3] bigint
terms: [0..] bigint
total = sum(terms)
--- input
+000 -0 -007 0
--- expected dzn
numbers = ["0", "0", "-7"];
terms = [];
total = "0";
```

```iris example
id: float-negative-zero-dzn
operation: dzn
--- spec
x: float
--- input
-0
--- expected dzn
x = -0.0;
```

```iris example
id: opening-offsets
operation: dzn
--- spec
n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
--- input
2
2 0 4 1 3
0
--- expected dzn
n = 2;
jobs_m = [2, 0];
jobs_steps_offsets = [0, 2, 2];
jobs_steps_machine = [0, 1];
jobs_steps_duration = [4, 3];
```

```iris example
id: empty-middle-offsets
operation: dzn
--- spec
jobs: [3] { steps: [0..] { machine: int, duration: int } }
--- input
2 0 4 1 3 0 1 1 9
--- expected dzn
jobs_steps_offsets = [0, 2, 2, 3];
jobs_steps_machine = [0, 1, 1];
jobs_steps_duration = [4, 3, 9];
```

```iris example
id: selected-before-rejection
operation: read
--- spec
count: line 0..
instances count key name {
  name: line word
  value: line int
  check value >= 0 "negative"
}
--- input
3
A
1
B
-2
C
3
--- options
{"selector": {"index": 0}}
--- expected data
{"iris":"1.0","schema":{"record":[["count","int"],["name","string"],["value","int"]]},"data":{"count":3,"name":"A","value":1}}
```

```iris example
id: all-first-rejection
operation: read_all
--- spec
count: line 0..
instances count key name {
  name: line word
  value: line int
  check value >= 0 "negative"
}
--- input
3
A
1
B
-2
C
3
--- expected error
{"iris":"1.0","code":"E-CHECK-FAILED","class":"check","message":"","spec_span":{"origin":null,"start":81,"end":86,"line":5,"column":3},"input_span":{"origin":null,"start":8,"end":10,"line":5,"column":1},"path":["value"],"instance":1,"context":[]}
```

```iris example
id: catalog-rejections
operation: catalog
--- spec
count: line 0..
instances count key name {
  name: line word
  value: line int
  check value >= 0 "negative"
}
--- input
3
A
1
B
-2
C
3
--- expected data
{"iris":"1.0","catalog":[{"index":0,"key":{"type":"string","value":"A"},"rejection":null},{"index":1,"key":{"type":"string","value":"B"},"rejection":{"iris":"1.0","code":"E-CHECK-FAILED","class":"check","message":"","spec_span":{"origin":null,"start":81,"end":86,"line":5,"column":3},"input_span":{"origin":null,"start":8,"end":10,"line":5,"column":1},"path":["value"],"instance":1,"context":[]}},{"index":2,"key":{"type":"string","value":"C"},"rejection":null}]}
```

```iris example
id: fatal-after-rejection-read
operation: read
--- spec
count: line 0..
instances count key name {
  name: line word
  value: line int
  check value >= 0 "negative"
}
--- input
3
A
1
B
-2
C
--- options
{"selector": {"index": 0}}
--- expected error
{"iris":"1.0","code":"E-INPUT-MISSING","class":"input","message":"","spec_span":{"origin":null,"start":70,"end":74,"line":4,"column":10},"input_span":{"origin":null,"start":13,"end":13,"line":7,"column":1},"path":["value"],"instance":2,"context":[]}
```

```iris example
id: fatal-after-rejection-read-all
operation: read_all
--- spec
count: line 0..
instances count key name {
  name: line word
  value: line int
  check value >= 0 "negative"
}
--- input
3
A
1
B
-2
C
--- expected error
{"iris":"1.0","code":"E-INPUT-MISSING","class":"input","message":"","spec_span":{"origin":null,"start":70,"end":74,"line":4,"column":10},"input_span":{"origin":null,"start":13,"end":13,"line":7,"column":1},"path":["value"],"instance":2,"context":[]}
```

```iris example
id: fatal-after-rejection-catalog
operation: catalog
--- spec
count: line 0..
instances count key name {
  name: line word
  value: line int
  check value >= 0 "negative"
}
--- input
3
A
1
B
-2
C
--- expected error
{"iris":"1.0","code":"E-INPUT-MISSING","class":"input","message":"","spec_span":{"origin":null,"start":70,"end":74,"line":4,"column":10},"input_span":{"origin":null,"start":13,"end":13,"line":7,"column":1},"path":["value"],"instance":2,"context":[]}
```

```iris example
id: typed-key-b
operation: read
--- spec
count: line 0..
instances count key name {
  name: line word
  value: line int
  check value >= 0 "negative"
}
--- input
3
A
1
B
2
C
3
--- options
{"selector": {"key_string": "B"}}
--- expected data
{"iris":"1.0","schema":{"record":[["count","int"],["name","string"],["value","int"]]},"data":{"count":3,"name":"B","value":2}}
```

```iris example
id: zero-instances-all
operation: read_all
--- spec
count: line 0..
instances count key name {
  name: line word
  value: line int
  check value >= 0 "negative"
}
--- input
0
--- expected data
{"iris":"1.0","schema":{"array":{"record":[["count","int"],["name","string"],["value","int"]]}},"data":[]}
```

```iris example
id: first-rejection-guard
operation: read_all
--- spec
instances key id {
  id: line word
  xs: line [] int
  check size(xs) > 0 "empty"
  check min(xs) >= 0 "negative"
  tail: line { x: int, check x > 0 "zero" }
}
--- input
A

0
B
-1
1
--- expected error
{"iris":"1.0","code":"E-CHECK-FAILED","class":"check","message":"","spec_span":{"origin":null,"start":55,"end":60,"line":4,"column":3},"input_span":{"origin":null,"start":2,"end":2,"line":2,"column":1},"path":["xs"],"instance":0,"context":[]}
```

```iris example
id: rejected-tail-conversion
operation: read
--- spec
instances key id {
  id: line word
  xs: line [] int
  check size(xs) > 0 "empty"
  check min(xs) >= 0 "negative"
  tail: line { x: int, check x > 0 "zero" }
}
--- input
A

bad
--- expected error
{"iris":"1.0","code":"E-INPUT-TOKEN","class":"input","message":"","spec_span":{"origin":null,"start":132,"end":135,"line":6,"column":19},"input_span":{"origin":null,"start":3,"end":6,"line":3,"column":1},"path":["tail","x"],"instance":0,"context":[]}
```

```iris example
id: unguarded-empty-min
operation: read
--- spec
instances key id {
  id: line word
  xs: line [] int
  check min(xs) >= 0 "negative"
  tail: line { x: int, check x > 0 "zero" }
}
--- input
A

1
--- expected error
{"iris":"1.0","code":"E-EVAL-EMPTY","class":"evaluation","message":"","spec_span":{"origin":null,"start":61,"end":64,"line":4,"column":9},"input_span":null,"path":[],"instance":0,"context":[]}
```

```iris example
id: library-unknown-member
operation: parse
--- spec
n: 0..Gecode.absent
values: [n] int
--- options
{"libraries": ["library Gecode\nlet max_int = 2\n"]}
--- expected error
{"iris":"1.0","code":"E-SOURCE-LIBRARY","class":"source","message":"","spec_span":{"origin":null,"start":13,"end":19,"line":1,"column":14},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: library-duplicate-namespace
operation: parse
--- spec
n: 0..Gecode.max_int
values: [n] int
--- options
{"libraries": ["library Gecode\nlet max_int = 2\n", "library Gecode\nlet max_int = 2\n"]}
--- expected error
{"iris":"1.0","code":"E-SOURCE-LIBRARY","class":"source","message":"","spec_span":{"origin":null,"start":8,"end":14,"line":1,"column":9},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: library-reserved-namespace
operation: parse
--- spec
n: 0..Gecode.max_int
values: [n] int
--- options
{"libraries": ["library iris\nlet max_int = 2\n"]}
--- expected error
{"iris":"1.0","code":"E-SOURCE-LIBRARY","class":"source","message":"","spec_span":{"origin":null,"start":8,"end":12,"line":1,"column":9},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: library-duplicate-constant
operation: parse
--- spec
n: 0..Gecode.max_int
values: [n] int
--- options
{"libraries": ["library Gecode\nlet max_int = 2\nlet max_int = 2\n"]}
--- expected error
{"iris":"1.0","code":"E-LIBRARY-CONSTANT","class":"source","message":"","spec_span":{"origin":null,"start":35,"end":42,"line":3,"column":5},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: library-mixed-library-bound
operation: parse
--- spec
n: 0..Gecode.max_int
values: [n] int
--- options
{"libraries": ["library Gecode\nlet max_int = 2n\n"]}
--- expected error
{"iris":"1.0","code":"E-SOURCE-TYPE","class":"source","message":"","spec_span":{"origin":null,"start":3,"end":20,"line":1,"column":4},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: library-nonfinite-library
operation: parse
--- spec
n: 0..Gecode.max_int
values: [n] int
--- options
{"libraries": ["library Gecode\nlet max_int = 2\nlet scale = 1e309\n"]}
--- expected error
{"iris":"1.0","code":"E-LIBRARY-CONSTANT","class":"source","message":"","spec_span":{"origin":null,"start":43,"end":48,"line":3,"column":13},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: library-nonliteral-library
operation: parse
--- spec
n: 0..Gecode.max_int
values: [n] int
--- options
{"libraries": ["library Gecode\nlet max_int = iris.max_int\n"]}
--- expected error
{"iris":"1.0","code":"E-LIBRARY-SYNTAX","class":"source","message":"","spec_span":{"origin":null,"start":29,"end":33,"line":2,"column":15},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: library-all-scalars
operation: read
--- spec
x = Limits.total
y = Limits.scale
z = Limits.label
b = Limits.enabled
--- input hex

--- options
{"libraries": ["library Limits\nlet total = 18446744073709551615n\nlet scale = 1.5\nlet label = \"ok\"\nlet enabled = true\n"]}
--- expected data
{"iris":"1.0","schema":{"record":[["x","bigint"],["y","float"],["z","string"],["b","bool"]]},"data":{"x":"18446744073709551615","y":1.5,"z":"ok","b":true}}
```

```iris example
id: taillard-catalog-spans
operation: catalog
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
          2           2        1111        2222           9           7
Times
  3  4
  5  2
Machines
  1  2
  2  1
Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound
          2           2        3333        4444          10           8
Times
  2  6
  4  3
Machines
  2  2
  1  2
Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound
          2           2        5555        6666           7           9
Times
  1  5
  3  4
Machines
  1  2
  1  2
--- expected data
{"iris":"1.0","catalog":[{"index":0,"key":{"type":"int","value":1111},"rejection":null},{"index":1,"key":{"type":"int","value":3333},"rejection":{"iris":"1.0","code":"E-CHECK-FAILED","class":"check","message":"","spec_span":{"origin":null,"start":703,"end":708,"line":15,"column":7},"input_span":{"origin":null,"start":377,"end":378,"line":15,"column":6},"path":["shop","order",0,1],"instance":1,"context":[{"path":["shop","order",0],"input_span":{"origin":null,"start":374,"end":374,"line":15,"column":3}}]}},{"index":2,"key":{"type":"int","value":5555},"rejection":{"iris":"1.0","code":"E-CHECK-FAILED","class":"check","message":"","spec_span":{"origin":null,"start":773,"end":778,"line":18,"column":3},"input_span":{"origin":null,"start":534,"end":535,"line":18,"column":71},"path":["shop","lower"],"instance":2,"context":[]}}]}
```

```iris example
id: taillard-selected-rejection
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
          2           2        1111        2222           9           7
Times
  3  4
  5  2
Machines
  1  2
  2  1
Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound
          2           2        3333        4444          10           8
Times
  2  6
  4  3
Machines
  2  2
  1  2
Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound
          2           2        5555        6666           7           9
Times
  1  5
  3  4
Machines
  1  2
  1  2
--- options
{"selector": {"key_int": 3333}}
--- expected error
{"iris":"1.0","code":"E-CHECK-FAILED","class":"check","message":"","spec_span":{"origin":null,"start":703,"end":708,"line":15,"column":7},"input_span":{"origin":null,"start":377,"end":378,"line":15,"column":6},"path":["shop","order",0,1],"instance":1,"context":[{"path":["shop","order",0],"input_span":{"origin":null,"start":374,"end":374,"line":15,"column":3}}]}
```

```iris example
id: reserved-discard
operation: parse
--- spec
let _ = 1
--- expected error
{"iris":"1.0","code":"E-SOURCE-NAME","class":"source","message":"","spec_span":{"origin":null,"start":4,"end":5,"line":1,"column":5},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: reserved-field
operation: parse
--- spec
let check = 1
--- expected error
{"iris":"1.0","code":"E-SOURCE-NAME","class":"source","message":"","spec_span":{"origin":null,"start":4,"end":9,"line":1,"column":5},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: late-setting
operation: parse
--- spec
x: int
comment "#"
--- expected error
{"iris":"1.0","code":"E-SOURCE-CONTEXT","class":"source","message":"","spec_span":{"origin":null,"start":7,"end":14,"line":2,"column":1},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: repeated-setting
operation: parse
--- spec
comment "#"
comment "#"
x: int
--- expected error
{"iris":"1.0","code":"E-SOURCE-DUPLICATE","class":"source","message":"","spec_span":{"origin":null,"start":12,"end":19,"line":2,"column":1},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: nonboolean-check
operation: parse
--- spec
check 1 "no truthiness"
--- expected error
{"iris":"1.0","code":"E-SOURCE-TYPE","class":"source","message":"","spec_span":{"origin":null,"start":6,"end":7,"line":1,"column":7},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: settings-prefix
operation: read
--- spec
format "example"
stop "%"
comment "#"
separators ","
x: int
--- input
1
%
ignored
--- expected data
{"iris":"1.0","schema":{"record":[["x","int"]]},"data":{"x":1}}
```

```iris example
id: original-bom-crlf
operation: read
--- spec
comment "#"
xs: [] line int
--- input hex
ef bb bf 23 20 69 67 6e 6f 72 65 64 0d 0a 31 0d 0a 3f 0d 0a
--- expected error
{"iris":"1.0","code":"E-INPUT-TOKEN","class":"input","message":"","spec_span":{"origin":null,"start":24,"end":27,"line":2,"column":13},"input_span":{"origin":null,"start":17,"end":18,"line":3,"column":1},"path":["xs",1],"instance":null,"context":[]}
```

## Executable example notation

Use an unindented backtick fence with info exactly `iris example`. Its first
line is `id: name-in-kebab-case`, unique across this version. Optional
`operation: read|parse|catalog|read_all|dzn` follows; the default is read.
The parts, in order, are `--- spec`, `--- input`, optional `--- params`,
optional `--- options`, and one `--- expected data|parse|error|dzn`.
Parse may omit input. Params is a JSON object of string arguments. Options
is a JSON object with only these optional members:

- `selector`: exactly one of `{"index":1}`, `{"key_int":7}` or
  `{"key_string":"B"}`. It applies to read or dzn.
- `libraries`: an ordered array of portable library source strings. Each
  becomes a separate supplied file, preserving declaration order and bytes.
- `requested_version`: a caller's version request, used for the refusal case;
  the suite and expected documents still describe 1.0.

Each literal part ends in LF. Use `no-final-newline` on spec, input or dzn
when needed. Use `hex` on those parts for arbitrary bytes, including an empty
input, CRLF or invalid UTF-8. These are byte encodings, not language escapes.
JSON expectations use the contracts in [Data](data.md) and [Errors](errors.md).
The extractor validates every block before replacing its owned destination.
The case loader validates operation-specific options and expected values;
the grammar checker recognizes reader and library syntax separately. It does
not resolve references, check types or evaluate input.

The 49 original Iris fences all have executable forms in their original
chapters, including the exercise in [Evidence](evidence.md). Historical 0.1
notation and host API sketches are informative, with text or host-language
fences. The prose tables explain scenarios whose complete extracted forms
appear above. Resource-heavy predictions describe permitted stops and are
not portable completion requirements.

## Decision coverage

Each row refers to its numbered disposition in the [63-decision
triage](../../docs/1.0-triage.md). The chapter is normative; the named grammar
production covers the syntax, and the final column names extracted examples.
Host ownership, narrowing, bulk access and resource policies add no source
production. Deferred and rejected parts remain outside the language: no user
functions, enum classes, arbitrary permutations, picture padding, regexes,
extra part statements, optional-prefix parsing, map type, general decimal
arithmetic, nondecimal bigint, bigint products, executable/versioned libraries,
incremental reading, version header, implicit promotion or truthiness.

| Decision | Normative rule and grammar | Failure and executable examples |
|---|---|---|
| 56 | [types and shapes](values.md#types-and-shapes); `stmt, reader, expr` | E-SOURCE-TYPE; opening-jobshop, empty-computed-string, computed-total, optional-rows, empty-string-sum |
| 15 | [types and shapes](values.md#types-and-shapes); `stmt, reader, expr` | E-SOURCE-TYPE; opening-jobshop, empty-computed-string, computed-total, optional-rows, empty-string-sum |
| 48 | [types and shapes](values.md#types-and-shapes); `stmt, reader, expr` | E-SOURCE-TYPE; opening-jobshop, empty-computed-string, computed-total, optional-rows, empty-string-sum |
| 7 | [types and shapes](values.md#types-and-shapes); `stmt, reader, expr` | E-SOURCE-TYPE; opening-jobshop, empty-computed-string, computed-total, optional-rows, empty-string-sum |
| 43 | [types and shapes](values.md#types-and-shapes); `stmt, reader, expr` | E-SOURCE-TYPE; opening-jobshop, empty-computed-string, computed-total, optional-rows, empty-string-sum |
| 19 | [types and shapes](values.md#types-and-shapes); `stmt, reader, expr` | E-SOURCE-TYPE; opening-jobshop, empty-computed-string, computed-total, optional-rows, empty-string-sum |
| 18 | [types and shapes](values.md#types-and-shapes); `stmt, reader, expr` | E-SOURCE-TYPE; opening-jobshop, empty-computed-string, computed-total, optional-rows, empty-string-sum |
| 52 | [types and shapes](values.md#types-and-shapes); `stmt, reader, expr` | E-SOURCE-TYPE; opening-jobshop, empty-computed-string, computed-total, optional-rows, empty-string-sum |
| 9 | [cursor](reading.md#cursor); `reader, scalar, stmt` | E-INPUT-MISSING, E-SOURCE-PATTERN; unicode-picture, colour-indices, matrix-zero-rows, format-psplib, short-counted-row, named-path |
| 49 | [cursor](reading.md#cursor); `reader, scalar, stmt` | E-INPUT-MISSING, E-SOURCE-PATTERN; unicode-picture, colour-indices, matrix-zero-rows, format-psplib, short-counted-row, named-path |
| 58 | [cursor](reading.md#cursor); `reader, scalar, stmt` | E-INPUT-MISSING, E-SOURCE-PATTERN; unicode-picture, colour-indices, matrix-zero-rows, format-psplib, short-counted-row, named-path |
| 14 | [cursor](reading.md#cursor); `reader, scalar, stmt` | E-INPUT-MISSING, E-SOURCE-PATTERN; unicode-picture, colour-indices, matrix-zero-rows, format-psplib, short-counted-row, named-path |
| 46 | [cursor](reading.md#cursor); `reader, scalar, stmt` | E-INPUT-MISSING, E-SOURCE-PATTERN; unicode-picture, colour-indices, matrix-zero-rows, format-psplib, short-counted-row, named-path |
| 31 | [cursor](reading.md#cursor); `reader, scalar, stmt` | E-INPUT-MISSING, E-SOURCE-PATTERN; unicode-picture, colour-indices, matrix-zero-rows, format-psplib, short-counted-row, named-path |
| 33 | [cursor](reading.md#cursor); `reader, scalar, stmt` | E-INPUT-MISSING, E-SOURCE-PATTERN; unicode-picture, colour-indices, matrix-zero-rows, format-psplib, short-counted-row, named-path |
| 35 | [cursor](reading.md#cursor); `reader, scalar, stmt` | E-INPUT-MISSING, E-SOURCE-PATTERN; unicode-picture, colour-indices, matrix-zero-rows, format-psplib, short-counted-row, named-path |
| 50 | [cursor](reading.md#cursor); `reader, scalar, stmt` | E-INPUT-MISSING, E-SOURCE-PATTERN; unicode-picture, colour-indices, matrix-zero-rows, format-psplib, short-counted-row, named-path |
| 34 | [cursor](reading.md#cursor); `reader, scalar, stmt` | E-INPUT-MISSING, E-SOURCE-PATTERN; unicode-picture, colour-indices, matrix-zero-rows, format-psplib, short-counted-row, named-path |
| 36 | [cursor](reading.md#cursor); `reader, scalar, stmt` | E-INPUT-MISSING, E-SOURCE-PATTERN; unicode-picture, colour-indices, matrix-zero-rows, format-psplib, short-counted-row, named-path |
| 37 | [cursor](reading.md#cursor); `reader, scalar, stmt` | E-INPUT-MISSING, E-SOURCE-PATTERN; unicode-picture, colour-indices, matrix-zero-rows, format-psplib, short-counted-row, named-path |
| 57 | [the interface](data.md#the-interface); `reader; host/export contract` | E-EXPORT-SCHEMA, E-EXPORT-NAME; opening-offsets, empty-middle-offsets, simple-choice-dzn, float-negative-zero-dzn, portable-library |
| 27 | [the interface](data.md#the-interface); `reader; host/export contract` | E-EXPORT-SCHEMA, E-EXPORT-NAME; opening-offsets, empty-middle-offsets, simple-choice-dzn, float-negative-zero-dzn, portable-library |
| 26 | [the interface](data.md#the-interface); `reader; host/export contract` | E-EXPORT-SCHEMA, E-EXPORT-NAME; opening-offsets, empty-middle-offsets, simple-choice-dzn, float-negative-zero-dzn, portable-library |
| 62 | [the interface](data.md#the-interface); `reader; host/export contract` | E-EXPORT-SCHEMA, E-EXPORT-NAME; opening-offsets, empty-middle-offsets, simple-choice-dzn, float-negative-zero-dzn, portable-library |
| 63 | [the interface](data.md#the-interface); `reader; host/export contract` | E-EXPORT-SCHEMA, E-EXPORT-NAME; opening-offsets, empty-middle-offsets, simple-choice-dzn, float-negative-zero-dzn, portable-library |
| 4 | [source](reading.md#source); `start, item, stmt` | E-SOURCE-NAME, E-SOURCE-CONTEXT, E-SOURCE-DUPLICATE; reserved-field, settings-prefix, repeated-setting, error-source-character |
| 5 | [source](reading.md#source); `start, item, stmt` | E-SOURCE-NAME, E-SOURCE-CONTEXT, E-SOURCE-DUPLICATE; reserved-field, settings-prefix, repeated-setting, error-source-character |
| 6 | [source](reading.md#source); `start, item, stmt` | E-SOURCE-NAME, E-SOURCE-CONTEXT, E-SOURCE-DUPLICATE; reserved-field, settings-prefix, repeated-setting, error-source-character |
| 8 | [source](reading.md#source); `start, item, stmt` | E-SOURCE-NAME, E-SOURCE-CONTEXT, E-SOURCE-DUPLICATE; reserved-field, settings-prefix, repeated-setting, error-source-character |
| 44 | [source](reading.md#source); `start, item, stmt` | E-SOURCE-NAME, E-SOURCE-CONTEXT, E-SOURCE-DUPLICATE; reserved-field, settings-prefix, repeated-setting, error-source-character |
| 45 | [source](reading.md#source); `start, item, stmt` | E-SOURCE-NAME, E-SOURCE-CONTEXT, E-SOURCE-DUPLICATE; reserved-field, settings-prefix, repeated-setting, error-source-character |
| 1 | [sections](reading.md#sections); `arm, labels, reader` | E-STRUCTURE-MISSING, E-STRUCTURE-ORDER, E-STRUCTURE-KEY; section-empty, section-order, settled-late-default, keyed-duplicate-first, format-col |
| 2 | [sections](reading.md#sections); `arm, labels, reader` | E-STRUCTURE-MISSING, E-STRUCTURE-ORDER, E-STRUCTURE-KEY; section-empty, section-order, settled-late-default, keyed-duplicate-first, format-col |
| 38 | [sections](reading.md#sections); `arm, labels, reader` | E-STRUCTURE-MISSING, E-STRUCTURE-ORDER, E-STRUCTURE-KEY; section-empty, section-order, settled-late-default, keyed-duplicate-first, format-col |
| 51 | [sections](reading.md#sections); `arm, labels, reader` | E-STRUCTURE-MISSING, E-STRUCTURE-ORDER, E-STRUCTURE-KEY; section-empty, section-order, settled-late-default, keyed-duplicate-first, format-col |
| 40 | [sections](reading.md#sections); `arm, labels, reader` | E-STRUCTURE-MISSING, E-STRUCTURE-ORDER, E-STRUCTURE-KEY; section-empty, section-order, settled-late-default, keyed-duplicate-first, format-col |
| 30 | [alternatives](reading.md#alternatives); `branch, reader` | E-STRUCTURE-UNKNOWN; nested-variant, literal-first, label-overflow, format-wcnf |
| 41 | [alternatives](reading.md#alternatives); `branch, reader` | E-STRUCTURE-UNKNOWN; nested-variant, literal-first, label-overflow, format-wcnf |
| 10 | [numbers](values.md#numbers); `scalar, numeric_range, expr` | E-SOURCE-TYPE, E-EVAL-OVERFLOW; adjusted-sentinel, minimum-remainder, minimum-literal, decimal-rounding, float-ordered-sum, format-wcnf |
| 11 | [numbers](values.md#numbers); `scalar, numeric_range, expr` | E-SOURCE-TYPE, E-EVAL-OVERFLOW; adjusted-sentinel, minimum-remainder, minimum-literal, decimal-rounding, float-ordered-sum, format-wcnf |
| 13 | [numbers](values.md#numbers); `scalar, numeric_range, expr` | E-SOURCE-TYPE, E-EVAL-OVERFLOW; adjusted-sentinel, minimum-remainder, minimum-literal, decimal-rounding, float-ordered-sum, format-wcnf |
| 17 | [numbers](values.md#numbers); `scalar, numeric_range, expr` | E-SOURCE-TYPE, E-EVAL-OVERFLOW; adjusted-sentinel, minimum-remainder, minimum-literal, decimal-rounding, float-ordered-sum, format-wcnf |
| 28 | [numbers](values.md#numbers); `scalar, numeric_range, expr` | E-SOURCE-TYPE, E-EVAL-OVERFLOW; adjusted-sentinel, minimum-remainder, minimum-literal, decimal-rounding, float-ordered-sum, format-wcnf |
| 29 | [numbers](values.md#numbers); `scalar, numeric_range, expr` | E-SOURCE-TYPE, E-EVAL-OVERFLOW; adjusted-sentinel, minimum-remainder, minimum-literal, decimal-rounding, float-ordered-sum, format-wcnf |
| 42 | [numbers](values.md#numbers); `scalar, numeric_range, expr` | E-SOURCE-TYPE, E-EVAL-OVERFLOW; adjusted-sentinel, minimum-remainder, minimum-literal, decimal-rounding, float-ordered-sum, format-wcnf |
| 32 | [numbers](values.md#numbers); `scalar, numeric_range, expr` | E-SOURCE-TYPE, E-EVAL-OVERFLOW; adjusted-sentinel, minimum-remainder, minimum-literal, decimal-rounding, float-ordered-sum, format-wcnf |
| 61 | [numbers](values.md#numbers); `scalar, numeric_range, expr` | E-SOURCE-TYPE, E-EVAL-OVERFLOW; adjusted-sentinel, minimum-remainder, minimum-literal, decimal-rounding, float-ordered-sum, format-wcnf |
| 47 | [prepare once](operations.md#prepare-once); `library_file, library_literal, item` | E-SOURCE-LIBRARY, E-LIBRARY-CONSTANT, E-CALL-PARAMETER; library-all-scalars, library-nonliteral-library, lazy-default, default-division |
| 60 | [prepare once](operations.md#prepare-once); `library_file, library_literal, item` | E-SOURCE-LIBRARY, E-LIBRARY-CONSTANT, E-CALL-PARAMETER; library-all-scalars, library-nonliteral-library, lazy-default, default-division |
| 21 | [prepare once](operations.md#prepare-once); `library_file, library_literal, item` | E-SOURCE-LIBRARY, E-LIBRARY-CONSTANT, E-CALL-PARAMETER; library-all-scalars, library-nonliteral-library, lazy-default, default-division |
| 22 | [one file several instances](operations.md#one-file-several-instances); `item (instances)` | E-CALL-SELECTION; instance-read, all-shared-fields, catalog-rejections, fatal-after-rejection-read, taillard-catalog-spans |
| 23 | [one file several instances](operations.md#one-file-several-instances); `item (instances)` | E-CALL-SELECTION; instance-read, all-shared-fields, catalog-rejections, fatal-after-rejection-read, taillard-catalog-spans |
| 24 | [one file several instances](operations.md#one-file-several-instances); `item (instances)` | E-CALL-SELECTION; instance-read, all-shared-fields, catalog-rejections, fatal-after-rejection-read, taillard-catalog-spans |
| 53 | [one file several instances](operations.md#one-file-several-instances); `item (instances)` | E-CALL-SELECTION; instance-read, all-shared-fields, catalog-rejections, fatal-after-rejection-read, taillard-catalog-spans |
| 3 | [failures and locations](operations.md#failures-and-locations); `stmt (check), path` | Errors registry; keyed-original-line, original-bom-crlf, taillard-catalog-spans, error-check-failed |
| 16 | [failures and locations](operations.md#failures-and-locations); `stmt (check), path` | Errors registry; keyed-original-line, original-bom-crlf, taillard-catalog-spans, error-check-failed |
| 20 | [failures and locations](operations.md#failures-and-locations); `stmt (check), path` | Errors registry; keyed-original-line, original-bom-crlf, taillard-catalog-spans, error-check-failed |
| 39 | [failures and locations](operations.md#failures-and-locations); `stmt (check), path` | Errors registry; keyed-original-line, original-bom-crlf, taillard-catalog-spans, error-check-failed |
| 54 | [failures and locations](operations.md#failures-and-locations); `stmt (check), path` | Errors registry; keyed-original-line, original-bom-crlf, taillard-catalog-spans, error-check-failed |
| 12 | [resource limits](operations.md#resource-limits); `reader; host policy` | E-EVAL-COUNT, E-NO-PROGRESS; matrix-zero-columns, error-eval-count, error-no-progress, progress-row |
| 25 | [resource limits](operations.md#resource-limits); `reader; host policy` | E-EVAL-COUNT, E-NO-PROGRESS; matrix-zero-columns, error-eval-count, error-no-progress, progress-row |
| 55 | [resource limits](operations.md#resource-limits); `reader; host policy` | E-EVAL-COUNT, E-NO-PROGRESS; matrix-zero-columns, error-eval-count, error-no-progress, progress-row |
| 59 | [checking the draft](README.md#checking-the-draft); `start, library_file` | Independent draft; every extracted example |

## Format failures and successful schemas

These cases keep the real input bytes used by the format discussion.

```iris example
id: format-qaplib-short
operation: read
--- spec
n: 1..
a: matrix[n, n] int wrapped
b: matrix[n, n] int wrapped
--- input
3

0 4 7
4 0
7 2 0

0 1 3
1 0 2
3 2 0
--- expected error
{"iris":"1.0","code":"E-INPUT-LINE-EXTRA","class":"input","message":"","spec_span":{"origin":null,"start":27,"end":34,"line":2,"column":21},"input_span":{"origin":null,"start":15,"end":16,"line":5,"column":3},"path":["a",1],"instance":null,"context":[]}
```

```iris example
id: format-nonogram-wide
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
title "Hand-made invalid clue"
width 5
height 5
rows
6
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
--- expected error
{"iris":"1.0","code":"E-CHECK-FAILED","class":"check","message":"","spec_span":{"origin":null,"start":443,"end":448,"line":14,"column":1},"input_span":{"origin":null,"start":53,"end":53,"line":5,"column":1},"path":["rows",0],"instance":null,"context":[]}
```

```iris example
id: format-cvrplib-depot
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
44 5f 53 45 43 54 49 4f 4e 0a 31 20 32 0a 32 20 36 30 20 0a 33 20 33 30
20 0a 34 20 35 30 0a 44 45 50 4f 54 5f 53 45 43 54 49 4f 4e 0a 31 0a 2d
31 0a 45 4f 46 0a
--- expected error
{"iris":"1.0","code":"E-CHECK-FAILED","class":"check","message":"","spec_span":{"origin":null,"start":989,"end":994,"line":27,"column":1},"input_span":{"origin":null,"start":276,"end":277,"line":12,"column":3},"path":["demands",0,"amount"],"instance":null,"context":[{"path":["depots",0],"input_span":{"origin":null,"start":309,"end":310,"line":17,"column":1}}]}
```

```iris example
id: format-psplib-short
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
20 20 20 20 32 20 20 20 20 20 20 20 20 20 20 20 34 0a 20 20 20 34 20 20
20 20 20 20 20 20 31 20 20 20 20 20 20 20 20 20 20 31 20 20 20 20 20 20
20 20 20 20 20 36 0a 20 20 20 35 20 20 20 20 20 20 20 20 31 20 20 20 20
20 20 20 20 20 20 31 20 20 20 20 20 20 20 20 20 20 20 36 0a 20 20 20 36
20 20 20 20 20 20 20 20 31 20 20 20 20 20 20 20 20 20 20 30 20 20 20 20
20 20 20 20 0a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 0a 52 45 51 55 45 53 54 53 2f 44 55 52 41 54 49 4f 4e 53
3a 0a 6a 6f 62 6e 72 2e 20 6d 6f 64 65 20 64 75 72 61 74 69 6f 6e 20 20
52 20 31 20 20 52 20 32 0a 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d
2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d
2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d 2d
2d 2d 2d 2d 2d 2d 2d 2d 2d 0a 20 20 31 20 20 20 20 20 20 31 20 20 20 20
20 30 20 20 20 20 20 20 20 30 20 20 20 20 30 0a 20 20 32 20 20 20 20 20
20 31 20 20 20 20 20 33 20 20 20 20 20 20 20 32 20 20 20 20 31 0a 20 20
33 20 20 20 20 20 20 31 20 20 20 20 20 32 20 20 20 20 20 20 20 31 20 20
20 20 33 0a 20 20 34 20 20 20 20 20 20 31 20 20 20 20 20 34 20 20 20 20
20 20 20 33 20 20 20 20 30 0a 20 20 35 20 20 20 20 20 20 31 20 20 20 20
20 31 20 20 20 20 20 20 20 32 20 20 20 20 32 0a 20 20 36 20 20 20 20 20
20 31 20 20 20 20 20 30 20 20 20 20 20 20 20 30 20 20 20 20 30 0a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 0a 52
45 53 4f 55 52 43 45 41 56 41 49 4c 41 42 49 4c 49 54 49 45 53 3a 0a 20
20 52 20 31 20 20 52 20 32 0a 20 20 20 20 34 20 20 20 20 34 0a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a
2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 2a 0a
--- expected error
{"iris":"1.0","code":"E-INPUT-MISSING","class":"input","message":"","spec_span":{"origin":null,"start":911,"end":918,"line":27,"column":26},"input_span":{"origin":null,"start":905,"end":905,"line":21,"column":37},"path":["precedence",2,"successors",1],"instance":null,"context":[]}
```

```iris example
id: format-jobshop-duplicate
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
instance handmade-invalid
3 3
0 2 0 3 2 1
1 1 2 4 0 2
2 3 0 1 1 2
--- expected error
{"iris":"1.0","code":"E-CHECK-FAILED","class":"check","message":"","spec_span":{"origin":null,"start":269,"end":274,"line":12,"column":5},"input_span":{"origin":null,"start":34,"end":35,"line":3,"column":5},"path":["jobs",0,"steps",1,"machine"],"instance":0,"context":[]}
```

```iris example
id: format-col-outside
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
c Four nodes, but the third edge names node 5.
p edge 4 3
e 1 2
e 2 3
e 3 5
--- expected error
{"iris":"1.0","code":"E-INPUT-BOUNDS","class":"input","message":"","spec_span":{"origin":null,"start":117,"end":125,"line":5,"column":13},"input_span":{"origin":null,"start":74,"end":75,"line":5,"column":5},"path":["edges",2,"v"],"instance":null,"context":[]}
```

```iris example
id: format-tsplib-missing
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
NAME : handmade-missing-weights
TYPE : TSP
DIMENSION : 5
EDGE_WEIGHT_TYPE : EXPLICIT
EOF
--- expected error
{"iris":"1.0","code":"E-STRUCTURE-MISSING","class":"structure","message":"","spec_span":{"origin":null,"start":1009,"end":1030,"line":25,"column":53},"input_span":{"origin":null,"start":85,"end":88,"line":5,"column":1},"path":["weights"],"instance":null,"context":[]}
```

```iris example
id: format-sudoku-box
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
# size=4 box=3x2
1..4
.41.
.14.
4..1
--- expected error
{"iris":"1.0","code":"E-CHECK-FAILED","class":"check","message":"","spec_span":{"origin":null,"start":88,"end":93,"line":4,"column":3},"input_span":{"origin":null,"start":7,"end":8,"line":1,"column":8},"path":["n"],"instance":0,"context":[]}
```

```iris example
id: format-tsptw-window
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
3
0 2 4
3 0 2
4 3 0
0 20
8 2
5 12
--- expected error
{"iris":"1.0","code":"E-CHECK-FAILED","class":"check","message":"","spec_span":{"origin":null,"start":108,"end":113,"line":8,"column":3},"input_span":{"origin":null,"start":27,"end":28,"line":6,"column":3},"path":["nodes",1,"due"],"instance":null,"context":[]}
```

```iris example
id: wcnf-prefix-commit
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
        otherwise => soft { weight: Weight }
      }
      literals: [until 0] int
    }
    check sum(c in clauses where c.cost is soft: c.cost.weight) < 18446744073709551615n "total weight too large"
  }
}
--- input
p bad 1 1 2
--- expected error
{"iris":"1.0","code":"E-INPUT-LITERAL","class":"input","message":"","spec_span":{"origin":null,"start":99,"end":105,"line":5,"column":12},"input_span":{"origin":null,"start":2,"end":5,"line":1,"column":3},"path":["formula"],"instance":null,"context":[]}
```

```iris example
id: wcnf-soft-fallback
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
        otherwise => soft { weight: Weight }
      }
      literals: [until 0] int
    }
    check sum(c in clauses where c.cost is soft: c.cost.weight) < 18446744073709551615n "total weight too large"
  }
}
--- input
7 1 0
--- expected data
{"iris":"1.0","schema":{"record":[["formula",{"variant":[["legacy",{"record":[["vars","int"],["n","int"],["top","bigint"],["clauses",{"array":{"record":[["weight","bigint"],["literals",{"array":"int"}],["hard","bool"]]}}]]}],["current",{"record":[["clauses",{"array":{"record":[["cost",{"variant":[["hard",{"record":[]}],["soft",{"record":[["weight","bigint"]]}]]}],["literals",{"array":"int"}]]}}]]}]]}]]},"data":{"formula":{"$tag":"current","clauses":[{"cost":{"$tag":"soft","weight":"7"},"literals":[1]}]}}}
```

```iris example
id: wcnf-hard-marker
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
        otherwise => soft { weight: Weight }
      }
      literals: [until 0] int
    }
    check sum(c in clauses where c.cost is soft: c.cost.weight) < 18446744073709551615n "total weight too large"
  }
}
--- input
h 1 0
--- expected data
{"iris":"1.0","schema":{"record":[["formula",{"variant":[["legacy",{"record":[["vars","int"],["n","int"],["top","bigint"],["clauses",{"array":{"record":[["weight","bigint"],["literals",{"array":"int"}],["hard","bool"]]}}]]}],["current",{"record":[["clauses",{"array":{"record":[["cost",{"variant":[["hard",{"record":[]}],["soft",{"record":[["weight","bigint"]]}]]}],["literals",{"array":"int"}]]}}]]}]]}]]},"data":{"formula":{"$tag":"current","clauses":[{"cost":{"$tag":"hard"},"literals":[1]}]}}}
```

```iris example
id: wcnf-optional-weights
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
        otherwise => soft { weight: Weight }
      }
      literals: [until 0] int
    }
    check sum(c in clauses where c.cost is soft: c.cost.weight) < 18446744073709551615n "total weight too large"
  }
}
check formula is current "current only"
soft_weights = flatten(formula.clauses.cost.weight)
soft_total = sum(soft_weights)
--- input
7 1 0 h 2 0 2 3 0
--- expected data
{"iris":"1.0","schema":{"record":[["formula",{"variant":[["current",{"record":[["clauses",{"array":{"record":[["cost",{"variant":[["hard",{"record":[]}],["soft",{"record":[["weight","bigint"]]}]]}],["literals",{"array":"int"}]]}}]]}]]}],["soft_weights",{"array":"bigint"}],["soft_total","bigint"]]},"data":{"formula":{"$tag":"current","clauses":[{"cost":{"$tag":"soft","weight":"7"},"literals":[1]},{"cost":{"$tag":"hard"},"literals":[2]},{"cost":{"$tag":"soft","weight":"2"},"literals":[3]}]},"soft_weights":["7","2"],"soft_total":"9"}}
```

```iris example
id: unfiltered-presence-populated
operation: read
--- spec
stations: [2] {
  sections until "END" { optional elevation: "E" int }
}
check all(s in stations: present(s.elevation)) "missing"
known = flatten(stations.elevation)
--- input
E 12
END
E 0
END
--- expected data
{"iris":"1.0","schema":{"record":[["stations",{"array":{"record":[["elevation","int"]]}}],["known",{"array":"int"}]]},"data":{"stations":[{"elevation":12},{"elevation":0}],"known":[12,0]}}
```

```iris example
id: unfiltered-presence-empty
operation: read
--- spec
stations: [0] {
  sections until "END" { optional elevation: "E" int }
}
check all(s in stations: present(s.elevation)) "missing"
known = flatten(stations.elevation)
--- input hex

--- expected data
{"iris":"1.0","schema":{"record":[["stations",{"array":{"record":[["elevation","int"]]}}],["known",{"array":"int"}]]},"data":{"stations":[],"known":[]}}
```

```iris example
id: filtered-presence-stays-optional
operation: read
--- spec
stations: [2] {
  sections until "END" { optional elevation: "E" int }
}
check all(s in stations where present(s.elevation): s.elevation >= 0) "negative"
--- input
E 12
END
END
--- expected data
{"iris":"1.0","schema":{"record":[["stations",{"array":{"record":[["elevation",{"optional":"int"}]]}}]]},"data":{"stations":[{"elevation":12},{}]}}
```

```iris example
id: comparison-records
operation: read
--- spec
steps: [2] { machine: int, duration: int }
--- input
0 4 1 3
--- expected data
{"iris":"1.0","schema":{"record":[["steps",{"array":{"record":[["machine","int"],["duration","int"]]}}]]},"data":{"steps":[{"machine":0,"duration":4},{"machine":1,"duration":3}]}}
```

```iris example
id: comparison-single-array
operation: read
--- spec
ids: [2] int
--- input
5 7
--- expected data
{"iris":"1.0","schema":{"record":[["ids",{"array":"int"}]]},"data":{"ids":[5,7]}}
```

```iris example
id: comparison-computed-field
operation: read
--- spec
values: [0..] int
total = sum(values)
--- input
3 4 5 6
--- expected data
{"iris":"1.0","schema":{"record":[["values",{"array":"int"}],["total","int"]]},"data":{"values":[4,5,6],"total":15}}
```

```iris example
id: comparison-local-value
operation: read
--- spec
values: [0..] int
let total = sum(values)
--- input
3 4 5 6
--- expected data
{"iris":"1.0","schema":{"record":[["values",{"array":"int"}]]},"data":{"values":[4,5,6]}}
```

```iris example
id: comparison-anonymous-count
operation: read
--- spec
xs: [0..] int
--- input
2 5 7
--- expected data
{"iris":"1.0","schema":{"record":[["xs",{"array":"int"}]]},"data":{"xs":[5,7]}}
```

```iris example
id: comparison-eof-count
operation: read
--- spec
xs: [] int
--- input
2 5 7
--- expected data
{"iris":"1.0","schema":{"record":[["xs",{"array":"int"}]]},"data":{"xs":[2,5,7]}}
```

## Presence, reuse and committed failures

These variations complete the worked observations without changing their readers.

```iris example
id: ignore-empty-row
operation: read
--- spec
ignore blank lines
n: 1..
rows: [n] line [] int
--- input hex
0a 20 09 0a 32 0a 0a 37 0a
--- expected error
{"iris":"1.0","code":"E-INPUT-MISSING","class":"input","message":"","spec_span":{"origin":null,"start":36,"end":40,"line":3,"column":11},"input_span":{"origin":null,"start":9,"end":9,"line":6,"column":1},"path":["rows",1],"instance":null,"context":[]}
```

```iris example
id: named-header-pattern
operation: read
--- spec
header: line "p cnf {vars:0..} {n:0..}"
--- input
p cnf 3 2
--- expected data
{"iris":"1.0","schema":{"record":[["header",{"record":[["vars","int"],["n","int"]]}]]},"data":{"header":{"vars":3,"n":2}}}
```

```iris example
id: named-header-block
operation: read
--- spec
header: line { expect "p", expect "cnf", vars: 0.., n: 0.. }
--- input
p cnf 3 2
--- expected data
{"iris":"1.0","schema":{"record":[["header",{"record":[["vars","int"],["n","int"]]}]]},"data":{"header":{"vars":3,"n":2}}}
```

```iris example
id: identical-choice-spellings
operation: parse
--- spec
label: choice {
  line "instance {id:int}" => numbered {}
  line "instance {name:bigint}" => named {}
}
--- expected error
{"iris":"1.0","code":"E-SOURCE-DUPLICATE","class":"source","message":"","spec_span":{"origin":null,"start":65,"end":89,"line":3,"column":8},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: identical-bounded-spellings
operation: parse
--- spec
label: choice {
  line "instance {id:1..}" => numbered {}
  line "instance {name:2..}" => named {}
}
--- expected error
{"iris":"1.0","code":"E-SOURCE-DUPLICATE","class":"source","message":"","spec_span":{"origin":null,"start":65,"end":86,"line":3,"column":8},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: choice-is-not-capture
operation: parse
--- spec
type Item = choice { "a" => a {} }
line "{x:Item}"
--- expected error
{"iris":"1.0","code":"E-SOURCE-TYPE","class":"source","message":"","spec_span":{"origin":null,"start":44,"end":48,"line":2,"column":10},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: named-choice-line-context
operation: parse
--- spec
type Item = line choice { "a" => a {} }
xs: [0] line Item
--- expected error
{"iris":"1.0","code":"E-SOURCE-CONTEXT","class":"source","message":"","spec_span":{"origin":null,"start":12,"end":16,"line":1,"column":13},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: flatten-original-token
operation: read
--- spec
sections until eof {
  weights: "n" keyed 1..4 of 1..
}
known = flatten(weights)
check all(w in known: w <= 3) "too heavy"
--- input
n 4 9
n 1 2
n 2 3
--- expected error
{"iris":"1.0","code":"E-CHECK-FAILED","class":"check","message":"","spec_span":{"origin":null,"start":81,"end":86,"line":5,"column":1},"input_span":{"origin":null,"start":4,"end":5,"line":1,"column":5},"path":["weights",3],"instance":null,"context":[]}
```

```iris example
id: sparse-key-duplicate
operation: read
--- spec
sections until eof {
  weights: "n" keyed 1..4 of 1..
}
known = flatten(weights)
check all(w in known: w <= 3) "too heavy"
--- input
n 4 2
n 1 2
n 2 3
n 2 bad
--- expected error
{"iris":"1.0","code":"E-STRUCTURE-KEY","class":"structure","message":"","spec_span":{"origin":null,"start":36,"end":41,"line":2,"column":16},"input_span":{"origin":null,"start":20,"end":21,"line":4,"column":3},"path":["weights"],"instance":null,"context":[]}
```

```iris example
id: sparse-key-outside
operation: read
--- spec
sections until eof {
  weights: "n" keyed 1..4 of 1..
}
known = flatten(weights)
check all(w in known: w <= 3) "too heavy"
--- input
n 4 2
n 1 2
n 2 3
n 5 bad
--- expected error
{"iris":"1.0","code":"E-STRUCTURE-KEY","class":"structure","message":"","spec_span":{"origin":null,"start":36,"end":41,"line":2,"column":16},"input_span":{"origin":null,"start":20,"end":21,"line":4,"column":3},"path":["weights"],"instance":null,"context":[]}
```

```iris example
id: sparse-absent-demand
operation: read
--- spec
sections until eof {
  weights: "n" keyed 1..4 of 1..
}
known = flatten(weights)
check all(w in known: w <= 3) "too heavy"
let total = sum(weights)
--- input
n 4 2
n 1 2
n 2 3
--- expected error
{"iris":"1.0","code":"E-EVAL-ABSENT","class":"evaluation","message":"","spec_span":{"origin":null,"start":139,"end":146,"line":6,"column":17},"input_span":null,"path":["weights",2],"instance":null,"context":[]}
```

```iris example
id: sparse-default-total
operation: read
--- spec
sections until eof { weights: "n" keyed 1..4 of 1.. default 1 }
total = sum(weights)
--- input
n 4 2
n 1 2
n 2 3
--- expected data
{"iris":"1.0","schema":{"record":[["weights",{"array":"int"}],["total","int"]]},"data":{"weights":[2,3,1,2],"total":8}}
```

```iris example
id: ambiguous-string-key
operation: read
--- spec
instances key id {
  id: line word
  xs: line [] int
  check size(xs) > 0 "empty"
  check min(xs) >= 0 "negative"
  tail: line { x: int, check x > 0 "zero" }
}
--- input
A
1
1
A
2
1
--- options
{"selector": {"key_string": "A"}}
--- expected error
{"iris":"1.0","code":"E-CALL-SELECTION","class":"caller","message":"","spec_span":null,"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: ambiguous-no-selector
operation: read
--- spec
instances key id {
  id: line word
  xs: line [] int
  check size(xs) > 0 "empty"
  check min(xs) >= 0 "negative"
  tail: line { x: int, check x > 0 "zero" }
}
--- input
A
1
1
A
2
1
--- expected error
{"iris":"1.0","code":"E-CALL-SELECTION","class":"caller","message":"","spec_span":null,"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: unguarded-local-after-rejection
operation: read
--- spec
instances key id {
  id: line word
  xs: line [] int
  check size(xs) > 0 "empty"
  let lo = min(xs)
  tail: line { x: int, check x > 0 "zero" }
}
--- input
A

1
--- expected error
{"iris":"1.0","code":"E-EVAL-EMPTY","class":"evaluation","message":"","spec_span":{"origin":null,"start":93,"end":96,"line":5,"column":12},"input_span":null,"path":["lo"],"instance":0,"context":[]}
```

```iris example
id: counted-instances-trailing
operation: read
--- spec
count: line 0..
instances count key name {
  name: line word
  value: line int
  check value >= 0 at value "negative score"
}
--- input
1
A
1
extra
--- expected error
{"iris":"1.0","code":"E-TRAILING-INPUT","class":"input","message":"","spec_span":null,"input_span":{"origin":null,"start":6,"end":11,"line":4,"column":1},"path":[],"instance":null,"context":[]}
```

```iris example
id: incomplete-header-check
operation: read
--- spec
sections until "DATA" {
  optional title: "Title:" rest
  optional n: "Count:" 0..
}
let complete = present(title) && present(n)
check complete "need a title and a count"
xs: [n] int
--- input
Title: X
DATA
--- expected error
{"iris":"1.0","code":"E-CHECK-FAILED","class":"check","message":"","spec_span":{"origin":null,"start":129,"end":134,"line":6,"column":1},"input_span":null,"path":["n"],"instance":null,"context":[]}
```

```iris example
id: incomplete-instance-count
operation: read
--- spec
instances {
sections until "DATA" {
  optional title: "Title:" rest
  optional n: "Count:" 0..
}
let complete = present(title) && present(n)
check complete "need a title and a count"
xs: [n] int
}
--- input
Title: X
DATA
--- expected error
{"iris":"1.0","code":"E-EVAL-ABSENT","class":"evaluation","message":"","spec_span":{"origin":null,"start":188,"end":189,"line":8,"column":6},"input_span":null,"path":["n"],"instance":0,"context":[]}
```

```iris example
id: single-index-keeps-optional
operation: read
--- spec
stations: [3] {
  sections until "END" {
    optional elevation: "E" int
    optional samples: "S" { row: [] int }
  }
}
check present(stations[0].elevation) "missing"
--- input
E 12
S 1 2
END
END
E 0
S
END
--- expected data
{"iris":"1.0","schema":{"record":[["stations",{"array":{"record":[["elevation",{"optional":"int"}],["samples",{"optional":{"record":[["row",{"array":"int"}]]}}]]}}]]},"data":{"stations":[{"elevation":12,"samples":{"row":[1,2]}},{},{"elevation":0,"samples":{"row":[]}}]}}
```

```iris example
id: element-presence-required
operation: read
--- spec
stations: [2] {
  sections until "END" { optional elevation: "E" int }
  check present(elevation) "missing"
}
known = flatten(stations.elevation)
--- input
E 12
END
E 0
END
--- expected data
{"iris":"1.0","schema":{"record":[["stations",{"array":{"record":[["elevation","int"]]}}],["known",{"array":"int"}]]},"data":{"stations":[{"elevation":12},{"elevation":0}],"known":[12,0]}}
```

```iris example
id: bigint-sign-arithmetic
operation: read
--- spec
terms: [0..] bigint
total = sum(terms)
answer = -total + 1n - 2n
--- input
0
--- expected data
{"iris":"1.0","schema":{"record":[["terms",{"array":"bigint"}],["total","bigint"],["answer","bigint"]]},"data":{"terms":[],"total":"0","answer":"-1"}}
```

```iris example
id: bigint-sentinel-bound
operation: read
--- spec
weights: [until 0n] 1n..
--- input
-1 0
--- expected error
{"iris":"1.0","code":"E-INPUT-BOUNDS","class":"input","message":"","spec_span":{"origin":null,"start":20,"end":24,"line":1,"column":21},"input_span":{"origin":null,"start":0,"end":2,"line":1,"column":1},"path":["weights",0],"instance":null,"context":[]}
```

```iris example
id: bigint-sentinel-missing
operation: read
--- spec
weights: [until 0n] 1n..
--- input
1
--- expected error
{"iris":"1.0","code":"E-INPUT-SENTINEL","class":"input","message":"","spec_span":{"origin":null,"start":10,"end":15,"line":1,"column":11},"input_span":{"origin":null,"start":2,"end":2,"line":2,"column":1},"path":["weights"],"instance":null,"context":[]}
```

```iris example
id: bigint-sentinel-malformed
operation: read
--- spec
weights: [until 0n] 1n..
--- input
bad 0
--- expected error
{"iris":"1.0","code":"E-INPUT-TOKEN","class":"input","message":"","spec_span":{"origin":null,"start":20,"end":24,"line":1,"column":21},"input_span":{"origin":null,"start":0,"end":3,"line":1,"column":1},"path":["weights",0],"instance":null,"context":[]}
```

```iris example
id: library-input-bound
operation: read
--- spec
n: 0..Gecode.max_int
values: [n] int
--- input
3 5 7 9
--- options
{"libraries": ["library Gecode\nlet max_int = 2\n"]}
--- expected error
{"iris":"1.0","code":"E-INPUT-BOUNDS","class":"input","message":"","spec_span":{"origin":null,"start":3,"end":20,"line":1,"column":4},"input_span":{"origin":null,"start":0,"end":1,"line":1,"column":1},"path":["n"],"instance":null,"context":[]}
```

```iris example
id: absent-key-index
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
--- options
{"selector": {"index": 0}}
--- expected data
{"iris":"1.0","schema":{"record":[["name",{"optional":"string"}],["n_jobs","int"],["n_machines","int"],["jobs",{"array":{"record":[["steps",{"array":{"record":[["machine","int"],["duration","int"]]}}]]}}]]},"data":{"n_jobs":3,"n_machines":3,"jobs":[{"steps":[{"machine":0,"duration":3},{"machine":2,"duration":2},{"machine":1,"duration":4}]},{"steps":[{"machine":1,"duration":2},{"machine":0,"duration":1},{"machine":2,"duration":3}]},{"steps":[{"machine":2,"duration":4},{"machine":1,"duration":3},{"machine":0,"duration":2}]}]}}
```

```iris example
id: malformed-known-section
operation: read
--- spec
sections until "END" {
  optional title: "Title:" rest
  n: "Count:" int
  points: after "Points"
    [n] line { x: int, y: int }
}
--- input
Count: bad
END
--- expected error
{"iris":"1.0","code":"E-INPUT-TOKEN","class":"input","message":"","spec_span":{"origin":null,"start":69,"end":72,"line":3,"column":15},"input_span":{"origin":null,"start":7,"end":10,"line":1,"column":8},"path":["n"],"instance":null,"context":[]}
```

```iris example
id: unbound-unselected-arm
operation: parse
--- spec
flag: 0..1
point: if flag == 1 then { x: int } else { x = missing }
--- expected error
{"iris":"1.0","code":"E-SOURCE-NAME","class":"source","message":"","spec_span":{"origin":null,"start":58,"end":65,"line":2,"column":48},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: unfiltered-optional-weight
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
        otherwise => soft { weight: Weight }
      }
      literals: [until 0] int
    }
    check sum(c in clauses where c.cost is soft: c.cost.weight) < 18446744073709551615n "total weight too large"
  }
}
check formula is current "current only"
let total = sum(formula.clauses.cost.weight)
--- input
7 1 0 h 2 0 2 3 0
--- expected error
{"iris":"1.0","code":"E-EVAL-ABSENT","class":"evaluation","message":"","spec_span":{"origin":null,"start":818,"end":845,"line":30,"column":17},"input_span":null,"path":["formula","clauses",1,"cost","weight"],"instance":null,"context":[]}
```

## Unicode scalar escapes

Source escapes denote Unicode scalars, including the upper endpoint.

```iris example
id: surrogate-string-escape
operation: parse
--- spec
x = "\u{D800}"
--- expected error
{"iris":"1.0","code":"E-SOURCE-STRING","class":"source","message":"","spec_span":{"origin":null,"start":4,"end":13,"line":1,"column":5},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: out-of-range-string-escape
operation: parse
--- spec
x = "\u{110000}"
--- expected error
{"iris":"1.0","code":"E-SOURCE-STRING","class":"source","message":"","spec_span":{"origin":null,"start":4,"end":15,"line":1,"column":5},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: unicode-scalar-escape
operation: read
--- spec
x = "\u{10ffff}"
--- input hex

--- expected data
{"iris":"1.0","schema":{"record":[["x","string"]]},"data":{"x":"\udbff\udfff"}}
```
