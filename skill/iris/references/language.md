# Iris 1.0 language reference

A condensed guide to the rules of Iris 1.0, in the order of the Iris
Language Specification's chapters. Load it when you need the exact rule
behind a statement, reader, expression or check. Every example is a
complete spec with an input and the data `iris read --json` prints (keys
sorted).

## Contents

1. [The result: records, fields and scope](#1-the-result-records-fields-and-scope)
2. [Source and settings](#2-source-and-settings)
3. [How input is scanned](#3-how-input-is-scanned)
4. [Scalar readers](#4-scalar-readers)
5. [Lines and patterns](#5-lines-and-patterns)
6. [Repetition](#6-repetition)
7. [Alternatives](#7-alternatives)
8. [Sections](#8-sections)
9. [Keyed rows and matrices](#9-keyed-rows-and-matrices)
10. [Values and expressions](#10-values-and-expressions)
11. [Checks](#11-checks)
12. [Parameters, libraries and instances](#12-parameters-libraries-and-instances)
13. [Limits](#13-limits)

## 1 The result: records, fields and scope

A spec is a block of statements, and a block yields a record. Statements
run top to bottom; each read consumes input from where the previous one
stopped.

| Form | Effect on input | Effect on the result |
|---|---|---|
| `x: R` | Run reader R once | Field x |
| `x = e` | None | Evaluate e once; field x |
| `let x = e` | None | Evaluate e once; local name x |
| `_: R` | Run R, with its ranges and checks | Nothing |
| `type T = R` | None | Name reader R for later use |
| `check e "message"` | None | Fail unless e is true |
| `{ ... }` | Run the statements in order | A record of their fields, in source order |
| `[n] R` | Run R n times | An array, even of zero or one element |

- **Every named read is a field**, including a count used only by a later
  reader. To keep a value out of the result, discard it with `_:`, read a
  count with `[0..] R`, or compute it with `let`. `let x: R` does not
  exist: a local cannot read input.
- A name is visible after its definition, in its block and in the blocks
  nested in it. A name cannot be defined twice in one block; an inner
  block may shadow an outer name.
- Only a bare `line "pattern"`, a bare `line { ... }` and section arms add
  fields to the enclosing record. A block read as `x: { ... }` is a nested
  record.
- A named reader (`type T = R`) runs its body at each use, with the names
  visible where it was defined. No recursion and no forward references.

```iris
type Pair = {
  a: int
  b: int
}
n: 1..
_: word
pairs: [n] Pair
let first = pairs[0]
sums = first.a + first.b
```

```input
2 ignored 1 2 3 4
```

```data
{"n": 2, "pairs": [{"a": 1, "b": 2}, {"a": 3, "b": 4}], "sums": 3}
```

## 2 Source and settings

A spec is UTF-8. A newline or a comma separates statements, and `#`
starts a comment to the end of the line. A statement continues on the next
line only inside `(...)` or `[...]`, after a binary operator, after the `:` or
`=` of a declaration, after the `|` between labels, before the message of a
`check` and before the body of an `after` arm. So a long expression breaks
after its operator, never before it. Strings use double quotes with
the escapes `\n`, `\r`, `\t`, `\"`, `\\` and `\u{...}`. Names are
case-sensitive ASCII identifiers.

Settings and parameters come before the first statement that reads, each
setting at most once, and an optional `format "name"` first:

| Setting | Meaning |
|---|---|
| `format "name"` | Names the format (`iris check` prints it) |
| `comment "c" "%"` | Lines starting with one of these prefixes, after blanks, are skipped |
| `stop "%"` | A line starting with this prefix ends the input |
| `separators ",;"` | These characters separate tokens, like blanks |
| `ignore blank lines` | Blank lines are skipped at every line boundary |

`instances { ... }`, if present, is the last statement of the spec.

## 3 How input is scanned

The input is UTF-8 with LF or CRLF line breaks; a byte order mark is
dropped. Positions are one-based lines and byte columns.

- A **token** is a maximal run of characters other than space, tab, line
  breaks and the `separators`. A token reader skips blanks, separators,
  line breaks and blank lines first, so tokens cross lines freely.
- `line R` starts at a line boundary, gives R exactly one line, and fails
  with `E-INPUT-LINE-EXTRA` on a token R leaves unread. If an earlier
  token reader used part of a line, the rest of that line must be empty;
  `line` never skips data.
- A **blank line** is empty or holds only spaces and tabs. Line readers
  see blank lines unless `ignore blank lines` is set or a
  `skip blank lines` statement consumes them at that point.
- **Comment** and **stop** prefixes are tested at the start of a line,
  after blanks. There are no comments after data: in `5 # x` both `#`
  and `x` are tokens. A prefix matches words too: with `comment "c"`, a
  line starting with `cost` is a comment.
- After the last statement only blanks, line breaks and comment lines may
  remain. The first extra token is `E-TRAILING-INPUT`.

```iris
comment "c"
stop "%"
separators ","
values: [] line [] int
```

```input
c two rows, then the end marker
1,2, 3
4
%
anything after the stop line is ignored
```

```data
{"values": [[1, 2, 3], [4]]}
```

## 4 Scalar readers

| Reader | Reads | Value |
|---|---|---|
| `int` | A signed decimal integer token, leading zeroes allowed | int (64-bit) |
| `lo..hi`, `lo..<hi`, `lo..`, `..hi` | An int within the bounds; an endpoint can be an expression of earlier names | int |
| `R subtract k` | Check R's range on the file value, then subtract k | int |
| `bigint`, `1n..` | An integer of any size; literals in the spec end in `n` | bigint (a JSON string) |
| `float`, `0.0..1.0`, `-1e9..1e9` | A decimal or exponent number; integer text is accepted | float |
| `decimal places p`, `decimal places 1 > 0` | Exact decimal text as an int in units of 10^-p; an optional `<`, `<=`, `>`, `>=` or `in lo..hi` bound in those units | int |
| `word` | One token | string |
| `one of "a" \| "b"` | One of the listed tokens | string |
| `one of "a" \| "b" as indices from 0` | The same, mapped to its position plus the base | int |
| `rest` | The rest of the current line, blanks trimmed; can be empty | string |
| `raw` | A whole line, exactly as written | string |
| `chars`, `chars "01"`, `chars "01" as indices from 0` | A whole line as an array of one-character strings, optionally checked against a vocabulary or mapped to indices | array |

`rest`, `raw` and `chars` need a line: write `line rest`, `line raw` and
`line chars`, or use them inside `line { ... }`, a pattern capture or a
section arm. Bounds are checked before `subtract`; the range describes the
file. `iris.max_int`, `iris.min_int`, `iris.max_float` and
`iris.min_float` give the limits of int and float.

```iris
n: 1..5
id: 1..n subtract 1
level: one of "low" | "high"
grade: one of "a" | "b" | "c" as indices from 1
price: decimal places 2
huge: bigint
ratio: 0.0..1.0
name: line rest
row: line raw
cells: line chars ".#" as indices from 0
```

```input
3 3 high c 3.5
123456789012345678901234567890 0.25
  The   name
  a  b
.##.
```

```data
{
  "cells": [0, 1, 1, 0],
  "grade": 3,
  "huge": "123456789012345678901234567890",
  "id": 2,
  "level": "high",
  "n": 3,
  "name": "The   name",
  "price": 350,
  "ratio": 0.25,
  "row": "  a  b"
}
```

## 5 Lines and patterns

| Statement | Meaning |
|---|---|
| `line "text {x:T} text"` | Match one whole line; captures become fields of the enclosing record |
| `x: line "..."` | The same captures as a record in field x |
| `line { ... }` | Run a block on one line; its fields join the enclosing record |
| `x: line R` | Run any reader on one line |
| `line of "*"` | A line of one or more copies of one character |
| `expect "tok"` | One token equal to tok |
| `skip blank lines` | Consume blank lines here |

A pattern is literal text with captures `{name:T}`, where T is a token
reader, a range, `rest` or a named scalar reader; `{_:T}` reads and
discards. Outer blanks of the line are trimmed. A run of blanks in the
pattern matches one or more blanks in the line, or none beside a literal
colon, so `"NAME : {x:word}"` matches `NAME : a` and `NAME:a`. A capture
ends at the next blank, or at the first occurrence of the literal that
follows it: `"{w:int}x{h:int}"` reads `3x4`. Two captures cannot be
adjacent, and `{{` and `}}` are literal braces. Captures are checked left
to right, so a later capture's range can use an earlier one.

```iris
line of "="
line "size {w:1..}x{h:1..}"
line "NAME : {name:word}"
header: line "p {kind:word} {count:0..<w * h}"
line {
  expect "coords"
  x: int
  y: int
}
note: line rest
```

```input
=========
size 3x4
NAME:demo
p edge 5
coords 7 -2
  a free text line
```

```data
{
  "h": 4,
  "header": {"count": 5, "kind": "edge"},
  "name": "demo",
  "note": "a free text line",
  "w": 3,
  "x": 7,
  "y": -2
}
```

## 6 Repetition

| Reader | Repeats | Before each element |
|---|---|---|
| `[n] R` | n times, n an expression | |
| `[n as i] R` | n times; i is 0, 1, ... inside R and not a field | |
| `[0..] R`, `[1..9] R` | A count read from the input and checked against the range | |
| `[] R` | Until R has no next item: the end of the line inside `line`, otherwise the end of the input | Stop when nothing is left |
| `[until s] T` | Until the token s (an int, bigint or string literal), which is consumed and dropped | The token is compared before T's range |
| `[until blank] R` | Until a blank line, which is consumed; R reads whole lines | A missing blank line fails |
| `[until blank or eof] R` | The same, or the end of the input | |

- The count is evaluated or read once, before the first element. Zero
  gives an empty array.
- A range in brackets reads the count without naming it. When a later
  reader needs the count, read it as a field (`m: 0..`) and write `[m] R`.
- `[] R` needs to know whether R starts with a token or with a line:
  `[] int` stops at the end of the input, `[] line [] int` gives one row
  per line, and a blank line gives an empty row.
- `[n as i]` is the only index; `[]` and `[until ...]` give none.
- Each element runs in a fresh scope; a check in R runs for each element.

```iris
n: 1..
rows: [n as i] line {
  _: i + 1..i + 1
  values: [0..] int
}
ends: [until -1] 0..
words: [until "end"] word
block: [until blank] line [] int
last: [until blank or eof] line [] int
```

```input
2
1 2 10 20
2 0
4 5 -1
a b end
1 2
3

9 9
```

```data
{
  "block": [[1, 2], [3]],
  "ends": [4, 5],
  "last": [[9, 9]],
  "n": 2,
  "rows": [{"values": [10, 20]}, {"values": []}],
  "words": ["a", "b"]
}
```

The row numbers are checked by `_: i + 1..i + 1` and are not exported.
`block` consumes the blank line that ends it; `last` also accepts the end
of the input.

## 7 Alternatives

`choice` looks at one token (or one trimmed line, with `line` on every
pattern), tries the patterns in source order and commits to the first that
matches by spelling. The arm's captures and body fields form a record,
tagged with the arm's name; JSON writes the tag as `"$tag"`. `otherwise`
comes last and starts at the untouched item. Without it, an item that
matches no pattern is `E-STRUCTURE-UNKNOWN`. `line choice { ... }` reads
the token choice and its body within one line.

`if e then R else S` chooses by a value read earlier; both readers must
give the same schema.

```iris
ops: [] line choice {
  "add" => add {
    x: int,
    y: int
  }
  "neg" => neg {
    x: int
  }
  otherwise => other {
    text: rest
  }
}
adds = sum(o in ops where o is add: o.x + o.y)
```

```input
add 1 2
neg 5
mul 3 4
```

```data
{
  "adds": 3,
  "ops": [
    {"$tag": "add", "x": 1, "y": 2},
    {"$tag": "neg", "x": 5},
    {"$tag": "other", "text": "mul 3 4"}
  ]
}
```

A field present in only some arms (here `y`) is optional when accessed
through the variant; test `o is add` before using it, or `present(o.y)`.

```iris
flag: 0..1
size: if flag == 1 then line "size {n:int}" else line "{n:int}"
```

```input
1
size 7
```

```data
{"flag": 1, "size": {"n": 7}}
```

## 8 Sections

`sections until "END" { ... }` reads header lines in any order until the
terminator line (`until eof` ends at the end of the input). Each arm is a
field: `name: "LABEL" R` reads R on the rest of the label's line, and
`name: after "LABEL" R` reads R from the lines after a line holding only
the label.

| Arm | Occurs |
|---|---|
| `x: "L" R` | Exactly once |
| `optional x: "L" R` | Zero or one time; the field is optional |
| `many x: "L" R` | Zero or more times; an array in file order |
| `x: "L" R default v` | Zero or one time; v (a constant) when absent |
| `required when e x: ...` | Required when e holds at the close, otherwise optional |
| `x: "L" \| "M" R` | Aliases share one field |
| `x: "L" keyed lo..hi of R default v` | One `L key payload` line per key, an array indexed by key - lo |

An arm whose reader names an earlier arm (`[n] ...` after `n: ...`)
requires that arm's line first. A repeated arm is `E-STRUCTURE-REPEATED`,
a missing one `E-STRUCTURE-MISSING`, an unknown line
`E-STRUCTURE-UNKNOWN` unless `skip other` is given, and a missing
terminator `E-STRUCTURE-TERMINATOR`. A quoted terminator is a pattern, so
`sections until "{n:int} {m:int}"` ends at a line of two numbers and adds
n and m as fields.

```iris
sections until "END" {
  optional title: "Title:" rest
  n: "Count:" 1..
  many notes: "Note:" rest
  mode: "Mode:" one of "fast" | "slow" default "slow"
  points: after "Points" [n] line {
    x: int,
    y: int
  }
}
check size(points) > 0 "no points"
```

```input
Count: 2
Note: first
Points
3 4
5 6
Note: second
END
```

```data
{
  "mode": "slow",
  "n": 2,
  "notes": ["first", "second"],
  "points": [{"x": 3, "y": 4}, {"x": 5, "y": 6}]
}
```

## 9 Keyed rows and matrices

`keyed n by id from b line { id: int, ... }` reads n lines in any order
and places each at index id - b. The first field must be the key; a key
outside b through b + n - 1, or a repeated key, is `E-STRUCTURE-KEY`.

```iris
n: 1..
rows: keyed n by id from 1 line {
  id: int,
  w: 0..
}
```

```input
3
2 20
1 10
3 30
```

```data
{"n": 3, "rows": [{"id": 1, "w": 10}, {"id": 2, "w": 20}, {"id": 3, "w": 30}]}
```

`matrix[r, c] T` reads r rows of c numeric values (int, bigint, float or
a decimal) and keeps both dimensions. The suffix chooses the row boundary:

| Suffix | A row |
|---|---|
| none | The next c tokens, across any lines |
| `strict` | Exactly one line of c tokens |
| `wrapped` | Starts on a fresh line and may span lines; blank lines before it are skipped |
| `layout p` | A triangle or full matrix chosen by a `layouts` field p; the matrix must be square |

```iris
n: 1..
type Packing = layouts {
  "FULL" => full
  "UPPER" => upper by rows
  "LOWER_DIAG" => lower diagonal by rows
}
packing: Packing
d: matrix[n, n] 0.. layout packing
m: matrix[2, n] int strict
```

```input
3 UPPER
1 2
3
7 8 9
4 5 6
```

```data
{
  "d": [[0, 1, 2], [1, 0, 3], [2, 3, 0]],
  "m": [[7, 8, 9], [4, 5, 6]],
  "n": 3,
  "packing": "UPPER"
}
```

A triangle is mirrored; an omitted diagonal is zero. Plain JSON writes a
matrix as an array of rows, like an array of arrays, but the two differ in
the schema: a matrix keeps its column count when it has no rows.

## 10 Values and expressions

Types: `int` (signed 64-bit, every operation checked for overflow),
`bigint`, `float` (finite binary64), `bool`, `string`, records, variants,
arrays and matrices. A field can be optional: absent from JSON, tested with
`present(x)`.

| Expression | Meaning |
|---|---|
| `+ - * / %` | Arithmetic on two values of one numeric type; `/` truncates toward zero for ints; bigint allows only `+`, `-` and `sum` |
| `== != < <= > >=` | Like scalars; strings order by Unicode scalar values |
| `&& \|\| !` | Booleans, short-circuit |
| `a[i]`, `r.f` | Zero-based index (a bad index fails); field |
| `jobs.steps.duration` | Projection through arrays; keeps one array level per array |
| `size(a)` | Elements, matrix rows, or the characters of a string |
| `sum(a)`, `min(a)`, `max(a)`, `distinct(a)` | Over one array level; `min` and `max` fail on an empty array |
| `flatten(a)` | Remove one array level (or drop absent elements) |
| `all(x in a: p)`, `any(x in a: p)` | Quantifiers; true and false on an empty array |
| `sum(x in a where p: e)` | Sum of e over the elements satisfying p; `where` also works with `all` and `any`; `min` and `max` take no binder |
| `present(x)`, `v is tag` | Presence of an optional value; the tag of a variant |
| `floor(x)`, `ceil(x)`, `round(x)` | A float to an int |
| `iris.max_int`, ... | Limits; host libraries add namespaces such as `Gecode.max_int` |

There is no promotion and no truthiness: `x * 2` is an error for a float
x (write `2.0`), and `if`, `&&` and `!` need booleans. There is no array
construction, slicing, string operation or user function.

```iris
jobs: [2] line {
  steps: [0..] {
    machine: 0..
    duration: 0..
  }
}
by_job = jobs.steps.duration
total = sum(flatten(jobs.steps.duration))
heavy = sum(j in jobs where size(j.steps) > 1: sum(j.steps.duration))
```

```input
2 0 4 1 3
1 1 6
```

```data
{
  "by_job": [[4, 3], [6]],
  "heavy": 7,
  "jobs": [
    {"steps": [{"duration": 4, "machine": 0}, {"duration": 3, "machine": 1}]},
    {"steps": [{"duration": 6, "machine": 1}]}
  ],
  "total": 13
}
```

## 11 Checks

`check e "message"` fails with `E-CHECK-FAILED` unless e is true. It runs
once, where it stands: inside a repeated block once per element, after the
element's earlier fields. It sees the names defined before it.

The reported input position is a **witness** chosen from the expression:

- a direct operand path, left to right: `check ready <= due` reports
  `ready`;
- in a failing `all`, the first failing element, and inside it a direct
  path that depends on the binder;
- in a failing `distinct`, the first repeated element;
- a value computed from several inputs (a `sum`, an `x = e` field)
  reports the start of the record that defines it.

`check e at path "message"` reports the value at path instead, for example
`check ready <= due at due "window closes before it opens"`. The path is
resolved only when the check fails. A check never changes what is read.

```iris
n: 1..
items: [n] line {
  ready: 0..
  due: 0..
  check ready <= due at due "window closes before it opens"
}
check distinct(items.ready) "two items share a ready time"
```

```input
2
0 5
3 1
```

```error
input.txt:3:3: window closes before it opens [E-CHECK-FAILED]
```

Inside `instances`, a false check rejects that instance only; see section
12. Any other error aborts the whole file.

## 12 Parameters, libraries and instances

`param name: R = default` declares a value supplied with
`--param name=VALUE`. R is a token scalar reader (no `subtract`, decimal
or index mapping); the default can use earlier parameters and library
constants. A parameter is not a field. Without a default it is required.

```iris
param scale: 1.. = 10
x: int
scaled = x * scale
```

```input --param scale=3
4
```

```data
{"scaled": 12, "x": 4}
```

A **library** is a named table of constants that a host registers. The
CLI takes it from a file with `--library FILE`:

```text
library Gecode
let max_int = 2147483646
let min_int = -2147483646
```

A spec then writes `Gecode.max_int`, for example
`param limit: 1.. = Gecode.max_int`. The `iris` namespace is always there.

**Instances.** `instances [count] [key path] { ... }`, the last statement,
reads several instances from one file. The statements before it form a
shared prefix; the body runs once per instance and the selected record
holds the prefix fields and that instance's fields. With a count, exactly
that many instances follow; without one, instances run to the end of the
input. `key path` names a field (a string or int) to select by.

```iris
count: line 0..
instances count key name {
  name: line word
  values: line [] int
  check sum(values) >= 0 at values "negative total"
}
```

```input --index 2
3
alpha
1 2
beta
-5 1
gamma

```

```data
{"count": 3, "name": "gamma", "values": []}
```

```input
3
alpha
1 2
beta
-5 1
gamma

```

```list
input.txt: 3 instances
  0 "alpha"
  1 "beta" (rejected: negative total)
  2 "gamma"
```

- `iris read` with neither `--index` nor `--key` needs exactly one
  instance; otherwise it fails with `E-CALL-SELECTION`.
- `--index N` (zero-based) or `--key K` selects one; `--all` reads every
  instance into a JSON array and fails on the first rejected one.
- `iris list` lists every instance with its key, a string key quoted,
  and its rejection.
- Every operation validates the whole file first: a malformed last
  instance fails a read of the first.
- Only a false check rejects an instance. Inside an instance, after the
  first false check the later checks of that instance are skipped.

## 13 Limits

The CLI bounds file size (`--max-file-bytes`, 64 MiB by default) and work
(`--max-work`, ten million units by default). Work grows with the input
read and the expressions evaluated; a quadratic check over a large array,
such as `all(a in xs: all(b in xs: ...))`, exhausts it. Prefer
`distinct(xs)`. A resource stop says nothing about the file's validity.
