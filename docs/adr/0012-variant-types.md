# 0012. Variant types for values with several forms

## Status

Accepted for Iris 1.0, 2026-12-16.

## Context

WCNF clauses start with `h` or a weight. Taillard headers select two
matrix layouts. Token shapes such as `7` and `3-9` also need different
fields. Iris 0.1 uses words or competing sections arms and pads fields
that only one form reads. The [survey](../1.0-ideas.md#add-variant-types-for-values-with-several-forms)
found variants in 96 of 553 reader specs. The
[draft formats](../../spec/1.0/formats.md) exercise both token and line
selection without speculative body reads.

## Decision

### One selected record

`choice` produces one tagged record. Each arm has a distinct tag and a
record schema. Its captures precede its body's fields in declaration
order. An empty body gives a record with just the tag if there are no
captures. Fields belong to that record, so two fields can read the same
named choice without colliding.

A `type` can name a choice or any reader containing one. Choices compose
with arrays, nested records and nested choices under
[ADR 0022](0022-readers-and-data.md). Repetition yields an array of tagged
records, including an empty array with the full element schema. A selected
arm can contain further choices or arrays. There are no recursive readers
or forward references.

Check every expanded reader at each use, including unselected arms and
zero-count arrays. A named line choice still requires a physical line
boundary. A bounded line cannot contain an operation that starts another
line. Pattern captures must expand to scalar readers allowed in that
pattern. A choice, record or array cannot be a capture. Bodies use the
ordinary statements permitted by their enclosing input context.

A field shared by all arms with the same schema is available directly.
A field missing from some arms is optional when its value type agrees
wherever it occurs. For hard clauses `c.cost.weight` is absent. Across
soft 7, hard and soft 2, `clauses.cost.weight` gives `[7, absent, 2]`.
`sum(flatten(clauses.cost.weight))` gives 9. A known tag refines the
available fields. If the same field has incompatible types, first narrow
to a matching arm. An unknown field is a source error.
See [narrowing](../../spec/1.0/values.md#what-a-successful-check-establishes).

### Select, then validate

In `line choice { ... }` the token match and body share one line.
In `choice { line "size" => size { n: line int } }` the pattern takes
the entire header line and the body reads the next line. All explicit
patterns must agree on token or whole-line matching. A final `otherwise`
has no pattern. Follow the [boundary rules](../../spec/1.0/reading.md#alternatives).

1. Test literal labels and capture patterns together in source order.
   Match the entire token or trimmed line. Token patterns cannot contain
   whitespace or `rest`.
2. Match captures by spelling. Integer readers match signed ASCII digit
   sequences, decimal and float readers their numeric syntax, word readers
   any nonempty token and vocabularies their listed words. Ignore numeric
   bounds, precision and machine limits at this step.
3. Commit to the first match before conversion or validation. Convert,
   bind and validate captures left to right, then run the body once.
   Conversion, bound and body failures never retry another arm.
4. A final `otherwise` receives the untouched item when no pattern
   matches. Without it, report an unknown variant. End of input is a
   missing item even with a fallback. Inside a bounded line its end is
   the missing-item boundary. An open array at its end reads no element.

Require at least one arm and distinct tags. Reject identical patterns
after normalizing whitespace and replacing captures with their spelling
rules. Thus int and bigint captures with otherwise identical patterns
are duplicates, as are two differently bounded int captures. Broader
overlaps remain legal. A word pattern can mask a later numeric pattern.
With `"instance {id:int}"` before `"instance {name:word}"`, `instance 007`
selects integer 7. An overflowing ID fails in that arm. Reversing the
patterns returns the name `"007"`. Literal labels obey the same order.

### Hosts and output

Expose the selected tag and its record through dynamic access and
schema-derived views, following [the data contract](../../spec/1.0/data.md).

| Host | Variant representation |
|---|---|
| Rust | Enum alternatives carrying borrowed record views |
| C++ | Tagged alternatives over borrowed record views |
| Java | Sealed interface with an indexed record view for each alternative |
| Kotlin | Properties over the Java alternatives |
| Python | Tagged values with attribute and mapping access to the selected fields |
| TypeScript | Read-only discriminated union with the tag selecting the record fields |

Keep row or column storage internal. Borrowed payloads require the backing
data to remain alive and stable. Views borrow from the owned result. A later read cannot
invalidate that result. Document any copies at binding boundaries.
Generated class and accessor spellings follow host conventions.

Plain JSON writes `"$tag"` first, followed by the selected record's fields.
Absent optional fields are omitted. Canonical JSON uses the same value
and includes every arm's record schema in branch order, even for an
empty array or an unselected arm. See the
[JSON rules](../../spec/1.0/data.md#json).

For dzn, a simple choice becomes a MiniZinc record with a string `tag`
and the union of compatible scalar fields. Use optional fields when an
arm omits them. Reject a field named `tag`, incompatible field types or
unsupported shapes at export. See the [dzn subset](../../spec/1.0/data.md#dzn).

## Consequences

Authors describe each form's own fields without padding. Hosts can
inspect the tag or use compatible fields as optional values. Preparation
knows all possible shapes before reading. Lookahead needs at most one
token or line, subject to [host resource limits](0021-resource-limits.md).

The [candidate cases](../../spec/1.0/cases.md#variant-composition-and-exports)
cover composition and schema-based export failure. Existing ordered-choice,
WCNF and Taillard examples supply the dispatch evidence. They are design
predictions. Executable 1.0 conformance belongs to the later implementation.

## Alternatives considered

Flattening tags and padded fields into parallel columns loses record
boundaries and requires dummy values. Trial reads with rollback can hide
malformed input behind another arm. Requiring disjoint spellings would
exclude the useful integer-before-word order. These alternatives are
superseded by records and committed selection.
