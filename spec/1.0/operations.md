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
param limit: 1.. = Gecode.max_int
n: 1..limit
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

A **parameter** is an input to one file operation. Use a
token scalar reader with a fixed result type. A textual argument must
convert as one complete token. Typed arguments must have the result
type. To keep these equivalent, exclude adjustments, exact decimal reads and
index mappings on parameters. Reject unknown or duplicate arguments.
In declaration order take a supplied value or evaluate the default once
only when absent, then validate bounds and vocabulary. Defaults can see
earlier parameters and imported constants. A missing required argument
fails before input. Parameters never become fields by themselves.

## One file, several instances

Without `instances` the file describes one record. With it, read the
prefix once. Run the body once per instance in a fresh scope inheriting
that prefix. The selected record has the prefix fields followed
by that instance's fields. Reject name collisions. An optional count
requires exactly that many bodies and then exhaustion. Otherwise apply
the eof repetition and progress rules. The optional key path is resolved
in the completed record. It selects a string or int, possibly absent.
Resolve it without relying on checks in the instance, since a rejected
instance must still yield its key. A missing optional field gives no
key. A bad subscript is fatal.
A key never changes which statements execute.

```iris
count: line 0..
instances count key name {
  name: line word
  value: line int
  check value >= 0 at value "negative score"
}
```

For `2\n2\n7\nb\n-1\n`, selecting the string key `"2"` returns
`{"count":2,"name":"2","value":7}`. Selecting **ordinal 2** fails the check.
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
  rejected instance.

All three operations validate the whole file. Require exhaustion, then
resolve selection, then report any relevant rejection. A truncated
second instance invalidates a read of the first. A catalog need retain
only the entries of completed instances.

### Checks during a read

A false check outside `instances`, including in a shared prefix, fails
immediately. Inside an instance, save its first false check with its
witness. Skip every later check in that instance, even in nested readers.
Finish all reads and computed fields. Resume checking at the next
instance. For example, `check size(xs) > 0 "empty"` can guard a later
`check min(xs) >= 0 "negative"`. It cannot guard `let lo = min(xs)`
inside an instance. See [what a successful check establishes](values.md#what-a-successful-check-establishes).

Only a boolean false rejects an individual instance. Any input,
structure or evaluation error aborts the file, including an evaluation
error in a check. Never resynchronize after an error.

### Stopping early

A separate host **instance iterator** reads the prefix once and yields
one completed instance at a time in file order. Each item has its ordinal,
key if present and either the successful record or the first rejection.
Finish the body before yielding, including after a failed check. A fatal
error ends iteration without yielding the broken instance.

A caller can stop at the first matching seed. The unread tail might
contain a duplicate or be malformed. Only successful exhaustion verifies
the whole structure, any declared count and the absence of trailing
input. Even the last counted item needs a subsequent end test. Earlier
items remain valid individually if a later call fails. Backing storage
for a retained record must survive advancement.

## Failures and locations

Use these distinctions when assigning codes under
[ADR 0020](../../docs/adr/0020-conformance-cases-and-error-codes-across-versions.md).
These are meanings for review. A registered spelling requires a case.

| Class | Distinguish |
|---|---|
| Source | Invalid encoding, token, pattern or syntax, duplicate or unbound name, unknown library, incompatible type, unresolved variant arm, invalid context or competing labels |
| Caller | Wrong version, bad arguments, unavailable, missing or ambiguous selection |
| Input | Bad encoding, absent item, malformed token, unrepresentable value, bound violation, unknown symbol, unexpected literal, short or extra line content, missing sentinel, trailing input |
| Structure | Unknown, missing, repeated or out-of-order section, missing terminator, unknown variant, invalid or repeated key, no progress |
| Evaluation | Negative count, invalid dimension, bad subscript, division by zero, absent required value, overflow, nonfinite result, empty extremum |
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
only on failure. A fault evaluating that path is fatal. Otherwise use
the following deterministic witness.

1. Descend through the decisive operand of a short-circuit expression.
   In a failing `all`, keep the first failing element and descend into
   its predicate. A failing `any` has no single witness, so use the
   collection. A failed `distinct` selects the first repeated element.
2. Inside a failing `all`, prefer a direct operand path that depends on
   the current binder, including through a subscript. Otherwise use the
   failing element before an unrelated outer field. Thus a clue row
   whose sum exceeds the puzzle width points to that row. Outside a
   binder prefer a direct operand path, then a uniquely selected input
   value, then the current record. Break ties left to right.
3. Resolve subscripts with the current bindings. A binder carries its
   element's path. Projection and `flatten` preserve the original path.
   After dropping a missing elevation the first remaining value can
   still be `stations[1].elevation`. Keep the selecting field and
   enclosing binder indices as context.
4. Use the original token span for a selected input scalar and the start
   of a selected record or array otherwise. Empty records start at the
   cursor on entry. Keyed placement changes the path, never the span.
   A direct alias or a uniquely selected value such as the first minimum
   keeps its input location. For a computed total with several inputs
   use the defining record. A missing slot has no token to report.

For example, the depot check in [CVRPLIB](formats.md#cvrplib) first
selects `depots[0]`, which contains 1. Its comparison reads
`demands[0].amount`. On the [bad file](../../formats/cvrplib/cases/depot-demand/input.txt)
report that field at the 2 in `1 2`, with `depots[0]` as context. The
implementation need retain input locations only for paths a later check
can select.
