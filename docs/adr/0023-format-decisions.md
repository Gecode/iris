# 0023. Decide what to read before reading the body

## Status

Accepted for Iris 1.0, 2026-12-16.

## Context

A short [PSPLIB row](../../formats/psplib/cases/missing-successor/input.txt)
must fail on that row. A [wrapped QAPLIB row](../../formats/qaplib/cases/wrapped-rows/input.txt)
must succeed. A [WCNF header](../../formats/wcnf/cases/top-beyond-64-bits/input.txt)
selects a dialect, and may give a number larger than any weight. Trying
several readers until one succeeds would make a malformed header look like
a different format. It would also require rolling back data and diagnostics.

## Decision

- A token reader can cross lines. `line` takes one physical line, even
  when empty. Use `skip blank lines` locally or `ignore blank lines`
  throughout. A bare line block contributes fields like a bare pattern.
- Choose by spelling. Test literals and captures on one token or line in
  source order. The first match commits, even if conversion, bounds or
  the body fail. An explicit fallback gets the untouched item. Prefix
  each whole-line pattern with `line`. Prefix the choice itself with
  `line` to confine a token choice and its body to one physical line.
- Infer section prerequisites from all references and check them at the
  header. Settle a default on first dependency or close. A later
  declaration is an error. For stricter order use `sections until`.
- Keep layout explicit. A matrix retains its dimensions with free tokens,
  strict rows or wrapped rows. `keyed` places records or values into an
  array by external key. Missing sparse entries are absent unless given a
  default. `many` keeps the supplied records in input order.
- Use the common type of the bounds for a numeric range. Unrestricted
  readers are `int`, `bigint` and `float`. Keep sign, comparisons,
  addition, subtraction and sums for big integers. Use binary64 for
  floating arithmetic and explicit conversions to integers. Read exact
  fractional quantities with `decimal places p` into integers and retain
  `p` in the field schema. Vocabularies yield text unless the author
  requests indices with a base.
- Test a terminator before the next element. A failed read cannot end
  a repetition successfully. Follow [0021](0021-resource-limits.md) for
  progress and resource stops.

## Consequences

This revises 0012–0015. See the [draft rules](../../spec/1.0/reading.md)
and [format readers](../../spec/1.0/formats.md). A reader may buffer
one token or line under a host limit. Literal labels permit direct lookup.
Overlapping patterns must preserve source order. For example, `7` and
`3-9` can select different arms without speculative reads of either body.
An author who puts a general word first can mask a later integer pattern.

## Alternatives considered

A mode that makes every read line-oriented needs escape hatches for
QAPLIB and DIMACS. An automatic fallback from a short row to a wrapped
one silently accepts a missing value. Buffering and sorting all sections
before reading them permits forward dependencies but loses the ability to
fail at the offending header and can require retaining the entire file.
