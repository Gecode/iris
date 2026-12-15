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

## Decision

### What a reader spec means

| Iris 0.1 rule | Recommendation for Iris 1.0 |
|---|---|
| Integer and float bounds (§3), checked arithmetic (§8) | Keep numeric domains and arithmetic errors in the language. `int` is signed 64-bit. A separate `bigint` has no language digit cap. Host constants and explicit ranges can impose narrower bounds. |
| Dimensions, repeat and skip counts, index bases up to 2³¹−1 (§§6–7) | Use nonnegative `int` for lengths, counts and zero-based indices. Require an index smaller than the selected length. Check arithmetic on external labels as on any other integer. |
| Array prefix products, matrix and alphabet cell counts up to 2³¹−1 (§6) | Drop the product bound. Each array has its own length. An explicit `n * m` in a reader spec still uses checked arithmetic. |
| No progress in an indefinite repeat or instance (§§7, 9) | Keep a language failure. Each successful body of an input-driven loop must advance the cursor. Check before starting the next iteration. Consuming an empty physical line advances it. Peeking or reaching end of input does not. Counted repeats may produce empty records. |
| Two parser counters up to 256 (§5.12) | Remove both. The implementation must bound recursion or use explicit stacks, including in checking, rendering and cleanup. |
| Idle work up to 2²⁰ and expression effort up to 2²⁰ + 16 times the input byte count (§10) | Retire both formulas, their charges, reset rules, failure positions and precedence. |
| Source size, token count, statements, strings and number of dimensions (§5.12) | Keep these free of additional language caps. The dzn rank cutoff (§B.5) is a rendering choice and the 100-byte excerpt (§11.1) is presentation. Neither restricts a read. |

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
| `types/robustness-9`, `params-instances/skipped-instances-13` | Retire the old upper bounds. Add a short input with a large legal count and a separate failure while skipping an instance. |
| `types/robustness-19`, `types/robustness-20`, `pinned/order-dimension-before-layout` | Rewrite to test missing elements and invalid dimensions without large allocations. |
| `structure/progress-1`, `structure/progress-3`, `params-instances/instances-14` | Rewrite to exercise no progress, including a branch that consumes nothing. |
| `work-budgets/*`, `pinned/idle-*`, `pinned/effort-*`, `pinned/budget-deferred-hard`, `pinned/dzn-effort-equal` | Retire the accounting tests. Reuse tiny versions of the expensive checks, empty rows and catalog traversals in host tests. Test evaluation order separately without filling a counter. |
| `spec-examples/*` | Retire as a group under ADR 0020. Replace boundary examples in §§5–7, 9–10 and appendix B with examples of the retained language rules. |

Retire `E-SPEC-NESTING`, `E-SIZE-LIMIT` and `E-BUDGET`. Retire `E-COUNT`
as well, since its set of failures changes. Test cancellation during parsing
and reading, bounded rejection of large empty results, and output limits in
each library. The suite should test observable values and errors without
requiring every evaluator to simulate the same work.
