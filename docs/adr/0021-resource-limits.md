# 0021. Resource limits belong to the host

## Status

Proposed for Iris 1.0, 2026-12-15. Hosts may stop at different points
for lack of resources. Whenever both finish, they must agree on the result.

## Context

Two short inputs expose different problems. A billion rows of one integer
each followed by just `1 2` should fail at the missing third integer. A
billion rows of **zero** integers need no input at all. The second result
can be cheap to represent and expensive to visit or print. See
[`robustness-19`](../../conformance/cases/0.1/types/robustness-19/spec.iris)
and [`robustness-21`](../../conformance/cases/0.1/work-budgets/robustness-21/spec.iris).

Iris 0.1 [charges a fixed amount](../../spec/0.1/10-work-budgets.md) for
selecting a row, even when selection returns a view. Adding ignored bytes
to the input buys more expression work. Neither counter limits a single
long line, parsing a reader spec, or writing the data. A streaming reader
would need the final byte count before it could enforce the expression
limit. See [the critique](../1.0-critique.md#budgets-and-limits) and
[PLAN.md §10](../../PLAN.md#10-toward-iris-10).

## Recommendation

### What a reader spec means

| Iris 0.1 rule | Recommendation for Iris 1.0 |
|---|---|
| Integer bounds (§3), checked arithmetic (§8) | Keep signed 64-bit `int` and checked arithmetic as language rules. A separate `bigint` has no language digit cap. |
| Float bounds and conversion (§§3–4) | Keep finite binary64 as a language domain. Follow the [draft numeric rules](../../spec/1.0/values.md#numbers), which allow subnormals and underflow to signed zero. Nonfinite results and out-of-range conversions to int fail. |
| Fixed `gecode.int_min` and `gecode.int_max` (§8.11) | Host libraries supply solver limits. Explicit ranges and checks enforce format or caller bounds. They are language checks even when the host supplies a bound. |
| Dimensions, repeat and skip counts, index bases up to 2³¹−1 (§§6–7) | Use nonnegative `int` through 2⁶³−1 for lengths and counts. Require zero-based indices below the selected length. Check arithmetic on external labels and keyed range lengths as on any other integer. |
| Array prefix products, matrix and alphabet cell counts up to 2³¹−1 (§6) | Drop the product bound. Each array has its own length. An explicit `n * m` in a reader spec still uses checked arithmetic. |
| No progress in an indefinite repeat or instance (§§7, 9) | Keep a language failure. Each successful body of an input-driven loop must advance the cursor. Check before starting the next iteration. Consuming an empty physical line advances it. Peeking or reaching end of input does not. Counted repeats may produce empty records. |
| Two parser counters up to 256 (§5.12) | Remove both. The implementation must bound recursion or use explicit stacks, including in checking, rendering and cleanup. |
| Idle work up to 2²⁰ and expression effort up to 2²⁰ + 16 times the input byte count (§10) | Retire both formulas, their charges, reset rules, failure positions and precedence. |
| Source size, token count, statements, strings and number of dimensions (§5.12) | Keep these free of additional language caps. Host limits bound their storage and processing. |
| dzn rectangular rank cutoff at 6 (§B.5), 100-byte excerpt (§11.1) | Export and presentation rules, independent of read limits. Follow the [draft export subset](../../spec/1.0/data.md#dzn) and diagnostic windows. |

The draft adds `decimal places p` with p from 0 through 18. This is a
language bound. Its scaled result must fit `int` without rounding.
Implementation maxima, including native size and recursion limits, cause
resource stops. They never narrow these language domains.

Check lengths before converting to a native size. Grow storage as values
arrive or reserve a checked, bounded amount. A claimed size alone never
justifies an allocation. A shortcut using the bytes remaining must preserve
the first failure and its location. For example, `1 bad` in the first
example fails at `bad`, even when the file is clearly too short. A stream
need not seek to its end.

### What a host can stop

Every library should expose finite, documented defaults that admit the
conformance suite, and let the caller lower or raise them subject to
documented implementation maxima. Apply them across a whole operation,
including ignored text that is scanned, discarded instances and any
rendering it performs. A new line, arm or instance never resets them.

- Bound reader-spec bytes, input bytes and output bytes separately. Check
  known sizes on entry and enforce streaming caps as bytes arrive or leave.
  Bound a buffered line or token before growing it.
- Bound working storage, nesting and result size. Count empty rows and
  records toward the result even when a compact representation shares
  them. Include offsets, strings, big integers and temporary check tables
  in storage planning. Check products and additions before allocation.
- Bound work even for discarded reads, nested counted repeats that consume
  nothing, repeated scans, large numeric conversions and checks. A host
  may meter batches. Document the units locally so a faster algorithm can
  do less work. A byte cap alone misses a quadratic check.
- Accept cancellation and a monotonic deadline from parsing through
  rendering. Check at entry and at bounded intervals inside long operations,
  even on a single line. Document any uninterruptible calls. A host needing
  a hard timeout must also control blocking I/O.

Report a resource stop with the exhausted limit, cancellation or deadline
as its reason. Abort the operation without returning partial data, a
successful catalog or an instance rejection. A streaming sink may already
have received a prefix and must discard it. An implementation unable to
represent a valid size reports a resource stop too. A driver reports such
a stop as a driver failure. It can never satisfy an expected language error.

A host iterator may already have yielded complete instances. Those results
remain valid individually. A resource stop prevents successful exhaustion.

## Consequences

These are recommendations for the [ADR 0020 ledger](0020-conformance-cases-and-error-codes-across-versions.md)
under [the 0.1 case tree](../../conformance/cases/0.1/). The frozen cases
stay in place.

| Cases | Disposition |
|---|---|
| `reader-specs/checks-4` through `checks-6`, `reader-specs/comprehensions-10` | Retire the parser counter tests. Exercise deep syntax under small limits in each library. |
| `types/robustness-9` | Rewrite: count 2147483648 is legal, so its empty tail fails for a missing element. |
| `params-instances/skipped-instances-13` | Rewrite: after the first instance's false check, continue reading its matrix and fail on `instance` where the third integer is required. No product-limit error remains. |
| `types/robustness-19`, `types/robustness-20`, `pinned/order-dimension-before-layout` | Rewrite to test missing elements and invalid dimensions without large allocations. |
| `structure/progress-1` through `progress-3`, `params-instances/instances-14` | Rewrite to exercise no progress, including a branch that consumes nothing. Preserve `progress-2`'s success when the terminator precedes any body execution. |
| `types/robustness-23`, `smoke/empty-arrays` | Rewrite the successful empty-array cases with the 1.0 shapes. Keep empty rows and zero-count success. |
| `work-budgets/*`, `pinned/idle-*`, `pinned/effort-*`, `pinned/budget-deferred-hard`, `pinned/dzn-effort-equal` | Retire the accounting tests, including their successful boundary cases. Preserve small checks, empty rows and catalog results as language cases. Exercise exhaustion in host tests. Test evaluation order without filling a counter. |
| `pinned/float-below-normal`, `pinned/float-underflow-to-zero` | Rewrite as successful subnormal and signed-zero conversions under the draft numeric rules. |
| `spec-examples/*` | Retire as a group under ADR 0020. Replace boundary examples in §§5–7, 9–10 and appendix B with examples of the retained language rules. |

These are hand-derived 1.0 outcomes, pending implementations. Add a
successful `matrix[0, 2147483648] int` case that retains both dimensions
without cells, plus negative and overflowing count expressions. The
[draft numeric cases](../../spec/1.0/cases.md#numbers-and-vocabulary)
cover exact decimal overflow and bigint growth. Keep integer-boundary
successes and arithmetic failures when rewriting their syntax. Reuse the
[progress and large-count candidates](../../spec/1.0/cases.md#progress-and-large-counts).

Retire `E-SPEC-NESTING`, `E-SIZE-LIMIT` and `E-BUDGET`. Retire `E-COUNT`
as well, since its set of failures changes. Under ADR 0020 §4, retained
count failures need fresh spellings registered with reproducing cases.
Never reuse a retired spelling for a resource stop or narrow it to the
remaining failures. Apply the same rule to numeric and export codes whose
meaning changes. This ADR registers no codes.

Test small size and work caps, cancellation and expired deadlines during
preparation, reading and rendering in each library. Include large empty
results, discarded instances and output prefixes. The suite should test
observable values and errors without requiring every evaluator to simulate
the same work.

## Points for the maintainer

- Confirm the proposed separation of language bounds, implementation maxima
  and caller controls, including finite defaults across the whole operation.
- Confirm the case dispositions and code retirements above. Exact defaults,
  metering units and API signatures belong to each implementation.
