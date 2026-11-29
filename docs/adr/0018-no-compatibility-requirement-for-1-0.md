# 0018. Iris 1.0 has no compatibility requirement

## Status

Accepted, 2026-11-14.

## Context

[ADR 0001](0001-language-and-package-versions.md) and
[PLAN.md §10.2](../../PLAN.md#102-compatibility-between-01-and-10) planned
Iris 1.0 to be compatible with Iris 0.1 by default. A valid 0.1 reader spec
would read the same data under 1.0 unless the 1.0 Specification listed the
change as breaking, every breaking change would have a mechanical rewrite in
`iris migrate` and a quick fix in the language server, and a reader spec could
state its version in a line whose absence meant the newest version an
implementation supports. How strong this promise should be was left open in
[§12](../../PLAN.md#12-decisions).

Iris 0.1 records Gecode 6.5.0 with its accidents: the deliberate differences
of the Specification's
[appendix C](../../spec/0.1/appendix-c-differences.md), the behavior pinned in
[appendix D](../../spec/0.1/appendix-d-pinned-details.md), and the Gecode
source lines behind each entry of the
[error code registry](../../spec/0.1/errors.md). The entries in
[1.0 ideas](../1.0-ideas.md) were collected under the compatibility
assumption, so they list irritations rather than redesigns. The Proposed ADRs
[0012](0012-variant-types.md) to [0015](0015-line-local-reads.md) each have a
"Compatibility" paragraph that shapes the design around 0.1 meanings. ADR
0013, for example, keeps `until eof` in a list as a sentinel expression
whenever any statement in the whole reader spec defines a value named `eof`.

A review on 2026-11-14 found that nothing said how strong the promise was, how
a reader spec selects a version, or what `iris migrate` guarantees.

## Decision

The maintainer decided on 2026-11-14 that Iris 1.0 has no compatibility
requirement with Iris 0.1 or Gecode 6.5.0. Gecode 6.5.0 was the starting
point. Every choice in 1.0 is judged on its merits: no construct is kept
because 0.1 has it, and none is changed only because it can be.

The decision covers the whole language: syntax, semantics, the data model,
canonical JSON, dzn output, and error codes.

It does not change Iris 0.1. `spec/0.1` stays frozen, corrections go to an
errata log and never change what 0.1 accepts, and the released 0.x packages
keep implementing Iris 0.1.

It does not decide whether packages read Iris 0.1 after 1.0, how a reader spec
or a host names a language version, or whether migration help is offered.
[ADR 0019](0019-reading-0-1-after-1-0.md) decides those rules.

## Consequences

The compatible-by-default rules of PLAN.md §10.2 are withdrawn. No 0.1 reader
spec is promised to read the same data under 1.0, and no rewrite is promised
for every change. This record withdrew the rule that a missing version line
means the newest version, because that default reads an unmarked 0.1 reader
spec by 1.0 rules. [ADR 0019](0019-reading-0-1-after-1-0.md) later accepted
that behavior: a 1.x package reads Iris 1.0 only, a 1.0 reader spec need not
declare its version, and a 0.1 reader spec is read as 1.0.

Gecode 6.5.0 is no oracle for 1.0 behavior. The 1.0 conformance suite needs
another way to stay honest, which the decision on how conformance cases and
error codes evolve has to give.

Every entry in `docs/1.0-ideas.md` is triaged on its merits, and the
[clean-slate critique](../1.0-critique.md) feeds the triage. The Compatibility
paragraphs of ADRs 0012 to 0015 no longer constrain their revision.

Holders of 0.1 reader specs bear the cost, among them Gecode 6.5 users who
move to Gecode 7. ADR 0019 weighs how much of that cost the project carries.

The consequence in ADR 0001 that implementations support both language
versions from 1.0 onward is reopened. ADR 0019 replaces it: the 1.x packages
read Iris 1.0 only. The
decision in [ADR 0003](0003-rust-reference-and-lossless-parser.md) that the
language version is a parameter of parsing remains. It becomes the seam
through which an implementation refuses a language version it does not know.

## Alternative considered

Compatible by default, as PLAN.md §10.2 had it. The maintainer rejected it,
because it would carry the accidents of Iris 0.1 and Gecode 6.5.0 into the
language of Gecode 7.
