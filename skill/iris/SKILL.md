---
name: iris
description: Iris 1.0 reader specs (`.iris` files) that describe text input formats for constraint solvers and other programs. Use when writing a reader spec from a format description or sample input, when changing what a spec exports, when debugging or explaining an existing spec, or when fixing an `iris check` or `iris read` error.
---

# Iris reader specs

A reader spec (or *spec*) is a short program in the Iris language that
reads a text input format and produces one record: named fields holding
integers, big integers, floats, booleans, strings, nested records,
variants and arrays of them. The `iris` CLI checks specs, reads files
with them and formats them. This skill covers **Iris 1.0**; write nothing
from other versions.

<!-- version-guidance -->
## Which language version

Run `iris --version` and look at the languages it lists, not at the
package version:

- `iris 0.1.0 (languages: 1.0)`, or any list containing `1.0`: this
  skill applies.
- `(languages: 0.1)`, which the released 0.1.0 packages print: the tool
  reads Iris 0.1, the language of Gecode 6.5.0. Gecode 6.5.0 and the
  0.1.0 packages for Rust, Python, TypeScript, C++ and Java read only
  Iris 0.1. Use the Iris 0.1 Specification (`spec/0.1/` in the Iris
  repository) and the 0.1 version of this skill, at the tag `rust-v0.1.0`.

A spec has no version declaration. A tool that reads Iris 1.0 reads every
spec as Iris 1.0, so an Iris 0.1 spec (with `repeat`, `list`, `offset`,
`index` or `find`) fails with a source error there, or reads differently.
To port one, rewrite it by hand with appendix A of the Iris 1.0
Specification ("Differences from Iris 0.1"), then follow the workflow
below; there is no `iris migrate`. Iris 1.0 is intended for Gecode 7, but
this skill describes no Gecode 7 API.
<!-- /version-guidance -->

## Commands

```sh
iris check SPEC                    # validate the spec: "SPEC: ok"
iris read SPEC FILE                # summary: names, types, scalars, array sizes
iris read SPEC FILE --json         # the record as plain JSON
iris read SPEC FILE --dzn          # the record as MiniZinc data
iris read SPEC FILE --index 1      # one instance of a multi-instance file
iris read SPEC FILE --key ft06     # the instance whose key is ft06
iris read SPEC FILE --all --json   # every instance, as a JSON array
iris read SPEC FILE --param k=3    # set a parameter declared with param
iris read SPEC FILE --library limits.txt  # register a library of constants
iris read SPEC FILE --max-work 100000000  # raise the work limit
iris read SPEC FILE --error-format json   # an error as one JSON document
iris list SPEC FILE                # instances with their keys and rejections
iris list SPEC FILE --json         # the same as a catalog document
iris fmt SPEC                      # format in place (--check, --diff)
```

`iris check` and `iris list` take `--library` too. Exit status 0 means
success; 1 an Iris error (in the spec, the input or a check), a resource
stop or an unreadable file; 2 a usage error such as an unknown or
conflicting option (`--json` with `--dzn`).

## Workflow

Keep scratch specs and test inputs in a scratch directory unless the task
says where they belong. Do each step until its completion criterion holds.

1. **Inspect the sample.** Read the format description and at least one
   sample file. Note every count and what it counts (values, records or
   lines), whether identifiers start at 0 or 1, separators and
   punctuation, comment lines, blank lines, sentinels and terminators,
   floats, very large integers, strings, and what ends the input.
   *Done when* you can say which statement reads each token of the sample.
2. **Write down the exported fields.** List the fields the consumer
   wants, with their types and shapes, and the values that must not
   appear (counts, row numbers, labels). Every named read and every
   `x = e` is a field; see the table below. *Done when* each field and
   each hidden value has a planned statement.
3. **Look for a close match** in [references/formats.md](references/formats.md)
   (QAPLIB, DIMACS CNF and colouring, TSP with time windows, job shop,
   Sudoku, bin packing, nonogram, WCNF, Taillard, TSPLIB, CVRPLIB,
   PSPLIB). If one fits, start from it. *Done when* you have a starting
   spec or know none fits.
4. **Draft the spec.** Find each input shape in
   [references/patterns.md](references/patterns.md) and adapt it. Put a
   range on every count and identifier (`n: 1..`, `u: 1..n`), use
   `subtract 1` to make 1-based identifiers 0-based, and run
   `iris check`. *Done when* it prints `ok`.
5. **Read the sample.** Run `iris read`, then `iris read --json`. Compare
   the exported field set with your list from step 2: no missing and no
   extra field at any level. Then compare values by hand: the counts,
   the first and last record, the shape of every array, and the type of
   each value (`1` and `1.0` differ; big integers print as strings).
   *Done when* every field is what the consumer expects.
6. **Fix errors** with [references/errors.md](references/errors.md). The
   reported position is where reading *noticed* the problem; the cause is
   often a wrong count or a line boundary earlier.
7. **Add checks** for every invariant the consumer relies on that ranges
   do not already enforce: permutations (`distinct`), sums against
   capacities, two fields of one record, numbering. Use `at` when a
   check must report a particular value. *Done when* every assumption the
   consumer makes about the data is a range or a `check`.
8. **Test invalid and edge-case input.** Make one invalid copy of the
   sample per range and check you rely on, plus one with a count too
   large (input ends early), one with trailing junk, and the smallest
   valid input (zero records, if allowed). Run each with
   `--error-format json` and confirm the code, the line and column, and
   the `path`. *Done when* every invalid copy fails at the place you
   intended and every valid one reads.
9. **Format and recheck.** Run `iris fmt SPEC`, then `iris fmt --check
   SPEC`, `iris check SPEC` and `iris read` on the sample once more.
   *Done when* all succeed on the formatted spec.

## Cheat sheet

```iris
format "example"
comment "#"
line "graph {name:word} {nodes:1..} {m:0..}"
type Node = 1..nodes subtract 1
edges: [m] line {
  u: Node
  v: Node
  check u != v at v "self-loop"
}
weights: line [nodes] 0..
let heaviest = max(weights)
check heaviest <= 100 "weight above 100"
total = sum(weights)
tags: [until "end"] word
groups: [0..] line [] Node
title: line rest
```

```input
# a triangle with a tail
graph tri 4 3
1 2
2 3
3 1
5 0 7 2
red blue
end
2
1 2 3

The small one
```

```data
{
  "edges": [{"u": 0, "v": 1}, {"u": 1, "v": 2}, {"u": 2, "v": 0}],
  "groups": [[0, 1, 2], []],
  "m": 3,
  "name": "tri",
  "nodes": 4,
  "tags": ["red", "blue"],
  "title": "The small one",
  "total": 14,
  "weights": [5, 0, 7, 2]
}
```

The CLI prints JSON keys in sorted order; the record itself keeps source
order. The count of `groups` was read by `[0..]` and is not a field, the
blank line is an empty group, and `heaviest` is local.

| Statement | Meaning | Exported |
|---|---|---|
| `x: R` | Run reader R once and bind its value | Field x |
| `x = e` | Compute a value from earlier names | Field x |
| `let x = e` | Compute a local value | Nothing |
| `_: R` | Run R, including its ranges and checks, and drop the value | Nothing |
| `type T = R` | Name a reader for later use | Nothing |
| `line "p {n:int} {m:0..}"` | Match one whole line; the captures join the enclosing record | Fields n and m |
| `x: line "p {n:int}"` | The same captures grouped in a record | Field x |
| `line { ... }` | Read a block within one line; its fields join the enclosing record | Its fields |
| `[n] R`, `[n as i] R` | n elements; i is the zero-based index, local to R | The array |
| `[0..] R`, `[1..10] R` | Read the count from the input, check its range, then the elements | The array |
| `[] R`, `[until s] R`, `[until blank] R`, `[until blank or eof] R` | Until the input ends, a sentinel, or a blank line | The array |
| `param p: 1.. = 10` | A value from `--param p=...` or the default | Nothing |
| `check e "msg"`, `check e at path "msg"` | Fail unless e holds where the check stands | Nothing |
| `expect "tok"`, `line of "*"`, `skip blank lines` | Consume a literal token, a rule line, blank lines | Nothing |

Readers: `int`, `bigint`, `float`, `word`, `rest`, `raw`, `chars`,
ranges `lo..hi`, `lo..<hi`, `lo..` and `..hi` (int; `1n..` is bigint and
`0.0..` float), `decimal places 2`, `one of "a" | "b"`, `R subtract k`,
`line R`, records `{ ... }`, `matrix[r, c] T`, `choice { ... }`,
`if e then R else S`, `keyed n by id from 1 line { ... }` and
`sections until "EOF" { ... }`. Settings come first: `format "name"`,
`comment "c" "%"`, `stop "%"`, `separators ","`, `ignore blank lines`.

Expressions: `+ - * / %` on numbers of one type (no promotion: write
`x * 2.0` for a float x), comparisons, `&& || !`, `a[i]` from 0,
`r.field`, projections such as `jobs.steps.duration`, `size`,
`distinct`, `sum`, `min`, `max`, `flatten`, `present`, `floor`, `ceil`,
`round`, `v is tag`, and binders `all(x in a: p)`, `any(x in a: p)`
and `sum(x in a where p: e)`. The `iris` namespace gives
`iris.max_int`, `iris.min_int`, `iris.max_float` and `iris.min_float`.
A `#` starts a comment in a spec.

## Traps

These cause most wrong specs. The rules behind them are in
[references/language.md](references/language.md).

- **Every named read is a field.** A count read as `n: 1..` is exported.
  Read it with `[0..] R` when only its array uses it, or discard a value
  with `_:`. A value that a later reader names (a range, a count, a
  check) must be read into a field.
- **Tokens cross lines.** `[3] int` reads three numbers wherever they
  are. Wrap a reader in `line` when the line structure matters; inside
  `line`, every token must be used, otherwise `E-INPUT-LINE-EXTRA`.
- **Blank lines count for line readers.** Token readers skip blank
  lines, but `line R` and `[] line R` see them (an empty row, or a
  failure). Use `ignore blank lines` for the whole file or
  `skip blank lines` at one place.
- **A comment prefix matches only at the start of a line.** In `5 # x`,
  `#` and `x` are tokens. There are no comments after data.
- **Checks run where they stand.** A check inside a repeated block runs
  once per element, sees that element's fields, and cannot see later
  fields. Write a check about the whole array after the array.
- **Projections keep their rows.** `jobs.steps.duration` is an array of
  arrays; `sum` needs `flatten` or a binder:
  `sum(j in jobs: sum(j.steps.duration))`.
- **Patterns match literally.** A space in a pattern matches one or more
  blanks (zero beside a colon). `"N = {n:int}"` accepts `N = 5`, not
  `N=5`; a capture ends at the next blank or at the first character of
  the literal that follows it.
- **`subtract` applies after the range.** `1..n subtract 1` accepts 1
  through n in the file and stores 0 through n-1.
- **Trailing input is an error.** `E-TRAILING-INPUT` usually means a
  count is wrong or a repetition stopped too early.
- **`[]` reads to the end** of the current line inside `line`, otherwise
  to the end of the file. It never guesses where the next field starts.

## What Iris 1.0 cannot express

Most formats need none of these. When one does, say so, read what Iris
can, and leave the rest to the host program. The full table, with
workarounds, is at the end of
[references/patterns.md](references/patterns.md#what-iris-10-cannot-express).

- A named read that stays out of the result: a count that a later range
  needs (`0..<m`) must be a field. Use `[0..] R` or `_:` when no later
  reader names it.
- Comparing neighbouring elements (sorted order, consecutive numbers in
  an open repetition `[]`): an element cannot see the array it belongs
  to. With a known count, `[n as i] { _: i + 1..i + 1, ... }` checks
  numbering.
- Building arrays in expressions: no concatenation, slicing, index
  ranges, mapping, user functions or recursion.
- Comments after data on a line, hexadecimal integers, regular
  expressions.
- Binary input: the input must be UTF-8 text.

## A failed input

```iris
comment "#"
line "{n:1..} {machines:1..}"
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<machines
    duration: 0..
  }
  check distinct(steps.machine) "a job uses a machine twice"
}
```

```input
# two jobs on three machines
2 3
2 0 4 1 3
3 2 1 0 5 2 2
```

```error
input.txt:4:11: a job uses a machine twice [E-CHECK-FAILED]
     4 | 3 2 1 0 5 2 2
       |           ^
spec: spec.iris:9
9 |   check distinct(steps.machine) "a job uses a machine twice"
  |   ^
```

The first line gives the input position (line 4, byte column 11), the
message and the code; `spec:` gives the spec line that reported it. With
`--error-format json` the same error is one JSON document on one line of
standard error (wrapped here), with the zero-based `path` of the value and
half-open byte offsets `start` and `end`:

```error-json
{"class": "check", "code": "E-CHECK-FAILED", "context": [],
 "input_span": {"column": 11, "end": 54, "line": 4, "origin": "input.txt", "start": 53},
 "instance": null, "iris": "1.0", "message": "a job uses a machine twice",
 "path": ["jobs", 1, "steps", 2, "machine"],
 "spec_span": {"column": 3, "end": 138, "line": 9, "origin": "spec.iris", "start": 133}}
```

`distinct` reports the first repeated element: the machine of job 1's
third step (indices count from 0). See
[references/errors.md](references/errors.md) for every code and for where
the cause usually is.

## References

Load a reference when its condition holds.

- [references/patterns.md](references/patterns.md): writing a spec for a
  given input shape (counts then records, counts in the input, numbered
  records, input until end of file, sentinels, blank-line blocks, rows
  of varying length, strings and whole lines, real numbers, big
  integers, keyword lines, character grids, compact tokens, headers and
  punctuation, KEY : VALUE sections, matrices, several instances),
  checks worth adding, and the table of what cannot be expressed.
- [references/language.md](references/language.md): the exact rules of
  a statement, reader, expression or check; settings; sections; keyed
  rows and matrices; parameters, libraries and instances; limits.
- [references/errors.md](references/errors.md): a failing `iris check`
  or `iris read`, an error code, or building inputs that fail on purpose.
- [references/formats.md](references/formats.md): the thirteen readers
  of the format library, each with a sample input and its data, as
  models of idiomatic specs.
- [references/embedding.md](references/embedding.md): using a spec from
  the CLI's JSON, Rust, Python, TypeScript, C++, Java or Kotlin.

The normative definition is the Iris Language Specification for Iris 1.0
(`spec/1.0/` in the Iris repository). Where this skill and the
Specification differ, the Specification is right.
