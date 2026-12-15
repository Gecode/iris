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
| `let x = e` | None | Evaluate e once and bind field x |
| `_: R` | Run all of R including its checks | No binding or field |
| `type T = R` | None | Name a scalar or block reader for later use |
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
references or recursion. Check line-only operations at use sites.
Every named read statement and `let` defines a field, including a count
used only to read another field. Only a read, including a capture or section arm,
can use `_` to discard its result. Parameters, names bound inside brackets
and expression binders are in scope without adding fields.

The outermost block yields a record too. An unassigned pattern statement
adds its captures directly to that block. Section arms add fields to the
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

A field may be optional. `present(x)` accepts an optional path. Only use
its value on a path guarded by that test, for example on the right of
`present(x) && ...` or `!present(x) || ...`. The same rule holds for
`v is tag` and fields specific to that tag. A variant field with the
same name, type and optionality in every arm is always accessible.
Guards narrow the tested path in the true arm of an `if`, in the body
of a filtered aggregate and through short-circuit evaluation. A prior
`check` gives no such guarantee, since catalog can continue after a
failed check. Comparing schemas includes names, order, optionality, tags
and shape kinds, excluding validation bounds and run-time lengths.

For `a: array of record { steps: array of record { duration: int } }`,
`a.steps.duration` is an array of arrays of integers. It preserves empty
rows and order. The equation

```text
a.steps.duration[i][j] == a[i].steps[j].duration
```

holds whenever the indices exist. Projection distributes over array
levels, never through an optional field. Projecting an optional field
would require an array of missing values and is rejected. An explicit
binder can filter records first. Indexing costs no copy. Paths in the
language use zero-based indices even for one-based labels in the file.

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
  Defer binary float arithmetic and sums.
- `scaled p` reads a decimal directly into an `int` in units of
  10 to the power −p. The literal p is 0 through 18. Append zeroes to
  the fractional part up to p places. Reject extra places, exponents
  and overflow. `scaled 1` reads both `36.6` and `36`, returning 366
  and 360. Bounds, arithmetic, JSON and dzn use those integers. Include
  the unit in a field name when it is not obvious to a caller.
- Operands have the same type. No promotion, truthiness, implicit
  string conversion or equality by rounding. A float reader accepts
  integer text by explicit choice of that reader. Integer expressions
  never become floats because one input happened to contain a dot.

An integer range is a reader. Its bounds are int expressions. The
result always has type `int`.

| Reader | Accepted integers |
|---|---|
| `int` | All signed 64-bit integers |
| `lo..` | At least lo |
| `..hi`, `..<hi` | At most hi, or strictly below hi, respectively |
| `lo..hi`, `lo..<hi` | From lo through hi, or from lo up to but excluding hi |

For example, `[n] 1..n` reads n integers, each between 1 and n.
An open end imposes no extra bound. Do not compute `hi - 1` for an
exclusive bound, since hi can be the minimum integer.

Other numeric readers name their conversion explicitly, for example
`float in -1e9..1e9`, `bigint >= 1n` and `scaled 1 > 0`. They accept
a one-sided comparison or `in` followed by a two-ended range. Bounds
have the result type. Evaluate the supplied bounds from left to right,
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
| `distinct(a)` | Whether a one-dimensional array of scalars has no equal pair |
| `sum(a)` | Left-to-right checked sum of int or bigint elements, zero of that type if empty |
| `min(a)`, `max(a)` | First least or greatest ordered scalar, failure if empty |
| `all(x in a: p)`, `any(x in a: p)` | Stop at the first deciding boolean, respectively true and false on empty input |
| `sum(x in a where p: e)` | Add e for each element satisfying p, in order, without forming a new array |

Aggregates other than `size` on a direct argument take one array level.
Use nested binders for nested sums. The binder ranges over immediate
elements or matrix rows. The optional `where` filter works with `sum`,
`all` and `any`. Its predicate runs before the body, even if the body
would fail on a rejected element. Check the types of **all** expressions,
including skipped ones, before reading. Arithmetic faults arise only in
expressions actually evaluated. No expression changes its scope or
iteration rules inside a check.
