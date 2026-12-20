# Porting the 0.1 corpus to 1.0

This record accounts for the cases of the frozen
[0.1 suite](cases/0.1/) in the [1.0 suite](cases/1.0/), as
[ADR 0020 §3](../docs/adr/0020-conformance-cases-and-error-codes-across-versions.md#3-the-10-suite-is-built-from-a-ledger-of-the-01-suite)
requires. The ledger [`cases/1.0/from-0.1.toml`](cases/1.0/from-0.1.toml)
gives each source case one disposition, and
[`scripts/check-ledger.sh`](../scripts/README.md#check-the-ledger) checks it
in both directions. The [accounting contract](README.md#accounting-for-the-01-corpus)
defines the dispositions.

## Sources

The source inventory has 971 cases: the 922 cases of `conformance/cases/0.1`
and the 49 format cases of the saved revision
`e32d9f308c9593116505843ef1f3cb432250cd56`. The format cases were rewritten
with the 1.0 format library. The 419 cases in `spec-examples/` are retired as
one group, since the 1.0 Specification has its own executable examples. The
other 503 cases each have their own entry.

| Area | Cases |
|---|---|
| `smoke` | 15 |
| `input` | 16 |
| `dzn` | 4 |
| `reader-specs` | 33 |
| `structure` | 36 |
| `types` | 66 |
| `params-instances` | 45 |
| `expressions` | 114 |
| `work-budgets` | 13 |
| `pinned` | 161 |

## Conversion survey

`convert-case` converts only a successful read of plain `name: int` lines
(see [the dry run](README.md#conservative-conversion-dry-run)). It was run on
each of the 503 individual sources; it converted none. Its refusals:

| Refusal | Cases |
|---|---|
| conversion cannot derive this expectation; rewrite the case | 214 |
| conversion supports read success without annotations only | 123 |
| conversion needs unique non-keyword names and plain int readers | 72 |
| conversion does not support "input.bin" | 58 |
| conversion does not support "params.json" | 27 |
| conversion needs name: int lines | 9 |

So no case is converted. A case is rewritten when 1.0 keeps the behaviour it
tests, even if it used a removed construct in passing, and retired when that
behaviour is gone.

## Layout of a rewritten case

A rewritten case lives in `cases/1.0/carried/<0.1 identifier>`, and its
`case.toml` says `carried_from = "<0.1 identifier>"`. It also names:

- `section`, the rule tested, as a link into `spec/1.0`;
- `source`, the text that decides the expectation;
- `change`, the heading of
  [appendix A](../spec/1.0/appendix-a-from-0.1.md) that describes the
  difference from 0.1;
- a `# Derivation:` comment that states the rule applied and, for an error,
  which token or construct the spans select.

A case keeps the 0.1 input bytes when the behaviour depends on them, and is
otherwise reduced so that its expectation can be derived by hand. Cases that
shared a reader spec in 0.1 share identical spec bytes where they still can.

## Independence

Each batch follows the same order.

1. Derive every expectation by hand from the Specification. Spans are
   computed by a helper that only finds substrings and counts bytes and
   line breaks; it knows no Iris.
2. Run the checks that need no implementation: the case schema, the draft
   tests (which check that each span agrees with its bytes), the 1.0 grammar
   check and the ledger.
3. Only then run the Rust and C++ drivers, and the Java accounting.
4. Settle each disagreement by quoting the Specification. A wrong case is
   corrected and listed below with the quoted text. A driver that disagrees
   with text that settles the case is reported as a reader bug, and the case
   is held back. Unclear text is reported to the design area. No value is
   accepted because a driver produced it.

Independent verification of the cases by area, using only the Specification
and the case files, follows the porting.

## Batch A: tooling and work budgets

Batch A replaced the format-only ledger check with `scripts/check-ledger.sh`,
retired the 419 Specification examples as a group, and retired the 88 cases
of the 0.1 work budgets individually: the 13 in `work-budgets/` and the 75
`effort-*`, `idle-*` and `budget-*` cases in `pinned/`. Iris 1.0 has no
relative budget formula, no work charges and no `E-BUDGET`; a resource stop
is a host result that says nothing about the file
([ADR 0021](../docs/adr/0021-resource-limits.md#what-a-reader-spec-means)).
No case was written, so no driver ran.

## Batch B: smoke, input and dzn

Batch B rewrote 32 of the 35 cases in `smoke/`, `input/` and `dzn/` and
retired three:

- `smoke/catalog-dzn` renders catalog data as dzn, which has no dzn form
  ([data](../spec/1.0/data.md#dzn)).
- `input/lexical-3` tests `ignore trailing`, and `input/robustness-11` the
  `tokens` setting; 1.0 has neither
  ([appendix A](../spec/1.0/appendix-a-from-0.1.md#settings-patterns-and-choices)).

Every value and span was written from the Specification before a driver ran.
The Rust and C++ drivers accepted all 32 at their first run, so no
expectation was corrected. The Java driver passed 9 and declined 23 as
misuse, each naming its owning task; `conformance/gaps/java.json` lists them.

Open questions for the Specification, which these cases avoid:

- [dzn](../spec/1.0/data.md#dzn) does not say whether a float may or must
  use an exponent, as for `1e17`, `1e-7` or `1e100`, so `smoke/dzn` uses
  floats that need none.
- When a repeated record is split into columns, the text does not name the
  column of a named inner array of scalars, as for `items: [n] { k: int, x:
  [k] int }`: `items_x` or `items_x_values`. Nor does it name the offsets of
  two consecutive unnamed levels, or say whether `_offsets` precedes
  `_values` in general; the cases follow the opening offsets example, which
  emits the offsets first.

## Batch C: reader specs and structure

Batch C covers the 69 cases of `reader-specs/` and `structure/`. It retired
13 and rewrote 44; 12 more are held back, as below.

- `checks-4`, `checks-5`, `checks-6` and `comprehensions-10` test the 0.1
  nesting limit. 1.0 has no `E-SPEC-NESTING`: a nesting maximum is a
  resource stop ([errors](../spec/1.0/errors.md#mapping-from-01)).
- `gecode-constants-3` to `-9` and `gecode-constants-line-after-name` test
  the 0.1 lexer's reserved `gecode.` prefix. 1.0 takes Gecode constants
  from a library and reserves no such prefix
  ([appendix A](../spec/1.0/appendix-a-from-0.1.md#parameters-libraries-and-complete-files)).
- `structure/robustness-17` tests the 0.1 pattern ellipsis, which 1.0 lacks
  ([appendix A](../spec/1.0/appendix-a-from-0.1.md#settings-patterns-and-choices)).

The rewrite of `reader-specs/types-5` first used `many` as a field name.
[Source](../spec/1.0/reading.md#source) makes `many` a modifier only at
the start of a section arm, but the grammar check rejected it, so the case
uses `list` instead. The independent checks caught this before any driver
ran.

The Rust and C++ drivers accepted the other 44 at their first run. The 12
held cases are not in the tree or the ledger. Their proposed expectations
are kept with the porting scripts, pending a decision:

- `reader-specs/settings-1` to `-6` put a setting inside a block, an `if`
  arm, an instance body or a section arm, and `reader-specs/instances-13`
  puts `instances` inside a block. The [grammar](../spec/1.0/grammar.lark)
  admits settings and `instances` only as top-level items, and
  [errors](../spec/1.0/errors.md#draft-registry) says that "the outer grammar
  rejects encoding, character, string and syntax errors" while placement
  needs the prose rules. So the cases expect `E-SOURCE-SYNTAX` at the
  keyword, and the grammar check agrees. Both drivers answer
  `E-SOURCE-CONTEXT` instead, following "Neither settings nor instances
  are permitted inside a reader" in [Source](../spec/1.0/reading.md#source).
  For `instances` inside a block they give a zero-width span after its
  body. Either the drivers or the grammar and its checker need to change.
- `reader-specs/instances-12` puts a statement after `instances`. The
  case expects `E-SOURCE-CONTEXT` at the `instances` keyword, the
  "keyword of the construct that violates its enclosing context"
  ([operations](../spec/1.0/operations.md#exact-diagnostic-spans)). Both
  drivers report the first token of the later statement, `b`, which is
  no keyword. The Specification does not say which construct violates
  "A single `instances` comes last".
- `structure/types-19` (`{x:int int}`) and `types-20` (`{x:}`) expect the
  entire quoted string: "A malformed decoded pattern instead selects the
  entire quoted string." Both drivers give a span inside the capture: the
  second `int`, and zero width before `}`. The Specification gives no
  separate span for a malformed reader inside a capture.
- `reader-specs/strings-3` has a backslash before a line break. The case
  expects the span from the opening quote through the backslash and the
  line break, "through the invalid escape"; C++ agrees. Rust runs the span
  to source EOF, as for an unclosed string.
- `structure/alphabets-10` (`line "{g:chars \"ab\"}"`) expects
  `E-SOURCE-PATTERN` on the entire quoted string, since `chars` is none of
  the readers a capture admits; C++ agrees. Rust reports
  `E-SOURCE-DUPLICATE` at the second backslash: it reads the vocabulary
  from the escaped source text rather than the decoded pattern.

The Java driver passed 18 of the 76 carried cases and declined the rest as
misuse, each naming its task.

## Batch D: types

Batch D covers the 66 cases of `types/`. It retired two: `alphabets-3`
tests `ignore trailing`
([appendix A](../spec/1.0/appendix-a-from-0.1.md#settings-patterns-and-choices)),
and `scalars-1` tests `num`
([appendix A](../spec/1.0/appendix-a-from-0.1.md#exact-numbers-and-checked-arithmetic)).
It rewrote 58; the alphabet cases now use `line chars` with a vocabulary,
and the packed layouts a `layouts` declaration. Six are held back.

The Rust and C++ drivers accepted the other 58 at their first run.

- `alphabets-7` (`g: [2] chars "ab"`) and `alphabets-9`
  (`g: line [] chars "ab"`) expect `E-SOURCE-CONTEXT` on the keyword
  `chars`, the "keyword of the construct that violates its enclosing
  context"; the examples `nested-named-line` and `ignore-delimiter-blank`
  select a single keyword the same way. Both drivers also include the
  vocabulary string.
- `types-11` (`a: 1 + 2`) expects `E-SOURCE-SYNTAX` at source EOF, where
  the grammar's `..` is missing after the bound `1 + 2`; Rust agrees. C++
  selects `1 + 2`.
- `types-16` (`a: 0.0.. subtract 1`) expects `E-SOURCE-TYPE` on the range
  reader, which the table of exact spans lists; both drivers select
  `subtract 1`. The table also lists "the operator", so the Specification
  should say which applies to an adjustment.
- `arithmetic-6` (`as indices from 9223372036854775807`) needs a
  representable last index, but the Specification names no code. The case
  proposes `E-SOURCE-NUMBER` on the literal; both drivers answer
  `E-SOURCE-TYPE` there.
- `types-18` (`line "{x:0..<}"`) expects `E-SOURCE-PATTERN` on the entire
  string, like `types-19` and `types-20` in batch C. Both drivers answer
  `E-SOURCE-SYNTAX`, zero-width before the closing brace.

The Java driver passed 34 of the 134 carried cases and declined the rest as
misuse, each naming its task.

## Batch E: parameters and instances

Batch E covers the 45 cases of `params-instances/` and rewrote all of them.
`skipped-instances-13` tested `E-SIZE-LIMIT`, which 1.0 retires
([errors](../spec/1.0/errors.md#mapping-from-01)). It was first retired,
but [ADR 0021](../docs/adr/0021-resource-limits.md#consequences) prescribes
a rewrite: after instance a's false check, reading continues through its
1000000000 by 1000000000 matrix and fails on `instance` where the third
integer is required. The
0.1 `instance` parameter became a selector with zero-based indices and
typed keys, `last` sections became terminators, and `find` on a parameter
became a keyed selection. Where 0.1 skipped a repeated section in an
unselected instance, 1.0 fails the whole file, so `skipped-instances-15`
to `-17` now expect `E-STRUCTURE-REPEATED` from `read`, `read_all` and
`catalog`. Two pairs of identical 0.1 cases now differ: `instances-2` and
`-3` select by index and by key, and `instance-options-1` and `-2` supply
both arguments and one.

The Rust and C++ drivers accepted the first 44 at their first run, and the
rewritten `skipped-instances-13` too.
`instances-9` assumes that the catalog of a reader spec without
`instances` has the single entry 0; the Specification says only that such
a file "describes one record".
The Java driver passed none of the 44 and declined them as misuse.

## Batch F1: arithmetic, checks and failure locations

Batch F1 covers 55 cases of `expressions/`: `arithmetic`, `checks`,
`comprehensions`, `control`, `expressions`, `failure-locations`,
`gecode-constants`, `power` and `robustness-3`. It retired the seven
`power` cases, since 1.0 removes the exponent operator
([appendix A](../spec/1.0/appendix-a-from-0.1.md#exact-numbers-and-checked-arithmetic)),
and rewrote 35; 13 more are held back, as below.

Several outcomes change. Type errors that 0.1 found while reading now fail
preparation, before any input. 1.0 allows float sums, so `arithmetic-3` sums
`0.1 0.2 0.3` from left to right to 0.6000000000000001. Strings are
scalars for `distinct`, so `expressions-13` succeeds. A binder may shadow
an outer name, so `comprehensions-1` to `-3` no longer conflict;
`comprehensions-1` fails its check at the element, which proves that the
binder shadows the field. Each failed check uses the witness rules of
[Failures and locations](../spec/1.0/operations.md#failures-and-locations).
The 0.1 `count` becomes `size` or a filtered `sum`, `defined` becomes
`present`, and `gecode.int_max` becomes a member of a supplied `Gecode`
library. `failure-locations-12` keeps the 0.1 intent that a field of an
element record is not in scope after the repetition, now as
`E-SOURCE-NAME`; `-13` projects the field explicitly.

The Rust and C++ drivers accepted the other 35 at their first run. The 13
held cases are not in the tree or the ledger:

- `comprehensions-8` (`y = distinct()`) is a syntax error, because the
  grammar requires an argument; the case expects `E-SOURCE-SYNTAX` at the
  closing parenthesis, and C++ and the grammar check agree. Rust reports
  `E-SOURCE-NAME` at `distinct`.
- `comprehensions-4` (`all(_ in a: true)`) expects `E-SOURCE-NAME` at `_`,
  the "first unresolved or forbidden name component"; C++ agrees. Rust
  selects the following `in`.
- `failure-locations-8` (`!all(...)` holds) and `-11` (a computed count
  compared with a literal) select the current record, the root, "the start
  of a selected record", zero-width at its first token; C++ agrees. Rust
  gives the root path with a null input span.
- `expressions-6` (`n[0]` on an int) and `expressions-8` (`r[0][0][0]`)
  expect `E-SOURCE-TYPE` at the subscript that requires an array, as the
  operator; C++ agrees. Rust selects the whole path from its first name.
- `expressions-9` (`all(x in n: true)` on an int) expects `E-SOURCE-TYPE`
  at the function name, as the table of exact spans says; Rust agrees.
  C++ selects the collection `n`.
- `expressions-10` (`sum(x in r: x)` with rows as the body) expects
  `E-SOURCE-TYPE` at the function name `sum`, like the example
  `empty-string-sum`. Both drivers select the body `x`.
- `checks-2` (`size(1, 2)`) and `comprehensions-5` (`all(a)` without a
  binder) call a known function with an unsupported argument form. The
  cases expect `E-SOURCE-TYPE` at the function name, following the 0.1
  mapping of `E-SPEC-FUNCTION`; C++ agrees. Rust answers `E-SOURCE-NAME`
  there. The Specification lists the functions but no code for a wrong
  argument count or form.
- `expressions-7` (`r[f[0]]`) expects `E-SOURCE-TYPE` at the bracketed
  subscript, as for `expressions-6`. Both drivers select the float index
  expression `f[0]` inside it. The table of exact spans names "the
  operator" but not the operand.
- `failure-locations-3` (`all(r in row: min(r) > 0)`) expects the witness
  `row[1][1]`, the first minimum, with `row[1]` as context: `min` keeps
  "the first selected extremum's path and source", and inside a failing
  `all` a direct operand path that depends on the binder is preferred.
  Both drivers select the failing element `row[1]`. The Specification
  should say whether an extremum counts as a direct operand path.
- `failure-locations-10` (`all(...) == true`) expects the root record,
  since an equality is no short-circuit expression and neither operand is
  a path. Both drivers descend into the `all` and select `a[0]`.

`checks-1` treats the unknown function `sqrt` as an unbound reference,
`E-SOURCE-NAME`; both drivers agree, but the Specification does not say so
directly.

The Java driver passed one of the 35 new cases, `control-3`, and declined
the rest as misuse, each naming its task.

## Batch F2: records

Batch F2 covers the 59 cases of `records`, `record-lists`, `spec-records`
and `spec-record-lists` in `expressions/`. It retired 12:

- `spec-records-1` to `-4` test `E-SPEC-CHECK-SCOPE`, which guards implicit
  lifting, and 1.0 removes that lifting
  ([errors](../spec/1.0/errors.md#mapping-from-01)).
- `spec-record-lists-1` to `-6` test where `each` may appear. 1.0 has no
  `each`; an explicit binder names the elements a check visits
  ([appendix A](../spec/1.0/appendix-a-from-0.1.md#checks-use-ordinary-values-and-explicit-quantifiers)).
- `spec-record-lists-9` and `-10` test the reserved `gecode.` prefix, like
  the `gecode-constants` cases of batch C.

It rewrote 43; four more are held back, as below. Columns became arrays of
records, and lifted checks became explicit binders or checks inside the
element reader. `records-8` does not copy the Gecode known failure of its
0.1 case. Two pairs of identical 0.1 cases now differ: `records-3`
computes each row's length as a field, and `records-14` adds an explicit
`at` path. Records are values in 1.0, so `spec-record-lists-21` and `-22`
now read, and an inner scope may reuse an outer name, so
`spec-record-lists-7` and `-11` now prepare.

One expectation was corrected after the first run. `spec-record-lists-15`
(`let k = x.a` with no `x`) first expected `E-SOURCE-NAME` at `x`. Both
drivers answered `E-SOURCE-LIBRARY`. [Prepare once](../spec/1.0/operations.md#prepare-once)
says to "look up the leading name in lexical scope", and the
[registry](../spec/1.0/errors.md#draft-registry) reproduces
`E-SOURCE-LIBRARY` with `Gecode.max_int` and no Gecode library, which has
the same form. The case now expects `E-SOURCE-LIBRARY` at `x`.

The Rust and C++ drivers accepted the other 42 at their first run. The four
held cases are not in the tree or the ledger:

- `records-9` (`all(l in lim: all(x in xs: x < l))`) expects the witness
  `xs[1]`, since the operand `x` depends on the current binder of the
  inner failing `all`, with `lim[1]` as context. Both drivers select
  `lim[1]` with empty context, although `xs[1]` is an enclosing binder
  element of the comparison.
- `spec-record-lists-24` (`xs[0][1]` on a record) expects `E-SOURCE-TYPE`
  at the subscript `[1]`, like `expressions-6` in batch F1; C++ agrees.
  Rust selects the whole path.
- `records-13` (`check size(row) == 2` inside the element) expects the
  current record `rows[1]`: `size` is not among the selections that keep
  a path, and the other operand is a literal. Both drivers select
  `rows[1].row`, reading `size(row)` as a uniquely selected input. The
  Specification should say whether a function of one path selects it.
- `spec-record-lists-20` (`a.b` on an int) expects `E-SOURCE-NAME` at `b`,
  the first unresolved name component, as for an unknown field of a record
  in `spec-record-lists-17`; Rust agrees. C++ answers `E-SOURCE-TYPE`
  there, and the 0.1 mapping sends `E-SPEC-FIELD` to `E-SOURCE-TYPE`. The
  Specification names no code for a field of a scalar.

The Java driver passed three of the 43 new cases, `record-lists-6`,
`spec-record-lists-7` and `-16`, and declined the rest as misuse, each
naming its task.

## Batch G: pinned cases

Batch G covers the 86 cases of `pinned/` that batch A did not retire as
work budgets. It retired 7:

- `power-negative-overflow`, `power-one-negative` and
  `power-zero-negative` test the exponent operator, which 1.0 removes
  ([appendix A](../spec/1.0/appendix-a-from-0.1.md#exact-numbers-and-checked-arithmetic)).
- `number-nul` tests `num`; `float-nul` and `integer-nul` keep the token.
- `dzn-effort-equal` tests an export exactly at the 0.1 effort budget,
  like the cases of batch A ([ADR 0021](../docs/adr/0021-resource-limits.md#what-a-reader-spec-means)).
- `select-ordinal-plus` and `select-ordinal-zeros` read the selector texts
  `+2` and `0002` as ordinals. 1.0 selectors are typed, and a string is
  never tried as an index
  ([appendix A](../spec/1.0/appendix-a-from-0.1.md#parameters-libraries-and-complete-files)).

It rewrote 77; two more are held back, as below. Several 0.1 results
change on purpose:

- Form feed, vertical tab and a lone CR are token data, not separators
  ([Cursor](../spec/1.0/reading.md#cursor)). `separator-cr`, `-ff` and
  `-vt` now fail with `b` missing at the end of input, `column-ff` and
  `-vt` likewise, and `pattern-blank-cr` no longer matches.
  `prefix-lone-cr` and `prefix-indent-ff` read one token each.
- Comment and stop prefixes are literal prefixes without a token
  boundary, so `prefix-digit`, `prefix-stop-digit` and
  `prefix-stop-underscore` now skip or stop at the longer line.
- `rest` trims only spaces and tabs, so `rest-added-separator` keeps
  its commas.
- Subnormal floats and underflow to zero are accepted
  ([Numbers](../spec/1.0/values.md#numbers)), so `float-below-normal` and
  `float-underflow-to-zero` now read.
- 0.1's unbound right operand in `order-left-before-right` is a source
  error in 1.0, so the case divides by zero on both sides. Preparation
  runs in source order, so `order-offset-before-range` and
  `order-range-before-dimension` report the first unbound name.
- Layout words became a `layouts` table selected by a field, and offsets
  became `subtract`. The two dzn shapes use the 1.0 export, with
  `array2d` and offsets columns ([dzn](../spec/1.0/data.md#dzn)), and a
  reserved name is rejected rather than quoted.
- Instance keys are declared: the selection cases read a string or int
  key path, and the empty-array selector became an empty string key.

The Rust and C++ drivers accepted all 77 at their first run, with no
corrections. The two held cases are not in the tree or the ledger:

- `prefix-empty` (`comment ""`). [Cursor](../spec/1.0/reading.md#cursor)
  says to reject empty prefixes but names no code. Both drivers answer
  `E-SOURCE-CONTEXT` at `""`. The case expected `E-SOURCE-PATTERN`, but
  an empty prefix is not a pattern; the Specification should name the code.
- `select-empty-float` (`let name = "outer"` before
  `instances key name { n: int, name = n * 10 }`) expects the instance's
  field to shadow the prefix local: "an inner scope can shadow an outer
  binding" ([the semantic model](../spec/1.0/values.md#the-semantic-model)),
  and the collisions that [instances](../spec/1.0/operations.md#one-file-several-instances)
  rejects are between record fields. Both drivers answer
  `E-SOURCE-DUPLICATE` at the instance's `name`. The Specification should
  say whether an instance body is an inner scope of its prefix.

The Java driver passed 12 of the 77 new cases (the ten integer token
cases, `order-range-before-dimension` and `trailing-word-nul`) and
declined the rest as misuse, each naming its task.

## The held cases

The maintainer decided the 37 held cases after an independent triage that
used only the Specification and the case files. All 37 are now in the tree
and the ledger.

New Specification text settles six questions, and the readers follow it:

- Q1. The grammar's `block` admits every item form, so a setting,
  parameter or `instances` inside a block parses and is a context error at
  its keyword ([Source](../spec/1.0/reading.md#source)). This settles
  `reader-specs/settings-1` to `-6` and `instances-13`, which now expect
  `E-SOURCE-CONTEXT` at the keyword. tree-sitter-iris follows the widened
  block, and the Zed extension pins the new grammar commit.
- Q2. A bad subscript selects the bracketed subscript
  ([exact spans](../spec/1.0/operations.md#exact-diagnostic-spans)):
  `expressions-6`, `-7`, `-8` and `spec-record-lists-24`.
- Q3. A field of a scalar is a type error at the field name
  ([types and shapes](../spec/1.0/values.md#types-and-shapes)):
  `spec-record-lists-20` now expects `E-SOURCE-TYPE`.
- Q4. An incompatible `subtract` selects the keyword: `types-16`.
- Q5. An unrepresentable last index is `E-SOURCE-NUMBER` at the base
  ([scalar readers](../spec/1.0/reading.md#scalar-readers)):
  `arithmetic-6`.
- Q6. An empty comment or stop prefix is `E-SOURCE-PATTERN` at its string,
  and a repeated or overlapping prefix is `E-SOURCE-DUPLICATE` at the second
  string ([Cursor](../spec/1.0/reading.md#cursor)): `prefix-empty`, and the
  new cases `rules/reading/stop-empty`, `prefix-repeated` and
  `prefix-overlap`.

The triage confirmed the other expectations as written, and the
Specification gained a sentence where the text was only implied:

- A statement after `instances` is a context error at `instances`
  (`instances-12`).
- A built-in function with the wrong number or form of arguments is a type
  error at its name, and any other function name is unbound
  ([expressions and checks](../spec/1.0/values.md#expressions-and-checks)):
  `checks-2`, `comprehensions-5`, and `checks-1` for `sqrt`.
- Rule 1 of [failures and locations](../spec/1.0/operations.md#failures-and-locations)
  does not descend through `!` or `==` into a compound operand, while a
  direct path operand still locates by rule 2: `failure-locations-8` and
  `-10`.

Two cases were wrong and were corrected, as the triage showed by quotation:

- `failure-locations-3` (`all(r in row: min(r) > 0)`) now expects the
  failing element `row[1]`. Rule 2 prefers "a direct operand path that
  depends on the current binder", and `min(r)` is none; the first minimum
  is a "uniquely selected value" only outside a binder.
- `records-13` (`check size(row) == 2`) now expects `rows[1].row`. The
  Specification's example `first-rejection-guard` fails
  `check size(xs) > 0` at the array `xs`, so `size` of a path selects that
  path.

The other held expectations stood, and the readers were fixed to meet
them and the decisions above, each with a regression test where a case
alone does not pin the behaviour:

| Cases | Fixed in | Behaviour |
|---|---|---|
| `reader-specs/strings-3` | Rust | A backslash before a line break is an invalid escape |
| `structure/alphabets-10` | Rust | A capture reader outside the admitted forms selects the whole quoted string |
| `structure/types-19`, `-20`, `types/types-18` | Rust, C++ | A malformed capture selects the whole quoted string |
| `expressions/comprehensions-8` | Rust | A call without arguments is a syntax error at `)` |
| `expressions/comprehensions-4` | Rust | A `_` binder is reported at its token |
| `expressions/checks-2`, `comprehensions-5`, `spec-record-lists-20` | Rust | A built-in with a wrong argument form, and a field of a scalar, are type errors |
| `expressions/failure-locations-8`, `-11` | Rust | A check with no selected operand starts at the root's first token |
| `expressions/failure-locations-10` | Rust, C++ | A witness does not descend through `!` or `==` into a compound operand |
| `expressions/records-9` | Rust, C++ | A failing `all` descends into a nested `all` over another collection |
| `expressions/expressions-9` | C++ | A quantifier over a scalar is a type error at the function name |
| `expressions/expressions-10` | Rust, C++ | A quantifier body of the wrong type is a type error at the function name |
| `expressions/expressions-6`, `-8`, `spec-record-lists-24` | Rust | A subscript of a non-array selects the bracketed subscript |
| `expressions/expressions-7` | Rust, C++ | A subscript of the wrong type selects the bracketed subscript |
| `types/types-11` | C++ | An expression in reader position needs `..` or `..<` |
| `types/alphabets-7`, `-9` | Rust, C++ | Context errors of `chars` select the keyword |
| `types/types-16` | Rust, C++ | An incompatible `subtract` selects the keyword |
| `types/arithmetic-6` | Rust, C++ | An unrepresentable last index is a source number error |
| `pinned/prefix-empty` | Rust, C++ | An empty prefix is an invalid pattern |
| `reader-specs/instances-12`, `-13`, `settings-1` to `-6` | Rust, C++ | Placement errors select the keyword |
| `pinned/select-empty-float` | Rust, C++ | An instance body may shadow a prefix `let`, but not a prefix field |

New cases pin the decisions that no carried case covered:
`rules/reading/param-in-block`, `rules/values/subtract-float-amount` and
`rules/operations/instance-field-collision`.

Two differences between the readers remain, in behaviour that no case
tests and the Specification leaves open:

- Where a record starts when its first element is an `expect`, a `line of`
  or another statement without a value: a failed literal check after
  `skip blank lines` and `expect "p"` on `"\np\n"` locates the root at
  [0,0) in Rust and at [1,1) in C++.
  [Effective input sources](../spec/1.0/operations.md#effective-input-sources-and-context)
  speaks of "its first element's token" without saying whether a token
  that yields no field counts.
- Where an instance record starts: C++ uses the instance's first token and
  Rust the first field of the prefix, so a literal check inside an
  instance can locate at different offsets.

A third difference was first recorded as open here, but the text decides it.
A capture reader with escaped quotes, such as `{x:one of \"a\" | \"b\"}`,
is a vocabulary in a capture. [Patterns](../spec/1.0/reading.md#patterns)
admits a built-in token reader there, and capture matching names
vocabularies. The capture syntax is read from the decoded pattern
([errors](../spec/1.0/errors.md#draft-registry)), so escaped quotes are
the only way to write its words. C++ rejected the escape as
`E-SOURCE-PATTERN`. Rust accepted the spec but decoded each word only once,
so `b` was not in its vocabulary. Both now lex the decoded capture and keep
reader-spec offsets. `rules/reading/capture-vocabulary` and
`-duplicate` pin the read and the span of a repeated word.

## Batch H: coverage

[`COVERAGE-1.0.md`](COVERAGE-1.0.md) maps every heading of the normative
chapters to cases, first to the existing examples, format cases and carried
cases. Nine rules had no case, and `rules/` holds one for each: the three
above, the two prefix duplicates and the empty stop prefix, literal braces
in a pattern, `let x: R`, and a count named `key` after `instances`. The
expectations were derived by hand before any driver ran, and both drivers
agreed with them at their first run.

The verification pass added six more:

- `format` in a block: Rust answered `E-SOURCE-SYNTAX`, since its parser
  knew `format` only at the top level. It now answers `E-SOURCE-CONTEXT` at
  the keyword, like the other settings.
- A number in a capture: C++ turned every error of a capture reader into
  `E-SOURCE-PATTERN` on the whole string. It now keeps `E-SOURCE-NUMBER`
  at the literal.
- The two capture vocabulary cases above.
- The successful `matrix[0, 2147483648] int` and an overflowing count
  expression that ADR 0021 asks for.

The overflowing count was first derived with the root path, since the span
table's arithmetic row named only a computed field, a local binding or the
current record. Both readers answered `["xs"]`. Neither
[Repetition](../spec/1.0/reading.md#repetition) nor the invalid count row
covers an arithmetic failure in a count, so naming the array path is a
change to the Specification, not a clarification. The maintainer approved
it on 2026-12-20: the case expects `["xs"]`, and the arithmetic row now
names the array or matrix path in a count or dimension expression, as the
invalid count row does.

The spec builders of Rust, Python and TypeScript printed that count as
`instances key {`, which reads `key` as the start of the key clause, so the
builder round trips failed on the case. Their `count` now prints a path
whose first name is `key` in parentheses, and a printing test in each pins
it. A binder over a projected field, such as `job.steps`, now starts its
paths at the field's elements in all three builders as well. They also
printed a capture's reader into its pattern string without escaping it
again, so `rules/reading/capture-vocabulary` printed unescaped quotes; all
three now escape the reader's text inside the string.

The Java reader still lacks most of the 1.0 language. It declines most
carried and `rules/` cases and names the owning task, and
`conformance/gaps/java.json` lists those cases. It gives a different answer
on eleven:

- `E-SOURCE-SYNTAX` for a setting inside a block (`settings-1` to `-6` and
  `rules/reading/format-in-block`): v1-037.
- The same for `instances` and `param` inside a block (`instances-13` and
  `rules/reading/param-in-block`): v1-042 and v1-043.
- `E-SOURCE-NAME` for a field of a scalar (`spec-record-lists-20`): v1-037.
- An unterminated string span that runs to the end of the source
  (`strings-3`): v1-037.

These are language gaps with the same owners.
