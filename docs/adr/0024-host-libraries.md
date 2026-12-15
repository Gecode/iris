# 0024. Host libraries declare typed constants

## Status

Proposed for Iris 1.0, 2026-12-15.

## Maintainer review

The maintainer's direction of 2026-11-14 gives hosts their own names and
keeps solver names out of the lexer. Decide whether to adopt the draft's
`library`, `use` and `const` mechanism, literal-only declarations and
intrinsic `iris` limits. Recommend constants only for the initial mechanism,
with no library versions, imports or executable extensions.

## Context

Iris 0.1 fixes `gecode.int_max` and `gecode.int_min` in the language.
Gecode cannot supply updated limits and another host cannot supply its
own names. The [host-constants idea](../1.0-ideas.md#let-a-host-declare-named-constants)
records this embedding cost. The [draft preparation rules](../../spec/1.0/operations.md#prepare-once)
already propose immutable typed libraries. This ADR records that design
beside the [numeric proposal](0014-integers-beyond-64-bits.md).

## Decision

### Register, import and resolve

A library is a named immutable table of typed scalar constants. The host
registers libraries during reader-spec preparation, either from host values
or from portable declarations. A reader spec states `use Gecode` before
its executable statements. This imports a namespace, so a reference is
`Gecode.max_int`. It introduces no bare constant names. Registration alone
does not put an external namespace in scope.

Resolve libraries, members and types before opening input. Freeze their
values in the prepared reader spec. Parameters remain per-operation values
and may default to imported constants. Library constants add no result
fields unless a reader spec explicitly binds one with `let`.

Reject duplicate registered namespaces, duplicate constants, attempts to
replace `iris` and duplicate uses. An unavailable library, a qualified
reference without its `use` or an unknown member fails preparation. Report
the responsible namespace or name. Never infer a value from the host or
silently substitute a fallback.

### Portable declarations

Use one `library Name` declaration followed by unique
`const name: type = literal` declarations. Use the same identifier, comment
and literal spelling rules as reader specs. Types are int, bigint, float,
bool and string. A literal must have the declared type. Signed numeric
literals are allowed. A bigint literal has the `n` suffix. Float constants
must convert to finite binary64 values under the ordinary float rules.

```text
library Gecode
const max_int: int = 2147483646
const min_int: int = -2147483646
```

A library may also declare `const max_total: bigint = 18446744073709551615n`.
Reject out-of-range int literals, nonfinite floats and mismatched types.
The initial declarations contain only literals. Expressions, references to
other constants, imports, callbacks, execution, file search and library
versions are outside this mechanism. Reader specs cannot open files.

The intrinsic namespace `iris` is always in scope and cannot be registered
or replaced. It supplies signed 64-bit `min_int` and `max_int`, and finite
binary64 `min_float` and `max_float`. The float minimum is the most
negative finite value. These are numeric limits. Host resource policies
remain operation controls governed by [ADR 0021](0021-resource-limits.md).

### The same declarations in every host

Rust, C++, Java, Kotlin, Python and TypeScript preparation APIs accept the
same typed tables or portable library text. Direct registration must
preserve the declared Iris type even when the host uses one integer type
for int and bigint. Export an equivalent literal declaration from a typed
table so the caller can supply it to tools, generators, the CLI and drivers.
Resolve names and derive schemas using those same declarations. Identical
reader specs, input, arguments and libraries must give identical values or
language failures whenever operations finish. Resource stops may differ.

A conformance case that depends on a library must supply its declarations
to every driver. Library transport and registered error codes belong to
the later [versioned conformance work](0020-conformance-cases-and-error-codes-across-versions.md).
The [candidate expectations](../../spec/1.0/cases.md#library-resolution)
record preparation failures without claiming a working driver protocol.

### Solver bounds and portable readers

An explicitly solver-bound reader can use `n: 1..Gecode.max_int` after
`use Gecode`. The bound comes from that solver's supplied declaration.
A portable format reader uses its own numeric bounds or unrestricted int
or bigint. Its host can request [checked narrowing](../../spec/1.0/data.md#the-interface)
after reading. The library mechanism does not impose a solver's range on
other readers.

Keep three outcomes distinct: a declared range rejects input, checked
narrowing fails a host conversion after a successful read, and a resource
policy stops an operation without deciding its language result.

## Consequences

Solver constants can track the solver that declares them. Tools need the
same declarations to resolve a reader spec. A missing library is an
explicit preparation failure. A portable declaration makes those names
available in another host without executing library code.

## Alternatives considered

Fixed solver names need language changes for new hosts or limits.
Parameters alone require each reader to redeclare library-owned names.
Implicit defaults can make a reader accept different files on different
hosts. General library code would require execution and dependency rules.
The initial mechanism needs only immutable scalar declarations.
