# 0014. Exact decimal integers beyond 64 bits

## Status

Proposed for Iris 1.0, 2026-11-03. Revised 2026-12-15 under
[PLAN.md §10](../../PLAN.md#10-toward-iris-10).

## Maintainer review

A separate exact decimal type with comparisons, addition, subtraction and
sums follows the design brief and [ADR 0023](0023-format-decisions.md).
Decide whether to adopt required support in every implementation, the
host representations and the JSON and dzn contracts below. Radix
conversion and further arithmetic remain deferred. This replaces the
earlier string value, `symbols` and `digits` proposals.

## Context

WCNF bounds each weight below 2⁶³ but permits a sum below 2⁶⁴ − 1.
A legacy header's `top` must exceed its soft sum. Two weights of
9223372036854775807 sum to 18446744073709551614. Checked 64-bit arithmetic
cannot validate that file. Reading a word leaves the value unvalidated
and prevents numeric comparisons. The [worked WCNF reader](../../spec/1.0/formats.md#wcnf)
uses a separate numeric type for weights and top.

## Decision

### Values and operations

Require `bigint` in every Iris 1.0 implementation as a separate exact
signed decimal integer type. Keep `int` signed 64-bit with checked
arithmetic. Counts, lengths, dimensions and indices still require int.
There is no implicit promotion between int, bigint and float.

Input has an optional `+` or `-` and one or more ASCII digits, always
base ten. Allow leading zeroes. A bigint literal in a reader spec ends
in `n`, for example `-7n`. Input never has that suffix. Decimal access
returns no leading plus or redundant zeroes, and returns `0` for every
zero spelling, including `-000`.

Numeric range readers infer bigint from bigint bounds, as in
`1n..<9223372036854775808n`. Require the same type for both bounds and
for operands. Support unary minus, equality, ordering, addition,
subtraction and left-to-right `sum`. An empty sum returns bigint zero `0n`
from its declared element type. Filtered sums add selected values in
iteration order. Multiplication, division, remainder and radix conversion
are outside the initial type. Unsupported operations are source errors,
including in an unselected arm or an empty array.

Use the existing [sentinel order](../../spec/1.0/reading.md#repetition):
convert a token with the base type, compare a same-type sentinel, then
validate the ordinary value's bounds. Thus `[until 0n] 1n..` accepts
`+00` as its terminator. A malformed token cannot terminate a list.
No string sentinel or equality by rounded float substitutes for bigint.

### Hosts and output

Preserve exact values in dynamic access and typed views, following
[the data contract](../../spec/1.0/data.md).

| Host | bigint representation |
|---|---|
| Rust | Exact big-integer values with canonical decimal access |
| C++ | Canonical decimal digits with sign, owned or borrowed with documented ownership |
| Java | `BigInteger` |
| Kotlin | `BigInteger` through the Java API |
| Python | Native `int` |
| TypeScript | Native `bigint` |

C++ borrowed digits require live, stable backing data. Document copies
and lifetimes, including retention across instance iteration. The
Rust arithmetic dependency and C++ internal storage remain implementation
choices. Python and TypeScript use one host type for both integer
kinds, while the Iris schema retains their distinction.

Provide scalar and bulk checked narrowing to the target machine range.
Fail at the first offending path without truncation or rounding. A
successful read remains successful if a later conversion fails.

Plain and canonical JSON encode bigint as canonical decimal strings,
including `"0"`. The canonical schema says `"bigint"`, even when the value
fits in int. dzn rejects bigint by schema at the first unsupported path,
including a zero value or an empty array. A host may project supported
fields before export. No value-dependent narrowing changes that rule.

### Limits

There is no language digit cap or optional bigint feature. Apply
[ADR 0021](0021-resource-limits.md) to token bytes, retained and temporary
storage, conversion, arithmetic, traversal and output. A host can stop a
large operation for resources. That stop does not establish invalid input
or satisfy a language-error expectation. Implementations that finish must
agree on exact values and failures.

Solver limits belong in explicitly solver-bound readers through the
[proposed host libraries](0024-host-libraries.md). Portable readers keep
the format's bounds and can narrow after reading. A solver-bound range
failure, a later checked conversion failure and a resource stop remain
distinct outcomes.

## Consequences

WCNF can validate its top and total exactly while literal IDs remain int.
Every native implementation needs exact comparison and addition. Costs
grow with the number of digits, including for a running sum. Decimal
strings preserve JSON interchange without making the Iris value a string.
The [candidate cases](../../spec/1.0/cases.md#bigint-values-and-exports)
supplement WCNF with canonical zero, typed empty sums and export failures.
They are hand-derived predictions pending executable 1.0 conformance.

## Alternatives considered

A string-only value validates spelling but cannot express WCNF's sum
check. Unbounded int makes every count and ordinary integer operation
pay for arbitrary precision. JSON numbers can lose precision in common
consumers. Optional bigint support makes a portable reader depend on its
host. Separate required bigint and canonical string output avoid these
costs. Other radixes can be judged later against concrete formats.
