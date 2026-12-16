# 0025. Public contracts at publication

## Status

Accepted for Iris 1.0, 2026-12-16.

## Context

Programs depend both on a package and on the names and types generated
from a reader spec. A change to a narrowing rule can break those programs
without changing a function signature in the package. The
[API inventory](../api-surface.md) describes the packages and the cost
of evolving their [builders](../builders.md).

## Decision

Develop against the intended 1.0 interfaces now. Until publication we
can change them freely, updating the current examples and consumers
together. No compatibility shims or change histories between drafts
are required. The following guarantees start at publication.

- Stabilise the documented reader, data, typed access and error APIs in
  Rust, C++, Java, Kotlin, Python and TypeScript. This includes preparing
  a reader spec, selecting or listing instances, accessing records and
  projections, and inspecting structured failures. Error codes remain
  open to additions under [ADR 0020](0020-conformance-cases-and-error-codes-across-versions.md).
- Maintain the command names, options, exit statuses and documented
  machine-readable output of the CLI. Keep the versioned schema and
  driver contracts. Human messages, excerpts and presentation can evolve.
- For an unchanged reader spec and library declarations, preserve generated
  public names, types, nesting and presence guarantees. Cover `iris gen`
  views, Rust's `iris!`, Java's `@IrisSpec`, its `iris.root` option and
  generated public handles, record components and accessors. Changing
  the reader spec itself can change those types.
- Parser internals, storage layout, generated helper code and source
  formatting are implementation choices. Publishing an implementation
  crate does not make all its internals part of the reading API.
- Decide builder stability **separately for each language** after trying
  its 1.0 builder. Exercise reader construction, typed use, diagnostics
  and generated examples with the format library. Record the decision
  and any opt-in mechanism before publishing that builder. No tier is
  assigned yet. The data and generated interface guarantees apply
  independently of how the reader spec was written.

## Consequences

A breaking change to these public contracts after publication requires
a new major version. Check generated clients as well as package APIs.
For example, changing a required field to an optional one in a generated
job shop view can break a solver even when the JSON on its inputs stays
identical. Keep release checks for that consumer separate from tests of
the generator's internal layout.
