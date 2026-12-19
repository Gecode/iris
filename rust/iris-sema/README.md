# gecode-iris-sema

The live Iris 1.0 preparation pass resolves lexical names and field slots before
reading input. It owns the ordered result schema, the input settings and the
prepared readers, counts and statements that `gecode-iris-core` executes. A
named reader is expanded again at each use, in the line context of that use.
It checks supported reader and expression types, including the int,
decimal or float cells, row boundary and layout of a matrix and the scalar
`at` path of a check. Float ranges and arithmetic stay separate from int and decimal
values, and both arms of a conditional reader must share one schema. It prepares
`sections` arms, their occurrences, defaults and prerequisites, and optional
values. It prepares exact `bigint` readers, literals and sums, which the
owned `BigInt` type holds as canonical decimal text, and ordered `choice`
readers, whose arms become a `Schema::Variant` of tagged records. A field
read through a variant is optional when only some arms declare it. A check
or presence test narrows an optional field of its own record to required
in the public schema, and an `is` test narrows a variant to the arms it
allows, so the public schema can differ from the declared storage schema.
Matrix expressions, a layout chosen by an expression other than a field,
float and decimal defaults, `one of ... as indices`, a binder over matrix
rows and `at` paths to records or collections are rejected as not
implemented yet. The earlier conservative semantic model is unavailable to live
consumers until its assigned port.

## Names

`analyze_with_names(parsed, libraries)` returns the analysis together with a
`names::NameIndex` that preparation records as it resolves names; `analyze`
and `analyze_with_libraries` record none and are unchanged. The index lists
each definition (a field, local, parameter, named reader, capture,
repetition index, binder, choice tag, library namespace or constant) with
the range of its name, its kind and its schema, and each reference with
the range it spells, its role and every definition it can stand for. A
named reader's fields keep one definition across its uses, a projection
such as `jobs.steps.duration` refers to the field it selects, and a tag
after `is` refers to the choice arm. Library names point into their
declaration, and `iris` names are intrinsic. Visibilities record where
each binding can be named, so `visible_at` gives the innermost definition
of every name at an offset. The index stops where preparation stops: it
holds the names up to the first error, and none when the parse has
diagnostics. `gecode-iris-lsp` uses it for navigation, hover and
completion.

See [development checks](../../conformance/gaps/README.md) for active checks,
unfinished cases and the saved 0.1 test run. The API descriptions and examples
below describe revision `e32d9f308c9593116505843ef1f3cb432250cd56`.

## Archived 0.1 API

Parse-time validity, name resolution, and conservative value facts for Iris 0.1.
This is the semantic layer in [PLAN.md §4.2](../../PLAN.md#42-the-rust-reference-implementation-is-layered),
part of milestone M3 ([§8.1](../../PLAN.md#81-rust-rust)). It depends only on
`gecode-iris-syntax`; it performs no I/O or expression execution.

```rust
let parsed = gecode_iris_syntax::parse(source, origin, gecode_iris_syntax::LanguageVersion::V0_1)?;
let analysis = gecode_iris_sema::analyze(&parsed);
```

`Analysis` retains at most the first language error in the order defined by
[Specification §11.2](../../spec/0.1/errors.md#112-error-order), plus a semantic
model. Invalid source can leave that model partial. The checker replays
`Parse::checks()` before global conflicts and structural expression resolution.
It never rejects unavailable ordinary names or uncertain runtime types.

The model exposes individual definitions and references in both directions,
source ranges, lexical scopes and value frames, named types, repeat fields,
record denotations, comprehension domains, and ordered check dependencies.
IDs belong to one analysis; CST handles remain owned by the model. Expressions
are queried by CST node. `Possibilities::Unknown` and finite `Known` sets keep
value type and depth uncertainty separate. Reference facts describe the selected
view; a definition inside a repeat keeps its local depth. Repeat fields retain
first-definition fallback facts separately.

`SemanticModel::output_entries` lists what a successful read can leave in its
data: one `OutputEntry` per name, in order of first definition, with its
definitions, whether it may be absent, and its facts at the top level. Those
facts join all the definitions, each shifted by its enclosing repeats, and a
definition inside a repeat adds the depth of the column an empty repeat leaves.
An entry may be absent when every definition is in an `if`, in an optional arm or
in the store of `sections`, outside all repeats. This is about the output, not
about what runs: a read of `repeat 0 {if 0 {x:int}}` runs no definition of `x` and
still publishes an empty `x` column. Whether later statements refer to a name
makes no difference.

Value targets follow statement order and branch joins. Sections and instances
use conservative summaries; these do not enumerate input orders or solve path
conditions. Facts describe successful values, not proof that a statement can
execute without a runtime error.

From `rust/`, `cargo test --locked -p gecode-iris-sema` checks model navigation,
uncertainty and shapes, output entries, diagnostic messages, and phase/operand ordering.
The driver conformance integration test lives in `gecode-iris-cli`.

`render_error` and `render_format_error` provide the shared source excerpts for
the CLI and browser. Checking keeps Specification error order; formatting stays
syntax-only. The CLI retains its public `render_error` re-export.
