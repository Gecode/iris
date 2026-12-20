# Patterns for common input shapes

Each pattern shows a spec, a sample input and the data `iris read --json`
prints (keys sorted). Find the shapes of your format, adapt the specs, and
combine them top to bottom: a spec reads the file in order.

## Contents

- [Counts, then records](#counts-then-records)
- [A count in front of its array](#a-count-in-front-of-its-array)
- [Numbered records](#numbered-records)
- [Arrays and matrices](#arrays-and-matrices)
- [A count of test cases](#a-count-of-test-cases)
- [Input until end of file](#input-until-end-of-file)
- [Sentinel-terminated input](#sentinel-terminated-input)
- [Blocks separated by blank lines](#blocks-separated-by-blank-lines)
- [Rows of varying length](#rows-of-varying-length)
- [Strings and whole lines](#strings-and-whole-lines)
- [Real numbers and exact decimals](#real-numbers-and-exact-decimals)
- [Big integers](#big-integers)
- [Lines that start with a keyword](#lines-that-start-with-a-keyword)
- [Two variants of one format](#two-variants-of-one-format)
- [Character grids](#character-grids)
- [Compact tokens](#compact-tokens)
- [Header lines, keywords and punctuation](#header-lines-keywords-and-punctuation)
- [KEY : VALUE headers and sections](#key--value-headers-and-sections)
- [Rows in any order](#rows-in-any-order)
- [Several instances in one file](#several-instances-in-one-file)
- [Checks worth adding](#checks-worth-adding)
- [What Iris 1.0 cannot express](#what-iris-10-cannot-express)

## Counts, then records

A count, then one record per line. `line` makes each record exactly one
line; a block without `line` would read its tokens across lines.

```iris
n: 1..
tasks: [n] line {
  duration: 1..
  deadline: 0..
  check duration <= deadline at deadline "deadline before the task can end"
}
total = sum(tasks.duration)
```

```input
3
4 10
2 3
5 20
```

```data
{
  "n": 3,
  "tasks": [
    {"deadline": 10, "duration": 4},
    {"deadline": 3, "duration": 2},
    {"deadline": 20, "duration": 5}
  ],
  "total": 11
}
```

When the consumer does not want the count, read it with `[1..]` instead of
`n: 1..` (next pattern). When a later reader names it (`0..<n`, `[n]`),
it must stay a field.

## A count in front of its array

Many formats write a count followed by that many values. `[0..] R` reads
the count, checks its range and reads the elements; the count is not a
field. Use `[1..] R` when the array cannot be empty.

```iris
nodes: 1..
neighbours: [nodes] line [0..] 1..nodes subtract 1
```

```input
3
2 2 3
1 1
0
```

```data
{"neighbours": [[1, 2], [0], []], "nodes": 3}
```

Several arrays sharing one count need the count as a field:

```iris
m: 0..
lo: line [m] int
hi: line [m] int
check all(x in lo: x >= 0) "negative lower bound"
```

```input
2
1 2
5 6
```

```data
{"hi": [5, 6], "lo": [1, 2], "m": 2}
```

## Numbered records

When each record starts with its number (1, 2, ...) and the consumer does
not want it, read it with a one-value range on the iteration index. A wrong
number fails at that number with `E-INPUT-BOUNDS`:

```iris
n: 1..
rows: [n as i] line {
  _: i + 1..i + 1
  value: int
}
```

```input
3
1 40
2 50
3 60
```

```data
{"n": 3, "rows": [{"value": 40}, {"value": 50}, {"value": 60}]}
```

To export the number, read it and check it: `id: int` then
`check id == i + 1 "wrong row number"` (an `E-CHECK-FAILED` at the
number). When the rows may come in any order, see
[Rows in any order](#rows-in-any-order).

## Arrays and matrices

| Shape | Reader |
|---|---|
| n values, wherever they are | `[n] int` |
| n values on one line | `line [n] int` |
| n lines of one value | `[n] line int` |
| n rows of m values, rows wrapped freely | `[n] [m] int` or `matrix[n, m] int` |
| n lines of exactly m values | `[n] line [m] int` or `matrix[n, m] int strict` |
| n rows, each starting on a new line and possibly wrapped | `matrix[n, m] int wrapped` |
| a triangle or full matrix chosen by a header word | `matrix[n, n] int layout p` with `p: Packing` and `type Packing = layouts { ... }` |

```iris
n: 1..
m: 1..
cost: matrix[n, m] 0.. strict
demand: line [m] 0..
check all(d in demand: d > 0) "zero demand"
```

```input
2 3
4 5 6
7 8 9
1 2 3
```

```data
{"cost": [[4, 5, 6], [7, 8, 9]], "demand": [1, 2, 3], "m": 3, "n": 2}
```

A matrix keeps its dimensions and plain JSON writes it as rows; index it as
`cost[i][j]`. An array of arrays can be ragged; a matrix cannot.

## A count of test cases

Programming-contest inputs start with a count of cases. Read them as an
array when the consumer wants all of them at once:

```iris
cases: [1..] {
  n: 1..
  values: [n] int
}
```

```input
2
3 1 2 3
1 9
```

```data
{"cases": [{"n": 3, "values": [1, 2, 3]}, {"n": 1, "values": [9]}]}
```

When the consumer reads one case at a time, use `instances` (see
[Several instances in one file](#several-instances-in-one-file)).

## Input until end of file

`[] R` repeats R until nothing is left: the end of the file, or the end of
the line inside `line`.

```iris
edges: [] line {
  u: 0..
  v: 0..
}
nodes = size(edges)
```

```input
0 1
1 2
2 0
```

```data
{"edges": [{"u": 0, "v": 1}, {"u": 1, "v": 2}, {"u": 2, "v": 0}], "nodes": 3}
```

`[] line R` sees blank lines; with `ignore blank lines` they are skipped.
`[] R` cannot be followed by a reader of the same kind: it reads to the
end.

## Sentinel-terminated input

`[until s] T` reads scalar values until the token s, which is consumed and
not stored. The sentinel is compared before T's range, so `[until 0]` ends
a list of nonzero literals and `[until -1] 1..n` ends a list of 1-based ids.

```iris
lists: [2] [until 0] -9..9
names: [until "END"] word
```

```input
1 -2 0
3
0
ann bob END
```

```data
{"lists": [[1, -2], [3]], "names": ["ann", "bob"]}
```

A sentinel ends a list of scalars only. Records ended by a sentinel line
can be read with `[] line choice` when the sentinel line ends the file:

```iris
items: [] line choice {
  "-1" => end {}
  otherwise => item {
    a: int,
    b: int
  }
}
check size(items) > 0 && items[size(items) - 1] is end "missing end line"
```

```input
1 2
3 4
-1
```

```data
{"items": [{"$tag": "item", "a": 1, "b": 2}, {"$tag": "item", "a": 3, "b": 4}, {"$tag": "end"}]}
```

## Blocks separated by blank lines

`[until blank or eof] line R` reads lines until one blank line, which it
consumes, or the end of the input. When blocks are separated by one **or
more** blank lines, skip the extra ones at the start of each block:

```iris
n: line 1..
blocks: [n] {
  skip blank lines
  rows: [until blank or eof] line [] int
}
```

```input
2

1 2
3


4 5 6

```

```data
{"blocks": [{"rows": [[1, 2], [3]]}, {"rows": [[4, 5, 6]]}], "n": 2}
```

`skip blank lines` outside the repetition skips only once; `ignore blank
lines` cannot be combined with `[until blank]`, since it removes the
delimiter. Without a count, `[] { skip blank lines ... }` works as long as
no blank line follows the last block (it would add an empty block).

## Rows of varying length

`line [] int` reads all the values of one line; `[0..] int` reads a count
and then that many values. Use the first when lines delimit rows and the
second when a count is given.

```iris
rows: [] line [] int
widths = size(rows)
check all(r in rows: size(r) > 0) "empty row"
```

```input
1 2 3
4
5 6
```

```data
{"rows": [[1, 2, 3], [4], [5, 6]], "widths": 3}
```

## Strings and whole lines

| Reader | Value |
|---|---|
| `word` | One token |
| `line rest`, `"Name: {name:rest}"` | The rest of the line, blanks trimmed |
| `line raw` | The whole line, blanks kept |
| `one of "on" \| "off"` | One of a fixed set of words |

```iris
title: line rest
author: line "by {name:word} ({year:int})"
tags: line [] word
mode: one of "on" | "off"
```

```input
  A tale of two cities
by Dickens (1859)
novel classic
on
```

```data
{
  "author": {"name": "Dickens", "year": 1859},
  "mode": "on",
  "tags": ["novel", "classic"],
  "title": "A tale of two cities"
}
```

Strings compare with `==`, `!=` and order; `size(s)` counts characters.
There are no other string operations.

## Real numbers and exact decimals

`float` reads decimal and exponent notation and also integer text; float
ranges use float bounds (`0.0..`, `-1e9..1e9`). Arithmetic needs floats on
both sides (`x * 2.0`), and `floor`, `ceil` and `round` convert to int.
`decimal places p` reads decimal text exactly, as an int in units of
10^-p, and rejects values that would need rounding.

```iris
n: 1..
points: [n] line {
  x: float
  y: -1e9..1e9
}
weight: decimal places 2
budget: decimal places 1 > 0
scaled = round(points[0].x * 10.0)
```

```input
2
1.5 2
-3e2 0.25
12.5 3
```

```data
{
  "budget": 30,
  "n": 2,
  "points": [{"x": 1.5, "y": 2.0}, {"x": -300.0, "y": 0.25}],
  "scaled": 15,
  "weight": 1250
}
```

## Big integers

`bigint` reads an integer of any size (`int` is signed 64-bit and fails
with `E-INPUT-OVERFLOW` beyond it). Bigint ranges and literals end in `n`.
Bigints allow comparison, `+`, `-` and `sum`; plain JSON writes them as
strings.

```iris
type Weight = 1n..<9223372036854775808n
limit: 1n..
weights: line [] Weight
check sum(weights) < limit "weights reach the limit"
```

```input
100000000000000000000
5000000000 7
```

```data
{"limit": "100000000000000000000", "weights": ["5000000000", "7"]}
```

## Lines that start with a keyword

A choice dispatches on the first token; `line choice` keeps each record on
its line. The JSON has a `"$tag"` per element.

```iris
queries: [0..] line choice {
  "add" => add {
    key: word,
    value: int
  }
  "del" => del {
    key: word
  }
  "sum" => total {}
}
adds = sum(q in queries where q is add: 1)
```

```input
3
add x 5
del x
sum
```

```data
{
  "adds": 1,
  "queries": [
    {"$tag": "add", "key": "x", "value": 5},
    {"$tag": "del", "key": "x"},
    {"$tag": "total"}
  ]
}
```

## Two variants of one format

When the first token or line tells the variant, read the whole body in a
choice; each arm has its own fields. When an earlier value tells it, use
`if e then R else S` (both readers must have the same fields).

```iris
data: choice {
  "sparse" => sparse {
    n: 1..
    entries: [0..] {
      at: 0..<n,
      value: int
    }
  }
  otherwise => dense {
    values: [0..] int
  }
}
```

```input
sparse 5 2
1 10
4 -3
```

```data
{"data": {"$tag": "sparse", "entries": [{"at": 1, "value": 10}, {"at": 4, "value": -3}], "n": 5}}
```

`otherwise` starts at the untouched token, so the dense variant reads the
first token as its count.

## Character grids

`line chars` reads one line as characters, keeping spaces. A vocabulary
string rejects other characters, and `as indices from b` maps each to its
position.

```iris
n: 1..
grid: [n] line chars ".#" as indices from 0
check all(r in grid: size(r) == n) "row length differs"
walls = sum(r in grid: sum(r))
```

```input
3
.#.
###
..#
```

```data
{"grid": [[0, 1, 0], [1, 1, 1], [0, 0, 1]], "n": 3, "walls": 5}
```

Use `line raw` for a row as one string, and omit `comment` when a grid row
can start with the comment prefix.

## Compact tokens

A token pattern in a choice splits a token on literal text; `separators`
turns punctuation between values into blanks.

```iris
type Pages = choice {
  "{lo:1..}-{hi:1..}" => span {}
  "{at:1..}" => single {}
}
pages: line [] Pages
size: line "{w:1..}x{h:1..}"
```

```input
1-3 7 10-12
4x5
```

```data
{
  "pages": [
    {"$tag": "span", "hi": 3, "lo": 1},
    {"$tag": "single", "at": 7},
    {"$tag": "span", "hi": 12, "lo": 10}
  ],
  "size": {"h": 5, "w": 4}
}
```

```iris
separators ",;"
rows: [] line [] int
```

```input
1,2;3
4, 5
```

```data
{"rows": [[1, 2, 3], [4, 5]]}
```

## Header lines, keywords and punctuation

Match fixed lines with patterns, rule lines with `line of`, and single
keywords with `expect`. `{_:T}` reads and discards a capture.

```iris
line of "*"
line "instance : {name:word}"
line "size : {n:1..} (version {_:int})"
line of "*"
line {
  expect "values"
  values: [n] int
}
```

```input
**********
instance : demo
size : 3 (version 2)
**********
values 4 5 6
```

```data
{"n": 3, "name": "demo", "values": [4, 5, 6]}
```

A space in a pattern needs one or more blanks in the line, except beside a
colon, where none is needed: `"size : {n:1..}"` also matches `size: 3`.

## KEY : VALUE headers and sections

`sections` reads header lines in any order until a terminator. Arms can be
optional, repeated (`many`), defaulted, or required only when a condition
holds; `after "LABEL"` reads the lines after a label line.

```iris
sections until "EOF" {
  optional name: "NAME :" rest
  many comments: "COMMENT :" rest
  n: "DIMENSION :" 1..
  kind: "TYPE :" one of "FULL" | "COORDS" default "COORDS"
  required when kind == "COORDS" coords: after "COORDS" [n] line {
    x: float,
    y: float
  }
  required when kind == "FULL" weights: after "WEIGHTS" matrix[n, n] 0..
}
```

```input
NAME : demo
DIMENSION : 2
COMMENT : made by hand
COORDS
0 0
3 4
EOF
```

```data
{
  "comments": ["made by hand"],
  "coords": [{"x": 0.0, "y": 0.0}, {"x": 3.0, "y": 4.0}],
  "kind": "COORDS",
  "n": 2,
  "name": "demo"
}
```

An arm that uses another (`[n]` after `n`) requires that arm's line to come
first. `skip other` skips unknown lines. A quoted terminator is a pattern
and can capture values.

## Rows in any order

`keyed n by id from b line { id: int, ... }` places each row at its key
minus b and fails on a key out of range or repeated. A sparse section arm
fills an array by key with a default.

```iris
n: 1..
rows: keyed n by id from 1 line {
  id: int,
  w: 0..
}
weights = rows.w
```

```input
3
2 20
3 30
1 10
```

```data
{"n": 3, "rows": [{"id": 1, "w": 10}, {"id": 2, "w": 20}, {"id": 3, "w": 30}], "weights": [10, 20, 30]}
```

## Several instances in one file

`instances` (the last statement) reads one instance per selection; the
statements before it are shared. `--index N`, `--key K` or `--all`
selects, and `iris list` shows the instances. With a count, exactly that
many follow; without one, instances run to the end of the file.

```iris
problems: 1..
instances problems key name {
  name: word
  n: 1..
  sizes: [n] 1..
}
```

```input --key b
2
a 2 4 5
b 1 7
```

```data
{"n": 1, "name": "b", "problems": 2, "sizes": [7]}
```

```input --all
2
a 2 4 5
b 1 7
```

```data
[
  {"n": 2, "name": "a", "problems": 2, "sizes": [4, 5]},
  {"n": 1, "name": "b", "problems": 2, "sizes": [7]}
]
```

The shared count is a field of every instance. A false check inside an
instance rejects only that instance; every operation still validates the
whole file, so a truncated last instance fails every read.

## Checks worth adding

Ranges catch most bad values. Add checks for what ranges cannot say:

| Invariant | Check |
|---|---|
| A permutation of 0..n-1 | `[n] 0..<n` and `check distinct(p) "..."` |
| No repeated value in each row | `check all(r in rows: distinct(r)) "..."` |
| Two fields of one record | Inside the record: `check lo <= hi at hi "..."` |
| A total against a capacity | `check sum(items.size) <= capacity "..."` |
| A count stated in a header | `check size(edges) == m "..."` |
| Every reference to an existing record | `[0..] 0..<n` on the reference |
| The first or last record | `check rows[0].demand == 0 "..."` |
| Values that a consumer stores in 32 bits | `0..Gecode.max_int` with a library, or a literal bound |

`check e at path "msg"` chooses the reported value. Put a per-record check
inside the record, so it reports that record.

## What Iris 1.0 cannot express

| Need | Status | Workaround |
|---|---|---|
| Keep a value that a later reader names out of the result | Not expressible | Export it; `[0..] R` and `_:` only work when nothing else names it |
| Compare neighbouring elements: sorted order, increasing ids | Not expressible | With a count, `[n as i] { _: i + 1..i + 1 }` checks numbering; otherwise leave it to the host |
| An index in an open repetition (`[]`, `[until ...]`) | Not expressible | Export the ids and check them in the host, or require a count |
| Build an array: concatenation, slicing, index ranges, mapping | Not expressible | Read the parts into fields; combine in the host |
| `min`, `max` or `distinct` with a binder | Not expressible | `all(x in a: ...)` for bounds; aggregate a projection (`max(rows.w)`) |
| User functions, recursion, nested formats of unbounded depth | Not expressible | Fixed depth with named readers |
| Records ended by a sentinel line in the middle of a file | Not expressible | `[] line choice` when the sentinel ends the file; a count or blank-line delimiter otherwise |
| Comments after data on a line | Not expressible | Read the line with `line rest` or `line raw` and leave parsing to the host |
| Hexadecimal or other bases, thousands separators | Not expressible | `word` and convert in the host |
| Regular expressions, case-insensitive labels | Not expressible | Patterns with captures; `one of` listing the spellings |
| Blank lines after the last of an uncounted list of blank-separated blocks | Workaround | A count, or accept an empty last block |
| Integers beyond 64 bits with multiplication or division | Not expressible | `bigint` supports comparison, `+`, `-` and `sum` only |
| Binary or non-UTF-8 input | Not expressible | Convert to text first |
