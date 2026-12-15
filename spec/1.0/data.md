# Data that hosts can use

## The interface

A host can inspect the schema, iterate fields in declaration
order, access a field by name, index an array, project a field, distinguish
absence from emptiness and inspect a variant tag. A generated view adds
typed names. Both routes reach the same values. No consumer has to
reconstruct records by zipping columns or infer types from the first row.

Use the [success guarantees](values.md#what-a-successful-check-establishes)
for dynamic schemas and generated types alike. An unconditional
`check present(title)` makes title required on success. A conditional
check on only one path leaves it optional. A rejection carries a
diagnostic and no typed record.

For [job shop](formats.md#job-shop) the following are API sketches.
The goal is that the loop is ordinary host code. Generated names may
follow host conventions. Own the data for as long as a borrowed view lives.

```python
for job in data.jobs:
    for step in job.steps:
        schedule(step.machine, step.duration)
```

```cpp
for (auto job : data.jobs())
  for (auto step : job.steps())
    schedule(step.machine(), step.duration());
```

A dynamic caller can follow `data["jobs"][0]["steps"][1]["duration"]`.
A bulk caller can request `jobs.steps.duration` and get a rank-two
projection. The rows have one common length in this reader spec.
Neither indexing nor projecting requires building a second copy.

| Host | Record and variant view | int, bigint |
|---|---|---|
| Rust | Borrowed structs, enum of payloads, Option | i64, an exact big integer with decimal access |
| C++ | Borrowed accessors, tagged alternatives, optional | int64_t, owned or borrowed canonical decimal digits with sign |
| Java | Indexed views, sealed interface, explicit presence | long, BigInteger |
| Kotlin | Properties over Java views, nullable optional fields | Long, BigInteger |
| Python | Attributes plus mapping access, tag, absent key | int for both |
| TypeScript | Read-only objects, discriminated union, optional property | bigint for both, checked conversion to number |

Strings are Unicode, floats are binary64 and booleans are native. Every
host should support scalar and bulk **checked narrowing**, reporting
the first offending path and target range. A read is still successful
if a later conversion fails. Offer row iteration and dimensions for
matrices, a contiguous numeric view when available, and an explicit
copy otherwise. For a rectangular projection expose shape and strides.
Ragged rows use ranges. Python and WebAssembly bindings should transfer
a column at a time for bulk access. A view cannot outlive or be invalidated
by reuse of the backing storage. Document when crossing a boundary copies.

## JSON

Plain JSON is for people and host interchange. Write records as objects,
omit absent fields, preserve empty records and arrays, and write a variant
as a record with `"$tag"` first. The dollar sign is unavailable in
identifiers. Emit arrays in index order and matrices as arrays of rows.
An absent array element is `null`. Thus a missing name and weights
12, missing and zero give `{"weights":[12,null,0]}`. No element shifts.
Strings, booleans and ints use JSON strings, booleans and integer tokens.
Big integers use canonical signed decimal **strings**, with zero written
as `"0"`. A generic JavaScript JSON parser can round large int tokens.
Use the typed API or a lossless parser for that range.

For conformance, wrap the same data with the language version and its
schema. A record is an ordered list of pairs. `optional`, `array` and
`matrix` wrap an element schema. A variant maps each tag to a record
schema in branch order, using the same ordered pair list. Scalar schemas
are their value type names, except that an exact decimal read uses
`{"type":"int","places":1}` for tenths, and likewise for other scales.
The value is an integer in both encodings. For example, a direct read
of `36.60` in tenths gives 366. A computed total has schema `"int"`.
Include matrix dimensions in the canonical
value, even when its rows are empty. For example, a 0 by 3 matrix and
a ragged array with a single empty row give

```json
{
  "iris": "1.0",
  "schema": {"record": [
    ["cost", {"matrix":"int"}],
    ["notes", {"optional":"string"}],
    ["ids", {"array":{"array":"int"}}]
  ]},
  "data": {"cost":{"shape":[0,3],"rows":[]}, "ids":[[]]}
}
```

The schema distinguishes an empty array of records from an empty
array of ints. Encode finite floats using a shortest round-trip decimal,
keeping negative zero. Compare decoded values by schema, including the
binary64 sign of zero, ordered schema pairs and dimensions. Insignificant
JSON whitespace, escapes and object order do not affect comparison.
This proposal needs its own schema before becoming the driver contract.

## dzn

Choose a translation once from the schema. Validate all names before
writing. Preserve names that are valid nonreserved MiniZinc identifiers.
Reject other names and collisions with generated names. No special case
for a single field. The initial export subset is deliberately smaller
than the read language.

- Give each top-level field its own assignment. Keep scalar values,
  records of scalars and arrays of either in native MiniZinc form.
  For example, `nodes = [(x: 3, y: 4)];` preserves `nodes[1].x`.
  Use `<>` for an absent optional scalar, including in an array.
- Export a matrix as `array2d(1..r, 1..c, [...])` in row order.
- When a repeated record contains another repetition, split that
  collection into columns. Join path components with underscores.
  Each repeated level below the first gets **one** `_offsets` array
  shared by all its columns. Append the number of preceding elements
  for each parent in order, then the final total. Flatten children in
  that order and apply the same rule recursively. For unnamed inner
  arrays use `_values` for the child path. Thus `clauses: [] [until 0] int`
  produces `clauses_offsets` and `clauses_values`. Keep independent
  top-level collections in native form when possible.
- Emit int as decimal, bool as lowercase, float as a round-trip decimal
  with a decimal point and at least one fractional digit, string as a
  quoted MiniZinc string with backslash, quote and control escapes.
  Index mappings and exact decimals are already ints.
- For unsupported shapes such as variants, bigint, optional collections
  or nested matrices, fail export with the first unsupported schema
  path, even if this particular value would fit. A host may project
  supported fields before export.

### Job shop

The [opening example](README.md#read-the-result-straight-from-the-reader-spec)
exports `n`, `jobs_m`, `jobs_steps_offsets`, `jobs_steps_machine` and
`jobs_steps_duration`. The offsets are `[0,2,2]`. In a one-based model,
job j occupies `offsets[j]+1..offsets[j+1]`. Equal neighbours give an
empty range. Offsets are counts, independent of the base of machine IDs.

The [library reader](formats.md#job-shop) has a name and two counts
outside the jobs. Even though every job has the same number of steps,
its [unnamed instance](../../formats/jobshop/cases/jsplib/input.txt)
uses exactly the same columns.

```minizinc
name = <>;
n_jobs = 3;
n_machines = 3;
jobs_steps_offsets = [0, 3, 6, 9];
jobs_steps_machine = [0, 2, 1, 1, 0, 2, 2, 1, 0];
jobs_steps_duration = [3, 2, 4, 2, 1, 3, 4, 3, 2];
```

This model prints the pairs in their original jobs.

```minizinc
opt string: name;
int: n_jobs;
int: n_machines;
array[int] of int: jobs_steps_offsets;
array[int] of int: jobs_steps_machine;
array[int] of int: jobs_steps_duration;
solve satisfy;
output [show(name) ++ "\n"] ++ [
  show([(jobs_steps_machine[k], jobs_steps_duration[k])
        | k in jobs_steps_offsets[j] + 1 .. jobs_steps_offsets[j + 1]]) ++ "\n"
  | j in 1 .. n_jobs
];
```

### Other shapes

These assignments compile together under MiniZinc 2.11.0 with the
matching model below. This tests the data syntax. Solver-specific
integer ranges remain the host's concern.

```minizinc
steps = [(machine: 0, duration: 4), (machine: 1, duration: 3)];
clauses_values = [1, -3, 2, 3];
clauses_offsets = [0, 3, 3, 4];
distances = array2d(1..2, 1..2, [0, 4, 7, 0]);
```

```minizinc
array[int] of record(int: machine, int: duration): steps;
array[int] of int: clauses_values;
array[int] of int: clauses_offsets;
array[int,int] of int: distances;
constraint assert(steps[2].duration=3 /\ clauses_offsets[3]=3 /\ distances[2,1]=7, "unexpected");
solve satisfy;
```

The [MiniZinc Language Specification](https://docs.minizinc.dev/en/stable/spec.html)
defines record literals and array constructors. Agreement on that syntax
does not establish support in every solver or older MiniZinc release.
