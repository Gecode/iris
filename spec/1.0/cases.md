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

Use the [job reader with a scoped count](README.md#when-the-count-belongs-to-the-array).
Input `1\n2 0 4 2 3` fails at `jobs[0].steps[1].machine`. Replacing
`[m: 0..]` with `[0..]` while keeping `0..<m` leaves m unbound, a source
error even for a job with no steps.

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
| [dimacs-col](../../formats/dimacs-col/cases/) | `five-cycle` has six edges, no weights. `both-directions-weights` keeps eight edges. `node-out-of-range` fails on 5. `repeated-node-line` selects the second 2. `too-few-edges` fails the size check. |
| [jobshop](../../formats/jobshop/cases/) | `jsplib` has no name. `or-library` selects handmade-or. `duplicate-machine` selects `jobs[0].steps[1].machine`. |
| [nonogram](../../formats/nonogram/cases/) | `five-by-five` has five rows. `row-too-wide` fails at row 0. Replace width with columns and require the same result. Adding the alias alongside width must fail. |
| [psplib](../../formats/psplib/cases/) | `four-jobs` includes the source and sink for six records. `nonrenewable` checks both R and N. `missing-successor` fails at line 21 column 37. `unknown-successor` fails on 7. `wrong-job-count` fails before precedence. |
| [qaplib](../../formats/qaplib/cases/) | `one-row-per-line` and `wrapped-rows` both succeed. `short-row` fails at the 2 on line 5 and `size-too-small` at the 7 on line 3. |
| [sudoku](../../formats/sudoku/cases/) | `four-by-four` gives first row `[1,0,0,4]`. `bad-box-size` rejects 3×2 for size 4. |
| [taillard](../../formats/taillard/cases/) | `flow-shop-second` and `seed-selector` agree on seed 5678. `job-shop` subtracts 1. `job-shop-catalog` lists two rejections after a success. `repeated-machine` selects the second instance's failure. |
| [tsplib](../../formats/tsplib/cases/) | `explicit-five` gives a full matrix. `euc-2d-five` retains 1.5. `missing-weights` fails at EOF for a missing conditional arm. |
| [tsptw](../../formats/tsptw/cases/) | `three-nodes` has three records. `reversed-window` points to line 6 column 3. |
| [wcnf](../../formats/wcnf/cases/) | `hard-and-soft` has three soft weights totalling 11. `p-line-top` has soft total 9. `soft-weights-reach-top` fails at 8. `top-beyond-64-bits` now passes and `weight-beyond-64-bits` fails. `unknown-variant` becomes an unknown argument if supplied. |
