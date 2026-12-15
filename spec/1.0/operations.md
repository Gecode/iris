# Checking, reading and listing

## Prepare once

A package reports its language version. A request for another version
is a usage error, following [ADR 0019](../../docs/adr/0019-reading-0-1-after-1-0.md).
Parse the reader spec, resolve all names and validate its types, line
contexts, labels and dependencies. Derive a schema before opening input.
A tool may continue after a source error for editing purposes. A broken
reader spec can never be executed.

```iris
use Gecode
param limit: int >= 1 = Gecode.max_int
n: int in 1..limit
values: [n] int
```

A **library** is a named immutable table of scalar constants registered
by the host when preparing a reader spec. `use Gecode` imports the
namespace, never bare names. The example needs an int named `max_int`.
The host can register it directly from its headers. A portable text
representation for tools is a sequence such as

```text
library Gecode
const max_int: int = 2147483646
```

One library declaration, then unique `const name: type = literal` lines
using scalar value types, including signed numeric literals. No nested
imports, file search, callbacks or execution. The intrinsic namespace
`iris` supplies `min_int`, `max_int`, `min_float` and `max_float`
(the finite extremes, minimum negative). Reject duplicate namespaces,
missing imports and unknown members before reading. Supply the same
library text to generators, tools and drivers. Reader specs cannot open
files. The portable format library needs no host constants.

A **parameter** is an input to one read or catalog operation. Use a
token scalar reader with a fixed result type. A textual argument must
convert as one complete token. Typed arguments must have the result
type. To keep these equivalent, exclude adjustments, scaled reads and
index mappings on parameters. Reject unknown or duplicate arguments.
In declaration order take a supplied value or evaluate the default once
only when absent, then validate bounds and vocabulary. Defaults can see
earlier parameters and imported constants. A missing required argument
fails before input. Parameters never become fields by themselves.

## One file, several instances

Without `instances` the file describes one record. With it, read the
prefix once. Run the body once per instance in a fresh scope inheriting
that prefix. The selected record has the public prefix fields followed
by that instance's fields. Reject name collisions. An optional count
requires exactly that many bodies and then exhaustion. Otherwise apply
the eof repetition and progress rules. The optional key path is resolved
in the completed record. It selects a string or int, possibly absent.
A key never changes which statements execute.

```iris
private count: line int >= 0
instances count key name {
  name: line word
  value: line int
  check value >= 0 at value "negative score"
}
```

For `2\n2\n7\nb\n-1\n`, selecting the string key `"2"` returns
`{"name":"2","value":7}`. Selecting **ordinal 2** fails the check.
The catalog has two entries, with keys `"2"` and `"b"`, the latter
carrying the rejection. A digit string is never tried as an ordinal.

- **Read** selects by one-based ordinal or exact typed key. With no
  selector require exactly one instance. Reject an absent match and
  an ambiguous key. Repeated keys remain listable by ordinal. A wrong
  selector type or key selection without a key declaration is a caller
  error. A read of a rejected selection returns its first failed check.
- **Catalog** takes no selector. List every ordinal, present key and
  first failed check, in input order. A zero-count file lists nothing.
- **Read all** returns the records in order, failing on the first
  rejected instance. This is a semantic operation. A host may expose
  iteration, with successful completion known only at file end.

Use one rule for all three. Within an instance remember the first
false check, including its witness, and finish the body. The next
instance starts clean. A false check in a single ordinary read without
`instances`, or in the shared prefix, fails immediately. Structural,
conversion and expression failures anywhere are fatal. Never attempt
resynchronization. An early match cannot excuse malformed later input.
Require exhaustion, then resolve selection, then report any relevant
rejection. This costs a full scan even for the first ordinal. A caller
that only wants a catalog need retain no completed record after extracting
its key and rejection.

## Failures and locations

Use these distinctions when assigning codes under
[ADR 0020](../../docs/adr/0020-conformance-cases-and-error-codes-across-versions.md).
These are meanings for review. A registered spelling requires a case.

| Class | Distinguish |
|---|---|
| Source | Invalid encoding, token, pattern or syntax, duplicate or unbound name, unknown library, incompatible type, unguarded access, invalid context or competing labels |
| Caller | Wrong version, bad arguments, unavailable, missing or ambiguous selection |
| Input | Bad encoding, absent item, malformed token, unrepresentable value, bound violation, unknown symbol, unexpected literal, short or extra line content, missing sentinel, trailing input |
| Structure | Unknown, missing, repeated or out-of-order section, missing terminator, unknown variant, invalid or repeated key, no progress |
| Evaluation | Negative count, invalid dimension, bad subscript, division by zero, arithmetic overflow, empty extremum |
| Check | A well-typed condition returned false |
| Export | Unsupported schema, name collision or unrepresentable output value |

Host resource stops and I/O failures remain separate. Input order is
execution order. Within a scalar read, evaluate bounds, locate the item,
convert, test the sentinel if applicable, check range, then adjust.
For extra input report the first extra item. For a missing item use the
zero-width gap at the bounded line end or logical end. On a structural
failure the source span covers the responsible keyword or label. On an
evaluation failure it covers the failing operator or subscript.

Record a class, precise reason, reader-spec span where applicable,
input span where applicable and a path of names and indices. Include
the instance ordinal separately. Spans are half-open UTF-8 byte offsets
from zero in the original text. Display one-based line and byte column.
Use a window around the offending scalar when displaying a long line.
Excerpt width, wording and terminal cell widths are presentation choices.

For a failed check resolve an explicit `at path` in the check's scope
only on failure. Otherwise use the following deterministic witness.

1. Descend through the decisive operand of a short-circuit expression.
   In a failing `all`, keep the first failing element and descend into
   its predicate. A failing `any` has no single witness, so use the
   collection. A failed `distinct` selects the first repeated element.
2. In a comparison prefer a direct path operand on the left, then one
   on the right. Resolve subscripts with the current bindings. A binder
   carries the path of its element. Do not select an index expression
   instead of the field it indexes. Keep enclosing binder indices as
   context. Fall back to the innermost retained element, then the
   current record. For computed values use the defining record's start.
3. Use the original token span for a selected input scalar and the start
   of a selected record or array otherwise. Empty records start at the
   cursor on entry. Keyed placement changes the path, never the span.
   A private binding may appear in a diagnostic even though it cannot
   be selected in the data.

For example, the depot check in [CVRPLIB](formats.md#cvrplib) first
selects `depots[0]`, which contains 1. Its comparison reads
`demands[0].amount`. On the [bad file](../../formats/cvrplib/cases/depot-demand/input.txt)
report that field at the 2 in `1 2`, with `depots[0]` as context. The
implementation need retain input locations only for paths a later check
can select.
