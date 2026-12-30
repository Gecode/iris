# Reading input

## Source

The [grammar](grammar.lark) uses Lark notation. Source is UTF-8. Reject
invalid sequences and literal NUL anywhere, including comments. Names
are case-sensitive ASCII identifiers. Reserve the boolean literals,
`until` and words that start a statement, setting or reader.
Other words such as `rows`, `upper` and `lower` are contextual only in
the productions that use them, and names elsewhere. After `required when n == 1`
no production uses `is` or `at`, so either can name the arm. At the start of a section arm `optional`,
`many` and `required` always introduce modifiers, so `optional: "k" int` is a
syntax error at its colon. Immediately after `instances`,
`key` introduces a key path. Write `instances (key)` to use a count
called key. The grammar checker leaves reserved-name checks to resolution.
A reserved word before `:` or `=` at the start of a statement stands where a
name is declared, so `line: int` is a name error at `line`. Where an expression
can start, `true` and `false` are literals, and `true(1)` is a syntax error at
the parenthesis.
A word that starts a built-in reader never names one: where only a scalar
reader fits, as in `param p: line int`, the word of any other reader is an
unexpected token. Another reserved word there is a name error.
Use LF or CRLF, space and tab. A `#` outside a string starts a comment to the
end of the line. A comment holds any character except NUL, a lone CR, a
vertical tab and a form feed, which source forbids everywhere. In a string
each of them is a forbidden character too, and any other control character is
an invalid string, so escape both. Double-quoted
strings use `\n`, `\r`, `\t`, `\"`, `\\` and `\u{...}` for one Unicode scalar
in hex. No normalization. Labels use literal text and the whitespace rules below.
Only patterns allow captures. Parentheses group expressions. Reader
prefixes apply to the entire reader on their right. A newline outside
brackets, a comma, a closing delimiter, a following option or `else` ends an
open range. The option words `subtract`, `layout`, `strict`, `wrapped` and
`default` are reserved here. Any other word after `..` starts the upper bound,
as in `1n.. type`, where the reserved `type` is a name error. After `..<`, or
after `..` without a lower bound, a bound must follow, so there even an option
word starts it.

A newline or comma separates statements. A line break, with any blank and
comment lines after it, can also stand where a statement cannot be complete:

- after `{` and after a comma;
- inside `(...)` and `[...]`, where it is a blank;
- after a binary operator, including `is`;
- after the `:` or `=` of a field, `let`, `type` or `param`;
- after the `|` between two labels;
- before the message of a check;
- before the body of an `after` arm.

A break anywhere else is a syntax error or ends the statement. A line that
starts with an operator therefore never continues the line before it, and an
option such as `layout` stays on the line of its reader. The operator of a
decimal bound and the `..` of a range belong to a reader, so no break follows
the `>` of `decimal places 2 > 0`, outside brackets. Put a long condition
in parentheses, or name a part of it with `let`.

Put settings and parameters before the first executable
statement. An optional `format "name"` comes first. Each setting occurs
at most once. No repeated prefix or symbol within a setting. A single
`instances` comes last at top level. A statement or another setting after it
is a context error at `instances`, and a `format` with neither after it one at
`format`. The grammar admits settings, parameters and
`instances` in any block, but each is a context error at its keyword in
every block, including an `instances` body and `line { ... }`.

## Cursor

The input is UTF-8, with LF or CRLF line breaks. A lone CR is data.
Remove one initial UTF-8 BOM. Retain original byte offsets. A nonempty
final suffix is one line. Thus `x\n` is one line, `x\n\n` two, and
an empty file has none. Validate each physical line before using it,
including comments. Fail on the first invalid sequence in that line.
After the last reader, allow trailing separators, breaks and comment
lines. Fail on the first extra token. A successful read consumes the file.
A `stop` line ends logical input, but the physical tail must still be valid UTF-8.

- At the start of a line outside a bounded reader, skip comment lines
  and recognize stop lines. Test after horizontal padding. `comment`
  lists literal prefixes and `stop` takes one prefix. Reject an empty
  prefix as an invalid pattern at its string. Reject a repeated prefix or
  one that overlaps another, whether comment or stop, as a duplicate at
  the second string. There are no inline
  comments. Omit these settings for pictures in which every line matters.
- A token is a maximal run excluding space, tab, line breaks and any
  additional scalars named by `separators`. Skip runs of separators.
  Between tokens one may pass through any number of lines, including
  blank ones. Never split a token to make a conversion succeed.
  `expect "x"` consumes exactly one token equal to x.
- Every switch to line mode starts at a physical line boundary. This
  includes section dispatch, choices with line patterns and lookahead for `[] line`.
  If the preceding token reader used part of a line, finish **only
  that line** first.
  Accept its remaining separators and break, or fail on its first extra
  token. By default the next blank line counts.
  Starting a required line at end of input fails. `line R` gives R that
  one line. Require exhaustion except for separators, consume the break
  if present and return R's value.
  Inside it, forbid operations that start a new physical line,
  including sections, strict or wrapped matrices and blank-line skips.
  A block can read several tokens inside one line.
- `raw` takes the entire line, preserving every space, tab and additional
  separator. `chars` does the same and returns its Unicode scalar values
  as one-character strings. Both require the start of a bounded line.
  `rest` reads the unconsumed suffix, trimming outer spaces and tabs.
  All three require a bounded line and accept empty text.

A blank line contains only spaces and tabs or is empty. The statement
`skip blank lines` consumes zero or more such lines at this boundary,
after finishing any partially used line as above. Leave the first
nonblank line untouched. The setting `ignore blank lines` skips them at
every line boundary, including before lookahead, dispatch and `line raw`.
Neither setting changes original line numbers. Reject `[until blank]`
and `[until blank or eof]` under `ignore blank lines` because the
delimiter would disappear.

For example, the following reader consumes an empty line as its first
row. The second row can contain a space as a cell.

```iris example
id: unicode-picture
operation: read
--- spec
rows: [2] line chars
--- input

a é
--- expected data
{"iris":"1.0","schema":{"record":[["rows",{"array":{"array":"string"}}]]},"data":{"rows":[[],["a"," ","é"]]}}
```

With `\na é\n`, the result is `{"rows":[[],["a"," ","é"]]}`.
A combining mark is a separate scalar. There is no implicit padding.

## Scalar readers

`word` returns the next token as a string. `one of "low" | "high"`
accepts a listed token and returns its spelling. With `as indices from b`
return b plus its zero-based position as an int. The same mapping applies
to a whole row of characters. Without the mapping, `line chars "roygbv"`
checks membership and keeps each letter as a string.

```iris example
id: colour-indices
operation: read
--- spec
colors: line chars "roygbv" as indices from 0
check size(colors) >= 3 "too short"
--- input
obbvb
--- expected data
{"iris":"1.0","schema":{"record":[["colors",{"array":"int"}]]},"data":{"colors":[1,4,4,5,4]}}
```

For `obbvb` the result is `{"colors":[1,4,4,5,4]}`. Require a nonempty
vocabulary of distinct symbols and a representable last index. An
unrepresentable last index is a source number error at b. On failure
point to the token or scalar, including in the middle of a row.

An integer token is an optional sign and one or more ASCII digits.
Allow leading zeroes, always base ten. Floats and exact decimals allow
a decimal point followed by one or more digits after the integer part.
A float also allows a final `e` or `E`, optional sign and one or more
digits. Conversion precedes [bounds and adjustment](values.md#numbers).
A named scalar reader has the same conversion and restrictions as its
definition. In a scalar position a name must expand to a scalar reader.
A reader such as `line int` still requires a line even though it produces
an integer.

## Patterns

A standalone `line "p {n:int}"` matches one whole line and adds its
captures as fields. A field such as `header: line "p {n:int}"` returns
the same captures grouped in a record. A bare `line { ... }` likewise adds
its fields to the enclosing scope after the line succeeds. Usual duplicate
name rules apply. Local type names stay inside the block. The following
two headers give identical fields on `p cnf 3 2`.

```iris example
id: header-pattern
operation: read
--- spec
line "p cnf {vars:0..} {n:0..}"
--- input
p cnf 3 2
--- expected data
{"iris":"1.0","schema":{"record":[["vars","int"],["n","int"]]},"data":{"vars":3,"n":2}}
```

```iris example
id: header-block
operation: read
--- spec
line { expect "p", expect "cnf", vars: 0.., n: 0.. }
--- input
p cnf 3 2
--- expected data
{"iris":"1.0","schema":{"record":[["vars","int"],["n","int"]]},"data":{"vars":3,"n":2}}
```

Prefix either with `header:` to get `header.vars` and `header.n`.

A capture has the form
`{name:T}` with a built-in token reader, a numeric range, `rest` or a
named scalar reader. For example, `line "p {n:1..} {i:0..<n}"` reads a
positive size and an index into it. The closing brace ends the range.
A name can denote a `layouts` type, and a `layout` can then name the capture.
The word of another built-in reader, as in `{x:raw}`, makes the pattern
invalid. Any other word is the name of a reader, so a reserved word such as
that of `{x:check}` is a name error at the word.
The first closing brace also ends the capture, even inside a string of its
reader. A named reader holds a vocabulary with a brace. An escape such as `\n`
in the reader of a capture stands for its character, so a line break may follow
a binary operator there but not the reader.
Use `{{` and `}}` for literal braces. Check and bind captures from left
to right. A final `rest` may be empty. Disallow adjacent captures.

Trim outer space and tab. Match runs of pattern space and tab to one
or more horizontal blanks, except immediately beside a literal colon and
before an empty final `rest`, where zero also suffices. Thus
`line "v {s:rest}"` accepts `v` with `s` empty. Other literal text must match
exactly, so blanks can stand beside a colon only where the pattern has them:
`line "a : {x:int}"` accepts `a:5`, and `line "a:{x:int}"` rejects `a : 5`.
A token capture ends at the next horizontal blank or the end of the
line. When followed immediately by literal text, end it at the **first**
occurrence of the first literal scalar within the token instead.
Require the delimiter. Convert that one slice, with no search for a
later split. This reads `box=2x3`, and with `"{key:word} : {v:word}"` both
`NAME : abc` and `NAME:abc`, since a literal colon preceded by padding ends a
capture in the same way. Pattern separators are independent of extra token separators.
`line of "*"` requires one or more copies of exactly one specified
scalar after trimming. It rejects `* note`.

## Repetition

A count in brackets is either an expression to evaluate or an integer
range to read. A range always consumes one count token, even for zero.

| Reader | Input | Result |
|---|---|---|
| `[2] int` | `5 7` | `[5,7]` |
| `[0..] int` | `2 5 7` | `[5,7]` |
| `[] int` | `2 5 7` | `[2,5,7]` |

Evaluate or read the count once before the first element. A bare name
in brackets always refers to a value. Given `type Count = 0..`,
`[Count] int` is a source error. Use `n: Count` then `[n] int`.
Both forms of count require `int`. A range checks the count itself.
Report a malformed or out-of-range count at its token on the array path.
Reject a negative count before starting the elements. Zero produces an
empty array without evaluating the element reader's bounds.

A range in brackets introduces no name. If R needs the count, read
`m: 0..` in the enclosing block and use `[m] R`. After the read,
`size` of the array gives the count in either form.

Run R in a fresh scope per element. In `[n as i] R`, the iteration
index i runs from 0 through n−1. It is local to R and adds no field.

| Form | Before each iteration |
|---|---|
| `[] R` | Stop if R's input mode has no next item. A line reader sees a blank line. A token reader looks past separators. |
| `[until blank] R` | At a line boundary, consume one empty or space/tab-only line and stop. Missing delimiter at end of input fails. R must read whole lines. |
| `[until blank or eof] R` | The same rule, also accepting logical end between complete elements. A partly read row must still finish. |
| `[until s] T` | Read a token, convert with T's base conversion and test equality to s **before** its bounds or adjustment. Consume and omit the sentinel. Missing sentinel fails. |

For a value sentinel use an int, bigint or string literal of the base
type. Limit T to int, bigint or word readers, including bounded integer
aliases. In particular `-1` can end `[until -1] 1..n`.
No floating sentinel or equality by text for numbers. `+00` ends an
integer list terminated by zero.

`[]` reads to the end of the current input, which is the end of the
bounded line inside `line` and end of file otherwise. Thus `[] line [] int`
reads a ragged array with an empty row for each blank line. Do not use
`[]` to guess where a following field begins. An invalid element fails.
For open repetition classify the **first input operation** statically.
A pattern, line, keyed row, sections header or line choice begins at
a line boundary, as do `skip blank lines`, blank-delimited readers and
strict or wrapped matrices.
A scalar token, ordinary matrix, token choice or sentinel list
begins with a token. Follow named readers and block bindings
through nonreading statements. Both conditional arms must begin with a token
or both at a line boundary, whatever keyword begins the line. Require
an unambiguous start, otherwise use an explicit count or line wrapper.
An extra token found on the way to that boundary, before the condition is
evaluated, is an error at the keyword that begins the line of the `then` reader.
A reader with a count expression inherits its element's start mode.
A reader with a range in brackets starts with the count token. Inside a bounded
line `[]` ranges over tokens only. Reject `[] raw` and `[] chars`.
A successful unbounded iteration must advance past its starting cursor.
The lookahead alone never counts. See [ADR 0021](../../docs/adr/0021-resource-limits.md).

## Alternatives

```iris example
id: bounded-choice
operation: read
--- spec
moves: [] line choice {
  "left" => turn { degrees: int }
  "go" => walk { distance: 0.. }
}
--- input
left 90
go 4
--- expected data
{"iris":"1.0","schema":{"record":[["moves",{"array":{"variant":[["turn",{"record":[["degrees","int"]]}],["walk",{"record":[["distance","int"]]}]]}}]]},"data":{"moves":[{"$tag":"turn","degrees":90},{"$tag":"walk","distance":4}]}}
```

`line choice` puts a token choice and its body on one line. With
`left 90\ngo 3\n` the result is

```json
{"moves":[{"$tag":"turn","degrees":90},{"$tag":"walk","distance":3}]}
```

`line` on a pattern matches a whole line and starts the body **after** it,
as in [Taillard](formats.md#taillard). Captures are fields of the chosen
record, available in the body before its other fields.

```iris example
id: ordered-label
operation: read
--- spec
label: choice {
  line "instance {id:int}" => numbered {}
  line "instance {name:word}" => named {}
}
--- input
instance 007
--- expected data
{"iris":"1.0","schema":{"record":[["label",{"variant":[["numbered",{"record":[["id","int"]]}],["named",{"record":[["name","string"]]}]]}]]},"data":{"label":{"$tag":"numbered","id":7}}}
```

Here `instance 007` gives `{"label":{"$tag":"numbered","id":7}}`.
Reversing the arms gives the name `"007"`. A token choice can distinguish
`7` from `3-9` with the same capture syntax.

```iris example
id: token-patterns
operation: read
--- spec
items: [] choice {
  "{n:0..}" => single {}
  "{lo:0..}-{hi:0..}" => interval { check lo <= hi "reversed interval" }
}
--- input
7 3-9
--- expected data
{"iris":"1.0","schema":{"record":[["items",{"array":{"variant":[["single",{"record":[["n","int"]]}],["interval",{"record":[["lo","int"],["hi","int"]]}]]}}]]},"data":{"items":[{"$tag":"single","n":7},{"$tag":"interval","lo":3,"hi":9}]}}
```

1. Inspect one token or one trimmed line. All explicit patterns in a
   choice must have the same scope. Use `line` on every pattern for
   whole-line matching or omit it on every pattern for tokens.
   The final `otherwise` has no prefix. A fallback alone uses token mode.
   Require at least one branch, distinct tags and at most one fallback,
   which must come last. A tag cannot be `_`. Test patterns in source order using the splitting rules above. A token pattern
   cannot contain whitespace or `rest`. Match the entire item.
2. Match captures by spelling only. Integer readers recognize signed
   digit sequences, decimal and float readers their respective numeric
   syntax, and word readers any nonempty token. A vocabulary and a `layouts`
   type recognize their listed words. Ignore numeric range, precision and machine limits
   while matching. Reject identical patterns after normalizing whitespace,
   without any beside a colon, and replacing captures by their spelling
   rules. Broader overlaps are
   legal.
3. Commit to the first match. Convert, bind and validate its captures
   left to right, then run its body once. A too-large integer still
   selects `numbered` and fails there. If none matches, `otherwise`
   starts at the untouched item. Without it report an unknown variant.
   End of input is a missing item even with a fallback.

Use `if e then R else S` for a decision already known from previous
fields, with no label to consume and no tag.

## Sections

```iris example
id: section-points
operation: read
--- spec
sections until "END" {
  optional title: "Title:" rest
  n: "Count:" int
  points: after "Points"
    [n] line { x: int, y: int }
}
--- input
Count: 2
Points
3 4
5 6
END
--- expected data
{"iris":"1.0","schema":{"record":[["title",{"optional":"string"}],["n","int"],["points",{"array":{"record":[["x","int"],["y","int"]]}}]]},"data":{"n":2,"points":[{"x":3,"y":4},{"x":5,"y":6}]}}
```

For `Count: 2\nPoints\n3 4\n5 6\nEND\n` the result is
`{"n":2,"points":[{"x":3,"y":4},{"x":5,"y":6}]}`.

1. At each line boundary, test the terminator first. `until eof`
   closes at logical end. A quoted terminator is a required whole
   pattern. Its captures become fields after the arms. Require a literal
   first word or an initial integer capture. Commit on that word or
   a signed decimal integer token respectively. A bad remaining capture
   fails even with `skip other`.
2. Otherwise dispatch by label. Match a literal prefix with pattern
   padding, ending at a token boundary or a colon. Blanks are optional on both
   sides of a colon in a label, whether the label has them or not. An `after` label
   requires the whole trimmed line. It wins over an equal inline label
   on a bare line. This distinguishes `rows` from `rows 5`. Require
   labels to be disjoint after whitespace normalization, except for
   this bare-line rule. Reject overlapping terminators too. Unknown
   lines fail unless `skip other` consumes that one line.
3. Aliases separated by `|` share one field and occurrence count.
   A [sparse keyed arm](#keyed-rows-and-matrices) occurs once per
   supplied key. A plain arm occurs once, `optional` zero or once,
   `many` zero or more in file order. A scalar with a default occurs
   zero or once and always yields a value. A `required when` arm is
   optional unless its boolean holds at close. Its declared field is
   optional. Reject a duplicate before reading its payload.
4. An inline arm reads the remainder as a bounded line, with any reader that
   `line` accepts, written out or named: `xs: "X" [] int` reads the rest of
   the line as an array. An `after` arm consumes the header, then reads its
   body with any reader. At either header,
   check prerequisites before the payload. Infer them from references
   to earlier arms anywhere in the reader, even in a conditional branch,
   a named reader, a type definition that nothing uses or a zero-count
   repetition. Resolve them in declaration
   order. They must be single required or defaulted fields. Report a
   missing prerequisite here, naming both labels. A `required when`
   condition itself is a close-time obligation.
5. Settle each unseen default at its first dependent header. Reject a
   later declaration even if it gives the same value. Unrelated headers
   can still arrive. To close a whole header together use a separate
   `sections until` before the data.
6. On close settle remaining defaults and check obligations in source
   order, including conditions over earlier settled fields. Defaults
   are constants checked against their scalar reader, with no optional
   or multiplicity modifier. Missing arms fail at the terminator or
   end. A missing terminator takes precedence. Partial sections have
   no value.

## Keyed rows and matrices

`keyed n by id from b line { ... }` reads n lines. Require an int id
as the first field, b a nonnegative literal. Place each record at
index id−b. Reject a key outside the n consecutive labels or a duplicate
at the key itself before reading further fields. Check the label range
without wrapping. Exactly n distinct keys fill all slots. A missing row
fails as a missing or malformed line. Plain repeats never reorder.

A sparse section arm such as `weights: "n" keyed 1..nodes of 1.. default 1`
reads one key and one payload on each matching line. The inclusive int
bounds give the legal keys. Evaluate them once at the first header or
close if unseen. A reversed range is empty. Require a representable
length. Place the payload at key minus lower bound. Check each key before
its payload, as for dense rows. The payload is any reader that `line` accepts,
and a block can group several fields.
At close, unfilled slots are absent or take the stated scalar default.
The arm contributes one array even if no line matched.

For four nodes and lines `n 1 2`, `n 2 3` and `n 4 2`, this gives
`[2,3,1,2]`. Without the default the third position is absent. Use
`many weights: "n" { node: 1..nodes, weight: 1.. }` for the three supplied
records instead. That form preserves input order and allows repeated keys.

`matrix[r, c] T` reads r rows of c numeric values, left to right, using
free tokens. Evaluate both nonnegative dimensions once in order.
The result retains both dimensions even with no rows. The suffix
chooses the row boundary.

| Suffix | How to read a row | Zero columns |
|---|---|---|
| None | Take the next c tokens across any lines | Consume nothing |
| `strict` | Take exactly one physical line and require c tokens | Require an empty row for each line of the matrix |
| `wrapped` | Start on a fresh nonblank line, skipping blank lines. Finish the last line used, even if the row spans several lines | Consume nothing |

For example, `matrix[r, c] int strict` and `[r] line [c] int` take the
same rows. Only the matrix retains c when r is zero.

A `layouts` declaration maps distinct input words to cell orders. A
field of that type exposes a string and retains its statically known
table for reading. A layout path must be present and have one identical
table on every possible branch. Tables are identical when they give the same
words the same orders, in whatever order they list them. Every reader that can
store the value counts, including an arm of a choice and the element of an
array or of a repeated section arm. A plain word or a conditional mixing
different tables cannot select a layout.
`layout field` selects that order before reading cells. Full is ordinary
row order. All other orders require a square matrix. Visit pairs (i,j)
in increasing (i,j) order for rows or (j,i) order for columns. Keep
i > j for lower or i < j for upper, adding i = j with `diagonal`.
Mirror adjusted values across the diagonal. Fill an omitted diagonal
with positive zero of T, without applying bounds or adjustments.
