# Errata

This log records corrections and clarifications of the frozen Iris 0.1
Language Specification. An erratum never changes what Iris 0.1 accepts or
rejects, which error it reports, or what data it produces. Where the text of
a chapter and an entry here disagree, the entry states what the text was
meant to say. [spec/README.md](../README.md#errata) describes how entries
are proposed and numbered.

Each entry names the section it affects, the correction or clarification,
and the conformance case that pins the behaviour. Where no case pins it,
the entry says so.

## E1. The differences in C.3 and C.4 are permanent

- **Date:** 2026-11-21
- **Sections:** [appendix C.3](appendix-c-differences.md#c3-exact-budget-arithmetic),
  [appendix C.4](appendix-c-differences.md#c4-dzn-floats-just-below-1e17)
- **Kind:** correction

Both sections call their difference temporary, say that the Gecode 6.5.0
bug is expected to be fixed before release, and say that the entry is to be
removed once the reference pin includes the fix. Iris 0.1 is defined by
Gecode 6.5.0 at commit `599f977b7855dba2a1a5f67db1892722372067d3`, and that
pin does not move. Read the notes as follows: both differences are
permanent parts of Iris 0.1, and neither entry will be removed. A later
Gecode release that fixes either bug does not change Iris 0.1.

The normative requirements of both sections are unchanged: exact budget
arithmetic, and the appendix B.3 rendering of the 50 floats with
99999999999999600 ≤ |f| < 100000000000000000.

**Pinned by:** C.4 by
`conformance/cases/0.1/spec-examples/appendix-b-dzn--dzn-float-precision-gap`.
No case pins C.3. Its difference appears only at sizes near 2³¹ leaves or
very large input, and the ordinary-sized cases in
`conformance/cases/0.1/spec-examples/10-work-budgets--*` agree with the
reference.

## E2. ADR 0016 ships in Iris 0.1

- **Date:** 2026-11-21
- **Sections:** [appendix C.5](appendix-c-differences.md#c5-direct-names-in-size);
  [ADR 0016](../../docs/adr/0016-size-lifts-like-count.md)
- **Kind:** clarification

ADR 0016 says that which language version label its change ships under is
left for later. It ships in Iris 0.1: the frozen Specification contains it
as appendix C.5 and in
[§8.12](08-expressions-and-checks.md#812-record-names-and-field-access).
In a check, a direct name in `size` lifts exactly as in `count`.

**Pinned by:**
`conformance/cases/0.1/spec-examples/08-expressions-and-checks--expressions-size-lifts`.

## E3. Parse-error lines are stated without Gecode's internals

- **Date:** 2026-11-21
- **Sections:** [§5.4](05-reader-specs.md#54-names), [§11.3.2](errors.md#1132-location-profiles)
- **Kind:** clarification

Two sentences explain a reported line by how Gecode 6.5.0 is built rather
than by what an implementation reports.

§5.4 says that reserved and discard definition checks "occur after
consuming the name", so the reported line may be the following token's
line. The requirement is: the reported reader-spec line of such an
`E-SPEC-NAME` is the line of the token after the defined name, which is
the name's own line when both share a line. Implementations need not
consume tokens in Gecode's order to report it.

§11.3.2 says that "`Interpreter::run` resets the reader-spec line before
`E-TRAILING-INPUT`". The requirement is: `E-TRAILING-INPUT` uses location
profile T, so its reader-spec location is null. `Interpreter::run` is the
reference implementation's function and places no requirement on others.

**Pinned by:** the §5.4 rule by
`conformance/cases/0.1/reader-specs/gecode-constants-line-after-name`, whose
defined name `gecode.x` is on line 1 and whose following token `:` is on
line 3, and which reports line 3. The §11.3.2 rule by
`conformance/cases/0.1/input/lexical-2` and
`conformance/cases/0.1/spec-examples/04-input--input-trailing`.

## E4. Unknown type names report the line after the parsed expression

- **Date:** 2026-11-21
- **Sections:** [§6.5](06-types-and-values.md#65-named-types-and-visibility),
  [§11.4](errors.md#114-parse-time-codes) (`E-SPEC-UNKNOWN-TYPE`)
- **Kind:** clarification

The Specification gives `E-SPEC-UNKNOWN-TYPE` profile P but does not say
which reader-spec line it reports. The requirement is: when a type position
does not begin with a base type, `alphabet`, or a visible named type, the
type is parsed as a range, so a complete expression is parsed as its lower
bound. When no `..` or `..<` follows that expression and the expression is
a name, possibly in parentheses, the reported line is the line of the token
after the complete expression. That is the name's own line only when the
two share a line. Gecode 6.5.0 behaves this way because `Parser::type` in
`gecode/instance/spec.cpp` calls `expr()` and then reports through `fail`,
which uses the line of `peek()`. Implementations need not parse in that
order, but must report that line rather than substitute the name's.

For example, this reader spec reports `E-SPEC-UNKNOWN-TYPE` at line 3, the
line of `y`, not line 1:

```iris
x: wrd

y: int
```

With parentheses, the expression ends at `)`, so the token after it decides
the line. This reader spec reports line 4, not line 2, where `)` is:

```iris
x: (wrd
)

y: int
```

**Pinned by:**
`conformance/cases/0.1/types/unknown-type-line-after-name` and
`conformance/cases/0.1/types/unknown-type-line-after-parens`, which hold
these two reader specs.
