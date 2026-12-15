# 0022. A reader produces one value

## Status

Proposed, 2026-12-15. The first decision for the maintainer is whether a
record belongs in the data. If it does, should the same names work in a
check, an untyped lookup, a generated view and JSON? I recommend yes to
both.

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

Every named read statement and `let` contributes a field. Use `_` to check and
discard a read. A count such as `m: 0..` stays available even when
`steps: [m] Step` depends on it. Hiding fields based on use would let
a new check change the host API. A host can select just the fields it
needs.

A range inside brackets reads the count itself. `[0..] Step` consumes
one nonnegative integer and that many steps. `[m: 0..] 0..<m` uses that
count as the upper bound for each element. Like an iteration index, a name in
brackets belongs to the repetition. It adds no field. Use `[]` when
there is no count token and the input boundary determines the length.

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
  where the model can use them and has a fixed representation for ragged
  rows. Conversion may fail independently of reading.
- A check inside a block can fail before the next row is read. A check on
  a complete column runs once. Moving a check can change failure order.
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
