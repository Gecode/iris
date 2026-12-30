# Errors and stops

This registry defines draft spellings. Message wording is informative; code,
class, paths and spans are machine contracts. A source error prevents execution.
A caller error prevents the requested operation. Only a false check can reject
one instance while scanning continues. All other language errors abort.
[Operations](operations.md#failures-and-locations) defines evaluation order and
witness selection. A code describes a failed invariant, not an implementation
exception. The first failing executed operation wins. Preparation validates
source encoding before syntax, then resolves declarations and checks types in
source order before admitting arguments or opening input.

A library declaration that is malformed, or that declares an invalid constant,
fails on its own, before any reader spec uses it. A preparation then reports the
encoding and syntax errors of the reader spec first, next the name of a library
in supplied order, and then every other error of the reader spec in source
order. So a library whose name is taken comes before a repeated setting, an
unrepresentable number and a malformed pattern.

Encoding, characters, strings and syntax are each validated over the whole
source before the next. After the encoding, one scan from the start of the
source checks its characters and strings, and the first invalid character or
string that it meets is the error, even after a syntax error in the source.
A string that is not closed on its line is found at the end of that line, so
its error comes before a forbidden character on a later line. Within a string
the first forbidden character, control character or invalid escape wins.

After syntax, statements are validated in source order, also those of a block,
and the first statement with an error gives the error. This includes a use of an
earlier section arm that can be absent or occur more than once: the statement
with the use has the error, also inside a type definition that nothing uses. A
use of a named reader can put an error into its definition, for example a
nested line. That error belongs to the statement with the use, so it comes
after every error of the statements before that one, although its span is
earlier. Within a statement a malformed pattern or an unrepresentable number
comes after another error whose span starts before it. The number after
`decimal places` is not such a number: it is part of the reader, so one that is
not 0 through 18 is found with the reader, however large it is, and before the
types of the branches of a conditional are compared. The key path of
`instances` is validated after the body.

## Structured errors

A canonical error is an object with exactly these members, all required:

| Member | Value |
|---|---|
| `iris` | `"1.0"` |
| `code` | A registered code below |
| `class` | Its registered class |
| `message` | For `E-CHECK-FAILED`, the message of the check. For another error a string whose wording does not participate in conformance comparison |
| `spec_span` | A source span or null |
| `input_span` | An input span or null |
| `path` | An array of field names and nonnegative signed 64-bit indices, or null |
| `instance` | A zero-based signed 64-bit instance index, or null outside an instance |
| `context` | An ordered array of witness objects, each with required `path` and `input_span` |

A span is exactly `{"origin":s,"start":a,"end":b,"line":l,"column":c}`.
The origin s is a string or null. a and b are nonnegative signed 64-bit byte
offsets with a ≤ b; l and c are positive signed 64-bit coordinates. All
refer to the original bytes, before BOM removal, CRLF handling or skipping.
Use a zero-width span for a missing token at line end or logical EOF.
A missing optional value has no input token; its span is null. A reader-spec
span can instead point to the demanding expression. Library source spans use
the library origin. Context witnesses use the same path and span rules.
An empty path selects the root; null means that no result path applies.

Compare every member except span origin strings and the messages of errors
other than `E-CHECK-FAILED`. Compare both source and input spans, including
offsets, coordinates, context and instance.
A producer must emit origin even when null. Do not silently drop fields that
a driver cannot report. Human tools can additionally render excerpts.

## Draft registry

The final column gives a reproducing scenario; complete executable forms belong
in the chapter examples and are extracted into the 1.0 suite. Source examples
without input fail during preparation. These scenarios do not invoke a 1.0
implementation. The outer grammar rejects encoding, character, string and syntax
errors. Malformed number spellings are syntax errors. Number representability,
decoded pattern validity, types, placement,
name resolution and library preparation require the additional prose rules.

| Code | Class | Failed invariant | Reproducing scenario |
|---|---|---|---|
| `E-SPEC-UTF8` | source | Reader-spec bytes are not UTF-8. | A reader spec containing byte ff. |
| `E-SOURCE-CHARACTER` | source | A source character is forbidden or unrecognized. | `x: int` followed by NUL. |
| `E-SOURCE-STRING` | source | A source string escape or closing quote is invalid. | `expect "x`. |
| `E-SOURCE-NUMBER` | source | A syntactically valid source numeric literal is unrepresentable, or the last index it implies is. | `x = 9223372036854775808`. |
| `E-SOURCE-SYNTAX` | source | The outer source syntax is invalid. | `x:`. |
| `E-SOURCE-PATTERN` | source | A decoded pattern or its capture syntax, or a decoded comment or stop prefix, is invalid. | `line "{x:int}{y:int}"` has adjacent captures. |
| `E-SOURCE-NAME` | source | A reference is unbound or a declaration uses a reserved or discard name. | `x = missing`. |
| `E-SOURCE-DUPLICATE` | source | Two declarations conflict in one scope, a label spelling is ambiguous, or a comment or stop prefix is repeated or overlaps another. | `x: int, x: int`. |
| `E-SOURCE-TYPE` | source | An expression, reader, path or branch has an incompatible static type or schema. | `x = 1 + 1n`. |
| `E-SOURCE-CONTEXT` | source | A well-formed construct occurs in a forbidden context. | `x: line line int`. |
| `E-SOURCE-LIBRARY` | source | A host library namespace or member is missing, duplicated or reserved. | `x: 0..Gecode.max_int` without a Gecode library. |
| `E-LIBRARY-SYNTAX` | source | A portable declaration is not library followed by literal constant declarations. | Library text `library Gecode` then `let max_int = 1 + 1`. |
| `E-LIBRARY-CONSTANT` | source | A portable constant name conflicts or its literal is unrepresentable. | Library text `library Gecode` then `let max_int = 9223372036854775808`. |
| `E-CALL-VERSION` | caller | The caller requested a language version the package does not implement. | Ask a 1.x package to read as 0.1. |
| `E-CALL-PARAMETER` | caller | An argument is unknown, duplicated, missing, wrongly typed or outside its declared reader domain. | `param n: 1..` with no argument. |
| `E-CALL-SELECTOR` | caller | The selector has the wrong type or selects a key when no key is declared. | `x: int` with a key selector. |
| `E-CALL-SELECTION` | caller | The file has no unique requested instance, including absent, missing and ambiguous selections. | `instances { x: line int }` on `1\n2\n` without a selector. |
| `E-INPUT-UTF8` | input | The input line or stopped tail contains invalid UTF-8. | `x: word` on byte ff. |
| `E-INPUT-MISSING` | input | A required token or physical line is absent. | `x: int` on empty input. |
| `E-INPUT-TOKEN` | input | A complete input token is not a spelling accepted by its scalar conversion. | `x: int` on `bad`. |
| `E-INPUT-OVERFLOW` | input | A valid numeric spelling cannot be represented, or an exact decimal would need rounding. | `x: decimal places 1` on `36.65`. |
| `E-INPUT-BOUNDS` | input | A converted input value is outside the declared domain. | `x: 1..3` on `4`. |
| `E-INPUT-SYMBOL` | input | A token or Unicode scalar is outside its vocabulary. | `x: line chars "ab"` on `c`. |
| `E-INPUT-LITERAL` | input | A required literal token or whole-line pattern does not match an available item. | `expect "p"` on `q`. |
| `E-INPUT-LINE-EXTRA` | input | Content remains when a bounded line or partly consumed line must end. | `x: line int` on `1 2`. |
| `E-INPUT-SENTINEL` | input | End of the bounded input arrives before a required scalar sentinel. | `xs: [until 0] int` on `1`. |
| `E-TRAILING-INPUT` | input | Disallowed input remains after the reader spec finishes. | `x: int` on `1 2`. |
| `E-STRUCTURE-TERMINATOR` | structure | A required section or blank delimiter is missing. | `xs: [until blank] line raw` on `A\n`. |
| `E-STRUCTURE-UNKNOWN` | structure | An available section header or choice item matches no arm and has no fallback. | `x: choice { "a" => a {} }` on `b`. |
| `E-STRUCTURE-MISSING` | structure | A required sections arm has not occurred when sections close. | `sections until "END" { x: "X" int }` on `END`. |
| `E-STRUCTURE-REPEATED` | structure | A single sections arm occurs twice or after its default has settled. | `sections until "END" { x: "X" int }` on `X 1\nX 2\nEND`. |
| `E-STRUCTURE-ORDER` | structure | A dependent section header precedes its unsettled prerequisite. | The Points header before Count in the sections example. |
| `E-STRUCTURE-KEY` | structure | A dense or sparse input key is duplicate or outside its legal range. | `xs: keyed 1 by id from 1 line { id: int, x: int }` on `2 bad`. |
| `E-NO-PROGRESS` | structure | An instance or open repetition completes an iteration without advancing input. | `on: 0..1, xs: [] [on] int` on `0 7`. |
| `E-EVAL-COUNT` | evaluation | A run-time count, matrix dimension or logical length is negative or exceeds signed 64-bit. | `n: int, xs: [n] int` on `-1`. |
| `E-EVAL-INDEX` | evaluation | An int subscript is outside the selected array. | `xs: [0] int, x = xs[0]` on empty input. |
| `E-EVAL-ABSENT` | evaluation | An evaluated operation demands an absent optional value. | An optional X sections arm followed by `x = x_value + 1` when X is absent. |
| `E-EVAL-DIVISION` | evaluation | An evaluated int or float division, or int remainder, has a zero divisor. | `x = 1 / 0`. |
| `E-EVAL-OVERFLOW` | evaluation | Checked int arithmetic, adjustment or float-to-int conversion is unrepresentable. | `x = iris.max_int + 1`. |
| `E-EVAL-NONFINITE` | evaluation | Float arithmetic rounds to a nonfinite result. | `x = 1e308 * 2.0`. |
| `E-EVAL-EMPTY` | evaluation | An evaluated min or max has no elements. | `xs: [0] int, lo = min(xs)` on empty input. |
| `E-EVAL-LAYOUT` | evaluation | A selected packed matrix layout requires a square matrix but dimensions differ. | A lower layout with `matrix[1,2] int`. |
| `E-CHECK-FAILED` | check | A well-typed check condition evaluates to false. | `x: int, check x > 0 "positive"` on `0`. |
| `E-EXPORT-SCHEMA` | export | A result schema is outside the dzn subset. | An array of choices containing array payloads, even when empty. |
| `E-EXPORT-NAME` | export | An exported or generated MiniZinc name is reserved, invalid or collides. | A simple choice with a payload field named tag. |
| `E-EXPORT-VALUE` | export | An exported string holds NUL, which a MiniZinc string cannot. | `x: word` on `a`, NUL and `b`. |

## Mapping from 0.1

[ADR 0020](../../docs/adr/0020-conformance-cases-and-error-codes-across-versions.md)
permits reuse only with unchanged meaning. Retain E-SPEC-UTF8,
E-CHECK-FAILED, E-NO-PROGRESS and E-TRAILING-INPUT for the same failed
invariants. Changed syntax, phase, domain or failure grouping uses a new
spelling. Every other 0.1 spelling is retired in 1.0, including codes whose
old feature has no counterpart. A replacement in this table is guidance for
the closest 1.0 operation; it is not an alias or translation rule. In
particular E-EXPECTED-VALUE splits into missing, malformed, overflow and bound
errors. Type errors that used to occur while reading now fail preparation.
Resource stops are not language errors.

| 0.1 code | 1.0 disposition |
|---|---|
| `E-SPEC-STRING` | Retired; E-SOURCE-STRING |
| `E-SPEC-NUMBER` | Retired; E-SOURCE-NUMBER |
| `E-SPEC-CHARACTER` | Retired; E-SOURCE-CHARACTER |
| `E-SPEC-PATTERN` | Retired; E-SOURCE-PATTERN |
| `E-SPEC-SYNTAX` | Retired; E-SOURCE-SYNTAX |
| `E-SPEC-PLACEMENT` | Retired; E-SOURCE-CONTEXT |
| `E-SPEC-NAME` | Retired; E-SOURCE-NAME |
| `E-SPEC-NAME-CONFLICT` | Retired; E-SOURCE-DUPLICATE |
| `E-SPEC-UNKNOWN-TYPE` | Retired; E-SOURCE-NAME |
| `E-SPEC-TYPE` | Retired; E-SOURCE-TYPE |
| `E-SPEC-NESTING` | Retired; Resource stop; no language replacement |
| `E-SPEC-FUNCTION` | Retired; E-SOURCE-TYPE |
| `E-SPEC-CONSTANT` | Retired; E-SOURCE-LIBRARY |
| `E-SPEC-RECORD-SCOPE` | Retired; E-SOURCE-NAME |
| `E-SPEC-FIELD` | Retired; E-SOURCE-TYPE |
| `E-SPEC-RECORD-VALUE` | Retired; E-SOURCE-TYPE |
| `E-SPEC-CHECK-SCOPE` | Retired; Implicit lifting removed |
| `E-BUDGET` | Retired; Resource stop; no language replacement |
| `E-CHECK-FAILED` | Retained, unchanged meaning |
| `E-CHECK-RECORDS` | Retired; Implicit alignment removed |
| `E-COMPARISON-TYPE` | Retired; E-SOURCE-TYPE |
| `E-COUNT` | Retired; E-EVAL-COUNT or E-SOURCE-TYPE |
| `E-DIVISION-ZERO` | Retired; E-EVAL-DIVISION |
| `E-EXPECTED-TOKEN` | Retired; E-INPUT-MISSING or E-INPUT-LITERAL |
| `E-EXPECTED-VALUE` | Retired; E-INPUT-MISSING, E-INPUT-TOKEN, E-INPUT-OVERFLOW or E-INPUT-BOUNDS |
| `E-EXPONENT` | Retired; Exponent operator removed |
| `E-FIELD-UNDEFINED` | Retired; E-EVAL-ABSENT |
| `E-FIND-MATCH` | Retired; find removed |
| `E-FUNCTION-EMPTY` | Retired; E-EVAL-EMPTY |
| `E-FUNCTION-TYPE` | Retired; E-SOURCE-TYPE |
| `E-INDEX-CONTEXT` | Retired; index statement removed |
| `E-INDEX-MISMATCH` | Retired; E-STRUCTURE-KEY |
| `E-INDEX-RANGE` | Retired; E-EVAL-INDEX |
| `E-INDEX-SCALAR` | Retired; E-SOURCE-TYPE |
| `E-INDEX-TYPE` | Retired; E-SOURCE-TYPE |
| `E-INSTANCE-EMPTY` | Retired; E-CALL-SELECTION |
| `E-INSTANCE-NOT-FOUND` | Retired; E-CALL-SELECTION |
| `E-INSTANCE-NUMBER` | Retired; E-CALL-SELECTOR |
| `E-INSTANCE-SELECTION` | Retired; E-CALL-SELECTION |
| `E-INTEGER-OVERFLOW` | Retired; E-EVAL-OVERFLOW |
| `E-INTEGER-TYPE` | Retired; E-SOURCE-TYPE |
| `E-LAYOUT` | Retired; E-SOURCE-TYPE or E-EVAL-LAYOUT |
| `E-LINE-MATCH` | Retired; E-INPUT-LITERAL, E-INPUT-MISSING or E-STRUCTURE-MISSING |
| `E-LIST-TERMINATOR` | Retired; E-SOURCE-TYPE |
| `E-NAME-UNDEFINED` | Retired; E-SOURCE-NAME |
| `E-NO-PROGRESS` | Retained, unchanged meaning |
| `E-OFFSET-TYPE` | Retired; E-SOURCE-TYPE |
| `E-PARAM-MISSING` | Retired; E-CALL-PARAMETER |
| `E-PARAM-TYPE` | Retired; E-CALL-PARAMETER |
| `E-PARAM-UNKNOWN` | Retired; E-CALL-PARAMETER |
| `E-PATTERN-REFERENCE` | Retired; Current-value pattern reference removed |
| `E-RANGE-BOUNDS` | Retired; E-SOURCE-TYPE |
| `E-REPEAT-DEPTH` | Retired; E-SOURCE-TYPE |
| `E-REPEAT-MISSING` | Retired; Optional schema or E-EVAL-ABSENT |
| `E-REPEAT-TERMINATOR` | Retired; E-INPUT-SENTINEL or E-STRUCTURE-TERMINATOR |
| `E-SECTIONS-REPEATED` | Retired; E-STRUCTURE-REPEATED |
| `E-SECTIONS-UNEXPECTED` | Retired; E-STRUCTURE-UNKNOWN |
| `E-SIZE-LIMIT` | Retired; Resource stop or E-EVAL-COUNT |
| `E-SKIP-EOF` | Retired; Arbitrary line skip removed |
| `E-SYMBOL` | Retired; E-INPUT-SYMBOL or E-INPUT-MISSING |
| `E-TRAILING-INPUT` | Retained, unchanged meaning |
| `E-TYPE-UNDEFINED` | Retired; E-SOURCE-NAME |
| `E-VALUE-TYPE-MIX` | Retired; E-SOURCE-TYPE |
| `E-SPEC-UTF8` | Retained, unchanged meaning |
| `E-UTF8` | Retired; E-INPUT-UTF8 |

## Resource and I/O stops

A resource stop or I/O failure yields no success document and no language error.
A host reports it through a distinct result alternative. A JSON tool writes
`{"iris":"1.0","stop":{"kind":"resource","message":"..."}}` or
uses kind `"io"`. These are the only required stop members; a host can
provide policy-specific details outside the portable conformance protocol.
The conformance suite never treats a resource stop as evidence that input is
invalid. It cannot require all implementations to finish a resource-heavy case.
Length overflow required by the language is E-EVAL-COUNT; a configured or
implementation-specific allocation, nesting or work maximum is a resource stop.

## Executable registry examples

These minimal cases reproduce each registered invariant. Chapter examples
exercise combinations, retained source bytes and file-wide precedence.

```iris example
id: error-source-utf8
operation: parse
--- spec hex
ff
--- expected error
{"iris":"1.0","code":"E-SPEC-UTF8","class":"source","message":"","spec_span":{"origin":null,"start":0,"end":1,"line":1,"column":1},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: error-source-character
operation: parse
--- spec hex
78 3a 20 69 6e 74 0a 00 0a
--- expected error
{"iris":"1.0","code":"E-SOURCE-CHARACTER","class":"source","message":"","spec_span":{"origin":null,"start":7,"end":8,"line":2,"column":1},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: error-source-string
operation: parse
--- spec
expect "x
--- expected error
{"iris":"1.0","code":"E-SOURCE-STRING","class":"source","message":"","spec_span":{"origin":null,"start":7,"end":10,"line":1,"column":8},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: error-source-number
operation: parse
--- spec
x = 9223372036854775808
--- expected error
{"iris":"1.0","code":"E-SOURCE-NUMBER","class":"source","message":"","spec_span":{"origin":null,"start":4,"end":23,"line":1,"column":5},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: error-source-syntax
operation: parse
--- spec
x:
--- expected error
{"iris":"1.0","code":"E-SOURCE-SYNTAX","class":"source","message":"","spec_span":{"origin":null,"start":3,"end":3,"line":2,"column":1},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: error-source-pattern
operation: parse
--- spec
line "{x:int}{y:int}"
--- expected error
{"iris":"1.0","code":"E-SOURCE-PATTERN","class":"source","message":"","spec_span":{"origin":null,"start":5,"end":21,"line":1,"column":6},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: error-source-name
operation: parse
--- spec
x = missing
--- expected error
{"iris":"1.0","code":"E-SOURCE-NAME","class":"source","message":"","spec_span":{"origin":null,"start":4,"end":11,"line":1,"column":5},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: error-source-duplicate
operation: parse
--- spec
x: int, x: int
--- expected error
{"iris":"1.0","code":"E-SOURCE-DUPLICATE","class":"source","message":"","spec_span":{"origin":null,"start":8,"end":9,"line":1,"column":9},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: error-source-type
operation: parse
--- spec
x = 1 + 1n
--- expected error
{"iris":"1.0","code":"E-SOURCE-TYPE","class":"source","message":"","spec_span":{"origin":null,"start":6,"end":7,"line":1,"column":7},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: error-source-context
operation: parse
--- spec
x: line line int
--- expected error
{"iris":"1.0","code":"E-SOURCE-CONTEXT","class":"source","message":"","spec_span":{"origin":null,"start":8,"end":12,"line":1,"column":9},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: error-source-library
operation: parse
--- spec
x: 0..Gecode.max_int
--- expected error
{"iris":"1.0","code":"E-SOURCE-LIBRARY","class":"source","message":"","spec_span":{"origin":null,"start":6,"end":12,"line":1,"column":7},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: error-library-syntax
operation: parse
--- spec
x: int
--- options
{"libraries": ["library Gecode\nlet max_int = 1 + 1\n"]}
--- expected error
{"iris":"1.0","code":"E-LIBRARY-SYNTAX","class":"source","message":"","spec_span":{"origin":null,"start":31,"end":32,"line":2,"column":17},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: error-library-constant
operation: parse
--- spec
x: int
--- options
{"libraries": ["library Gecode\nlet max_int = 9223372036854775808\n"]}
--- expected error
{"iris":"1.0","code":"E-LIBRARY-CONSTANT","class":"source","message":"","spec_span":{"origin":null,"start":29,"end":48,"line":2,"column":15},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: error-call-version
operation: read
--- spec
x: int
--- input
1
--- options
{"requested_version": "0.1"}
--- expected error
{"iris":"1.0","code":"E-CALL-VERSION","class":"caller","message":"","spec_span":null,"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: error-call-parameter
operation: read
--- spec
param n: 1..
xs: [n] int
--- input hex

--- expected error
{"iris":"1.0","code":"E-CALL-PARAMETER","class":"caller","message":"","spec_span":{"origin":null,"start":6,"end":7,"line":1,"column":7},"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: error-call-selector
operation: read
--- spec
x: int
--- input
1
--- options
{"selector": {"key_string": "A"}}
--- expected error
{"iris":"1.0","code":"E-CALL-SELECTOR","class":"caller","message":"","spec_span":null,"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: error-call-selection
operation: read
--- spec
instances { x: line int }
--- input
1
2
--- expected error
{"iris":"1.0","code":"E-CALL-SELECTION","class":"caller","message":"","spec_span":null,"input_span":null,"path":null,"instance":null,"context":[]}
```

```iris example
id: error-input-utf8
operation: read
--- spec
x: word
--- input hex
ff
--- expected error
{"iris":"1.0","code":"E-INPUT-UTF8","class":"input","message":"","spec_span":null,"input_span":{"origin":null,"start":0,"end":1,"line":1,"column":1},"path":null,"instance":null,"context":[]}
```

```iris example
id: error-input-missing
operation: read
--- spec
x: int
--- input hex

--- expected error
{"iris":"1.0","code":"E-INPUT-MISSING","class":"input","message":"","spec_span":{"origin":null,"start":3,"end":6,"line":1,"column":4},"input_span":{"origin":null,"start":0,"end":0,"line":1,"column":1},"path":["x"],"instance":null,"context":[]}
```

```iris example
id: error-input-token
operation: read
--- spec
x: int
--- input
bad
--- expected error
{"iris":"1.0","code":"E-INPUT-TOKEN","class":"input","message":"","spec_span":{"origin":null,"start":3,"end":6,"line":1,"column":4},"input_span":{"origin":null,"start":0,"end":3,"line":1,"column":1},"path":["x"],"instance":null,"context":[]}
```

```iris example
id: error-input-overflow
operation: read
--- spec
x: decimal places 1
--- input
36.65
--- expected error
{"iris":"1.0","code":"E-INPUT-OVERFLOW","class":"input","message":"","spec_span":{"origin":null,"start":3,"end":19,"line":1,"column":4},"input_span":{"origin":null,"start":0,"end":5,"line":1,"column":1},"path":["x"],"instance":null,"context":[]}
```

```iris example
id: error-input-bounds
operation: read
--- spec
x: 1..3
--- input
4
--- expected error
{"iris":"1.0","code":"E-INPUT-BOUNDS","class":"input","message":"","spec_span":{"origin":null,"start":3,"end":7,"line":1,"column":4},"input_span":{"origin":null,"start":0,"end":1,"line":1,"column":1},"path":["x"],"instance":null,"context":[]}
```

```iris example
id: error-input-symbol
operation: read
--- spec
x: line chars "ab"
--- input
c
--- expected error
{"iris":"1.0","code":"E-INPUT-SYMBOL","class":"input","message":"","spec_span":{"origin":null,"start":8,"end":18,"line":1,"column":9},"input_span":{"origin":null,"start":0,"end":1,"line":1,"column":1},"path":["x",0],"instance":null,"context":[]}
```

```iris example
id: error-input-literal
operation: read
--- spec
expect "p"
--- input
q
--- expected error
{"iris":"1.0","code":"E-INPUT-LITERAL","class":"input","message":"","spec_span":{"origin":null,"start":7,"end":10,"line":1,"column":8},"input_span":{"origin":null,"start":0,"end":1,"line":1,"column":1},"path":[],"instance":null,"context":[]}
```

```iris example
id: error-input-extra
operation: read
--- spec
x: line int
--- input
1 2
--- expected error
{"iris":"1.0","code":"E-INPUT-LINE-EXTRA","class":"input","message":"","spec_span":{"origin":null,"start":3,"end":7,"line":1,"column":4},"input_span":{"origin":null,"start":2,"end":3,"line":1,"column":3},"path":["x"],"instance":null,"context":[]}
```

```iris example
id: error-input-sentinel
operation: read
--- spec
xs: [until 0] int
--- input
1
--- expected error
{"iris":"1.0","code":"E-INPUT-SENTINEL","class":"input","message":"","spec_span":{"origin":null,"start":5,"end":10,"line":1,"column":6},"input_span":{"origin":null,"start":2,"end":2,"line":2,"column":1},"path":["xs"],"instance":null,"context":[]}
```

```iris example
id: error-trailing-input
operation: read
--- spec
x: int
--- input
1 2
--- expected error
{"iris":"1.0","code":"E-TRAILING-INPUT","class":"input","message":"","spec_span":null,"input_span":{"origin":null,"start":2,"end":3,"line":1,"column":3},"path":[],"instance":null,"context":[]}
```

```iris example
id: error-structure-terminator
operation: read
--- spec
xs: [until blank] line raw
--- input
A
--- expected error
{"iris":"1.0","code":"E-STRUCTURE-TERMINATOR","class":"structure","message":"","spec_span":{"origin":null,"start":5,"end":10,"line":1,"column":6},"input_span":{"origin":null,"start":2,"end":2,"line":2,"column":1},"path":["xs"],"instance":null,"context":[]}
```

```iris example
id: error-structure-unknown
operation: read
--- spec
x: choice { "a" => a {} }
--- input
b
--- expected error
{"iris":"1.0","code":"E-STRUCTURE-UNKNOWN","class":"structure","message":"","spec_span":{"origin":null,"start":3,"end":9,"line":1,"column":4},"input_span":{"origin":null,"start":0,"end":1,"line":1,"column":1},"path":["x"],"instance":null,"context":[]}
```

```iris example
id: error-structure-missing
operation: read
--- spec
sections until "END" { x: "X" int }
--- input
END
--- expected error
{"iris":"1.0","code":"E-STRUCTURE-MISSING","class":"structure","message":"","spec_span":{"origin":null,"start":26,"end":29,"line":1,"column":27},"input_span":{"origin":null,"start":0,"end":3,"line":1,"column":1},"path":["x"],"instance":null,"context":[]}
```

```iris example
id: error-structure-repeated
operation: read
--- spec
sections until "END" { x: "X" int }
--- input
X 1
X 2
END
--- expected error
{"iris":"1.0","code":"E-STRUCTURE-REPEATED","class":"structure","message":"","spec_span":{"origin":null,"start":26,"end":29,"line":1,"column":27},"input_span":{"origin":null,"start":4,"end":5,"line":2,"column":1},"path":["x"],"instance":null,"context":[]}
```

```iris example
id: error-structure-order
operation: read
--- spec
sections until "END" {
  n: "Count:" int
  points: after "Points" [n] line int
}
--- input
Points
Count: 0
END
--- expected error
{"iris":"1.0","code":"E-STRUCTURE-ORDER","class":"structure","message":"","spec_span":{"origin":null,"start":57,"end":65,"line":3,"column":17},"input_span":{"origin":null,"start":0,"end":6,"line":1,"column":1},"path":["points"],"instance":null,"context":[]}
```

```iris example
id: error-structure-key
operation: read
--- spec
xs: keyed 1 by id from 1 line { id: int, x: int }
--- input
2 bad
--- expected error
{"iris":"1.0","code":"E-STRUCTURE-KEY","class":"structure","message":"","spec_span":{"origin":null,"start":4,"end":9,"line":1,"column":5},"input_span":{"origin":null,"start":0,"end":1,"line":1,"column":1},"path":["xs"],"instance":null,"context":[]}
```

```iris example
id: error-no-progress
operation: read
--- spec
on: 0..1, xs: [] [on] int
--- input
0 7
--- expected error
{"iris":"1.0","code":"E-NO-PROGRESS","class":"structure","message":"","spec_span":{"origin":null,"start":14,"end":16,"line":1,"column":15},"input_span":{"origin":null,"start":2,"end":2,"line":1,"column":3},"path":["xs",0],"instance":null,"context":[]}
```

```iris example
id: error-eval-count
operation: read
--- spec
n: int, xs: [n] int
--- input
-1
--- expected error
{"iris":"1.0","code":"E-EVAL-COUNT","class":"evaluation","message":"","spec_span":{"origin":null,"start":13,"end":14,"line":1,"column":14},"input_span":null,"path":["xs"],"instance":null,"context":[]}
```

```iris example
id: error-eval-index
operation: read
--- spec
xs: [0] int, x = xs[0]
--- input hex

--- expected error
{"iris":"1.0","code":"E-EVAL-INDEX","class":"evaluation","message":"","spec_span":{"origin":null,"start":19,"end":22,"line":1,"column":20},"input_span":null,"path":["x"],"instance":null,"context":[]}
```

```iris example
id: error-eval-absent
operation: read
--- spec
sections until "END" { optional value: "X" int }
x = value + 1
--- input
END
--- expected error
{"iris":"1.0","code":"E-EVAL-ABSENT","class":"evaluation","message":"","spec_span":{"origin":null,"start":53,"end":58,"line":2,"column":5},"input_span":null,"path":["value"],"instance":null,"context":[]}
```

```iris example
id: error-eval-division
operation: read
--- spec
x = 1 / 0
--- input hex

--- expected error
{"iris":"1.0","code":"E-EVAL-DIVISION","class":"evaluation","message":"","spec_span":{"origin":null,"start":6,"end":7,"line":1,"column":7},"input_span":null,"path":["x"],"instance":null,"context":[]}
```

```iris example
id: error-eval-overflow
operation: read
--- spec
x = iris.max_int + 1
--- input hex

--- expected error
{"iris":"1.0","code":"E-EVAL-OVERFLOW","class":"evaluation","message":"","spec_span":{"origin":null,"start":17,"end":18,"line":1,"column":18},"input_span":null,"path":["x"],"instance":null,"context":[]}
```

```iris example
id: error-eval-nonfinite
operation: read
--- spec
x = 1e308 * 2.0
--- input hex

--- expected error
{"iris":"1.0","code":"E-EVAL-NONFINITE","class":"evaluation","message":"","spec_span":{"origin":null,"start":10,"end":11,"line":1,"column":11},"input_span":null,"path":["x"],"instance":null,"context":[]}
```

```iris example
id: error-eval-empty
operation: read
--- spec
xs: [0] int, lo = min(xs)
--- input hex

--- expected error
{"iris":"1.0","code":"E-EVAL-EMPTY","class":"evaluation","message":"","spec_span":{"origin":null,"start":18,"end":21,"line":1,"column":19},"input_span":null,"path":["lo"],"instance":null,"context":[]}
```

```iris example
id: error-eval-layout
operation: read
--- spec
type Order = layouts { "L" => lower by rows }
order: Order
x: matrix[1,2] int layout order
--- input
L
--- expected error
{"iris":"1.0","code":"E-EVAL-LAYOUT","class":"evaluation","message":"","spec_span":{"origin":null,"start":78,"end":84,"line":3,"column":20},"input_span":null,"path":["x"],"instance":null,"context":[]}
```

```iris example
id: error-check-failed
operation: read
--- spec
x: int, check x > 0 "positive"
--- input
0
--- expected error
{"iris":"1.0","code":"E-CHECK-FAILED","class":"check","message":"","spec_span":{"origin":null,"start":8,"end":13,"line":1,"column":9},"input_span":{"origin":null,"start":0,"end":1,"line":1,"column":1},"path":["x"],"instance":null,"context":[]}
```

```iris example
id: error-export-schema
operation: dzn
--- spec
items: [0] choice { "a" => a { xs: [0] int } }
--- input hex

--- expected error
{"iris":"1.0","code":"E-EXPORT-SCHEMA","class":"export","message":"","spec_span":null,"input_span":null,"path":["items"],"instance":null,"context":[]}
```

```iris example
id: error-export-name
operation: dzn
--- spec
items: [0] choice { "a" => a { tag: int } }
--- input hex

--- expected error
{"iris":"1.0","code":"E-EXPORT-NAME","class":"export","message":"","spec_span":null,"input_span":null,"path":["items","tag"],"instance":null,"context":[]}
```

```iris example
id: error-export-value
operation: dzn
--- spec
x: word
--- input hex
61 00 62 0a
--- expected error
{"iris":"1.0","code":"E-EXPORT-VALUE","class":"export","message":"","spec_span":null,"input_span":null,"path":["x"],"instance":null,"context":[]}
```
