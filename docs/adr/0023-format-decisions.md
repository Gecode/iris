# 0023. Decide what to read before reading the body

## Status

Proposed, 2026-12-15. Review together with [0022](0022-readers-and-data.md).
The choices for the maintainer are how much lookahead to allow, whether
to require section dependencies in the text, and how far to go beyond
machine integers. The [triage](../1.0-triage.md) records the release cut.

## Context

A short [PSPLIB row](../../formats/psplib/cases/missing-successor/input.txt)
must fail on that row. A [wrapped QAPLIB row](../../formats/qaplib/cases/wrapped-rows/input.txt)
must succeed. A [WCNF header](../../formats/wcnf/cases/top-beyond-64-bits/input.txt)
selects a dialect, and may give a number larger than any weight. Trying
several readers until one succeeds would make a malformed header look like
a different format. It would also require rolling back data and diagnostics.

## Decision

- Read tokens across lines by default. Give `line` exactly one physical
  line, even when empty. Use `raw` for its untrimmed contents. Confine
  pattern matching to the same boundary. A reader never borrows a token
  from the next line to finish a short row.
- Choose a variant by a literal token or a whole label line. An explicit
  fallback leaves the discriminator for its reader. A matching label
  commits. Use `sections` for labelled fields arriving in input order,
  with prerequisites inferred from field uses, one obligation per alias group, and
  defaults fixed on first use or close.
- Read a word from a finite vocabulary as text. Request indices
  explicitly, with a base, for either words or Unicode scalar values.
  A range is itself a checked signed 64-bit integer reader. Write
  `1..` for a positive count, `0..<m` for an index and `int` for an
  unrestricted integer. Brackets distinguish array lengths from
  element ranges. Request `bigint` explicitly
  for decimal integers needing equality, ordering or sums beyond that
  range. Use scaled integers for fixed decimal places. A host may supply
  typed constants by namespace. No solver participates in tokenization.
- Keep iteration local. Test a terminator at the cursor before the next
  element. On an unsuccessful read never try the next arm or return the
  prefix as a shorter array. Follow [0021](0021-resource-limits.md) for
  progress and resource stops.

## Consequences

This revises the proposals in 0012–0015. Their original examples document
the alternatives. The [draft rules](../../spec/1.0/reading.md) and
[format readers](../../spec/1.0/formats.md) give the combined proposal.
The lexer can dispatch on a fixed set of labels. A reader may buffer a
line, with a host limit. A wrong typed capture can identify the bad token.

A user needing mixtures such as `7` and `3-9` in the same position must
currently read a word or change the format. Arbitrary backtracking,
recursive grammars, general decimal arithmetic and radix conversion would
all introduce new failure and cost rules. Revisit if this excludes
important instances that cannot be handled by bounded token inspection.

## Alternatives considered

A mode that makes every read line-oriented needs escape hatches for
QAPLIB and DIMACS. An automatic fallback from a short row to a wrapped
one silently accepts a missing value. Buffering and sorting all sections
before reading them permits forward dependencies but loses the ability to
fail at the offending header and can require retaining the entire file.
