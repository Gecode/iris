# Reading Iris errors

Load this when `iris check` or `iris read` fails and the cause is not
obvious, when you need the meaning of an error code, or when you build
inputs that must fail at a chosen place.

## What an error looks like

An error from `iris read` names the input position first, then the spec
line that reported it:

```iris
n: 1..
pairs: [n] line {
  a: 0..9
  b: 0..9
}
```

```input
2
1 2
3 12
```

```error
input.txt:3:3: integer outside the declared range [E-INPUT-BOUNDS]
     3 | 3 12
       |   ^
spec: spec.iris:4
4 |   b: 0..9
  |      ^
```

- `input.txt:3:3` is the one-based line and **byte** column of the
  offending token (a multi-byte character counts its bytes).
- The message wording can change between versions; the code in brackets
  is stable.
- `spec: FILE:LINE` with its excerpt is the spec construct that failed
  (here the range). Trailing input has no spec line, since no statement
  is responsible.
- An error in the spec itself, or one that has no input token (a
  division by zero, an index out of range), gives only the spec position:
  `spec.iris:3:7: division by zero [E-EVAL-DIVISION]`.

`--error-format json` prints the same error as one JSON document on
standard error:

```error-json
{"class": "input", "code": "E-INPUT-BOUNDS", "context": [],
 "input_span": {"column": 3, "end": 10, "line": 3, "origin": "input.txt", "start": 8},
 "instance": null, "iris": "1.0", "message": "integer outside the declared range",
 "path": ["pairs", 1, "b"],
 "spec_span": {"column": 6, "end": 44, "line": 4, "origin": "spec.iris", "start": 40}}
```

| Member | Meaning |
|---|---|
| `code`, `class` | The registered code and its class: source, caller, input, structure, evaluation, check, export |
| `input_span` | `line` and `column` (one-based), `start` and `end` (zero-based byte offsets, half-open), and `origin`, the name of the file; null when no input applies |
| `spec_span` | The same for the spec; null for trailing input and caller errors |
| `path` | Field names and zero-based indices of the value, `[]` for the root, null when no value applies |
| `instance` | The zero-based instance index inside `instances`, otherwise null |
| `context` | For a failed check, the enclosing binder elements (each with `path` and `input_span`) |
| `message` | Human wording, not a contract |

Exit status 1 means an Iris error, an unreadable file or a resource stop
(`stopped at the work limit ...`, which says nothing about validity;
raise `--max-work`). With `--error-format json` the last two print
`{"iris":"1.0","stop":{"kind":K,"message":M}}` with K `"io"` or
`"resource"`, which has no `code`. Exit status 2 is a usage error of the CLI.

## Where the real cause is

The position is where reading **noticed** the problem. Look before it:

| Symptom | Usual cause |
|---|---|
| `E-INPUT-TOKEN` or `E-INPUT-BOUNDS` on a value that looks right | An earlier count is too small or too large, so the reader is out of step; or a 1-based value read with a 0-based range |
| `E-INPUT-LINE-EXTRA` | A `line` reader does not use every token of its line: a missing field, a wrong count, or a trailing comment the format allows |
| `E-INPUT-MISSING` at a blank line | A line reader met a blank line: add `skip blank lines` there, or `ignore blank lines` |
| `E-INPUT-MISSING` at the end of the file | A count is too large, or a repetition expects more than the file holds |
| `E-TRAILING-INPUT` | A count is too small, a `[until blank]` stopped early, a comment prefix is missing, or the format has a footer |
| `E-INPUT-LITERAL` | A pattern's spacing or punctuation differs from the line: a space in a pattern needs at least one blank, except beside a colon |
| `E-STRUCTURE-UNKNOWN` in sections | A header the spec does not list; add an arm or `skip other` |
| `E-SOURCE-CONTEXT` | `rest`, `raw` or `chars` outside a line; a line-starting reader inside `line`; a setting after a read |
| `E-SOURCE-TYPE` | Mixed types: `x * 2` for a float, `1 + 1n`, a projection where a scalar is needed |
| `E-SOURCE-SYNTAX` on `repeat`, `list` or `index` | An Iris 0.1 spec: rewrite it in Iris 1.0 |
| `E-CHECK-FAILED` at the start of a record | The check's value is computed (a `sum`, a field `x = e`); add `at path` to report a particular value |

For a check, `spec:` points at the `check` keyword, and the input
position is the **witness**: the direct operand of the failing comparison
(left to right), the first failing element of an `all`, the first
repeated element of a `distinct`, or the start of the record that defines
a computed value. `check e at path "msg"` reports path instead.

## Codes

Source errors (exit before any input is read):

| Code | Meaning |
|---|---|
| `E-SPEC-UTF8` | The spec is not UTF-8 |
| `E-SOURCE-CHARACTER` | A forbidden character, such as NUL |
| `E-SOURCE-STRING` | A bad escape or an unclosed string |
| `E-SOURCE-NUMBER` | A numeric literal that does not fit |
| `E-SOURCE-SYNTAX` | Not Iris 1.0 syntax |
| `E-SOURCE-PATTERN` | A bad pattern: adjacent captures, a capture without a type, an empty comment prefix |
| `E-SOURCE-NAME` | An unknown name, or a reserved one |
| `E-SOURCE-DUPLICATE` | A name defined twice in a block, two labels that overlap, a repeated prefix |
| `E-SOURCE-TYPE` | Incompatible types or schemas |
| `E-SOURCE-CONTEXT` | A construct in the wrong place |
| `E-SOURCE-LIBRARY` | A library namespace or member that is missing, repeated or reserved |
| `E-LIBRARY-SYNTAX`, `E-LIBRARY-CONSTANT` | A bad `--library` file |

Caller errors:

| Code | Meaning |
|---|---|
| `E-CALL-VERSION` | A language version the tool does not read |
| `E-CALL-PARAMETER` | An unknown, repeated, missing or invalid `--param` |
| `E-CALL-SELECTOR` | `--key` without a declared key, or a key of the wrong type |
| `E-CALL-SELECTION` | No unique instance: none matches, or several instances and no selector |

Input and structure errors:

| Code | Meaning |
|---|---|
| `E-INPUT-UTF8` | The input is not UTF-8 |
| `E-INPUT-MISSING` | A token or line is absent (end of line, blank line or end of file) |
| `E-INPUT-TOKEN` | A token is not a number (or the kind its reader needs) |
| `E-INPUT-OVERFLOW` | A number does not fit, or an exact decimal would need rounding |
| `E-INPUT-BOUNDS` | A value outside its range |
| `E-INPUT-SYMBOL` | A word or character outside its `one of` or `chars` vocabulary |
| `E-INPUT-LITERAL` | `expect`, a pattern or `line of` does not match |
| `E-INPUT-LINE-EXTRA` | A bounded line has tokens left over |
| `E-INPUT-SENTINEL` | The input ends before an `[until s]` sentinel |
| `E-TRAILING-INPUT` | Input remains after the spec ends |
| `E-STRUCTURE-TERMINATOR` | A sections terminator or a delimiting blank line is missing |
| `E-STRUCTURE-UNKNOWN` | A section header or choice item matches no arm |
| `E-STRUCTURE-MISSING` | A required section arm never occurred |
| `E-STRUCTURE-REPEATED` | A single section arm occurred twice |
| `E-STRUCTURE-ORDER` | A section header came before an arm it depends on |
| `E-STRUCTURE-KEY` | A keyed row's key is out of range or repeated |
| `E-NO-PROGRESS` | An open repetition or instance read nothing |

Evaluation, check and export errors:

| Code | Meaning |
|---|---|
| `E-EVAL-COUNT` | A negative or too large count or dimension |
| `E-EVAL-INDEX` | An index outside its array |
| `E-EVAL-ABSENT` | An operation needs an optional value that is absent |
| `E-EVAL-DIVISION` | Division or remainder by zero |
| `E-EVAL-OVERFLOW` | Integer arithmetic, `subtract` or float-to-int conversion out of range |
| `E-EVAL-NONFINITE` | Float arithmetic overflowed |
| `E-EVAL-EMPTY` | `min` or `max` of an empty array |
| `E-EVAL-LAYOUT` | A triangular layout for a matrix that is not square |
| `E-CHECK-FAILED` | A check was false |
| `E-EXPORT-SCHEMA`, `E-EXPORT-NAME` | `--dzn` cannot express the record or a field name |
| `E-EXPORT-VALUE` | `--dzn` cannot express a string that contains NUL |

## Building inputs that fail on purpose

For each range or check, copy a valid input and change one token. Then
confirm the error with `--error-format json`:

1. Decide which token the failure should point at. A range points at the
   token it read. A check points at its witness, so write the comparison
   with the value you want reported as a direct operand, or add `at`.
2. Change only that token, so nothing before it moves.
3. Confirm the code, `input_span.line` and `input_span.column`, and the
   `path`. A different position usually means a count or a line boundary
   is wrong before it.

Two failures that look alike can differ in code: a value outside a range
is `E-INPUT-BOUNDS`, the same test written as a check is
`E-CHECK-FAILED`. Both point at the token.

```iris
n: 1..
order: [n] 1..n subtract 1
check distinct(order) "a position repeats"
```

```input
4
2 4 1 4
```

```error-json
{"class": "check", "code": "E-CHECK-FAILED", "context": [],
 "input_span": {"column": 7, "end": 9, "line": 2, "origin": "input.txt", "start": 8},
 "instance": null, "iris": "1.0", "message": "a position repeats",
 "path": ["order", 3],
 "spec_span": {"column": 1, "end": 39, "line": 3, "origin": "spec.iris", "start": 34}}
```

```input
4
2 5 1 3
```

```error
input.txt:2:3: integer outside the declared range [E-INPUT-BOUNDS]
```

```input
4
2 4 1
```

```error
input.txt:3:1: expected an integer [E-INPUT-MISSING]
```

```input
4
2 4 1 3 9
```

```error
input.txt:2:9: input remains after the reader spec ends [E-TRAILING-INPUT]
```
