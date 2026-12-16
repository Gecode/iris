# Appendix A · Differences from Iris 0.1

This appendix is informative. The frozen [Iris 0.1
Specification](../0.1/README.md) defines 0.1. The preceding chapters define
1.0. Iris 1.0 has [no compatibility requirement](../../docs/adr/0018-no-compatibility-requirement-for-1-0.md)
with 0.1 or Gecode 6.5.0. A reader spec that both versions accept can read
different data. Review the input boundaries, resulting paths and checks
when moving a reader spec.

The maintainer [deferred `iris migrate`](../../docs/adr/0019-reading-0-1-after-1-0.md).
Use the worked comparisons here and the [thirteen format readers](formats.md)
as guidance. Released 0.x packages implement 0.1. The planned 1.x packages
implement 1.0 only, with no source version declaration or host version
selection. An old reader spec is interpreted as 1.0 if supplied to a 1.x
package. The 0.x line receives no fixes after 1.0.0; there is no maintenance
branch. This appendix promises neither a translator nor acceptance of old
syntax. Unpublished drafts can change without compatibility shims.

## Records replace implicit columns

In 0.1, repetitions publish their fields as columns. A record is not a
value. For example, the following historical 0.1 reader reads two pairs:

```text
repeat 2 {
  machine: int
  duration: int
}
```

On input `0 4 1 3`, the 0.1 data entries are `machine = [0,1]` and
`duration = [4,3]`. The caller must keep these columns paired. In 1.0,
write `steps: [2] { machine: int, duration: int }`. Its data is
`{"steps":[{"machine":0,"duration":4},{"machine":1,"duration":3}]}`.
The caller can index `steps[1].duration` or project `steps.duration`,
which gives `[4,3]`. A single field needs no record wrapper: `ids: [2] int`
on `5 7` gives `{"ids":[5,7]}`. Neither form unwraps a single element.

Nested repetitions retain every level. In [job shop](formats.md#job-shop),
`jobs.steps.duration` is an array of arrays. Empty jobs keep an empty row.
The [opening example](README.md#read-the-result-straight-from-the-reader-spec)
gives `[[4,3],[]]`, rather than requiring the host to infer grouping from
parallel columns. Record field order and array element types are known before
input, including for empty arrays. An explicit matrix also keeps its width
when it has no rows. Ordinary arrays of arrays remain ordinary arrays.

## Read fields, compute fields, bind local calculations

In 0.1, `let total = sum(values)` defines a data entry. In 1.0,
`let total = sum(values)` is local; `total = sum(values)` exposes a field.
Given `values: [0..] int`, input `3 4 5 6` followed by the latter statement
gives `{"values":[4,5,6],"total":15}`. With `let` it gives only
`{"values":[4,5,6]}`. Change a caller that previously looked up a computed
column, or explicitly keep that field with `=`.

Every named read remains a field. In `n: 0..` followed by `xs: [n] int`,
n is visible in the result. Use `xs: [0..] int` when only the array needs
the count. On `2 5 7` this gives `{"xs":[5,7]}`. In contrast, `xs: [] int`
reads through end of input and gives `{"xs":[2,5,7]}`. `[n]` uses an
existing int value; `[0..]` reads a count. A reader name is not a count.
`_` discards a read or capture after validating it. It cannot name a
parameter, local calculation or reusable reader. There is no `store _` form.

Bindings are immutable and local to their block. Duplicate names in one
scope fail preparation; inner scopes can shadow outer names. A named
`type` can name any reader, including records, arrays, choices and line
readers. Its bounds use the bindings at each use, rather than evaluating
the type once at its declaration. Recursion and forward references fail
preparation. See [PSPLIB](formats.md#psplib) for reusable readers.

## Checks use ordinary values and explicit quantifiers

Iris 0.1 can lift a check over repeat records implicitly, and some names
change meaning between a record and its whole column. Iris 1.0 evaluates
each check once where written. A check inside a repeated reader runs once
per element. An outer check uses an explicit binder when needed.

For steps with machine IDs `[0,0]`, a check inside the job,
`check distinct(steps.machine) "machine used twice"`, fails on the second
ID. To check several jobs from outside, write
`check all(j in jobs: distinct(j.steps.machine)) "machine used twice"`.
The caller and the check use the same paths. Review every formerly lifted
check instead of copying its text mechanically.

Conditions have type bool. `true` and `false` are literals. Names, calls,
types and shapes are checked even in branches that input never selects.
There is no truthiness, implicit numeric promotion or mixed numeric
comparison. Aggregates visit one array level; nested sums need nested
binders or explicit `flatten`. `size` measures immediate elements, and
strings count Unicode scalar values. `min` and `max` fail on empty arrays.
Short-circuit `&&` and `||` demand only the operands they evaluate.

## Absence keeps its position

Iris 0.1's partly defined columns can lose rows or fail during column
construction. Iris 1.0 describes optionality in the schema. `present(x)`
tests presence; a use requiring an absent value fails at that use. Projection
preserves every position. With elevations 12, absent and 0,
`stations.elevation` is `[12,absent,0]`. Plain JSON writes
`[12,null,0]`. `sum(stations.elevation)` fails, while
`sum(flatten(stations.elevation))` gives 12. An absent record field is
omitted in plain JSON; zero, false, empty text and empty arrays remain.

`flatten` removes one layer according to the declared element type. For
optional rows `[[1,2],absent,[]]`, one call gives `[[1,2],[]]`; two give
`[1,2]`. Successful checks can strengthen public types using the fixed
[narrowing rules](values.md#what-a-successful-check-establishes). A direct
unfiltered check of every element's presence strengthens that element
field, even for an empty array. A check of one index or a filtered subset
does not. Narrowing never changes which layer `flatten` removes. Changing
a check can change generated host types.

## Physical lines are explicit boundaries

The old fixed array declaration and list forms become composable readers.
`[3] int` reads three tokens across lines. `line [3] int` requires all three
on one physical line. `[3] line int` requires three lines. A blank line is
a line: `rows: [] line [] int` on `4 8\n\n15` gives
`{"rows":[[4,8],[],[15]]}`. With `line [2] int`, a short row fails at its
own boundary rather than taking a value from the next row. See
[QAPLIB](formats.md#qaplib) and [TSP with time windows](formats.md#tsp-with-time-windows).

Switching from token mode to line mode finishes the partly consumed line
first. `n: 1..` followed by `rows: [n] line [2] int` on
`2 9\n1 2 3\n` fails on 9. With `[n] [2] int`, the same input gives
`{"n":2,"rows":[[9,1],[2,3]]}`. Reader names retain these boundary
requirements; wrapping a named line reader in another line fails preparation.

`raw` and `chars` require a bounded line and preserve spaces and tabs.
`chars` returns Unicode scalar values, with no implicit padding or stripping.
`line chars "roygbv" as indices from 0` reads `obbvb` as `[1,4,4,5,4]`.
Without the mapping it returns letters. `one of` likewise returns text unless
an index mapping is stated. The old alphabet type is replaced by these
readers; see [Sudoku](formats.md#sudoku).

Use `skip blank lines` locally or the file setting `ignore blank lines`.
The latter cannot coexist with a blank-delimited repetition. `[until blank]`
requires a delimiter even after the last group. `[until blank or eof]`
accepts end of input between complete elements. On `A\n\nB\n`, groups
of raw lines succeed only with the latter form and give `["A"]` then
`["B"]`. Neither form accepts a partly read final element.

## Settings, patterns and choices

Settings and parameters precede executable statements. Settings occur once;
`format` comes first when present. Input splitting uses spaces, tabs, LF and
CRLF plus explicit scalar separators. A lone CR is data. Source rejects NUL.
An initial input BOM is ignored while original byte offsets are retained.
Comment and stop prefixes apply at physical line boundaries, including before
raw lines. There are no inline comments, local comment skips, `tokens`
setting or `ignore trailing` escape from whole-file validation.

Bare line patterns and bare line blocks add their fields to the enclosing
record. Naming one adds a record level. Both DIMACS headers in
[Patterns](reading.md#patterns) give `{"vars":3,"n":2}` on `p cnf 3 2`.
Adding `header:` gives `{"header":{"vars":3,"n":2}}`. Pattern padding,
capture boundaries and committed conversion follow the 1.0 rules rather
than 0.1's numeric-prefix scanning and current-value reference forms.
`expect` matches a complete token. Use explicit readers for material that
the old `find` or arbitrary line skips bypassed. [DIMACS CNF](formats.md#dimacs-cnf)
uses a line header followed by clauses whose tokens can cross lines.

A `choice` returns a tagged record. Test token or line spellings in source
order; commit to the first match. A selected conversion, bound or body failure
never retries. Thus `"instance {id:int}"` before
`"instance {name:word}"` maps `instance 007` to numbered ID 7, but an
out-of-range integer fails instead of becoming a name. An explicit fallback
starts at the untouched item. Compatible fields unique to some arms are
optional. [WCNF](formats.md#wcnf) uses this to keep a missing hard-clause
weight distinct from soft weight zero. Plain JSON uses `"$tag"`.

`line choice` bounds the complete token choice and its selected body to one
line. A `line` pattern on an arm consumes a whole header line, leaving the
body to read subsequent lines. These are different boundaries. All explicit
patterns in one choice use the same matching mode. [Taillard](formats.md#taillard)
uses line patterns to select its flow-shop and job-shop dialects.

## Sections, keys and matrices

Sections contribute named fields in declaration order. Aliases share a field
and occurrence count. `optional`, `many`, defaults and `required when` state
the allowed occurrences. A `many` field keeps supplied rows in file order.
Duplicate single arms fail before reading their payload; they are fatal even
in an instance. A malformed selected capture cannot become an unknown line.
The old `last` modifier is replaced by explicit section boundaries.
The width and columns aliases in [nonogram](formats.md#nonogram) share one
occurrence count, so supplying both is a duplicate.

Dependencies follow references in the entire arm reader, even in an unchosen
branch or a zero-count repetition. A dependent header fails immediately when
its prerequisite is missing. Defaults settle at the first dependent header
or at close. A declaration after settlement fails even if its value agrees.
In [TSPLIB](formats.md#tsplib), an omitted matrix packing defaults to
`FULL_MATRIX` at `EDGE_WEIGHT_SECTION`; a later `COMMENT` is legal but a
later `EDGE_WEIGHT_FORMAT` is not. A conditional obligation is checked at
close. A missing terminator precedes missing arms.

Dense `keyed` readers place rows by their input key and require each legal
key once. Sparse keyed sections leave absent positions or fill defaults.
Reject a duplicate or invalid key before its payload. The four-node colouring
input with supplied weights 2, 3 and 2 gives `[2,3,1,2]` under a default of
1; without it the third slot is absent. `many` gives three records instead.
There is no map type. See [DIMACS colouring](formats.md#dimacs-graph-colouring) and
[CVRPLIB](formats.md#cvrplib).

`matrix[r,c]` explicitly distinguishes a matrix from nested arrays. Free,
strict and wrapped rows have different boundary rules. Layout vocabularies
map file words to full, lower or upper orders by rows or columns, optionally
including the diagonal. Packed matrices must be square. Omitted diagonals
are positive zero, without applying the element's bounds or adjustment.
This replaces a layout string interpreted without a declared vocabulary.

## Exact numbers and checked arithmetic

Iris 1.0 has int, bigint, float, bool and string values. Numeric range
readers infer their conversion from like-typed bounds. `1..` reads int,
`1n..` bigint and `-1e9..1e9` float. `0..1.0` fails preparation. There is
no `num` promotion based on a later token. Input integers remain decimal;
sign and leading zeroes do not change their value. An int adjustment uses
`subtract` after checking the original value. A sentinel is converted and
tested before bounds or adjustment. `1 3 -01` with
`[until -1] 1..3 subtract 1` therefore yields `[0,2]`.

The exponent operator is removed; write the supported arithmetic explicitly.
For minimum int modulo −1 the result is mathematical zero, while division
still overflows. The signed minimum int is directly spellable as
`-9223372036854775808`; the positive magnitude alone is outside int.
Int arithmetic remains checked signed 64-bit arithmetic. Bigint provides
exact sign, comparisons, addition, subtraction and sum. Counts and indices
stay int. Multiplication, division and remainder on bigint are deferred.
In [WCNF](formats.md#wcnf), two weights of 9223372036854775807 sum to
18446744073709551614. Both JSON forms and dzn encode every bigint as a
canonical decimal string, including small values.

Binary64 arithmetic rounds after each operation, with ties to even. Sum
runs left to right from positive zero. Subnormal values and signed underflow
to zero are legal; nonfinite results and division by zero fail. Checked
`floor`, `ceil` and `round` return int. `round` breaks exact halves away from
zero, so −2.5 gives −3. This changes 0.1's float arithmetic restrictions.

`decimal places p` reads exact fixed-unit quantities as int. It never uses
a float or rounds away digits. With p = 1, `36.6` and `36.60` both give
366; `36` gives 360; `36.65` fails. Direct fields retain places in their
schema; computed totals do not infer units. The six [bin packing](formats.md#bin-packing)
triplet sizes sum to 2000 tenths, exactly twice their capacity of 1000.

## Parameters, libraries and complete files

Parameters declare a fixed token scalar reader and never add result fields.
Only absent arguments evaluate defaults, in declaration order. For
`param divisor: int = 0` and `param count: 0.. = 6 / divisor`, supplying
count 1 skips that division. Omitting both fails before reading. This
reverses 0.1's eager default evaluation. Unknown and duplicate arguments
fail; there is no special `instance` parameter.

Hosts register immutable scalar libraries at preparation. Qualified names
resolve directly, with ordinary lexical shadowing. `Gecode.max_int` comes
from an explicitly supplied Gecode library rather than a lexer-specific
`gecode.int_max`. Portable `library` declarations contain literal constants
only. Missing namespaces and members fail before input. No imports, search
paths or callbacks are part of the language.

`read`, `read_all` and `catalog` validate the complete file before returning.
Select by zero-based index or typed key separately. An int key never falls
back to an index; a digit string remains a string. The 0.1 ordinal started
at one and could stop before later instances. For three instances A, B and
C with shared count 3, index 1 and key `"B"` select the same complete B
record, including that count. Read-all returns the three records in file
order, each including shared fields. Catalog returns their indices, optional
typed keys and first check rejections. An ambiguous key fails selection.

Only a false check rejects an individual instance. Save its first rejection,
skip later checks in that instance, and finish reads and calculations.
Reading A can succeed when B is rejected. Read-all then fails on B, while
catalog lists its rejection. A truncated C aborts all operations even after
B's rejection. A calculation such as `min([])` remains fatal, including
after a rejected check. A shared-prefix rejection is immediate.

## Owned results, exports, diagnostics and limits

The caller owns the result. A later read or destruction of the reader cannot
invalidate it. Views borrow from that result; there is no live instance
cursor. Dynamic access and generated views use the same schema and successful
check guarantees. Bulk access exposes shape and documents copies. Checked
narrowing reports the first offending path without turning a successful
read into an input failure.

Canonical JSON replaces 0.1's flat `entries` with a recursive schema and
data. It preserves empty shapes, optionality, variant alternatives, decimal
places and matrix dimensions. Plain JSON writes matrices as rows and omits
absent record fields. dzn uses native scalar records and simple choices;
choices have a string tag and optional compatible scalar fields. For nested
repetitions, columns share one offsets array per repeated level. Offsets
`[0,2,2,3]` keep an empty middle job without unpairing machine and duration.
Bigint stays string-valued. Unsupported shapes and generated-name collisions
fail before output, even for an empty value. See [the consumers](data.md#dzn).

Structured errors distinguish source, caller, input, structure, evaluation,
check and export failures. Paths include field names and zero-based indices;
instance indices are separate. Spans use original UTF-8 byte offsets, with
one-based lines and byte columns. Indexed selection, projection, flattening
and keyed placement retain the original input token. An explicit `at` path
can select a witness. Wording and terminal excerpt width are presentation
choices. The [registry](errors.md) maps retired and retained 0.1 codes;
retained spellings keep their meaning.

Resource stops and I/O failures are separate from language errors. The CLI
and editor enable finite limits by default; library callers opt in.
Implementation maxima still apply. The old relative budget formulas do not
define 1.0. A reader that finishes must give the same answer regardless of
limits. Counts and lengths use nonnegative signed 64-bit integers. Open
repetitions must advance. A declared count alone is no reason to allocate
that many cells or to predict a missing token before examining actual input.

General functions, recursive rules, enum classes, arbitrary matrix layouts,
speculative parsing, general optional prefixes, general decimal arithmetic,
and executable or versioned libraries are deferred. Complex variants,
optional collections and nested matrices remain outside the dzn subset.
The language does not promise portable ordering of multiple editor errors.
