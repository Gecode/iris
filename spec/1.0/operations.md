# Checking, reading and listing

## Prepare once

A package reports its language version. A request for another version
is a usage error, following [ADR 0019](../../docs/adr/0019-reading-0-1-after-1-0.md).
Parse the reader spec, resolve all names and validate its types, line
contexts, labels and dependencies. Derive a schema before opening input.
A tool may continue after a source error for editing purposes. A broken
reader spec can never be executed.

```iris example
id: library-limit
operation: read
--- spec
param limit: 1.. = Gecode.max_int
n: 1..limit
values: [n] int
--- input
2 5 7
--- options
{"libraries": ["library Gecode\nlet max_int = 2\n"]}
--- expected data
{"iris":"1.0","schema":{"record":[["n","int"],["values",{"array":"int"}]]},"data":{"n":2,"values":[5,7]}}
```

A **library** is a named immutable table of scalar constants registered
by the host when preparing a reader spec. Resolve qualified names like
`Gecode.max_int` directly. Look up the leading name in lexical scope.
If a local record shadows a library, a missing member on that record
is an error. Never retry resolution on the library.

Tools and hosts can exchange declarations in this form.

```text
library Gecode
let max_int = 2147483646
let min_int = -2147483646
```

After `library Name`, each `let name = literal` binds one unique constant
in that namespace. Infer the type from a signed numeric, string or boolean
literal using the same rules as in a reader spec. No expressions, imports,
file search, callbacks or execution. The intrinsic `iris` namespace supplies
`min_int`, `max_int`, `min_float` and `max_float`. The float limits are
the most negative and most positive finite binary64 values. Reject duplicate
namespaces, replacement of `iris`, missing libraries and unknown members
before reading. Use identical declarations for tools, generators and
drivers. Neither a library nor a constant can have a name that
[source](reading.md#source) reserves, or the name `_`. The name of a library is
checked when the library is registered. See [ADR 0024](../../docs/adr/0024-host-libraries.md).

The [grammar](grammar.lark) entry `start` recognizes reader specs;
`library_file` recognizes one portable declaration file. Its constants use
`library_literal`, not expressions. Separate declarations with a newline or
comma, as in source. A constant and its literal stay on one line. A final
separator is optional. Grammar recognition does
not establish that a namespace can be registered, a literal is representable,
or a referenced member exists.

A **parameter** is an input to one file operation. Use a
token scalar reader with a fixed result type. A textual argument must
convert as one complete token. Space, tab and LF cannot be part of one. A lone
CR can, as in [input](reading.md#cursor). Typed arguments must have the result
type. To keep these equivalent, exclude adjustments, exact decimal reads and
index mappings on parameters. Reject unknown or duplicate arguments.
In declaration order take a supplied value or evaluate the default once
only when absent, then validate bounds and vocabulary. Defaults can see
earlier parameters and library constants. A missing required argument
fails before input. Parameters never become fields by themselves.

## One file, several instances

Without `instances` the file describes one record. With it, read the
prefix once. Run the body once per instance in a fresh scope inheriting
that prefix. The selected record has the prefix fields followed
by that instance's fields. Reject name collisions. An optional count
requires exactly that many bodies and then exhaustion. Otherwise apply
the eof repetition and progress rules. The optional key path is resolved
in the completed record. It selects a string or int, possibly absent.
Resolve it without relying on checks in the instance, since a rejected
instance must still yield its key. A missing optional field gives no
key. A bad subscript is fatal.
A key never changes which statements execute.

```iris example
id: instance-read
operation: read
--- spec
count: line 0..
instances count key name {
  name: line word
  value: line int
  check value >= 0 at value "negative score"
}
--- input
2
2
7
b
-1
--- options
{"selector": {"key_string": "2"}}
--- expected data
{"iris":"1.0","schema":{"record":[["count","int"],["name","string"],["value","int"]]},"data":{"count":2,"name":"2","value":7}}
```

For `2\n2\n7\nb\n-1\n`, selecting the string key `"2"` returns
`{"count":2,"name":"2","value":7}`. Selecting **index 1** fails the check.
The catalog has two entries, with keys `"2"` and `"b"`, the latter
carrying the rejection. A digit string is never tried as an index.

- **Read** selects by zero-based index or exact typed key. With no
  selector require exactly one instance. Reject an absent match and
  an ambiguous key. Repeated keys remain listable by index. A wrong
  selector type or key selection without a key declaration is a caller
  error. A read of a rejected selection returns its first failed check.
- **Catalog** takes no selector. List every index, present key and
  first failed check, in input order. A zero-count file lists nothing.
- **Read all** returns a plain array in file order. Each element includes
  the same shared prefix fields as an individual read. For zero instances
  return `[]`. If any instance was rejected, report the first rejection
  after validating the file. Return no partial array.

All three operations validate the whole file. Require exhaustion, then
resolve selection, then report any relevant rejection. A truncated
second instance invalidates a read of the first. A catalog need retain
only the entries of completed instances.

Use zero-based indices for selection, catalogs, diagnostics and the CLI.
For a valid file, `read_all(file)[i]` and a read by index i give the
same record. The result owns its data. Implementations can discard
unselected records while scanning. No operation delivers instances
before the file has been validated.

### Checks during a read

A false check outside `instances`, including in a shared prefix, fails
immediately. Inside an instance, save its first false check with its
witness. Skip every later check in that instance, even in nested readers.
Finish all reads, local calculations and computed fields. Resume checking at the next
instance. For example, `check size(xs) > 0 "empty"` can guard a later
`check min(xs) >= 0 "negative"`. It cannot guard `let lo = min(xs)`
inside an instance. See [what a successful check establishes](values.md#what-a-successful-check-establishes).

Only a boolean false rejects an individual instance. Any input,
structure or evaluation error aborts the file, including an evaluation
error in a check. Never resynchronize after an error.

### Resource limits

The CLI and editor enable finite limits by default. Library callers
opt in. Apply configured limits across the whole operation, including
discarded instances. An implementation maximum can still stop a read.
A resource stop yields no result and says nothing about file validity.
See [ADR 0021](../../docs/adr/0021-resource-limits.md).

## Failures and locations

The [draft registry](errors.md) assigns codes and defines structured documents
under
[ADR 0020](../../docs/adr/0020-conformance-cases-and-error-codes-across-versions.md).
Every registered spelling requires an extracted reproducing case.

| Class | Distinguish |
|---|---|
| Source | Invalid encoding, token, pattern or syntax, duplicate or unbound name, unknown library, incompatible type, incompatible variant field, invalid context or competing labels |
| Caller | Wrong version, bad arguments, unavailable, missing or ambiguous selection |
| Input | Bad encoding, absent item, malformed token, unrepresentable value, bound violation, unknown symbol, unexpected literal, short or extra line content, missing sentinel, trailing input |
| Structure | Unknown, missing, repeated or out-of-order section, missing terminator, unknown variant, invalid or repeated key, no progress |
| Evaluation | Negative count, invalid dimension, bad subscript, division by zero, absent required value, overflow, nonfinite result, empty extremum |
| Check | A well-typed condition returned false |
| Export | Unsupported schema, name collision or unrepresentable output value |

Host resource stops and I/O failures remain separate. Input order is
execution order. Within a scalar read, evaluate bounds, locate the item,
convert, test the sentinel if applicable, check range, then adjust.
For extra input report the first extra item. For a missing item use the
zero-width gap at the bounded line end or logical end. On a structural
failure the source span covers the responsible keyword or label. On an
evaluation failure it covers the failing operator or subscript.

Record a class, precise reason, reader-spec span where applicable,
input span where applicable and a path of names and indices. Include
the zero-based instance index separately. Spans are half-open UTF-8 byte offsets
from zero in the original text. Display one-based line and byte column.
Use a window around the offending scalar when displaying a long line.
Excerpt width, wording and terminal cell widths are presentation choices.

For a failed check resolve an explicit `at path` in the check's scope
only on failure. A fault evaluating that path is fatal. The condition is
false there, so its true facts do not count for the type of the path. After
`check x is a`, the path in `at x.w` is a type error if the arms of x give w
different types. Without an `at` path use the following deterministic witness.

1. Descend through the decisive operand of a short-circuit expression.
   Do not descend through other operators, such as `!` or `==`, into
   a compound operand. A direct path operand still locates by rule 2.
   In a failing `all`, keep the first failing element and descend into
   its predicate. A failing `any` has no single witness, so use the
   collection. A failed `distinct` selects the first repeated element.
2. Inside a failing `all`, prefer a direct operand path that depends on
   the current binder, including through a subscript. Otherwise use the
   failing element before an unrelated outer field. Thus a clue row
   whose sum exceeds the puzzle width points to that row. Outside a
   binder prefer a direct operand path, then a uniquely selected input
   value, then the current record. Break ties left to right.
3. Resolve subscripts with the current bindings. A binder carries its
   element's path. Projection and `flatten` preserve the original path.
   After dropping a missing elevation the first remaining value can
   still be `stations[1].elevation`. Keep the selecting field and
   enclosing binder indices as context.
4. Use the original token span for a selected input scalar and the start
   of a selected record or array otherwise. Empty records start at the
   cursor on entry. Keyed placement changes the path, never the span.
   A direct alias or a uniquely selected value such as the first minimum
   keeps its input location. For a computed total with several inputs
   use the defining record. A missing slot has no token to report.

A field that an expression computes is a direct operand path like any other.
With `row: [1] { a: int, len = a + 1 }` and `check len > 5 "short"` in the
row, the path is `row[0].len` and the input span is the start of the row.

For example, the depot check in [CVRPLIB](formats.md#cvrplib) first
selects `depots[0]`, which contains 1. Its comparison reads
`demands[0].amount`. On the [bad file](../../formats/cvrplib/cases/depot-demand/input.txt)
report that field at the 2 in `1 2`, with `depots[0]` as context. The
implementation need retain input locations only for paths a later check
can select.

### Exact diagnostic spans

The rules below select machine spans, including when several descriptions of
one failure would be useful to a person. Tokens exclude surrounding padding.
A compound scalar reader's source span runs from its first token through its
last bound or vocabulary option, excluding a following `subtract` adjustment.
For a named scalar reader use its definition's scalar span. A captured reader
uses the corresponding substring inside the source string, excluding braces
and the capture name. Source offsets always refer to the unescaped reader-spec
bytes. A malformed decoded pattern instead selects the entire quoted string.
An integer literal beyond 64 bits still has type int, so
`x = 1n + 99999999999999999999` is a type error at the operator, which comes
before the literal in the source. A float literal out of range has type float
in the same way, so `xs[1e309]` is a type error at the subscript, whose bracket
comes before the literal.
For the same reason a subscript of a value that is no array is an error before
any error inside the brackets.
A span that selects a whole expression, such as the condition of a check that
is no bool, includes the parentheses around its operands and leaves out those
around itself: `check (x + (1.0))` with a float x selects `x + (1.0)`.
The unexpected token of a syntax error is the first one that no valid source
continues with after the tokens before it. In `a: 0..b: int` it is the second
colon, because b can be the upper bound.

| Failure | Source span | Input span and path |
|---|---|---|
| Encoding | Null for input; invalid byte sequence for source | First invalid sequence; null path because the physical line is validated before dispatch |
| Forbidden source character | That Unicode scalar's bytes | Null |
| Malformed source string | From opening quote through the invalid escape or control character, or to source EOF if unclosed. An escape that `\u{` opens includes the character that ends it, such as the closing quote; `\u` without a brace ends after the `u` | Null |
| Syntax | Unexpected token, or zero-width source EOF for a missing token. A break that cannot stand there is zero-width at the end of its line, after a comment | Null |
| Source number | The complete numeric literal, including its sign | Null |
| Name or library reference | First unresolved or forbidden name component | Null |
| Duplicate declaration | Second declared name or second setting keyword; second label string for overlapping labels; second prefix string for a repeated or overlapping comment or stop prefix | Null |
| Incompatible type | The operator, function name, field name, range reader, count expression, conditional `if`, `subtract` keyword or bracketed subscript that requires the incompatible schemas | Null |
| Sentinel of another type than its element | The element reader; only its prefix for `line`, `[...]` or `matrix[...]`, and the definition's reader for a name | Null |
| Reader where a scalar is required, as in `matrix[1, 1] T` or `param p: T` | The name that denotes the reader | Null |
| Forbidden context | Keyword of the construct that violates its enclosing context, including a named reader's definition | Null |
| Library syntax or constant | Unexpected token or offending literal/name in the supplied declaration | Null |
| Missing or invalid argument | Parameter's declared name, when one applies | Null |
| Version or selector/selection | Null | Null; no result path |
| Scalar conversion, bounds or vocabulary | Scalar reader as defined above | Complete offending token, or individual character for chars; target field/element path |
| Missing item | Scalar reader, `line` for a missing physical line, or `choice` for missing choice lookahead | Zero-width bounded line end or logical EOF, target path |
| Literal mismatch | Quoted pattern or `line of` string | Entire mismatching trimmed line in line mode, token in token mode; current record path |
| Extra bounded content | `line`, `strict` or `wrapped` keyword imposing the boundary | First extra token; bounded result path, including the row index |
| Missing sentinel or delimiter | `until` | Zero-width bounded line end or logical EOF; array path |
| Trailing input | Null | First extra token; root path |
| Unknown section or choice | `sections` or `choice` | Dispatch token (or trimmed line for line-pattern choice); current record or choice path |
| Missing, repeated or out-of-order arm | Responsible label string | Closing terminator for missing arm, otherwise matching header prefix; arm field path |
| Bad key | `keyed` | Key token; containing array path, before placing a row |
| No progress | Empty repeat brackets `[]`, or `instances` | Zero-width iteration-entry cursor; prospective element path |
| Invalid count | Count or dimension expression | Null; array or matrix path |
| Bad index | Complete bracketed subscript | Null; field being computed, or current record in a check |
| Absent demand | Demanding path expression | Null; absent field/element path |
| Arithmetic, conversion or empty aggregate | Operator or function name | Null; computed field or local binding, the array or matrix path in a count or dimension expression, otherwise current record path |
| Packed nonsquare matrix | `layout` | Null; matrix path |
| False check | `check` keyword | Effective source of the selected witness; witness path |
| Export schema, name or value | Null | Null; first unsupported schema, conflicting field or unwritable value path |

`_` adds no element to a path. An error at `a` in `r: { _: { a: int } }` has the
path `r.a`, and one in `r: { _: int }` the path `r`. An element of a discarded
array still adds its index.

A local calculation has no result field, but an evaluation failure names that
local binding in `path`. An error in a check uses its current record unless
an absent demand identifies a more precise path. For a failed section order,
the message identifies both labels; wording remains informative. A repeated
namespace points to the second library's namespace name; a reserved namespace
to that namespace. Library declarations are separate original sources.

### Effective input sources and context

A directly read scalar keeps its token span. A record, array or matrix keeps
a zero-width start, after padding and skipped lines:

- A record starts at the first token that it reads, also inside a nested
  record. A discarded value, a count, a character of `chars` and the text of
  an `expect` or `line of` are tokens that it reads. The literal text of a
  `line` pattern, a section label with its key and a sentinel are not. The
  record of a choice arm starts at the item that selects the arm. The record
  of an instance starts at the first token that the instance reads, not at
  that of the prefix.
- An array or matrix starts at the first of its elements that has input. An
  absent or defaulted element and a cell of an omitted diagonal have none.
- A value without such a token or element keeps its entry cursor.

A scalar alias, projection, index or flattening keeps the selected value's
path and effective input source. An array of selected values starts at the
first one that has input. `min` and `max` keep the first selected extremum's
path and source. A computed value with no unique selected input uses the
zero-width start of its defining record and its own field path, also when it
is computed before the record reads its first token. A scalar comparison
outside a binder prefers a direct path operand to such a derived value.
Literal-only checks select the current record. Missing optional values and
values supplied by a `default` have a path and no input span. The selection
passes over such a value as over a literal. An explicit `at` path overrides
this selection, including its effective source, but not the source span of
the `check` keyword, and can name such a value. A row of a matrix starts at
the first of its cells that has input, and a row without one at the entry
cursor of the matrix. With `f = m[1]`, a failed `check size(f) > 5 "short"`
has the path `m[1]`.

The ordered `context` array contains, first, the paths of enclosing
expression-binder elements, outermost first. Then include the input paths
used to compute dynamic subscripts on the selected witness path, in
left-to-right evaluation order. Follow aliases to their input paths. Omit
literals, absent and defaulted values, the witness itself and repeated paths,
keeping the first occurrence.

A computed subscript contributes each input value that is an operand of its
calculation:

- A path contributes the inputs of its own subscripts and then the value it
  selects.
- Arithmetic, a sign and a rounding function contribute the inputs of their
  operands. In `xs[n - offset[k]]` these are `n`, `k` and `offset[..]`.
- `min` and `max` contribute the element that they select, after the inputs of
  the subscripts in their argument.
- `size` and `sum` contribute the array or string they are applied to, and a
  sum over a binder the array it ranges over, but nothing from its filter and
  body. In place of `flatten(m)` take `m`.
- An iteration index, a parameter and a library constant contribute nothing.

A local value contributes the one input value that it selects, if any, and not
how it was computed or selected. After `let k = n - 9` the witness of a failed
`check xs[k] > 5 "small"` has no context, and after `let k = idx[j]` it has
`idx[..]` without `j`. Name `k = n - 9` as a field to have it in the context.
A local bool is a condition with a name: a check that fails on it alone, or
under `!`, `&&` or `||`, has the witness of that condition with its context.
Compared with `==` or `!=` it is a local value like any other.

Ordinary reader repetition indices already occur in the
witness path and add no context entries. Other operands of a comparison do
not add context. Each context span is that value's effective source. No
additional implementation-specific entries are permitted.

Thus `all(row in order: distinct(row))` selects the repeated matrix cell
and carries its row as context. In the unchanged [Taillard catalog
input](../../formats/taillard/cases/job-shop-catalog/input.txt), index 1,
key 3333, fails at `shop.order[0][1]`, bytes [377,378), with row
`shop.order[0]` at [374,374) as context. Index 2, key 5555, fails at
`shop.lower`, bytes [534,535), with empty context. These remain the paths
after subtracting one from the machine IDs. The CVRPLIB depot example
carries `depots[0]` as the selector context and points at the selected demand.
