# 0022. A reader produces one value

## Status

Accepted for Iris 1.0, 2026-12-16.

## Context

The [graph reader](../../formats/dimacs-col/dimacs-col.iris) has to put
`distinct(node)` in an `if`. Inside a check, `node` would mean one node.
The [job shop reader](../../formats/jobshop/jobshop.iris) has names for
jobs and steps, but the host gets two matrices. The host must know which
indices belong together. [F8](../gecode-7-example-friction.md#f8-records-arrive-as-columns)
describes the C++ cost. Neither problem needs a new check function.

## Decision

Use three ideas throughout the language.

1. A **reader** consumes input at the cursor and produces one value.
   A field binds that value. A block reads in order and yields a record
   of its fields. The outermost block works the same way.
2. **Repetition** makes an array of the value the inner reader produces.
   Repeating an integer yields integers, repeating a block yields records,
   and repeating a list yields arrays. A line boundary changes where the
   reader may read, leaving its value alone.
3. An **expression** consumes no input. Its type and the meaning of its
   names are independent of who asks for the result. Selecting a field
   across an array projects a column, preserving each array level.
   Iteration in a predicate needs an explicit binder.

```text
containers: [] line int
check size(containers) >= 3 "need three IDs"
```

With a record per line, write `containers: [] line { id: int }`.
Now `containers[2].id` and `containers.id[2]` select the same integer.
Adding a second field leaves both paths valid. No field is silently
unwrapped. The scalar form solves the one-column case without an extra
name. A host that needs only the length asks for the length of the array.

A named read `x: R` adds a field. A computed field `x = e` and a local
binding `let x = e` each evaluate an expression once without reading.
The read and the computed field appear in the result. The local name
stays in scope only. All three bindings are immutable.
Use `_` to check and discard a read. A count such as `m: 0..` stays
available even when `steps: [m] Step` depends on it. There are no local
reads. A host can select just the fields it needs.

A range inside brackets reads the count itself. `[0..] Step` consumes
one nonnegative integer and that many steps. Only the array goes into
the result. If a step uses the count as a bound, give it a field as
above. Use `[]` when the input boundary determines the length.

A `type` names any reader, including a line or a repetition. Its input
requirements still apply at each use. A name inside brackets always
denotes a value. Even if `type Count = 0..` exists, `[Count]` cannot
silently consume a token.

Projection preserves positions, including absent fields. `flatten`
removes one declared layer, dropping absent elements or joining arrays.
An expression that needs a missing value fails at that use. Infer a small
set of facts about presence, tags and values. Publish the stronger type
where these rules guarantee it for every successful result. Include
direct, unfiltered `all` checks of element presence. A test of only one
index or a filtered subset cannot strengthen the entire column.

Only a false check rejects one instance. Skip its remaining checks,
finish its reads and calculations, and resume checks in the next instance.
Evaluation errors always abort. Ordinary selection validates the whole
file. So do catalog and read-all. Select by zero-based index or typed
key. Read-all returns a plain array of the same records, each with its
shared fields, or reports the first rejection after validation. The
caller owns the result. Views borrow from it. Subsequent reads have
independent storage.

Resolve and type-check the whole reader spec up front,
including empty repeats, absent fields and unselected alternatives.
Use the same schema for the reader, builders, generated views and encoders.
The [draft](../../spec/1.0/README.md) gives the rules, including how a
multi-instance file yields one record per selection.

## Consequences

- A typed host can iterate records without constructing an object graph.
  Each native implementation may store columns or rows. A column can be
  strided. Contiguous access has a separate contract.
- JSON preserves record names and array boundaries. dzn handles records
  where the model can use them. Nested repetitions share offsets across
  their columns, even when every row happens to have the same length. Conversion may fail independently of reading.
- A check inside a block can fail before the next row is read. A check on
  a complete column runs once. Moving a check can change failure order.
  Report the original token when a check singles out one input value,
  including through projection, indexing, keyed placement and `flatten`.
- This replaces the 0.1 rules on lifting, `as` and `each`, including
  [ADR 0016](0016-size-lifts-like-count.md) for 1.0 only. Migration needs
  human judgement wherever the intended grouping is unclear.

## Alternatives considered

Grouping handles only would leave the CLI and dynamic callers guessing.
Keeping both global columns and records would require duplicate names and
a collision rule for two lists of points with fields `x` and `y`.
Returning only explicitly exported fields adds a second list of names to
simple formats. Reserving an underscore prefix silently changes the
interface on rename. Forcing rows or columns into the public contract
would decide a performance question the caller need never encounter.
