# Spec builders

This guide is the design brief for **spec builders**: APIs that construct a
reader spec in host-language code instead of in `.iris` text. Every
implementation gets one: Rust, Python, C++, Java, Kotlin, and TypeScript.

People ask for builders to get type safety. A misspelled entry name or a
wrong value type should fail when the program is compiled, or when its
type checker runs. It should not wait until data is read. Builders also
bring the host language's abstraction to reader specs: a function can
produce a fragment, and a loop can produce fields.

The Rust builder exists, as the `gecode-iris-build` crate re-exported by
`gecode_iris::build`; it builds Iris 1.0 reader specs, and its section below
is compiled as a test. The
Python builder exists too, as the `gecode_iris.build` module, and its section
shows its API. So does the TypeScript builder, the `gecode-iris/build` entry
point, whose jobshop example runs as a test. The C++, Java, and Kotlin builders exist as well, each tested in its
implementation. The principles are the part to follow. Each implementation
chooses final names in its own idiom, and its API guide on the site documents
them. [PLAN.md §8.15](../PLAN.md#815-spec-builders)
gives the deliverables and the milestone.

## Principles

### 1. A builder writes a reader spec

A builder emits Iris text for one language version. It then parses and
checks that text with the implementation's ordinary `Spec::parse`. The
result is the same `Spec` type a text spec produces, plus typed handles.
Every builder also returns its text (`source()` or the language's
equivalent). The text can be saved as a `.iris` file, run with `iris read`,
opened in the playground, or shown to the agent skill.

Text is the contract because it already is one. The Specification defines
it, the conformance suite tests it, and every implementation parses it. A
shared syntax-tree format for builders would be a second contract between
implementations. It would need its own tests and would drift. A reader spec
is small, so printing it and parsing it again costs nothing that matters.

It follows that:

- Builders add no semantics. Each builder construct prints to exactly one
  syntactic form of the language version. There are no builder-only
  features and no shortcuts past the checker.
- A builder never reimplements name resolution, typing, or the static
  checks. `build()` runs the implementation's checker, and its errors are
  the language's errors with the language's codes.
- A builder covers the whole language version. A construct the builder
  cannot express makes the builder incomplete, so builders get no raw-text
  escape hatch.
- The same calls give byte-identical text. That supports snapshot tests,
  caching, and diffs. Builders print one statement per line with two-space
  indentation, as `iris fmt` does. They add only the parentheses that
  precedence requires.

### 2. Typed handles name result fields

Every statement that defines a result field, a named read or a computed
field `name = expr`, returns a **typed handle**. A handle carries the
field's result path, value type, depth, and whether it can be absent. It
serves two purposes:

- In the builder it is an expression. It prints as the name Iris resolves
  from where it is used: the field itself inside its record, and a
  [projection](../spec/1.0/values.md#projection-and-flattening) such as
  `jobs.steps.duration` outside, as in Iris itself.
- After reading it is a key into the data. `data.get(handle)`, or the
  language's indexing form, returns the host type for that value type,
  depth and presence. It cannot fail on a name or a type, unless the handle
  belongs to another reader spec.

A `let` local, a parameter and a comprehension binder are expressions but
not handles, since they are not in the result. A typed parameter handle
also sets the parameter: `params.set(limit, 3)` formats the value as the
[parameter rules](../spec/1.0/operations.md#prepare-once) expect.

The same handle types also serve typed views generated from text specs
(see [Type safety for text specs](#type-safety-for-text-specs)). The typed
data layer is shared, and builders are one way to obtain handles.
Rust's handle type is `gecode_iris::handle::Field`, which views and `iris!`
import from the data API; `gecode_iris::build` re-exports the same type.

**Depth is the number of arrays the path crosses.** A field declared in a
block inside `[n]` and `[m]` has depth 2, plus one for each array prefix of
its own reader. The handle's type is then its data type as soon as it is
created. Nothing has to be lifted when it leaves an array. Each language
encodes this as cheaply as it can:

| Language | Encoding |
|---|---|
| Rust | Phantom depth types `D0`, `D1`, ... with a successor trait. Impls go up to a fixed depth, and deeper fields get a dynamic depth. |
| C++ | A `std::size_t` template parameter: `Field<std::int64_t, 2>`. |
| TypeScript | A depth parameter, `Field<"int", 2>`, mapped to the data type by conditional types. Keep the type-level arithmetic shallow for checker speed. |
| Java, Kotlin | The data view type as the parameter, `IntField<List<long[]>>`, with one generic `get`. Both declare handles with factories that fix the depth (`int2`), and `build()` checks them. Kotlin's factories give the same classes Kotlin's types, `IntField<List<LongArray>>`. |
| Python | The data view type as the parameter, `IntField[list[list[int]]]`, in the type stubs. Scopes come in depth-specific classes, `Scope0` to `Scope8`, and deeper fields get a dynamic handle. |

A computed field takes the shape of its expression, which the block does
not determine: `copy = xs.x` has the arrays of the projection, and a copy
of an optional field can be absent. A language whose handle types encode
depth and presence gives a computed field those of its block by default,
and lets the program state others, as Rust's
`compute_as::<D1, Required, _>`.

**Absence is in the type.** A handle is optional when a successful read can
leave its field absent: Rust `Option`, C++ `std::optional`, Java
`@Nullable`, Kotlin `T?`, Python `T | None`, TypeScript `T | undefined`.
The success schema of the checked spec decides it, not the builder's own
flow analysis. Fields of an `optional` or `required when` sections arm,
and a field that some arms of a choice lack, are optional. A sections arm
with a default is as present as the block that holds the sections. Both arms
of `if c then R else R` read one schema, so a field read through either
keeps the presence it has outside. A check can establish more, as
`check present(x)` or a check that leaves only the arms that have the field
([what a successful check establishes](../spec/1.0/values.md#what-a-successful-check-establishes)).
`required(handle)` asserts that, and `build()` refuses the assertion when
the success schema does not guarantee it.

**Choices fit every arm.** A field of a choice arm has one path, the same in
every arm that has it. It is optional unless every arm has it. Arms may give
the field different value types or depths, as
`choice { "a" => a { y: int }, "b" => b { y: float } }` does. The handle that
an arm returns has the value type and depth of its own arm, so expressions in
the arm are typed. It reads the data only when every arm agrees with it. When
the arms disagree, the program reads the field through a dynamic form of
either handle. A generated view has one handle per path: typed when the arms
agree, and dynamic when they do not.

**Every handle is checked at `build()`.** The builder records each handle it
returns with its call site. `build()` checks each against the success
schema of the checked spec: its path names a field, and its value type,
depth and presence are the field's. A handle made in a choice arm is checked
against the value type and depth of the field in that arm, and its presence
against every arm. A handle that does not fit is a builder
error at the call site that made it, not a wrong value or a failed `get`
later.

**Dynamic forms cover what static types refuse.** Iris 1.0 resolves names
in order, rejects a second declaration of a name in one scope
(`E-SOURCE-DUPLICATE`) and gives operands one type, so a builder's static
types can follow every valid spec. Two forms step outside them, in every
language:

- **`.dynamic()`** turns an expression into one with no static value type,
  which every operator and statement accepts. The language checks it at
  `build()`, as `E-SOURCE-TYPE` when the types disagree.
- **A dynamic handle** reads a field whose choice arms disagree, or whose
  depth is beyond what the language encodes. It reads the language's
  dynamic view (Rust's and Java's `Values`, and so on). A handle from
  an arm gives one: `.dynamic()` leaves its value type to the data, and
  `.any_depth()`, `.anyDepth()` in TypeScript, its depth. Python's
  `.dynamic()` leaves both.

### 3. Catch statically what is cheap, and the rest at `build()`

The host type system checks what it can express without contortions:
expression value types (an `int` compared with a `string`), handle kinds (a
record where a field is expected), and the data types of accesses.
Everything else is the checker's job at `build()`. Builders add only these
checks of their own, each reported at `build()` or earlier with the call
site that caused it:

- **Scope discipline.** A scope accepts statements only while it is the
  innermost open block. Kotlin enforces this statically with `@DslMarker`,
  and at runtime for a labelled receiver, and Java by construction, since its
  statements always go to the bound block. The other languages check it at
  runtime, because a statement added to an outer scope would land in the wrong
  place in the text.
- **Provenance.** A handle from another builder, or from a text spec, is an
  error.
- **References.** A handle must be printable where it is used: in reach
  of the scope, and not shadowed by a nearer definition of its first name.
  A capture handle is bound by exactly one pattern.
- **Handles.** Every handle the builder returned fits the success schema,
  as above, and a `required` assertion holds.
- **Printable text.** Some values have no spelling: a name that is not an
  identifier, `_` where a name is required, a bigint literal without
  decimal digits, a non-finite float, and adjacent captures in a pattern.
  The builder rejects them early. Strings print with the escapes of the
  [source rules](../spec/1.0/reading.md#source), and the minimum integer
  prints as `-9223372036854775808`, which Iris 1.0 reads.
- **The name `_`.** A read named `_` checks its input and keeps nothing,
  so it is written `discard()` and gives no handle; so do a discarded
  sections arm and a discarded capture `{_:T}`. A `let`, parameter, named
  type, computed field or binder cannot be called `_`.

A second declaration of one name in a scope is the language's
`E-SOURCE-DUPLICATE`, reported by `build()` with its code and the call site
of the second. Iris 1.0 has no redefinition, so a helper called twice in
one scope fails there instead of replacing a field.

### 4. Users choose field names; the builder chooses internal names

Field names appear in the data, in JSON and dzn output, and in other
programs, so the user supplies them. Builders never transform them: no
case conversion, and no prefixes the user did not ask for. The user also names the
locals, parameters, named types and array indexes (`[n as i]`) that the
program refers to.

Comprehension binders never reach the data, so they are the builder's
business. The builder generates deterministic fresh names, unless the user
supplies names for readable output. Records need no names in Iris 1.0: a
handle projects through the arrays between its record and the scope that
uses it (`jobs.steps.machine`), and a comprehension ranges over a handle
(`all(j in jobs: ...)` from Rust's `over(jobs).all(|j| ...)`).

**Generated handle names.** A view or generated builder names each handle
by its result path joined with `_`, as dzn names fields:
`jobs.steps.duration` is `jobs_steps_duration`, in the case convention of
the host language. A host keyword takes the language's escape, such as
Rust's raw `r#fn`. A language that bounds the width of a name ends a
longer one in a hash of the whole name, as Rust does past 40 columns, so
the name still depends on nothing else. Two paths that would get one name, such as a root field
`a_b` and the field `b` of a record `a`, or `aB` and `a_b` after a case
conversion, are an error of the generator that names both paths, as dzn's
`E-EXPORT-NAME` is for exported names. So is a path whose name the
generated code keeps for its own members, such as `spec` and `root` of
Rust's `iris!`. Generators never add a numeric suffix, since which handle
got it would depend on the order of declaration; the user renames a field
instead.

### 5. Blocks use the host's block idiom

Record blocks, `line { ... }`, choice and `sections` arms, `instances`
and the readers of `if` arms open blocks. Each language uses the form its
users expect for nested structure:

| Language | Blocks | Getting handles out |
|---|---|---|
| Rust | Closures taking `&Scope<D, O>` | Return them; handles are `Copy` |
| C++ | Lambdas taking `auto&` scopes | Return a `std::tuple`, bind with structured bindings |
| Python | `with` statements | Python has no block scope; names stay visible |
| Kotlin | Lambdas with receivers, marked with `@DslMarker` | Declared handles, as in Java |
| Java | Lambdas without parameters; the open block is a scoped value | Declared handles (see the Java section) |
| TypeScript | Callbacks | Return an object and destructure |

Settings such as an arm's `optional` and `many`, or an array's terminator,
take the language's form for options: builder methods in Rust, chained
methods in C++ that each return the arm with a new type, keyword arguments
in Python, named arguments in Kotlin, option values such as `optional()` in Java, and
an options object in TypeScript.

### 6. Operators only where they mean the same thing

A host operator may build an Iris operator only when the two agree on
every value both accept. Elsewhere a named function makes the difference
visible. Integer `/` and `%` truncate toward zero in Iris
([Numbers](../spec/1.0/values.md#numbers)). Rust, C++, Kotlin, and
Java do the same, but Python's `//` and `%` floor. Rust's `PartialOrd` and
Kotlin's `compareTo` must return a primitive, so comparisons are methods
there.

| Iris | Rust | C++ | Python | Kotlin | Java | TypeScript |
|---|---|---|---|---|---|---|
| `+ - *`, unary `-` | operators | operators | operators | operators | methods | methods |
| `/ %` | operators | operators | `div()`, `rem()` | operators | `div()`, `rem()` | `div()`, `rem()` |
| `< <= > >=` | `lt()` ... | operators | operators | infix `lt` ... | methods | methods |
| `== !=` | `eq()`, `ne()` | operators | operators | infix `eq`, `ne` | methods | methods |
| `&& \|\| !` | `& \| !` | operators | `& \| ~` | infix `and`, `or`, `!` | methods | methods |
| `x[i]` | `at()` | `[]` | `[]` | `at()` | `at()` | `at()` |
| record field | `get()` | `get()` | `get()` | `[]` | `get()` | `get()` |

Iris 1.0 has no exponent operator. A choice's `x is tag` is a method, as
Rust's `x.is("tag")`, since no host operator means it.

Language notes:

- **Python** follows SQLAlchemy and pandas. `__bool__` raises a `TypeError`
  that explains the fix, which catches `if n > 3:` and the chained
  `0 <= x < n`. `&` and `|` bind tighter than comparisons, so their
  operands need parentheses. The error message for a bare `and` says so.
  Handles hash by identity, so `==` can build expressions.
- **C++** overloads of `&&` and `||` lose short-circuiting. That does not
  matter while building a tree, but the API guide says so.
- **Kotlin** members win over top-level functions, so receiver methods may
  be named `check` and `let`, after the Iris statements, even though the
  standard library has functions of those names. All infix functions have one
  precedence, below arithmetic, so `(x ge 1) and (x le 9)` needs its
  parentheses.

Ranges follow the same rule. Kotlin's `lo..hi` and `lo..<hi` mean exactly
Iris's `lo..hi` and `lo..<hi`, so Kotlin overloads `rangeTo` and
`rangeUntil` for expressions. Rust's `lo..hi` excludes `hi`, so it prints as
Iris `lo..<hi`, and Rust's `lo..=hi` prints as Iris `lo..hi`. That is right
for Rust users, but the API guide must point out that the spellings
cross. The other languages name the bound: `atLeast(lo)` and `range(lo).below(hi)`
in Java and TypeScript, `int_range(lo, below=hi)` in Python, and
`Range{.from = lo, .below = hi}` in C++.

### 7. Patterns use the host's interpolation idiom

A line pattern is literal text with captures in it. Each language already
has a way to put values into text:

| Language | Pattern form |
|---|---|
| Rust | `pattern!("DIMENSION : {n}")`, capturing identifiers from scope like `format!` (Rust 1.58+) |
| C++ | `pattern("DIMENSION : {}", n)`, with placeholders checked against arguments at compile time, like `std::format_string` |
| Python | `t"DIMENSION : {n}"` (template strings, PEP 750, Python 3.14+); a tuple `("DIMENSION : ", n)` on older Pythons |
| TypeScript | A tagged template, `` p`DIMENSION : ${n}` `` |
| Java | `pattern("DIMENSION : {}", capture(n, intType()))`, with placeholders counted against the captures; Java's string templates were withdrawn |
| Kotlin | As in Java, `readLine("DIMENSION : {}", capture(n, int()))`; string templates are eager |

An interpolated capture handle becomes a capture, `{n:2..46340}`. A capture
handle is created before its pattern, with its reader, so that the pattern
and later statements can refer to it, and exactly one pattern binds it. Iris
1.0 [patterns](../spec/1.0/reading.md#patterns) only capture: there is no
reference to a value bound earlier, so the builder never has to choose
between the two. A discarded capture is a value too: `discard_capture(int())`
prints `{_:int}`. A final `rest` capture reads the rest of the line. Literal
braces print doubled, `{{` and `}}`, and two adjacent captures are an error
of the builder, since Iris rejects them.

### 8. Errors point at the host code

Every builder statement records where it was called: Rust
`#[track_caller]`, C++ `std::source_location` default arguments, Java and
Kotlin `StackWalker`, Python frames (skipping functions marked
`@track_caller`), and TypeScript `Error().stack` where available. A `build()` error shows the language error code and message, the
line of emitted text, and the host call site. A check failure while reading
has a reader spec location. The builder maps it back to the host call site,
so that `E-CHECK-FAILED` names the line of the user's program.

### 9. Composition is the point

A helper function that takes a scope and returns handles is a reusable
fragment, for example "read a TSPLIB matrix of size `n`". Iris has no
abstraction of its own, so this is the main thing builders add besides
types. A helper called twice in one scope declares its fields twice,
which Iris 1.0 rejects as `E-SOURCE-DUPLICATE` at the second call site, so
a helper that defines fields takes a block of its own or a name prefix from
its caller. The API guides show a helper in every language. Kotlin helpers are extensions of the receiver of
a block, such as `StatementScope`. Java helpers are plain static
methods, since the open block is a scoped value.

### 10. Builders follow language versions

Each builder targets the language its package reads. For Iris 1.0,
[choices](adr/0012-variant-types.md) have tagged values and
[big integers](adr/0014-integers-beyond-64-bits.md) have exact host
representations. A local `let` binds an expression for reuse. Only
named reads and computed fields contribute result handles.

Try each 1.0 builder on real formats, including construction, typed use,
diagnostics and generated examples, before choosing its stability tier and
any opt-in mechanism. No language has a builder tier yet. Interfaces can
change freely before publication. The published data and generated view guarantees
apply independently of the builder, as [ADR 0025](adr/0025-public-contracts.md)
specifies. The sections below describe the 1.0 builders.

## The running example

All the sketches build [`formats/jobshop/jobshop.iris`](../formats/jobshop/jobshop.iris):

```iris
format jobshop

comment "#" "+++"
instances {
  sections skip other {
    "instance {name:word}" optional
    "{n_jobs:1..} {n_machines:1..}" last {
      check n_jobs <= (gecode.int_max - 2) / 2 / n_machines "there are too many jobs and machines"

      repeat n_jobs as jobs {
        each job
        repeat n_machines as steps {
          each step
          machine: 0..<n_machines
          duration: 0..
        }
      }
    }
  }

  check distinct(job.machine) "a job uses a machine twice; each job must use every machine once"
  check sum(j in jobs: sum(j.duration)) <= gecode.int_max "the total duration is too large"
}
```

The resulting data has `name` (string, depth 0, optional), `n_jobs` and
`n_machines` (int, depth 0), and `machine` and `duration` (int, depth 2).
The builder's text differs from this file in one way only: it names the
records and the comprehension variable itself, and it omits `each step`
and `as steps`, since nothing refers to them.

For brevity the sketches shorten the two long check messages to `MSG_*`.

### Rust

The Rust builder reads Iris 1.0. It builds the job shop format of the
Specification instead of the 0.1 file above:

```iris
comment "#" "+++"
ignore blank lines
instances key name {
  sections until "{n_jobs:1..} {n_machines:1..}" skip other {
    optional name: "instance" word
  }
  jobs: [n_jobs] line {
    steps: [n_machines] {
      machine: 0..<n_machines
      duration: 0..
    }
    check distinct(steps.machine) "a job uses a machine twice"
  }
}
```

Builders suit specs assembled at run time. For a spec fixed at compile
time, the `iris!` macro (PLAN.md §8.1) is the more natural route in Rust:
it checks the spec when the program compiles and gives the same typed
handles, generated from the text, as described in
[Type safety for text specs](#type-safety-for-text-specs).

`rust/gecode-iris/tests/build_jobshop.rs` compiles this program, and checks
that it prints the text above exactly.

```rust
use gecode_iris::build::{distinct, lit, pattern, range, until, word, SpecBuilder};

let b = SpecBuilder::new();
b.comment(&["#", "+++"]);
b.ignore_blank_lines();
let (name, n_jobs, n_machines, machine, duration) = b.instances(|i| {
    let n_jobs = i.capture("n_jobs", range(lit(1)..));
    let n_machines = i.capture("n_machines", range(lit(1)..));
    let header = i.sections(until(pattern!("{n_jobs} {n_machines}")));
    let name = header
        .skip_other()
        .arms(|a| a.arm("name", &["instance"]).optional().read(word()));
    let (_, (machine, duration)) = i.field("jobs").each(n_jobs).line().block(|job| {
        let (_, (machine, duration)) = job.field("steps").each(n_machines).block(|step| {
            let machine = step.field("machine").read(range(lit(0)..lit(n_machines)));
            let duration = step.field("duration").read(range(lit(0)..));
            (machine, duration)
        });
        job.check(distinct(machine), "a job uses a machine twice");
        (machine, duration)
    });
    i.key(name);
    (name, n_jobs, n_machines, machine, duration)
});
let spec = b.build()?; // parses and checks the emitted text

let data = spec.read(input, "jobshop1.txt", &Params::new())?;
let jobs: i64 = data.get(n_jobs);
let first_job: Vec<i64> = data.get(machine).row(0).iter().collect();
let label: Option<&str> = data.get(name);
```

A field reads like its text, left to right: `field("jobs")`, then the
prefixes `.each(n)`, `.line()` and the others, then a reader. Each array
prefix raises the handle's depth. `block` returns the record's handle and
the closure's value, so the handles of a nested block come out as a tuple.
A section arm takes a reader the same way. `a.arm("xs", &["X"]).read(int())`
is `xs: "X" int`, `.inline(|r| r.each(n).read(int()))` gives the rest of the
label's line to a reader that needs prefixes, a `choice` or an `if`,
`.after(...)` starts it on the next line and `.keyed(low, high)` stands before
the reader of one element.
A Rust range over `lit` is an Iris range: `a..b` prints `a..<b` and `a..=b`
prints `a..b`. `range` reads ints, `float_range` floats and `bigint_range`
bigints, from the type of the ends.

A handle is a `Field<V, D, O>` with a value type `V`, a depth `D` and a
presence `O`, which come from the success schema: it is `Maybe` inside an
optional or `required when` arm and for a field that some choice arms lack.
Both arms of `if_` read one schema, so a handle from either has the
presence of the field outside it. A check can guarantee more than the
builder sees: `s.required(handle)` asserts presence, and `build()` refuses
the assertion when the success schema does not guarantee it. A computed
field's handle has the depth and presence of its block; give one with arrays
of its own, or one that can be absent, its own with
`s.compute_as::<D1, Required, _>("copy", xs_x)`. `build()` checks every
handle the builder returned against the success schema and reports one that
does not fit, as `BuildErrorKind::Handle` or `Presence`, at the call that
made it. When the arms of a choice give a field different value types,
`data.get(y.dynamic())` reads it as a `RecordRef`; when they give it
different depths, `data.get(y.any_depth())` reads it as `Values`.
`s.let_` returns
a `Local`, an expression that is not a handle, since a local is not in the
result. Operands must have one type, as Iris 1.0 requires, so an int
compared with a string or multiplied by a float does not compile.
`.dynamic()` turns the static type off, and the language checks the rest
at `build()`:

```rust
b.compute("x", big(1).dynamic() * big(2).dynamic()); // E-SOURCE-TYPE at build()
```

Binders of comprehensions print as fresh names, `over(xs).all(|x| x.gt(0))`
as `all(x in xs: x > 0)`, unless `.named(..)` names them.

Every statement method takes `#[track_caller]`, so each statement records the
line that called it. A `BuildError` displays the language error code and
message, the line of emitted text, and the call site. `BuildError::error`
keeps the language error, with its code and its location in the emitted
text, and `BuildError::call_site` gives the call site. The builder's own
checks report a call site too: a statement through a closed block, a handle
of another builder, an unprintable name or a reference that cannot be
printed where it is used. The spec that `build()` returns maps each
statement's offset in the text to its call site, so a failure while reading
gets one as well: `Error::call_site` returns it. A spec parsed from text has
none.

`#[track_caller]` reaches only so far:

- A statement in a block closure records its own line, which is the line you
  want. No closure is ever part of the chain.
- A statement in a helper function records the line inside the helper. Put
  `#[track_caller]` on the helper to record the helper's caller.
- `pattern!` writes no statement. It expands to a `Pattern` value, and the
  `line`, `capture` or `arm` that takes the value records the call site.
- Expressions record nothing, so a failure in one has its statement's call site.

`iris gen builder --lang rust SPEC` prints a builder program for a 1.0
spec: a `Handles` struct with one field per handle, named as the view names
them, a `builder()` function and a `main` that prints the text. No language
has a builder tier yet.

### C++

The C++ builder reads Iris 1.0 and builds the job shop of the Rust
section. C++ can overload every operator Iris has, and `pattern` checks its
placeholders against its arguments at compile time, as `std::format` does.
Gecode 7 models are C++ programs, so this builder is also the way to keep a
model and its reader in one language. C++26 reflection (available in GCC 16
with `-freflection`) could later read data into a user `struct`. The
builder must not depend on it while the library targets C++23.

```cpp
#include <iris/build.hpp>
using namespace iris::build;

SpecBuilder b;
b.comment({"#", "+++"});
b.ignore_blank_lines();
auto handles = b.instances([&](auto &i) {
  auto n_jobs = i.capture("n_jobs", range({.from = 1}));
  auto n_machines = i.capture("n_machines", range({.from = 1}));
  auto header =
      i.sections(until(pattern("{} {}", n_jobs, n_machines))).skip_other();
  auto name = header.arms([&](auto &a) {
    return a.arm("name", {"instance"}).optional().read(word());
  });
  // block returns the record's handle and the lambda's value.
  auto steps =
      std::get<1>(i.field("jobs").each(n_jobs).line().block([&](auto &job) {
        auto fields = std::get<1>(
            job.field("steps").each(n_machines).block([&](auto &step) {
              auto machine = step.field("machine").read(
                  range({.from = 0, .below = n_machines}));
              auto duration = step.field("duration").read(range({.from = 0}));
              return std::tuple(machine, duration);
            }));
        job.check(distinct(std::get<0>(fields)),
                  "a job uses a machine twice");
        return fields;
      }));
  i.key(name);
  auto [machine, duration] = steps;
  return std::tuple(name, n_jobs, n_machines, machine, duration);
});
auto [name, n_jobs, n_machines, machine, duration] = handles;
iris::Spec spec = b.build(); // throws iris::build::BuildError; try_build returns std::expected

iris::Data data = spec.read("jobshop1.txt", iris::Selector::key("la01"));
std::int64_t jobs = data.get(n_jobs);
std::int64_t first_machine = data.get(machine)[0][0];
std::optional<std::string_view> label = data.get(name);
```

`cpp/tests/build_test.cpp` builds this program, checks that it prints the
text of the Rust section exactly, and reads an instance by its key. Fields
read like their text, as in Rust: `field("jobs")`, then the prefixes
`.each(n)`, `.line()` and the others, then a reader or `block`. The
handles are bound after each block returns, so that names inside a block
do not shadow them under `-Wshadow`. `range({.from = 0, .below = n})`
prints `0..<n` and `.to` an inclusive end; `float_range` and
`bigint_range` read floats and bigints.

A handle is an `iris::Field<V, D, P>` with a value type `V`, a depth `D`
and a presence `P`, as in Rust, and `iris::Data::get` returns what the
handle's type says: a value at depth 0, a `Column` at depth 1, `Rows` of
columns deeper down, `Values` at `iris::dynamic_depth`, and
`std::optional` at each position that is `Presence::Maybe`. `get` throws
`iris::AccessError` when the data does not have the handle's shape, and
`try_get` returns a `std::expected` instead. Handles live in
`<iris/handle.hpp>`, which `<iris/iris.hpp>` includes, so code that only
reads needs no builder: a generated view, or a handle written out as
`constexpr iris::Field<std::int64_t, 2> duration{"jobs.steps.duration"}`,
reads the same as the builder's. The paths of a builder's handles are
interned for the life of the program, so handles outlive the builder and
every spec it built. `iris::narrow<int>` narrows a required int `Column`
or `Rows` of depth 2 into a `std::vector<int>`, checking every value.

`s.required(handle)` asserts presence, `s.compute(name, expr)` gives a
computed field the depth and presence of its block, and
`s.compute_as<D, P>(name, expr)` gives it others; `build()` checks each
assertion and each handle against the success schema and reports one that
does not fit, at the call that made it. `y.dynamic()` and `y.any_depth()`
read a field whose choice arms disagree on its value type or its depth, as
in Rust. `s.let(name, expr)` returns a
`Local`, an expression that is not a handle, since a local is not in the
result. Operands must have one type, as Iris 1.0 requires, so an int
compared with a string or multiplied by a float does not compile;
`.dynamic()` turns the static type off and leaves the rest to `build()`.
`library<std::int64_t>("gecode", "int_max")` names a host constant, and
the public headers never name Gecode. Binders of comprehensions print as
fresh names: `over(xs).all([](auto x) { return x > 0; })` prints
`all(x in xs: x > 0)`. A parameter handle also sets its parameter:
`params.set(scale, 3)` after `auto scale = b.param("scale", int_())`; a
value of another type, or a handle to an array, does not compile. Copying
an expression copies its whole operation list, so a long chain built in a
loop should move it: `total = std::move(total) + x`.

Every statement method takes a `std::source_location` default argument, so
each statement records the line that called it. Statements in a helper
function record the helper's line unless the helper takes and passes on a
`std::source_location` of its own. The builder's own checks are recorded
when they happen and `build()` throws the first: a statement through a
closed block (`BuildErrorKind::Scope`), a handle of another builder
(`Provenance`), a name or string without a spelling in Iris
(`Printable`) and a reference that cannot be printed where it is used
(`Reference`). A language error is `Language`. A `BuildError` has the
kind, the language error if there is one, the emitted text and line, and
the call site. The spec that `build()` returns maps each statement's
offset in the text to its call site, so a failure while reading gets one
as well: `iris::Error::call_site()` returns it, and `what()` ends with a
`call site: file:line:column` line. A failure that names no statement,
such as `E-TRAILING-INPUT`, has no call site, nor does a spec parsed from
text.

`iris gen builder --lang cpp SPEC` prints a builder program for a 1.0
spec: a `Handles` struct with one member per handle, named as the view
names them, a `builder()` function and a `main` that prints the text.
Blocks whose lambdas would nest too deep for compilers, which bound the
nesting of brackets, become functions before `builder()`. No language has
a builder tier yet.

### Python

The Python builder reads Iris 1.0 and builds the job shop spec of the Rust
section above. `with` blocks match Python's own nesting, and names defined
inside them remain visible afterwards. Type stubs carry the handle types, so
that pyright and mypy know `data[machine]` is `list[list[int]]`. The builder
is pure Python; `build()` parses the emitted text with the Rust parser and
keeps each statement's call site. Patterns are t-strings on Python 3.14 and
later, `t"{n_jobs} {n_machines}"`, and tuples on every version.
`python/tests/test_build_printing.py` checks the text of each statement.

```python
from gecode_iris import build as ib

b = ib.SpecBuilder()
b.comment("#", "+++")
b.ignore_blank_lines()
with b.instances() as i:
    n_jobs = i.capture("n_jobs", ib.int_range(1))
    n_machines = i.capture("n_machines", ib.int_range(1))
    with i.sections(ib.until((n_jobs, " ", n_machines)), skip_other=True) as a:
        name = a.arm("name", "instance").optional().read(ib.word)
    with i.field("jobs").each(n_jobs).line().block() as job:
        with job.field("steps").each(n_machines).block() as step:
            machine = step.field("machine").read(ib.int_range(0, below=n_machines))
            duration = step.field("duration").read(ib.int_range(0))
        job.check(ib.distinct(machine), "a job uses a machine twice")
    i.key(name)
spec = b.build()  # raises ib.BuildError, naming the host line

data = spec.read("jobshop1.txt", key="la01")
data[n_jobs]   # int
data[machine]  # list[list[int]]
data[name]     # str | None
```

A field reads as in Rust: `field("jobs")`, the prefixes `.each(n)`,
`.line()` and the others, then `.read(reader)`, or `.block()`, `.pattern()`,
`.keyed(...)` or `.choice()` entered with `with`. The scope a `with` gives is
one of `Scope0` to `Scope8`, after the number of arrays above it, and a
handle's type is what `data[handle]` returns: `ib.IntField[list[int]]` below
one array, and `ib.IntField[int | None]` for a field that can be absent.
Deeper than eight arrays, a handle is an `ib.DynField`, which reads `Any`. A
block's record handle is `scope.record`. `required(handle)` asserts presence
as in Rust, and `compute(name, expr, as_=ib.IntField[list[int]])` gives a
computed field a handle type of its own. `build()` checks every handle against
the success schema and raises `BuildError` with `kind` `"handle"` or
`"presence"` at the call that made it. `y.dynamic()` is a `DynField`, which
reads a field whose choice arms disagree on its value type or its depth.
`let(name, expr)` returns an expression that is not a handle.

Iris `/` and `%` are `ib.div()` and `ib.rem()`, `&& || !` are `& | ~`, and
`x is tag` is `x.is_("tag")`. A record expression reads a field through
`get(handle)`, or `member(name)` for one without a handle here. Operands of
one type check statically; `.dynamic()` leaves the type to the language at
`build()`, as in Rust. `ib.over(xs).filter(...).all(...)` builds a
comprehension and `ib.library("Gecode", "max_int", ib.IntExpr)` a library
constant, which `build(libraries=[...])` checks.

`iris gen builder --lang python SPEC` prints a builder program for a 1.0
spec: a frozen `Handles` dataclass with one field per handle, named as the
view names them, a `builder()` function that returns the builder and its
handles, and a main block that prints the text. The program targets Python
3.10, with tuple patterns, and passes `ruff format`, `ruff check` and ty.

### Kotlin

`iris-kotlin` wraps the [Java builder](#java) in a type-safe builder, in the
style of kotlinx.html and the Gradle Kotlin DSL, in the package
`dev.gecode.iris.kotlin.build`. The builder adds no semantics of its own: every
statement calls the Java one, which makes the checks, and the handle classes are
Java's. The job shop format, as `JobshopTest` in `java/iris-kotlin` builds and
reads it:

```kotlin
import dev.gecode.iris.kotlin.build.*

private val name = optionalString0("name")
private val nJobs = int0("n_jobs")
private val nMachines = int0("n_machines")
private val steps = record2("jobs.steps")
private val machine = int2("jobs.steps.machine")
private val duration = int2("jobs.steps.duration")

private fun StatementScope.job() {
    read(steps, array(nMachines)) {
        read(machine, 0..<nMachines)
        read(duration, atLeast(0))
    }
    check(distinct(machine), "a job uses a machine twice")
}

val jobshop = irisSpec {
    comment("#", "+++")
    ignoreBlankLines()
    instances(key = name) {
        sections(
            until("{} {}", capture(nJobs, atLeast(1)), capture(nMachines, atLeast(1))),
            skipOther = true,
        ) {
            arm(name, "instance", word(), optional())
        }
        read(record1("jobs"), array(nJobs).line()) { job() }
    }
}

val data = jobshop.read(path, Selector.key("la01"))
val count: Long = data[nJobs]
val firstJob: LongArray = data[machine][0]
val label: String? = data[name]
```

**Handles are declared, as in Java.** Kotlin has receivers and destructuring, so
its blocks could return handles. They would then need a class or a `Triple` to
carry each group out of its block, and a scope class for each depth to give them
a type. A declared handle has its type at once, needs neither, and is what
`iris gen --lang kotlin` prints, so moving from a text spec to a builder changes
no access.

**The types are Kotlin's.** `int2("x")` is an `IntField<List<LongArray>>` and
`optionalInt0("best")` an `IntField<Long?>`, so `data[handle]` is null where the
field can be absent, and the compiler asks for the check. Kotlin reads the
type argument through JSpecify's annotations. `data[handle]` is the member `get`
of `Data`; the `data["name"]` of `iris-kotlin` is an extension with a string.

**Blocks are last lambdas.** A Java reader nests its block inside its arrays and
lines, which would put a Kotlin lambda inside parentheses. What stands between
the field and the block is an *opening* instead: `read(jobs, array(n).line()) {
... }` is `jobs: [n] line { ... }`, and `choice()`, `keyed(n, by = id, from = 1)`
and, for an arm, `after(...)` make others. A reader without a block is a value,
`read(xs, array(n, int()))`. An array that names its index nests as in Java,
`array(n) { i -> block { ... } }`, since the index belongs to the block.

**Each block has the statements of its receiver.** A receiver is marked with
`@DslMarker`, so an inner block cannot call the statements of an outer one, and
an arm outside `sections` does not compile, where Java throws. A labelled
receiver, `this@irisSpec.read(...)`, passes the compiler and fails as a
`BuildException` of kind `SCOPE` at its own line. A helper is an extension of
`StatementScope`. `path(name)` puts a name below the open record, so that a
helper reads the same fields in different records.

**Expressions.** `+ - * / %`, prefix `-` and `!` are operators, `lo..hi` and
`lo..<hi` are ranges of ints, bigints and floats, and comparisons are infix
functions, `lt le gt ge eq ne`, beside `and`, `or` and `isTag`. Kotlin's
`compareTo` must return an `Int` and `==` a `Boolean`, so neither can build an
expression. `x[field]` is a record's field, since the Java `get` is an operator in
Kotlin, so an index is `x.at(i)`. A comprehension is
`over(xs).filter { it gt 0 }.sum { it * it }`. Options of a statement are named
arguments: `instances(count, key = name)`, `sections(end, skipOther = true)`.

**Errors.** `build()` and a failed read name the Kotlin line of the statement,
as in Java. `@file:TrackCaller` passes over the functions of a file.

`iris gen builder --lang kotlin SPEC` prints a builder program for an existing
spec, in ktfmt's kotlinlang layout. The builder has no stability tier yet.

#### Friction in the Kotlin format builders

The thirteen hand-written builders in
[`java/iris-examples`](../java/iris-examples/src/main/kotlin/examples) showed
these rough edges. The Kotlin builder shares Java's handles, so the first three
rows of the [Java table](#friction-in-the-format-builders), on paths, depths and
`optional`, apply to it too. The last four rows come from the trial of
[the API inventory](api-surface.md#66-kotlin), which also compiled mistakes on
purpose. No proposal decides the builder's stability.

| Friction | Proposal |
|---|---|
| **An array that names its index.** An opening gives its block no index, so `BuildPsplib` nests as Java does, `read(requests, array(jobs) { i -> line(block { ... }) })`, and ktfmt puts each part on a line of its own: the body stands four levels deeper than in `read(xs, array(n)) { ... }`. | An opening whose block takes the index: `read(requests, arrayIndexed(jobs).line()) { i -> ... }`. |
| **One precedence for every infix function.** `BuildNonogram` needs `(size(it) eq 1) or ((size(it) gt 1) and (min(it) gt 0))`. Leaving parentheses out is mostly a type error, but `a or b and c` over bools compiles as `(a or b) and c`, unlike in Iris. | Kotlin fixes the precedence. Say so in the KDoc of `and` and `or`, and offer `allOf(...)` and `anyOf(...)`, whose arguments need no parentheses. |
| **A number on the left.** `1_000_000 / width` does not compile, since the operator would be Kotlin's: `lit(1_000_000) / width`. | Extensions with a number as receiver, `operator fun Long.div(other: IntOperand)`, as `rangeTo` has. |
| **Numbers alone make Kotlin's ranges.** `2..jobs` is an Iris range, but `1..36` is a `kotlin.ranges.IntRange` and no reader. `BuildSudoku` writes `range(1, 36)`, and `BuildTsplib` `floatRange(-1e9, 1e9)`. | Keep `range`, and name it in the KDoc of `rangeTo`. Overloads that take Kotlin's ranges would double the readers. |
| **`Int` does not widen to `Long`.** A literal adapts, but a constant does not: `BuildPsplib` declares `FEWEST_JOBS = 3L`, and an `Int` variable needs `toLong()`. | Overloads of the comparisons and `lit` with `Int`. Java widens by itself, so only the Kotlin layer needs them. |
| **The star import.** ktfmt removes an explicit import of `rangeUntil` as unused, so a file that uses `..<` imports `dev.gecode.iris.kotlin.build.*`, which detekt's default rules report. Every builder here does, under an exception in the module's `detekt.yml`. | Nothing in the API: the defect is ktfmt's. The [README](../java/iris-kotlin/README.md) names both ways out. |
| **Types from the Java package.** The argument of a helper is `count: Scalar<ValueKind.Int>` in `BuildTaillard`, which imports `Scalar` and `ValueKind` from `dev.gecode.iris.build`, beside the builder's star import. | Type aliases in `dev.gecode.iris.kotlin.build` for the types that helpers name, such as `typealias IntScalar = Scalar<ValueKind.Int>`. |
| **Imports of operators.** Taking a `CatalogEntry` apart imports `component1`, `component2` and `component3`, and a property `by data` imports `getValue`. Nothing at the use names them. | Show the imports in the KDoc of each, as the examples do. |
| **No records.** `BuildTsplib` and `BuildCvrplib` read into records in Java. In Kotlin, `spec.reader` takes a `@JvmRecord data class` only while every field is present and has the component's name: `@FieldPath` has the target `RECORD_COMPONENT`, which Kotlin rejects, and `val name: String?` leaves no annotation that `RecordReader` sees, so creating the reader fails. Both programs join the columns by hand, with a nullable step for each optional section. | Read data classes through their primary constructor, with Kotlin's own nullability, as the planned kotlinx.serialization route would. |
| **Kotlin's own `check`.** `check(n == late) { "..." }` compiles in a block, as the standard library's `check(Boolean, () -> Any)`. It compares the two handles while the spec is built: usually it throws an `IllegalStateException` without a call site, and where the handles are equal it passes, and the reader spec has no such check. | Member functions `check(Boolean)` and `check(Boolean, () -> Any)` of `StatementScope`, deprecated at level `ERROR`, whose message names `eq`. A member wins over a top-level function. |
| **Readers that no statement uses.** `atLeast(3)` on a line of its own compiles and adds nothing, as in Java. | Mark the readers and expressions with `@MustUseReturnValues` once Kotlin's check of unused return values is stable. |
| **Messages for a wrong reader.** `read(n, 1..36)` and `read(w, int())` for a string `w` are refused, but the compiler reports the overload with a block: a `StatementScope.() -> Unit` was expected. | Another name for the block forms would separate the overloads, at the price of a second word for `read`. Leave it. |
| **Messages for a wrong operand.** `n > 0` is an unresolved `compareTo`, `a && b` asks for a `Boolean`, `1 lt n`, `100 / n` and an `Int` variable give "none of the following candidates is applicable" with every overload, and `check(n gt 0)` without its message is again Kotlin's `check`. None names the function to use. | The KDoc of `StatementScope.check` lists `lt`, `eq`, `and` and `lit`. The overloads of the two rows on numbers and `Int` above remove the most common cases. |

### Java

Java 27 is the baseline, so the builder can use every final feature up to
it. Three of them shape the design, and the others are deliberately left
out (see the end of this section). `dev.gecode.iris.build` implements it.

**The open block is a scoped value.** Scoped values (JEP 506, final in
Java 25) let a caller share an immutable value with every callee for a
bounded extent. That is exactly the "current block" of a builder. Each
block binds a new scope while its body runs. The statements are static
methods of `Iris` that add to whatever scope is bound, so the body lambdas
take no parameters, and the code reads like the Iris text it prints. This
has three consequences:

- Statements always go to the innermost open block. Principle 3's scope
  discipline holds by construction, as `@DslMarker` makes it hold in
  Kotlin.
- A helper is an ordinary static method that calls `read`, `check`, and so
  on. It needs no scope parameter, where a Kotlin helper has a receiver.
- A statement made outside any open block throws `IllegalStateException`,
  naming the statement. That happens when a body lambda is kept and run
  later, or run on another thread. A statement that its block does not take,
  such as an arm outside `sections`, throws `BuildException` of kind `SCOPE`
  at that call. Java cannot reject it at compile time without a receiver per
  block, as Kotlin has.

**Handles are declared, and one generic `get` reads them.** Java has no
tuples, and lambdas cannot assign local variables, so handles cannot
easily come back out of nested blocks. Java therefore declares them, in the
style of jOOQ's fields and the JPA static metamodel. A handle names a field
of the result by its path, as a generated view does, and a factory fixes the
value type, the number of arrays and the presence: `int0("n")`,
`int2("jobs.steps.machine")`, `optionalString0("name")`. The types of `java.util`
and `java.lang` spell the shape: `IntField<List<long[]>>`. Above depth 3,
`intN("x", depth)` reads `Values`, and `dynamic("x")` leaves the type and
the depth open too. A statement takes the handle that it defines, and
`build()` checks each one against the success schema: a path that is not the
statement's field, another value type or depth, or a handle that is not
optional for a field that a read can leave absent is an error at the
statement. No statement can therefore make a field look more present than it
is, and Java needs no `required`.

The type argument is the data view type, so a single
`<V extends @Nullable Object> V get(Field<V>)` returns `Long`, `long[]`,
or `List<long[]>` without overloading, and erasure does not matter.
Subtypes by value type (`IntField<V>`, `StringField<V>`, ...) carry the
expression methods. JSpecify annotations on type arguments put absence
in the type: `StringField<@Nullable String>` reads as `String?` in
Kotlin, and NullAway checks it in JSpecify mode. NullAway's support for
generics is still partial. Handle constants are named in lower camel case,
like the fields they stand for, not in constant case. Handles for a spec built
at run time are locals (`var weight = int2("rows.weight");`), which lambdas can
capture because they are effectively final.

**Records receive data.** `spec.reader(Shop.class, MethodHandles.lookup())`
maps fields to the components of a record. A component reads the field of its
own name, spelled exactly as the component is, and `@FieldPath("n_jobs")` gives
another name or a path; no case mapping turns `nJobs` into `n_jobs`. A record
field reads into another record class. The method checks every component once,
when the reader is created, and throws `IllegalArgumentException` naming the
component, its type and the types it could have. Then each read goes through the
canonical constructor. Passing a `Lookup` lets the library construct records in
the user's module without the module having to open its packages. Error Prone
warns about `long[]` and `double[]` components (`ArrayRecordComponent`), as a
record compares arrays by identity. `Value` is a sealed interface of records, so
an exhaustive `switch` with record patterns takes a choice or a dynamic field
apart.

Readers are values, `array(n, line(block(() -> { ... })))`, which nest as their
Iris text does. google-java-format lays out the code. The job shop format, as
`JobshopTest` in `java/iris` builds and reads it:

```java
import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Data;
import dev.gecode.iris.FieldPath;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import dev.gecode.iris.build.*;
import java.util.List;
import org.jspecify.annotations.Nullable;

final class Jobshop {
  static final StringField<@Nullable String> name = optionalString0("name");
  static final IntField<Long> nJobs = int0("n_jobs");
  static final IntField<Long> nMachines = int0("n_machines");
  static final RecordField<List<Value.RecordValue>> jobs = record1("jobs");
  static final RecordField<List<List<Value.RecordValue>>> steps = record2("jobs.steps");
  static final IntField<List<long[]>> machine = int2("jobs.steps.machine");
  static final IntField<List<long[]>> duration = int2("jobs.steps.duration");

  static final Spec spec =
      spec(() -> {
        comment("#", "+++");
        ignoreBlankLines();
        instances(
            key(name),
            () -> {
              sections(
                  until("{} {}", capture(nJobs, atLeast(1)), capture(nMachines, atLeast(1))),
                  skipOther(),
                  () -> arm(name, "instance", optional(), word()));
              read(jobs, array(nJobs, line(block(Jobshop::job))));
            });
      });

  private static void job() {
    read(
        steps,
        array(
            nMachines,
            block(() -> {
              read(machine, atLeast(0).below(nMachines));
              read(duration, atLeast(0));
            })));
    check(distinct(machine), "a job uses a machine twice");
  }
}

// Through handles
Data data = Jobshop.spec.read(path, Selector.key("la01"));
long count = data.get(Jobshop.nJobs);
long[] firstJob = data.get(Jobshop.machine).getFirst();
@Nullable String label = data.get(Jobshop.name);

// Into records
record Step(long machine, long duration) {}
record Job(List<Step> steps) {}
record Shop(@Nullable String name, @FieldPath("n_jobs") long nJobs, List<Job> jobs) {}
var reader = Jobshop.spec.reader(Shop.class, MethodHandles.lookup());
Shop shop = reader.of(data);
```

Java has no operator overloading, so expressions are method chains:
`plus`, `minus`, `times`, `div`, `rem`, `neg`, the comparisons `lt`, `le`,
`gt`, `ge`, `eq` and `ne`, and `and`, `or` and `not` on booleans. `lit` starts a
chain where the first operand is a literal, as in `lit(2).times(x)`.
`over(xs).filter(test).sum(value)`, and `all` and `any`, are the comprehensions,
whose bodies are lambdas from the element. `let("total", value)` returns a local
of the value's own expression type. A name of one value type refuses an operand
of another at compile time; `.dynamic()` leaves that to the language. A field of
unknown type has `asInt()` and its kin.

Parameters are handles too. `var k = intParam("k")` with `param(k, atLeast(1))`
declares one, `k` is an expression, and `Params.of().with(k, 3L)` binds it to a
value of its type in place of text. `library("host", "most")` names a library's
constant, and `spec(libraries, body)` and `Builder.build(libraries)` take the
declarations.

`Builder.source()` returns the text, and `spec(body)` is
`builder(body).build()`. A `BuildException` names the failed check with
`kind()`, and `callSite()` is the `StackTraceElement` of the statement:
the first frame on the stack outside the builder, found with
`StackWalker`. A statement in a helper method therefore names the helper's
line, unless the helper is annotated `@TrackCaller`. When the language rejects
the text, `failure()` gives the `IrisException`, `text()` the emitted text, and
`emittedLine()` the line that the error names. The spec that `build()` returns
keeps the call site of each emitted line, so an `IrisException` from reading
names its statement as well: `callSite()` returns an
`Optional<StackTraceElement>`, and the message ends with a `call site:` line. A
rejection in a catalog has the call site of its check too, as
`IrisError.callSite()`. A failure that names no statement has none, nor does one
of a spec parsed from text.

`import module` (JEP 511, final in Java 25) imports every package the
module exports. Static members still need the static import of `Iris.*`.
A compact source file also imports `java.base`, whose `java.lang.reflect.Field`
and `java.util.regex.Pattern` make those two simple names ambiguous. A file that
names one of them adds a single-type import, such as
`import dev.gecode.iris.Field;`. The site's Java examples can be compact source
files (JEP 512, final in Java 25): a bare `void main()` run with
`java Jobshop.java`.

What the builder does not use:

- **Preview features**, because a published library cannot require
  `--enable-preview`. Java 27 still previews Lazy Constants (third preview,
  JEP 531). Once they are final, `spec` becomes a lazy constant: it is
  built on first use, and a build failure is no longer wrapped in an
  `ExceptionInInitializerError`. Until then, a test loads every spec class.
  Primitive types in patterns (fifth preview) are not needed.
- **String templates**, which were withdrawn, so a pattern is a template with
  `{}` for each capture, `line("{} {}", capture(n, intType()), capture(m, intType()))`.
- **Value classes**, which have not been delivered. Handles are small,
  immutable final classes without identity semantics, so they can become
  value classes later without an API change.

`iris gen builder --lang java SPEC` prints a class `SpecBuilder` for a 1.0 spec,
with the view's handles as constants, a `specBuilder()` that returns the
`Builder`, and a `main` that prints the text.

#### Friction in the format builders

The thirteen hand-written builders in
[`java/iris-examples`](../java/iris-examples/src/main/java/examples) showed
these rough edges, and the trial of task v1-005 the last one. No proposal
decides the builder's stability.

| Friction | Proposal |
|---|---|
| **Paths far from the statements.** A handle repeats its parent's path, and only `build()` finds a wrong one. `BuildTsplib` has the same four fields under `nodes` and `display`, and needs a record of handles whose factory joins strings, `optionalFloat1(path + ".x")`. | `under("nodes")` returns the handle factories with that prefix: `under("nodes").float1("x")`. A repeated group then takes one argument, and no path is joined by hand. |
| **The depth in every name.** Most handles are single values, yet read `int0("n")`, `string0("name")`. | Plain names at depth 0, `intField("n")` and `stringField("name")`, and digits only for arrays. `int` is a keyword, so the bare type name is not free. |
| **`optional` marks every level.** `optionalFloat1("nodes.x")` reads as `@Nullable List<@Nullable Double>`, though the coordinates of a section that occurs are all present. The caller tests each element or reads records instead, as `BuildTsplib` does. | `optional(float1("nodes.x"))` for a field that is absent only as a whole, read as a nullable `double[]`. `build()` knows from the schema whether elements can be absent, and refuses it then. The present factories stay for absent elements. |
| **`import static Iris.*`.** A method of the class hides every imported method of its name: a private `decimal(Data, IntField<Long>)` in `BuildBinpack` made `decimal(1)` a type error that names the private method. | Say so in the Javadoc of `Iris`, with the qualified call `Iris.decimal(1)` as the way out. The statements need the import, so there is no better default. |
| **`after(...)` around the reader.** The text puts `after` before the label, `weights: after "EDGE_WEIGHT_SECTION" matrix[n, n]`, and the builder wraps the reader in it, inside the longest expression of the arm. Leaving it out is a syntax error of the printed text, at the right call site, that does not mention `after`. | Mark the label: `arm(weights, after("EDGE_WEIGHT_SECTION"), matrix(n, n, atLeast(0)))`. The reader then stands alone, and the order is that of the text. |
| **Nested lambdas.** A table is `array(n, line(block(() -> { ... })))`, and google-java-format indents the body by 14 columns, so bodies move to methods for their layout alone. | `line(Runnable)` and `array(count, Runnable)` for a record body, beside `readLine(Runnable)`: `array(n, line(() -> { ... }))`. |
| **Unused readers.** A reader is a value, so `array(3, intType());` without `read` around it compiles and adds nothing to the spec. No check reports it. | An annotation `@CheckReturnValue` in `dev.gecode.iris.build` on the factories of readers and expressions, which Error Prone reads by its simple name. |

Five more were settled in task v1-005. A null handle, as a static field gives
that is declared below the spec, throws a `NullPointerException` that says to
declare handles above it; a lazy constant removes the cause later.
`Spec.source()` returns the text of a built or parsed spec. `RecordReader.read`
takes a `Selector`, and `readAll` returns a list of records.
`ErrorCode.toString()` returns the registered code. A catalog's rejection has
its call site in `IrisError.callSite()`; a component of the error needs no
lookup in the spec that made it, which `spec.callSite(error)` would.

### TypeScript

TypeScript can infer the most, and users expect it to, as Zod, Kysely, and
Drizzle have taught them. The builder is the `gecode-iris/build` entry
point of the `gecode-iris` package. It reads Iris 1.0 and follows the Rust
builder statement for statement, with the job shop format of the Rust
section. It is pure TypeScript: it prints the reader spec and parses it
with the package's `Spec`, which runs the Rust reader as WebAssembly. Like
the rest of the package, it reads integers as `number` and gives `bigint`
on request, `data.get(n, { bigint: true })`. `test/build-reading.test.ts`
in `typescript/` checks that this program prints the conformance case's
text exactly and reads its data:

```ts
import { distinct, p, range, SpecBuilder, until, word } from "gecode-iris/build";

const b = new SpecBuilder();
b.comment("#", "+++");
b.ignoreBlankLines();
const handles = b.instances((i) => {
  const nJobs = i.capture("n_jobs", range(1));
  const nMachines = i.capture("n_machines", range(1));
  const name = i.sections(until(p`${nJobs} ${nMachines}`), { skipOther: true }, (a) =>
    a.arm("name", ["instance"]).optional().read(word()),
  );
  const [, [machine, duration]] = i
    .field("jobs")
    .each(nJobs)
    .line()
    .block((job) => {
      const [, steps] = job
        .field("steps")
        .each(nMachines)
        .block((step) => {
          return [
            step.field("machine").read(range(0).below(nMachines)),
            step.field("duration").read(range(0)),
          ] as const;
        });
      job.check(distinct(steps[0]), "a job uses a machine twice");
      return steps;
    });
  i.key(name);
  return { name, nJobs, nMachines, machine, duration };
});
const spec = b.build(); // parses and checks the emitted text

const data = spec.read(input, "jobshop1.txt");
const jobs: number = data.get(handles.nJobs);
const machines: number[][] = data.get(handles.machine);
const label: string | undefined = data.get(handles.name);
```

A field reads like its text, left to right: `field("jobs")`, then the
prefixes `.each(n)`, `.eachAs(n)`, `.open()`, `.until(...)`,
`.untilNumber(...)`, `.untilBlank()` and `.line()`, then a finish:
`.read(reader)`, `.block(body)`, `.keyed(...)`, `.choice(body)` or
`.if(condition, then, otherwise)`. Each array prefix raises the handle's
depth. `block` returns the record's handle and the callback's value.
Readers are functions: `int()`, `range(lo).below(hi)` and
`range(lo).to(hi)`, `floatRange`, `bigintRange`, `decimal(places)`,
`oneOf`, `charsOf`, `word()`, `rest()`, `raw()`, `matrix(rows, columns,
reader)` and a named type, `ty(defineType(...))`. Arms of `sections` are
fluent, `a.arm(name, labels).optional().many().read(reader)`, with
`requiredWhen`, `readOr`, `after` and `keyed`, and `a.discard(labels)`
reads a section and keeps nothing. Patterns are tagged templates,
`` p`${nJobs} ${nMachines}` ``, whose interpolations are captures,
`discardCapture(reader)` or expressions.

A handle is `Field<V, D, P>`: its value type (`"int"`, which includes
decimals in their stored units, `"bigint"`, `"float"`, `"bool"`,
`"string"`, `"record"`, a matrix type such as `"intMatrix"`, or `"dyn"`), the
number of arrays its path crosses (0 to 8, or `null` past 8) and its
presence, `"required"` or `"maybe"`, which come from the success schema as
in Rust. `data.get(handle)` returns the entry with that type: `T | null`
for elements an array can leave absent and `| undefined` for a field that
can be absent. A handle is any object with the shape of the exported
`Handle` interface, `{ path, valueType, depth, presence }`, so `data.get`
accepts handles that the builder did not make, such as those of
`iris gen --lang typescript` or `Field.declared(...)`. `s.required(handle)`
asserts that a check makes a field present, `compute(name, value, { depth,
presence })` gives a computed field its own shape, and `build()` checks
every handle the builder returned against the success schema, as
`BuildError` kinds `"handle"` and `"presence"` at the call that made it.
`y.dynamic()` and `y.anyDepth()` read a field whose choice arms disagree on
its value type or its depth. `let(name, value)` returns a `Local`, an
expression that is not a handle.

Expressions are methods of their operands: `plus`, `minus`, `times`,
`div`, `rem`, `neg`, `eq`, `ne`, `lt`, `le`, `gt`, `ge`, `and`, `or`,
`not`, `is` and `get`, and functions such as `sum`, `min`, `max`, `size`,
`distinct`, `present`, `round`, `floor` and `ceil`. Comprehensions are
`over(xs).filter(...).sum((x) => ...)`, `.all` and `.any`. Operands must
have one type, as Iris 1.0 requires, so an int compared with a string does
not compile. A literal receiver takes `lit(1).minus(x)`, an int beyond the
safe integers `intLit(9007199254740993n)` and a float that prints with its
point `floatLit(3.0)`. A JavaScript `boolean` is not a condition, and an
expression is not text: `b.check(true)` and `` `${n}` `` throw a
`TypeError` that names the fix, and the type checker rejects the first.

A callback must not be `async`: the builder records statements in order
and rejects a callback that returns a promise. Errors name the caller.
Every statement records the frame of the user's call from `Error().stack`.
A `BuildError` and an `IrisError` from a built spec, whether from parsing,
reading, or cataloging, carry it as `callSite`, `{ file, line, column,
function }`, and its text adds the line `call site: FILE:LINE:COLUMN`. A
helper wrapped in `trackCaller` passes its own caller's frame on to the
statements it makes.

`iris gen builder --lang typescript SPEC` prints a builder program for a
1.0 spec: an exported `Handles` interface with one entry per handle, named
as the view names them, an exported `builder()` function that returns the
builder and its handles, and a block that prints the text when Node runs
the file. No language has a builder tier yet.

## Type safety for text specs

Many users will keep writing `.iris` text and still want typed access.
`gecode-iris-sema` already infers each name's value types, depths, and possible
absence. That is enough to generate the same handles a builder returns:

- **`iris gen --lang L SPEC`** prints a module of declared handles, in the
  style of the Java section, for Rust, Python, C++, Java, Kotlin, or
  TypeScript. A name whose facts are not a single value type and depth
  gets a dynamic handle. Every language has a printer. Rust reads
  Iris 1.0 and prints one `pub const` per entry of the success schema,
  named by its result path joined with `_` (`jobs_steps_duration` for
  `jobs.steps.duration`), to use by path (`jobshop::n_jobs`). Its depth is
  the number of arrays the path crosses, and it is `Maybe` when the success
  schema marks the entry absent in some result, so `check present` and
  `required` make it required. Locals, parameters and binders are not in
  results and get no handle. Python reads Iris 1.0 too and prints one
  module-level handle per entry with the same names, and `_` after a name
  that Python has:
  `jobs_steps_machine = iris.declared(("jobs", "steps", "machine"), iris.IntField[list[list[int]]])`,
  read as `data[jobshop.jobs_steps_machine]`; a declared handle reads data,
  but no builder accepts it. Two paths with one name, and the names `ib` and `iris`,
  are errors. C++ reads Iris 1.0 too and names its handles by the same
  rule. C++ prints a header of `inline constexpr` handles in a
  namespace named after the spec's file, read as
  `data.get(jobshop::jobs_steps_machine)`. Java prints a class of `public static
  final` handles named after the spec's file, with the path in lower camel case,
  read as `data.get(Jobshop.jobsStepsMachine)`; above depth 3 its handles read
  `Values`. Kotlin prints an `object` of the same names with Kotlin's types,
  read as `data[Jobshop.jobsStepsMachine]`. TypeScript reads Iris 1.0 and prints a module of object
  literals typed as `Handle`, named as the Rust view names them,
  `export const jobs_steps_machine: Handle<"int", 2, "required"> = {...}`,
  read as `data.get(jobshop.jobs_steps_machine)` after a namespace import;
  it imports only the `Handle` type, a reserved word is exported through
  an alias, `export { $if as if }`, and a depth above 8 keeps its value
  type with the depth `null`, as the builder's handles do. A field named
  `then`, which would make the module look like a promise, is an error.
  A name redefined with another value type, a
  depth that varies, and a parameter without a default are all dynamic, and
  so is a depth above 8 in Rust and Python; C++ templates take any depth. A name is `Maybe` when it is not always in the output,
  as in the builder. `repeat 0 {if 0 {x:int}}` runs no definition of `x`, but
  every read publishes its empty column, so `x` is not `Maybe`.
- **The `iris!` macro** (PLAN.md §8.1) expands to a value with a `spec`
  field and one field per handle, the handles that `iris gen --lang rust`
  prints, generated at compile time, so that Rust needs no generated file.
  Both forms name handles by the
  [rule for generated names](#4-users-choose-field-names-the-builder-chooses-internal-names),
  so a field `spec` or `root` is an error; `root(&data)` gives the record view of a
  result. The
  value's struct is declared inside the expansion and has no name outside
  it; code that keeps the parts stores `spec` and copies the handles.

  ```rust
  let jobshop = iris!(file = "jobshop.iris");
  let data = jobshop.spec.read_path("jobshop1.txt", &params)?;
  let jobs: i64 = data.get(jobshop.n_jobs);
  let label: Option<&str> = data.get(jobshop.name);
  let durations = data.get(jobshop.jobs_steps_duration);
  ```
- **In Java, an annotation processor** does the same at compile time.
  `@IrisSpec("jobshop.iris")` on a class generates its handle constants
  and matching nested records. `dev.gecode:iris-processor` is that processor; its
  handles are those of `iris gen --lang java`, beside the parsed spec and a
  record reader.
- **Deserialization** into user types is the third route: serde in Rust and
  kotlinx.serialization in Kotlin, both planned, and records in Java (see
  the Java section). Rust and Kotlin check shapes when they read. Java
  checks once, when the reader is created. None of them checks when the
  program is compiled.

Builders and generated views share the handle types, so a program can move
from a text spec to a builder, or the other way, without changing its data
access.

## Testing builders

Each implementation's builder is tested in four ways:

1. **Round trip over the corpus.** A generator in the Rust workspace,
   `iris gen builder --lang L SPEC`, prints builder code that reconstructs a
   reader spec. CI runs it on every reader spec in `conformance/cases/0.1`
   and `formats` that `iris check` accepts, 773 distinct files today, and
   for the languages whose builders write Iris 1.0, on every distinct
   spec in `conformance/cases/1.0` and `formats` that `iris check` accepts. It runs the generated
   programs in each language and compares their output with the original,
   as syntax trees. Whitespace, comments, redundant parentheses, and
   generated record names do not count as differences; for Iris 1.0,
   `compare --version 1.0` parses both specs with the grammar of
   `spec/1.0` and also renames binders consistently. The Rust round trip
   reads every case of each spec through the built spec as the case
   expects. It compiles the spec's views and its `iris!` expansions, from
   the file and inline, beside the builder program, whose handles must
   agree, reads each case through the expansions and `Spec::parse`, which
   must agree, and compares the record views and every handle with untyped
   access. The Python round trip runs every program in one process, reads
   every case through the built spec and compares every builder and view
   handle with untyped access. The TypeScript round trip reads every case
   through the built spec too, and compares the builder program's handles
   with those of the spec's view. The Java round trip does the same with the
   view, the handles and the records of the annotation processor, and the
   Kotlin one with the view and the types of the program's properties, whose
   nullability it reads through Kotlin's reflection.
   Rust, Python, C++, Java, Kotlin and TypeScript have generators so far. The generated code
   must pass the language's own tools unchanged before it runs: rustfmt and
   Clippy for Rust; `ruff format`, `ruff check` and ty for Python;
   clang-format and clang-tidy 22.1.8, with the `.clang-format` and
   `.clang-tidy` of `cpp/`, for C++, which then builds with the warnings
   of `cpp/` as errors; and google-java-format, through the Spotless
   check of `java/`, for Java, which then compiles in one javac run with
   the flags of `java/`, Error Prone and NullAway included; and ktfmt in
   kotlinlang style, through the same Spotless check, for Kotlin, which then
   compiles in one kotlinc run with the warnings as errors; and oxfmt,
   oxlint with `--type-aware --deny-warnings` and strict tsc, with the
   settings of `typescript/`, for TypeScript, which then runs in Node
   against the built package. The C++ round
   trip also runs as the CTest test `builder-round-trip`, with the
   compiler and flags of the CTest build.
   This proves that the builder covers the language and that its printer is
   right. The comparison is a new `gecode-iris-conformance` subcommand. The
   generator doubles as a migration tool for users who want to move a text
   spec into code.
2. **Idiomatic format builders.** Each format in `formats/` gets a
   hand-written builder in every language. These are the site's examples.
   Their tests read the format's cases and compare the data with the
   expected results. Every language has them: the C++ ones are headers in
   `cpp/examples`, which the CTest test `format-builders` runs on every
   format case, taking the reader spec's spans only where both select the
   same text and requiring every located error's call site in the header,
   while `format-builder-sources` compares each built text with its format
   as a syntax tree, the Java and Kotlin ones are in `java/iris-examples`,
   whose `FormatBuildersTest` does both for each language inside
   `./gradlew build`, and the
   TypeScript ones are in `typescript/examples`, which
   `test/format-builders.test.ts` runs on every format case inside
   `npm test`.
   The Python ones are in `python/examples`, through which pytest's
   `tests/test_format_builders.py` reads every format case, judging an
   error's place in the spec by its call site in the builder.
   The Rust ones are in `rust/gecode-iris/examples`, through which the
   `format_builders` test reads every format case by the same rule and
   compares each built text with its format as a syntax tree.
3. **Type tests.** Accesses must have the expected types, and misuse must
   fail to compile: Rust `trybuild`, TypeScript `@ts-expect-error` with
   a local type-equality helper, Python `assert_type` under pyright and mypy, C++
   `static_assert` and compile-failure tests in CTest, Java and Kotlin
   compilation tests.
4. **Builder checks.** Unit tests cover scope discipline, provenance,
   references and capture binding, unprintable text, handles that do not
   fit the success schema, and the mapping of errors to host call sites.

## Prior art and sources

- Kotlin type-safe builders and `@DslMarker`:
  [kotlinlang.org/docs/type-safe-builders.html](https://kotlinlang.org/docs/type-safe-builders.html).
- Python template strings, PEP 750, new in Python 3.14:
  [`string.templatelib`](https://docs.python.org/3.14/library/string.templatelib.html).
- Java string templates were withdrawn and removed from JDK 23:
  [JEP 465](https://openjdk.org/jeps/465),
  [JDK-8329949](https://bugs.openjdk.org/browse/JDK-8329949).
- Java features final by Java 25:
  [JEP 506, scoped values](https://openjdk.org/jeps/506),
  [JEP 511, module imports](https://openjdk.org/jeps/511), and
  [JEP 512, compact source files](https://openjdk.org/jeps/512). Java 27
  finalized no language features; Lazy Constants remain in preview
  ([JDK 27 release notes](https://www.oracle.com/java/technologies/javase/27-relnote-issues.html)).
- C++26 reflection (P2996) is implemented in GCC 16 behind `-freflection`:
  [GCC 16.1](https://isocpp.org/blog/2026/04/gcc-16.1).
- TypeScript 7, the native compiler, is stable:
  [InfoQ](https://infoq.com/news/2026/08/typescript-7-released/). Builder
  types need nothing beyond what TypeScript 5 already supports.
- Typed column handles: jOOQ. Expression overloading with a raising
  `__bool__`: SQLAlchemy and pandas. Inference from schema builders: Zod,
  Kysely, and Drizzle.
