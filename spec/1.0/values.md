# Values and expressions

## The semantic model

A **reader** starts with bindings and a cursor and either fails or returns
one value and the advanced cursor. The cursor may stay put for an empty
result. An **expression** sees only bindings. It cannot consume, rewind,
probe input, mutate a value or perform I/O. A **statement** executes at its
position in a block. It can read, bind, check or configure subsequent
reading. Its effects are visible only as specified below.

A **binding** associates one name with an immutable value. A **field** is
a binding that also occurs in the resulting record. A **schema** is the
ordered description of the possible result, determined before any input
or parameter values are supplied. A **path** selects a value by field
names and zero-based indices. A **projection** selects the same field
from every record in an array.

| Form | Effect on input | Effect on bindings and data |
|---|---|---|
| `x: R` | Run reader R once | Bind its value as field x |
| `x = e` | None | Evaluate e once and bind field x |
| `let x = e` | None | Evaluate e once and bind a local name |
| `_: R` | Run all of R including its checks | No binding or field |
| `type T = R` | None | Name any reader for later use |
| `check e "message"` | None | Require a true boolean |
| `{ ... }` | Execute statements in order | Return a record in source order |
| `[n] R` | Evaluate n and run R that many times | Return an array, even for zero or one |
| `[0..] R` | Read a nonnegative count and run R that many times | Return the array of elements |
| `if e then R else S` | Run only the chosen reader | Return its value, both arms have the same schema |

Read a block left to right with a fresh scope extending the enclosing one.
A name becomes visible after its definition. A declaration cannot use
itself. Reject duplicate names within a scope. An inner scope can shadow
an outer binding. The right side still sees the outer binding. Reader
names, library namespaces and values share a scope. A named reader
uses bindings visible where defined, including an enclosing iteration's
values. Execute its body and evaluate bounds at each use. No forward
references or recursion. Check the expanded reader at every use.
For example, `type Path = [0..] Point` reads its own count each time.
Given `type Row = line [n] int`, `line Row` contains a nested line and
is a source error. Where a scalar is required, a name must denote one.
Every named read defines a field, even a count used only by another
reader. A computed field `x = e` is visible on the same terms. A local
`let x = e` is available in scope and absent from the result schema.
All bindings are immutable. Reject `let x: R` and assignment to an
existing name in the same scope. Only a read, including a capture or section arm,
can use `_` to discard its result. Parameters, iteration indices
and expression binders are in scope without adding fields.

The outermost block yields a record too. A bare line pattern or line block
adds its fields directly to the enclosing record. Section arms add fields to the
same block in declaration order. No other statement silently adds fields.
A missing optional field has a place in the schema and no value. An
empty array, an empty string, zero and a record with no fields are all
present values.

## Types and shapes

The scalar value types are `int`, `bigint`, `float`, `bool` and `string`.
A record has distinct, ordered fields. A variant has distinct tags, each
with a record schema. An array has a single element schema. A matrix
has two dimensions and a scalar element type. Indexing it once selects
a row. Each matrix value retains its dimensions even for zero rows.
Ordinary nested arrays can be ragged. There is no implicit rectangularity
test. A matrix and an array of arrays have different schemas.

A field or array element can be optional. `present(x)` tests whether
a path has a value. A use that needs a value tests for presence at that
point and fails if absent. This includes arithmetic, comparisons and
array dimensions. A skipped use demands nothing. A direct alias such
as `let copy = x` preserves absence. Testing `present(copy)` tests the
same value as `present(x)`. A missing field differs from a bad index,
which fails even inside `present`. An unknown field is
always a source error. A name absent from a record schema is unbound,
and selecting a field of a scalar is a type error at the field name.

For a variant, a field available in only some arms is optional when
its underlying schema agrees wherever it occurs. For example, a hard
clause has no weight. Its `cost.weight` is absent. Projecting across
soft 7, hard and soft 2 yields `[7, absent, 2]`. A field in every arm
is required if required in each. A known tag selects its arm's schema.
If the field has incompatible types, narrow by tag before accessing it.
A name found in no arm is always a source error.
Schema equality compares names, order, optionality, tags, decimal
places and shape kinds. It ignores validation bounds and run-time lengths.

## Projection and flattening

For jobs with arrays of steps, these paths select the same value.

```text
jobs.steps.duration[i][j] == jobs[i].steps[j].duration
```

Project through any number of arrays. Preserve order and every position,
including empty rows. A missing record or field gives an absent position.
Selecting a field never concatenates rows. Indexing uses zero-based
positions even for one-based labels. Neither operation requires a copy.

`flatten(xs)` removes one layer according to the **declared** element
type of xs, before any narrowing. For optional elements keep each
present value once. Otherwise the elements must be arrays. Concatenate
them in order. The result is an array in both cases.

| xs | `flatten(xs)` | `flatten(flatten(xs))` |
|---|---|---|
| Optional integers `[12, absent, 0]` | `[12, 0]` | Type error |
| Optional rows `[[1, 2], absent, []]` | `[[1, 2], []]` | `[1, 2]` |
| Rows of optional integers `[[12], [], [absent, 0]]` | `[12, absent, 0]` | `[12, 0]` |

Thus `sum(stations.elevation)` requires every elevation. Write
`sum(flatten(stations.elevation))` to total just the known elevations.
The first call on optional rows keeps the same meaning even if a check
has established that every row is present.

## Numbers

- `int` is signed 64-bit. Arithmetic is checked at each operator.
  Division truncates toward zero. Remainder has the dividend's sign and
  is zero for the minimum integer modulo −1. Division of that pair
  overflows. Both operations fail for a zero divisor. Unary minus on the
  literal magnitude 9223372036854775808 forms the minimum integer.
- `bigint` is an exact signed decimal integer. A literal ends in `n` in
  the reader spec, never in the input. Allow sign, comparison, addition,
  subtraction and sum. No multiplication, division, indexing or size
  operands of this type. A running sum can grow by one digit at a time.
- `float` is finite IEEE 754 binary64, converted with round-to-nearest,
  ties-to-even. Permit subnormals and underflow to signed zero. Reject a
  result that rounds to infinity. Preserve the sign of zero on input
  and unary minus. Zeros compare equal. Permit ordering and equality.
  Evaluate `+`, `-`, `*` and `/` with the same rounding after **each**
  operation. Division by either zero and any nonfinite result fail.
  Sum in order from positive zero. No reassociation or fused operations
  that change an intermediate result or failure.
- `floor(x)`, `ceil(x)` and `round(x)` convert a float to an int, rounding
  down, up and to nearest respectively. For `round`, exact halves go
  away from zero. Thus `round(2.5)` is 3 and `round(-2.5)` is −3.
  Fail if the mathematical integer is outside the signed 64-bit range.
- `decimal places p` reads decimal text exactly as an `int` in units of
  10 to the power −p. The literal p is 0 through 18. Pad the fractional
  part with zeroes or discard only trailing zeroes beyond p. Reject
  exponents, rounding and overflow. Never convert through a float.
  With `type Tenths = decimal places 1`, both `36.6` and `36.60` give
  366, `36` gives 360 and `36.65` fails. Bounds and arithmetic use these
  integers. Retain `places` on directly read fields through aliases and
  array elements. A computed field gets no inferred scale.
- Operands have the same type. No promotion, truthiness, implicit
  string conversion or equality by rounding. A float reader accepts
  integer text by explicit choice of that reader. Integer expressions
  never become floats because one input happened to contain a dot.

A numeric range is a reader. Infer the conversion from the common type
of the supplied bounds. Require at least one bound and reject mixed
types. An endpoint can be an expression. `lo..hi` includes both ends,
`lo..<hi` excludes hi. An omitted end imposes no extra bound. Never
compute `hi - 1` for an exclusive bound.

| Reader | Type | Meaning |
|---|---|---|
| `1..` | int | Positive integer |
| `0..<m` with int m | int | Zero-based index below m |
| `..0` | int | Nonpositive integer |
| `1n..<9223372036854775808n` | bigint | Positive weight below 2⁶³ |
| `-1e9..1e9` | float | Coordinate in the closed interval |

Use `int`, `bigint` or `float` without bounds. An exact decimal reader
can append a comparison or `in` with a two-ended integer range, for
example `decimal places 1 > 0`. Evaluate bounds from left to right,
then any adjustment, on entry to the scalar reader.
An empty interval accepts no ordinary value. It is useful for zero nodes,
and constructing an empty array of that type succeeds. `subtract k` on
an int checks the file value first, then subtracts the int k with overflow
checking. Omitting it performs no arithmetic. The sentinel rule is in
[Reading](reading.md).

## Expressions and checks

Use the precedence of [the grammar](grammar.lark), highest first for
selection, unary operators, products, sums, a single comparison, `&&`,
then `||`. Evaluate left to right, short-circuiting the last two.
`!` requires a boolean. `true` and `false` are booleans. Equality takes
like scalars. Order takes like numbers or strings in Unicode scalar order.
No comparison of records or arrays. A subscript must be an in-bounds int.

| Expression | Result |
|---|---|
| `size(a)` | Number of immediate elements, rows for a matrix, Unicode scalar values for a string |
| `distinct(a)` | Visit scalars in order, returning false at the first repeat and true at the end |
| `sum(a)` | Left-to-right checked sum of numeric elements, zero of that type if empty |
| `min(a)`, `max(a)` | First least or greatest ordered scalar, failure if empty |
| `all(x in a: p)`, `any(x in a: p)` | Stop at the first deciding boolean, respectively true and false on empty input |
| `sum(x in a where p: e)` | Add e for each element satisfying p, in order, without forming a new array |

A built-in function with the wrong number or form of arguments is a type
error at its name; any other function name is unbound.
`size` needs only the length. `distinct`, `sum`, `min` and `max` demand
each scalar when visited, in order. Thus `distinct` on `[2,2,absent]`
returns false and on `[2,absent,2]` fails at the second position.
Aggregates other than `size` on a direct argument take one array level.
Use nested binders for nested sums. The binder ranges over immediate
elements or matrix rows. The optional `where` filter works with `sum`,
`all` and `any`. Its predicate runs before the body, even if the body
would fail on a rejected element. Check the types of **all** expressions,
including skipped ones, before reading. Arithmetic faults arise only in
expressions actually evaluated. No expression changes its scope or
iteration rules inside a check.

## What a successful check establishes

Determine the declared shape first. Then track facts on paths through
the reader spec. For example, suppose a file can omit a title and a count.

```iris example
id: complete-header
operation: read
--- spec
sections until "DATA" {
  optional title: "Title:" rest
  optional n: "Count:" 0..
}
let complete = present(title) && present(n)
check complete "need a title and a count"
xs: [n] int
--- input
Title: X
Count: 0
DATA
--- expected data
{"iris":"1.0","schema":{"record":[["title","string"],["n","int"],["xs",{"array":"int"}]]},"data":{"title":"X","n":0,"xs":[]}}
```

At top level, the count is available when the array starts. The host
gets a required title and count. The local `complete` adds no field.
Inside `instances` a false check leaves the array read running. If n is absent, that read aborts the file.
The next **check** can still rely on both facts because it runs only
when every earlier check on its path passed.

Use the following rules to derive the same public types before input.

1. Track a binding and its fixed field paths, including literal indices, as
   [Facts about one element](#facts-about-one-element) describes.
   Follow direct aliases and named boolean tests, also those of a field
   that a bare `line { ... }` adds to the enclosing record. Use the adjusted
   value of a read. Record presence from `present(x)`, a tag from
   `v is tag`, equality to a literal and integer bounds from comparisons
   with integer literals, including on `size(xs)`, as
   [Integer bounds](#integer-bounds) describes. A comparison that
   completed on a direct scalar path, or on `size` of a direct path,
   establishes the presence of that path on both outcomes. A value is present only if every value on its path is, so
   `present(v.a)` records the presence of v too. Reverse comparisons when
   the literal is on the left. False comparisons contribute their
   complements.
2. Negation exchanges the true and false paths. For `a && b` assume a
   while testing b. For `a || b` assume its negation. Combine facts
   along each path and keep only common guarantees where paths meet.
   Apply these rules to conditional readers and filters too. After
   sections close, a known true `required when` condition implies
   presence, which is a fact as well and can make another such condition
   true. Match the condition after resolving aliases or use the
   recorded facts: presence, tags, literals and bounds. Match it when its
   sections close and at each later check in the same record, also one in a
   bare `line { ... }`. For [TSPLIB](formats.md#tsplib), knowing
   `metric == "EXPLICIT"` guarantees weights. Having weights alone
   says nothing about the metric.
3. A check adds its true facts to subsequent execution where failure
   ends reading. Inside an instance keep those facts for subsequent
   checks and successful results only. Reads and computed fields
   must remain safe to execute after rejection. After `check v is cap` in
   an instance, `x = v.limit` therefore has its type without the check: x is
   absent in a rejected instance whose arm has no `limit`, `[v.limit] int`
   aborts the file there, and a `limit` with different types in several arms
   stays a type error. The facts of a check end with the record in which it
   stands: after `r: { check present(x) "need x" }` the x of the enclosing
   record is optional as before. Put the check after r to make x required.
   What a check says about the fields of its own record shows in the type of
   that record. A fact about an iteration is local too. Apply guarantees of the element reader to its
   element schema, never to the enclosing scope after a repetition.
   Conversely `check present(rows[0].x)` tells us about that one row.
   Facts from several checks count together: `check present(x)` and then
   `check n > 0` make the condition `present(x) && n > 0` true, as one check
   of both does.
   A direct, unfiltered `check all(r in rows: present(r.x)) "missing x"`
   makes x required on every element, just as a check inside the
   element reader would. This holds for an empty array, without proving
   any element exists. A filtered check covers only its subset and
   cannot strengthen the column. `flatten` still uses the declared type.
4. At each successful exit make guaranteed fields required and restrict
   a known variant to its tag. A computed field whose expression is a path
   has the type of the value at that path: what its reader guarantees, and
   what the facts at the end of the record tell. The check can come before
   the field or after it, and name the path or the field. If the path goes
   through arms whose readers guarantee different things, only what they all
   declare holds. So `x = v` and `check v is cap`,
   in either order, leave x the arm cap alone. An index into an absent array
   fails, so `x = xs[0]` is an `int` in every result, also where xs is
   optional. The x of rule
   3 is an `int` in the result, although it can be absent while the
   instance is read. Retain ordinary scalar types. Bounds
   can justify omitting a run-time test. They introduce no host
   subtypes. Additional proofs may optimise execution only. Preserve
   the first failure and its location.

No general theorem proving is required. In particular keep checks for
presence, indices, overflow and empty extrema whenever needed. Adding
or removing a check can change a generated API.

### Facts about one element

A path can select an element with a literal index: an int literal, also after
minus signs or in parentheses, or a library constant. `rows[0].x` is such a
path. `rows[k].x` is none, whatever is known of k. Presence, tags, literals and
bounds on such a path serve later conditions and expressions as those on
other paths do. After `check rows[0] is cap`, `rows[0].limit` has the type that
the arm cap gives it, and a condition `rows[0] is cap` is true.

A fact about every element holds for each element that a literal index selects.
After `check all(r in rows: present(r.x)) "missing x"`, the value `rows[0].x`
is present. A literal index after a projection selects from the array that the
projection goes through, so `rows.x[0]` is the path `rows[0].x`. If it goes
through several arrays, the first index belongs to the outermost one.

All elements of an array share one type, which a fact about one of them leaves
unchanged. The fact shows in a computed field that names the element or a value
inside it, before or after the check. The array itself is present if one of
its elements is.

```iris example
id: first-row-present
operation: read
--- spec
rows: [2] {
  sections until "." {
    optional x: "X" int
  }
}
first = rows[0]
check present(rows[0].x) "need the first x"
sections until eof {
  required when present(rows[0].x) cost: "COST" int
  required when present(rows[1].x) fee: "FEE" int
}
--- input
X 3
.
.
COST 4
--- expected data
{"iris":"1.0","schema":{"record":[["rows",{"array":{"record":[["x",{"optional":"int"}]]}}],["first",{"record":[["x","int"]]}],["cost","int"],["fee",{"optional":"int"}]]},"data":{"rows":[{"x":3},{}],"first":{"x":3},"cost":4}}
```

### Integer bounds

A comparison of an int or a bigint with a literal of its type bounds the
value. One side is a direct path, or `size` of a direct path, and the other
the literal. Minus signs before the literal belong to it, and a library
constant counts as the literal of its value. The values are integers, so `n > 0`
bounds n from below by 1, and its complement bounds n from above by 0.
`n == 3` does both, by 3.

Along a path of execution the tightest lower and upper bounds hold. Where
paths meet, the weaker of the two lower bounds holds, and the weaker of the
two upper bounds, if both paths have one. Thus `n == 1 || n == 2` bounds n
by 1 and 2. A comparison of the same path or size with a literal is decided
when it has one value for all integers within the bounds.

| Known | Decided | Open |
|---|---|---|
| `n > 0` | `n >= 1`, `n != 0` and `!(n < 1)` are true, `n == 0` is false | `n > 1`, `n == 1` |
| `!(n > 0)` | `n <= 0` is true, `n == 1` is false | `n == 0` |
| `n >= 0 && n < 2` | `n < 5` is true, `n == 2` is false | `n == 1` |
| `n > 0 && n < 2` | `n == 1` is true | |
| `size(xs) >= 2` | `size(xs) > 1` is true | `size(xs) == 2` |

```iris example
id: bound-requires-arm
operation: read
--- spec
n: 0..
check n > 0 "need a job"
sections until eof {
  required when n > 0 cost: "COST" int
  required when n > 1 link: "LINK" int
}
--- input
1
COST 7
--- expected data
{"iris":"1.0","schema":{"record":[["n","int"],["cost","int"],["link",{"optional":"int"}]]},"data":{"n":1,"cost":7}}
```

Nothing else bounds a value. In particular these do not:

- the range of the reader, as in `n: 1..`, and the range of `int`;
- a comparison with another value or a parameter, as in `n > m`, and one
  of a computed value, as in `n - 1 >= 0`;
- an inequality, which excludes its literal alone, so `n >= 0 && n != 0`
  leaves `n > 0` open. Where paths meet, an inequality holds only if both
  establish it with the same literal;
- a comparison of a name bound to `size(xs)`, as in `let k = size(xs)`,
  which is a value of its own and bounds no `size(xs)`.

### Contradictory facts

No value satisfies `k < 3 && k > 5`, so no successful result passes that
check. The types still depend on what it establishes, as in the schema of an
array without elements. The first recorded fact decides:

- Facts are recorded in the order of evaluation. Those of an earlier check
  come before those of a later one, those of an enclosing scope before those
  of an inner one, and those of a before those of b in `a && b` and `a || b`.
- A tag, equality, inequality or bound that the facts recorded before it
  decide to be false contradicts them and adds nothing. After `k < 3`, the
  bound of `k > 5` is thus dropped: `k < 4` is true and `k > 4` is false. After
  `check v is cap`, a later `check v is free` leaves v the arm cap alone. So
  does a later check outside the record that has v as a field and the first
  check in it.
- Equality with an integer literal is three facts, the equality and the two
  bounds, and each of them counts by itself. After `k != 3`, the condition
  `k == 3` leaves `k == 3` false but bounds k by 3 on both sides.

The facts of one condition are first combined along `&&` and `||` and then
recorded. So `n > 0 || n > 1` bounds n from below by 1, although its second part
is tested only where n is at most 0.
