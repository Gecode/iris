# 0024. Host libraries declare typed constants

## Status

Accepted for Iris 1.0, 2026-12-16.

## Context

Iris 0.1 fixes `gecode.int_max` and `gecode.int_min` in the language.
Gecode cannot supply updated limits and another host cannot supply its
own names. The [host-constants idea](../1.0-ideas.md#let-a-host-declare-named-constants)
records this embedding cost. The [draft preparation rules](../../spec/1.0/operations.md#prepare-once)
use immutable typed libraries. See also [exact integers](0014-integers-beyond-64-bits.md).

## Decision

### Supply constants before reading

A library is a named immutable table of scalar constants. Supply it when
preparing a reader spec, as typed host values or portable text. Write
`n: 1..Gecode.max_int` directly. Resolve the name during preparation.
No import statement, file search, executable extension or solver-specific
token is needed. A reference adds no field to the result.

Resolve the leading name in lexical scope first. When a local value
shadows a library, look up the member on that value alone. Never fall
back to the library on a miss. Reject duplicate library registrations,
duplicate constants, unavailable names and attempts to replace `iris`.
A prepared reader keeps the resolved values. A parameter can use one
as a default and can vary between reads.

### Portable declarations

```text
library Gecode
let max_int = 2147483646
let min_int = -2147483646
```

Each `let` binds a name in the library namespace. Infer the scalar type
from its literal. For example, `7`, `7n` and `7.0` give int, bigint and
float. Accept signed numbers, strings and booleans. Use the reader spec's
lexical, range and finite-value rules. Declarations contain literals
only. Reject expressions, imports and references to other constants.

The intrinsic namespace `iris` supplies `min_int`, `max_int`, `min_float`
and `max_float`. These are signed 64-bit and finite binary64 limits.
The lower float bound is the most negative finite value. Host resource
limits are separate [operation controls](0021-resource-limits.md).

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

An explicitly solver-bound reader can use `n: 1..Gecode.max_int`. The bound comes from that solver's supplied declaration.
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
