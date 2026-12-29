# Formatting reader specs

This guide defines the style for `iris fmt`. It covers Iris 1.0 reader
specs, the language that the formatter reads. The rules marked R1–R14
were decided for Iris 0.1 on 2026-11-01, before the formatter existed,
and carry over to the same forms in 1.0. Rules R15–R19 place the forms
that 1.0 added on 2026-12-18. [Decisions](#decisions) records the
alternatives considered and the evidence behind each.

Every reader in `formats/` and every example of the agent skill is formatted.
The other examples of the Specification keep the shorter layout that their text
needs, such as a small record on one line.

The [Iris Language Specification](../spec/1.0/README.md) defines the
language. Formatting changes whitespace and line breaks while preserving
tokens, comments, strings, names, numbers, and statement order. In particular,
it preserves every byte inside a string, including a line pattern's captures,
blanks, and escapes. It never adds or removes a comma, adds parentheses, or
changes a range's spelling to make a line fit.

Every Iris code block in this guide is a complete reader spec that
`iris check` accepts. “Before” means valid source with a different layout;
“after” applies the rules. The two versions in each pair have the same
meaning.

## Fixed points

The formatter has one style and one setting: the line width. It reads
`max_line_length` from `.editorconfig` for the reader spec's path, using
100 when that property is unset or `off`. It reads no other property and
has no configuration file of its own. These decisions and the starting
layout rules are settled in [PLAN.md §8.12](../PLAN.md#812-formatter-iris-fmt-in-iris-syntax):

- Put each statement on its own line.
- Indent inside braces by two spaces per level.
- Use no column alignment.
- Keep single blank lines and collapse longer runs to one.
- Keep comments in place.
- Change the style only in minor package releases and record changes in
  the changelog.

The remaining sections spell out the details. A statement may
occupy several lines when it needs to wrap.

## Source, comments, and blank lines

[Source](../spec/1.0/reading.md#source) defines source text, whitespace,
comments, strings and statement separators.

Use spaces for indentation, LF for line endings outside strings and
comments, and one final LF in a nonempty file (R1). An empty reader spec
stays empty. Remove trailing whitespace outside strings and comments.
Keep string and comment contents byte for byte, including any literal CR;
the LF that ends a comment is its delimiter, not part of its text.

Keep a standalone comment between the same surrounding tokens and indent
it at that position. Keep a trailing comment after the same token, with
one separating space (R2). Do not align, reword, wrap, or move comments to
another line. If a comment interrupts a statement, preserve that break
and indent the continuation by two spaces. A directive comment, such as
one starting with `# iris:`, follows the same rule.

Keep blank lines between the same surrounding tokens, including within a
statement. Collapse each run to one blank line. Remove leading and trailing
blank lines of the file, and blank lines directly after `{` or directly
before `}`, so a body holding only blank lines becomes `{}`. Do not insert
blank lines between groups of statements or arms (R3). A comment-only file follows the same rules as any nonempty file.

Before:

```iris
# dimensions
n:int    # number of rows


m: # columns
int
```

After:

```iris
# dimensions
n: int # number of rows

m: # columns
  int
```

The same rules apply inside a block.

Before:

```iris
n:int
rows:[n] line { # records
 # keep this comment before the field
 x: # field type
 int


}
```

After:

```iris
n: int
rows: [n] line { # records
  # keep this comment before the field
  x: # field type
    int
}
```

A comma may separate statements, fields and arms in place of a newline.
Keep it after the statement it ends, with no space before it, and start
the next statement on its own line (R15). The formatter never adds or
removes a comma.

Before:

```iris
a:int , b:int
point:{x:int,y:int}
```

After:

```iris
a: int,
b: int
point: {
  x: int,
  y: int
}
```

## Names, strings, and numbers

Keep the spellings of strings, names and
[numbers](../spec/1.0/values.md#numbers). Leading zeros, exponent case
and escapes are unchanged. Use spaces around `=` and binary operators;
attach unary `-` and `!` to their operands (R4).

Before:

```iris
let label="a\nb\tc\\d\"e\u{e9}"
let i=007
let f=1.5E2
let lo=-9223372036854775807-1
let flag=!(i==7)
```

After:

```iris
let label = "a\nb\tc\\d\"e\u{e9}"
let i = 007
let f = 1.5E2
let lo = -9223372036854775807 - 1
let flag = !(i == 7)
```

Token boundaries take priority over compact spacing (R5). Field
selections and indices have no spaces around their dot or before their
bracket, unless gluing would change the tokens.

## Declarations and readers

[Scalar readers](../spec/1.0/reading.md#scalar-readers) and
[repetition](../spec/1.0/reading.md#repetition) define readers. Write
`name: reader`, with no space before the colon and one after it (R6).
Write `name = expression`, `let name = expression` and
`type Name = reader` with one space on each side of `=` (R4). Put one
space between a reader prefix, such as `[n]` or `line`, and the reader
on its right. Keep the discard name `_` and contextual keyword names in
the same spacing.

Attach `..` and `..<` to their present bounds (R7). Keep omitted bounds
omitted. Spaces inside bound expressions follow the expression rules.
Put one space between an option keyword and its value, and keep options
in source order (R8).

Before:

```iris
type Item=0 ..< 10
a :Item
low:.. 3
high:0 ..
cost:1 .. 9 subtract 1
price:decimal places 2 >= 0
share:decimal places 3 in 0 .. 1
n:int
rows:[n]    line    [ ]   word
total=n*2
_:float
```

After:

```iris
type Item = 0..<10
a: Item
low: ..3
high: 0..
cost: 1..9 subtract 1
price: decimal places 2 >= 0
share: decimal places 3 in 0..1
n: int
rows: [n] line [] word
total = n * 2
_: float
```

## Settings, format metadata and input statements

[Source](../spec/1.0/reading.md#source),
[cursor](../spec/1.0/reading.md#cursor) and
[patterns](../spec/1.0/reading.md#patterns) define settings, format
metadata, `expect`, `line` and `skip`. Use one space between a keyword
and its argument, and between consecutive strings (R8). Keep every
setting at its original position. A
[line pattern](../spec/1.0/reading.md#patterns) is one string token: even
reader syntax inside its captures keeps its exact source spelling.

Before:

```iris
format   "dimacs-cnf"
comment "c"   "%"
separators   ","
ignore   blank   lines
expect   "BEGIN"
line   "p cnf {vars:0..} {clauses:0..}"
skip   blank lines
line   of   "-"
```

After:

```iris
format "dimacs-cnf"
comment "c" "%"
separators ","
ignore blank lines
expect "BEGIN"
line "p cnf {vars:0..} {clauses:0..}"
skip blank lines
line of "-"
```

## Blocks and repetitions

Put the opening brace after the header with one space before it. Expand
every nonempty body, including a single-statement body; put its closing
brace on a line at the header's indentation (R9). Write an empty body
as `{}`. A body containing a comment is expanded. Keep a repetition's
`as` and its index name inside the brackets.

Before:

```iris
n:int
pairs : [n as i] {x:int,y:int}
cells:[n] line {value:0..9}
empty:[0] { }
clause:[until 0] -9..9
```

After:

```iris
n: int
pairs: [n as i] {
  x: int,
  y: int
}
cells: [n] line {
  value: 0..9
}
empty: [0] {}
clause: [until 0] -9..9
```

## Alternatives

[Alternatives](../spec/1.0/reading.md#alternatives) define conditional
readers, vocabularies, layouts tables and ordered choices. Keep `then` and `else` on the
line of the reader before them. Join `} else {` as for
blocks (R9). After `} else`, an `else if` condition and a scalar `else`
reader break as a header of their own
(see [Line breaking](#line-breaking)). Put one space on each side of `|` between labels, and of
`=>` in a layouts table, whose entries each take a line, like the
statements of a body (R16). A choice puts each branch on its own line in
the same way, with its pattern, or `otherwise`, then `=>`, the tag and the
branch's block, laid out as a body one level deeper. `is` takes one space
on each side, as a comparison operator does, and a big integer literal
such as `1n` keeps its spelling.

Before:

```iris
flag:0..1
point:if flag==1 then {x:int,y:int} else {x=0,y=0}
size:if flag==1 then 0..9 else 10..99
order:one of "low"|"high"
type Packing=layouts {"FULL"=>full,"LOWER"=>lower diagonal by rows}
```

After:

```iris
flag: 0..1
point: if flag == 1 then {
  x: int,
  y: int
} else {
  x = 0,
  y = 0
}
size: if flag == 1 then 0..9 else 10..99
order: one of "low" | "high"
type Packing = layouts {
  "FULL" => full,
  "LOWER" => lower diagonal by rows
}
```

Before:

```iris
type Weight=1n..<9223372036854775808n
cost:choice {"h"=>hard {},otherwise=>soft {weight:Weight}}
move:choice {line "go {steps:0..}"=>go {},otherwise=>stop {}}
check cost is hard||move is stop "a hard cost or a stop"
```

After:

```iris
type Weight = 1n..<9223372036854775808n
cost: choice {
  "h" => hard {},
  otherwise => soft {
    weight: Weight
  }
}
move: choice {
  line "go {steps:0..}" => go {},
  otherwise => stop {}
}
check cost is hard || move is stop "a hard cost or a stop"
```

## Sections and arms

[Sections](../spec/1.0/reading.md#sections) define arms. Put each arm on
its own line, indented two spaces inside `sections`. Keep an arm's
modifier, name, labels and reader on one line; a reader's block follows
the block rules. Only an `after` arm may break, before its reader (R10).

Before:

```iris
sections until   "EOF"   skip   other {
optional name:"NAME :"   rest
many comments:"COMMENT :"|"NOTE :" rest
n:"DIMENSION :" 1..
kind:"KIND :" one of "a"|"b" default "a"
required when kind=="b" extra:"EXTRA :" int
# sparse weights
weights:"WEIGHT" keyed 1 .. n of 0.. default 0
points:after "POINTS"   [n] line {x:int,y:int}
}
```

After:

```iris
sections until "EOF" skip other {
  optional name: "NAME :" rest
  many comments: "COMMENT :" | "NOTE :" rest
  n: "DIMENSION :" 1..
  kind: "KIND :" one of "a" | "b" default "a"
  required when kind == "b" extra: "EXTRA :" int
  # sparse weights
  weights: "WEIGHT" keyed 1..n of 0.. default 0
  points: after "POINTS" [n] line {
    x: int,
    y: int
  }
}
```

A sparse arm's key range attaches `..` to its bounds, like any range.

## Keyed rows and matrices

[Keyed rows and matrices](../spec/1.0/reading.md#keyed-rows-and-matrices)
define `keyed` readers and matrices. Attach a matrix's dimensions to
`matrix`, with one space after their comma and none inside the brackets
(R5). Put one space before `strict`, `wrapped` and `layout` (R8).

Before:

```iris
n:1..
nodes:keyed n by id from 1 line {id:int,x:float}
grid:matrix [n , n] int   strict
type Packing=layouts {"FULL_MATRIX"=>full}
packing:Packing
cost:matrix[n,n] 0..   layout packing
```

After:

```iris
n: 1..
nodes: keyed n by id from 1 line {
  id: int,
  x: float
}
grid: matrix[n, n] int strict
type Packing = layouts {
  "FULL_MATRIX" => full
}
packing: Packing
cost: matrix[n, n] 0.. layout packing
```

## Expressions and checks

[Expressions and checks](../spec/1.0/values.md#expressions-and-checks)
define expression syntax, precedence and checks. Apply R4 to every
binary operator: `+`, `-`, `*`, `/`, `%`, comparisons, `&&`, and `||`.
Do not add spaces inside parentheses or between a function name and `(`.
Put one space after a comma and none before it (R5). Comprehensions use
`binding in domain: expression`, with the same colon spacing as a
declaration (R6), and one space on each side of `where`. These rules
apply recursively to nested calls, comprehensions, indexing, and field
selections.

Before:

```iris
values:[3] int
let first=values [ 0 ]
let a=2*3+first%2
let b=(first-1)/2
check all(v in values:v>=0)&&any(v in values:v==first) "nonnegative values include the first"
let positive=any(v in values where v>0:v>first)
let n=size (values)
```

After:

```iris
values: [3] int
let first = values[0]
let a = 2 * 3 + first % 2
let b = (first - 1) / 2
check all(v in values: v >= 0) && any(v in values: v == first)
  "nonnegative values include the first"
let positive = any(v in values where v > 0: v > first)
let n = size(values)
```

A check keeps its `at` path and message after its expression, separated
by one space when they fit (R8).

Before:

```iris
x:int
y:int
check x>0   "positive"
check x<=y   at   y   "ordered"
```

After:

```iris
x: int
y: int
check x > 0 "positive"
check x <= y at y "ordered"
```

## Instances and placement

An instances statement follows the block rules. Formatting preserves all
placement restrictions of [source](../spec/1.0/reading.md#source): it
never moves settings or parameters past an executable statement, or
moves anything past `instances`.

## Line breaking

The width includes indentation. Count Unicode scalar values, each as one
column, rather than UTF-8 bytes or terminal display cells (R11). The width
is a target: an indivisible token or a comment can exceed it. Preserve
strings, comments and glued format names even when they are wider than
the limit.

First apply the mandatory statement, block, arm, comment, and blank-line
breaks above. Keep each remaining construct flat when it fits. Otherwise
use the following order (R12–R14). Continuations start two spaces beyond
the statement or arm's indentation, with another two spaces for each
nested broken expression. Continuations never align with an earlier token.
Existing comments and blank lines are hard breaks and take priority.

The Specification permits a line break inside a statement only
[at a few places](../spec/1.0/reading.md#source): inside parentheses and
brackets, after a binary operator, after the `:` or `=` of a declaration,
after the `|` between labels, before a check's message and before the
reader of an `after` arm. The formatter breaks nowhere else. Options and
the string arguments of a setting therefore stay on their statement's line
(R8, R13), and so do `then` and `else` (R16).

1. If a check has a message, move the message to a continuation line before
   breaking its expression. Keep an attached trailing comment after the
   message.
2. If labels still need wrapping, keep the first after `one of` or the arm's
   colon and put every other label on a continuation line. The `|` ends the
   line before it (R17).
3. Within an expression, break at its loosest binary precedence level
   that has an operator outside parentheses. Break after every operator
   at that level, keeping the operator on the preceding line. Recursively
   break operands that still exceed the width. Never break after `..` or
   `..<`: a newline there would end an open range. Break inside the
   bounds instead. The header of a statement ends at its first `{`. When
   a conditional's `then` reader has a block, the text after its `} else`
   is a header of its own, up to its next `{` or the conditional's end:
   its expressions break at the indentation of the closing brace, and
   `else` stays on the brace's line.
4. If a call still needs wrapping, break after `(`, put every argument
   on its own continuation line, and put `)` on a separate line at the
   call's starting indentation. For a comprehension, first break after
   its colon; if its binding, domain and filter still do not fit, also
   break after `(`; if they still do not fit, break before `where` and
   indent the filter two more spaces (R18). Put its closing `)` on a
   separate line. Apply the expression rules to the domain, filter and
   body.
5. Parenthesized expressions, complex indices and a repetition's count
   may break after their opener and before their closer in the same way
   (R19). A matrix's dimensions break only when one is not a plain name
   or literal. Keep unary operators with their operands and keep postfix
   names, dots, and simple bracket suffixes together. If the reader or
   expression after the `:` or `=` of a declaration has no internal break,
   break before it when this makes the line fit. No other expression
   moves: one after a keyword, such as an option's argument, and one inside
   a nested reader, such as a conditional's condition, stay in place. If
   none of these breaks helps, allow the remaining indivisible group to
   exceed the width.

A sections arm never breaks, except that an `after` arm may break before
its reader when the arm's first line does not fit (R10). Put an opening
brace after the last header token, even in a wrapped header. Indent its
body relative to the start of the header. Trailing comments stay on
their attached line even if this exceeds the width; when a statement
wraps, the comment follows the token it originally followed. Do not
break inside a token or add a token to meet the width.

### Options and conditional readers at width 40

Before:

```iris
type Packing=layouts {"FULL_MATRIX"=>full}
packing:Packing
dimension:1..
weights:matrix[dimension, dimension] 0.. layout packing
use_coordinates:0..1
node:if use_coordinates==1 then 0..100 else 0..1000000
```

After:

```iris
type Packing = layouts {
  "FULL_MATRIX" => full
}
packing: Packing
dimension: 1..
weights: matrix[dimension, dimension] 0.. layout packing
use_coordinates: 0..1
node: if use_coordinates ==
  1 then 0..100 else 0..1000000
```

### An expression and message at width 40

Before:

```iris
first_value:int
second_value:int
third_value:int
check first_value > 0 && second_value > 0 && third_value > 0 "all values must be positive"
check first_value <= second_value at second_value "values must not decrease"
```

After:

```iris
first_value: int
second_value: int
third_value: int
check first_value > 0 &&
  second_value > 0 &&
  third_value > 0
  "all values must be positive"
check first_value <=
  second_value at second_value
  "values must not decrease"
```

### String lists and labels at width 40

Before:

```iris
comment "LONG_COMMENT_PREFIX" "ANOTHER_COMMENT_PREFIX" "THIRD_COMMENT_PREFIX"
type Metric=one of "EXPLICIT"|"EUC_2D"|"CEIL_2D"|"GEO"
metric:Metric
```

After:

```iris
comment "LONG_COMMENT_PREFIX" "ANOTHER_COMMENT_PREFIX" "THIRD_COMMENT_PREFIX"
type Metric = one of "EXPLICIT" |
  "EUC_2D" |
  "CEIL_2D" |
  "GEO"
metric: Metric
```

### Comprehensions and counts at width 40

Before:

```iris
first_count:1..
second_count:1..
values:[first_count * second_count + first_count] int
check all(value in values where value > first_count:value >= second_count) "too small"
```

After:

```iris
first_count: 1..
second_count: 1..
values: [
  first_count * second_count +
    first_count
] int
check all(
  value in values
    where value > first_count:
  value >= second_count
)
  "too small"
```

### Sections at width 40

Before:

```iris
n:1..
sections until "EOF" skip other {
  points:after "NODE_COORD_SECTION" [n] line {x:int,y:int}
}
```

After:

```iris
n: 1..
sections until "EOF" skip other {
  points: after "NODE_COORD_SECTION"
    [n] line {
      x: int,
      y: int
    }
}
```

The formatter uses the parsed structure to distinguish a continuation from
the next statement. Whitespace changes must preserve both tokenization and
the syntax tree.

## Survey of Iris 0.1 examples

Rules R1–R14 rest on this survey of Iris 0.1 reader specs, made before
the formatter existed. The primary sample is Gecode's six embedded reader
specs at Gecode commit `599f977b7855dba2a1a5f67db1892722372067d3`:
`examples/{sat,tsp,tsptw,job-shop,nonogram}.cpp` and
`examples/sudoku-instances.hh`. The secondary sample is the `--- spec`
text in all 417 `iris example` blocks across
[`spec/0.1/`](../spec/0.1/README.md). Three use byte encoding; of the
414 text examples, 353 pass the pinned reference's `-check`. The counts
below use those 353, including examples whose input later fails, and
exclude the 61 rejected text examples and three byte examples. Repeated
examples count separately. Final-newline counts honor the example's
`no-final-newline` marker.

Counts are occurrences, except where the unit says files or lines.
Punctuation inside strings and comments is excluded. In particular,
capture colons and range operators inside patterns do not count as source
punctuation. These are source-style counts, not votes: many Specification
examples deliberately compress statements or exercise unusual syntax.

| Feature and existing styles | Gecode six | Specification text examples |
|---|---:|---:|
| Colons: no space before, one after / no space on either side | 18 / 0 | 100 / 359 |
| Assignment `=`: one space on each side / no spaces | 3 / 0 | 5 / 219 |
| Binary operators other than `-`: spaces / compact / line break | 44 / 0 / 1 | 15 / 137 / 1 |
| Unary `!`: attached / spaced | 2 / 0 | 15 / 0 |
| Source range operators: attached to every present bound / spaced | 9 / 0 | 26 / 0 |
| Opening square brackets: attached, with no inner space / spaced | 7 / 0 | 228 / 0 |
| Field-selection dots: attached / spaced | 5 / 0 | 25 / 0 |
| Calls: name attached to `(` / separated | 20 / 0 | 102 / 0 |
| Opening parentheses: no following space / following space | 21 / 0 | 120 / 0 |
| Commas: no following space / one following space | 0 / 0 | 51 / 0 |
| Brace pairs: nonempty inline / nonempty multiline / empty | 8 / 15 / 0 | 165 / 12 / 24 |
| Multiline nonempty bodies: one-space / two-space indentation increment | 0 / 15 | 6 / 6 |
| `else`: same line as closing brace / next line | 1 / 0 | 10 / 0 |
| Standalone / trailing source comments | 0 / 2 | 0 / 1 |
| Blank-line runs: single / longer | 13 / 0 | 0 / 0 |
| Files with / without a final LF | 6 / 0 | 191 / 162 |
| Physical lines wider than 100 | 3 | 10 |

The eight inline Gecode bodies are four in TSP and four in nonogram.
All 15 multiline bodies use two-space indentation and put the opening
brace after the header. TSP's seven bodyless sections arms and nonogram's
two each occupy their own line. Gecode has two trailing comments, with
20 and three spaces before `#`; the Specification's one has one space.
Gecode's only wrapped expression ends its first line with `||` and
indents the continuation by eight spaces from the margin, six beyond the
statement's indentation. None of the six wraps a range, option list,
string list, function argument list, or check message separately. There
are no standalone source comments, Unicode-width examples, or comments
between sections arms in either counted sample.

For plain keyword spacing, the six have six input settings (four
`comment`, one `stop`, one `separators`), all with one space before each
argument; all six `format` declarations also use one space. There is one
`layout` option and one alphabet `blank` option, both separated by one
space; no other declaration options occur. The Specification sample has
26 settings with string arguments, three format declarations, and 47
declaration or alphabet options, all using one separating space. The
corpus supplies no example of a whitespace change that must keep `gecode`
separate from a field dot.

## Decisions
## Decisions

Beyond the fixed points above, every layout rule in this guide belongs to
one of these decisions. R1–R14 were made on 2026-11-01 for Iris 0.1, and
their evidence names 0.1 forms. “No example” means the survey supplies no
preference, rather than evidence of agreement. R15–R19 were made on
2026-12-18, when the formatter moved to Iris 1.0. No corpus written by
hand predates them, so their reasons rest on consistency with R1–R14.

| Rule | Decision | Rejected alternative | Reason and evidence |
|---|---|---|---|
| R1: source whitespace and file ending | Spaces, LF outside protected text, trim trailing whitespace, one final LF for nonempty files; empty files stay empty. | Preserve original whitespace bytes and file endings. | All six Gecode specs end in LF; the Specification has 191 with and 162 without. A predictable file ending is useful, but the latter intentionally test optional LF. Preserve literal bytes inside strings and comments. |
| R2: comment spacing and attachment | One space before trailing `#`; preserve its token attachment and line, and indent standalone comments at their position. Never reflow comment text. | Retain original spacing before `#`, or move long trailing comments above statements. | Gecode has two padded comments (20 and three spaces); the Specification has one with one space. One space follows the settled no-alignment rule. There are zero standalone or between-arm comments to settle their indentation. |
| R3: blank-line edges | Keep interior single blank lines, including inside constructs, trim blank lines at file edges and directly inside braces, and insert none. | Preserve edge blank lines or insert blank lines between statement groups. | Gecode has 13 single blank-line runs and no longer runs; the Specification has none. Keeping grouping changes the common style least. Edge trimming has no positive example in this sample. |
| R4: operators | One space around assignment and every binary operator, including `^`; no space after unary `-` or `!`. | Compact operators, or special compact spacing for multiplication and powers. | Gecode has 3 spaced assignments and 44 spaced non-minus binary operators, with one wrapped operator; the Specification has 219 compact assignments and 137 compact non-minus binary operators. All 17 unary `!` occurrences are attached. Prefer the application specs' readable expressions over compressed syntax examples. Gecode has no power operator. |
| R5: expression and dimension punctuation | Tight brackets, dots, parentheses, and call openers; one space after commas. Keep a separating space on both sides of a field dot when gluing would change tokens. | Space inside delimiters, compact commas, or break postfix chains freely. | Gecode has 7 tight bracket openers, 5 tight field dots, and 20 tight calls, with no competing style. The Specification has 228, 25, and 102 respectively. Its 51 commas are compact; comma spacing is a deliberate readability departure. The token-boundary exception is required for meaning, with zero surveyed examples. |
| R6: colons | No space before `:`, one after, for declarations and comprehensions. | Compact colons or spaces on both sides. | Gecode uses this for all 18 source colons; the Specification has 100 spaced-after and 359 compact. Keeping Gecode's style changes common reader specs least. Capture colons remain inside unchanged strings. |
| R7: ranges | Attach `..` and `..<` to present bounds; when wrapping, break after the range operator. | Spaces around the range operator, or a break before it. | All 9 Gecode and 26 Specification source range operators attach to their bounds. Neither sample has a wrapped range; breaking after the operator follows Gecode's one binary-expression continuation. |
| R8: keyword arguments and options | One separating space; keep arguments and options on the statement's line and in source order. | Put every option or message on its own line even when short. | All 6 Gecode input settings, 6 format declarations, and its 2 declaration options use one separating space. The Specification has 26 settings with string arguments, 3 format declarations, and 47 declaration or alphabet options with the same spacing. No option or message is wrapped separately. Preserving order is required for meaning. The 1.0 Specification permits no line break before an option. |
| R9: braces and conditional joins | Opening brace after the header; expand nonempty blocks; compact empty `{}`; join `} else` and `} else if` unless comments or blank lines intervene. Keep an else-declaration on that line. | Keep short bodies inline, expand empty bodies, or put braces and `else` on separate lines. | Gecode has 15 multiline and 8 inline bodies. Expanding the latter makes the settled one-statement-per-line rule uniform. All 15 multiline openings follow the header; its sole `else` and all 10 in the Specification share a closing-brace line. The Specification has 24 compact empty bodies; Gecode has none. |
| R10: sections arms | One arm per line, modifiers on its pattern line, expanded body indented another two spaces. Preserve bodyless arms. In 1.0, an arm keeps its modifier, name, labels and reader on one line; only an `after` arm, which the Specification lets break before its reader, breaks there. | Inline short arms or put modifiers on separate lines. | All 9 Gecode bodyless arms occupy their own line; both multiline and inline arm bodies occur. The two inline nonogram arm bodies expand under R9. There are no comments between arms in the sample. |
| R11: width measurement and overflow | Count Unicode scalar values; permit overflow for protected tokens, comments, and groups with no useful permitted break. | Count UTF-8 bytes or terminal display cells; treat the width as a hard limit. | Gecode already has 3 lines over 100; the Specification has 10. Neither has a Unicode-width layout example. Scalar counting is predictable without a terminal or font; a hard limit would require rewriting some string or comment contents. A line that has no permitted break exceeds the width too. |
| R12: continuation indentation and expressions | Two additional spaces per continuation level; break after every operator at the loosest available precedence before recursing. Keep fitting constructs flat. | Align continuations under an operand, use four extra spaces, or put operators at line starts. | Gecode's only wrapped expression uses a trailing `||` and six additional spaces. Two additional spaces follows the settled brace indentation without column alignment. There is only one wrapped expression in the Specification too. The exact recursive policy has no existing example. |
| R13: messages, options, and string lists | Move a check message to its own line before breaking its expression. Options and the strings of `comment` do not move, and the brace follows the last header token. | Move option groups and string items to their own lines, break expressions first, or move the opening brace to its own line. | Neither corpus supplies a wrapped message, option list, or string list. Moving the message keeps checks readable while retaining Gecode's compact common case. Until 2026-12-29 option groups and string items moved too; the 1.0 Specification permits no line break before them. |
| R14: calls, comprehensions, and delimiters | Broken calls have one argument per line and a separate closer. Break comprehensions after `:` first. Break inside parentheses and brackets only as needed, retaining unary and simple postfix groups. Move an expression with no internal break after its introducer if that makes it fit and the introducer is the `:` or `=` of a declaration. | Pack arguments on continuation lines or align them under the opener. | All 20 Gecode calls and 102 Specification calls attach the opener; neither corpus supplies a wrapped argument list or an expression moved after its introducer. This supplies a consistent fallback at narrow widths without introducing alignment or changing tokens. The 1.0 Specification permits no line break after a keyword. |
| R15: statement commas | Keep each comma after the statement, field or arm it ends, with no space before it, and start the next on its own line. | Remove commas, or keep comma-separated statements on one line. | The formatter changes only whitespace, so a comma stays. One statement per line is a fixed point, and R9 already expands the short records that the draft Specification writes on one line. |
| R16: conditional readers, layouts tables and choices | Keep `then reader` and `else reader` on the statement's line, like options. Join `} else {` as in R9. Put each layouts entry and each choice branch on its own line, like a body. | Give `then` and `else` each a continuation line, or keep a layouts table or a choice inline. | The 1.0 Specification permits no line break before `then` or `else`. Joining `} else` follows the 0.1 `if` statement. A layouts table maps words to orders like a small body, and the TSPLIB tables have up to nine entries. A choice's branches are ordered like statements, and each has a block of its own. |
| R17: labels | One space around `\|`. When labels overflow, keep the first in place and put each other label on its own continuation line, ending the line before it with `\|`. | Put `\|` at the start of a line, or pack several labels per line. | R12 keeps operators at line ends, and the 1.0 Specification permits a line break after `\|` but none before the first label. TSPLIB's metric vocabulary has five labels. |
| R18: comprehension filters | One space around `where`. When the head still overflows after breaking after `(`, break before `where` and indent the filter two more spaces. | Break inside the filter's condition first. | The filter belongs to the binding's line, so it continues that line rather than starting a new item; R14 breaks a comprehension's head before its parts. |
| R19: repetition counts | Keep `[count]` attached and tight. When it overflows, break after `[` and before `]`, like parenthesized expressions, then break the count inside. A nested reader's expressions do not move after their keyword. | Break the count's operators first, leaving `]` on the last operand's line, or move a matrix's element range to its own line. | A repetition count is the only bracketed expression a 1.0 reader prefix has; R14 already breaks delimiters this way. Moving a nested range would separate it from the reader it bounds. |

## Checking the examples

Every before and after reader spec above passes `iris check`. The
`guide_examples` test in `gecode-iris-syntax` formats each before version
at its stated width, 40 under a heading that says so and 100 otherwise,
compares the result with the after version, and checks that the after
version is already formatted. The formatter itself is checked by the
`repository_formatting` test, which reports same-tree and idempotence
counts at several widths for every reader spec in the repository, and by
the `format_conformance` test in `iris-driver`, which checks that every
conformance case the Rust reader passes reads the same data, or fails
with the same error, after its spec is formatted at each width.
