# gecode-iris-gen

Generates spec builder programs and typed views from Iris 1.0 reader specs, as
described in [docs/builders.md](../../docs/builders.md). It belongs to the
builder work of [PLAN.md §8.15](../../PLAN.md#815-spec-builders). It depends
only on `gecode-iris-syntax` and `gecode-iris-sema`, and `iris gen builder` and
`iris gen` are its commands. Rust, Python, TypeScript and C++ have a builder
backend and a view printer; the other languages answer `ViewError::NoBuilder` or
`NoPrinter`, naming the task that ports them.

`builder_code` lowers a spec that `iris check` accepts into a `Program`, a flat
list of events with expressions in postfix form, and renders it. Nothing in a
`Program` belongs to one language, and neither lowering nor rendering recurses,
so generation handles every nesting that the language allows.

```rust
use gecode_iris_gen::{Language, builder_code};
use gecode_iris_syntax::LanguageVersion;

let parsed = gecode_iris_syntax::parse(b"x: int\n", "x.iris", LanguageVersion::V1_0)?;
let analysis = gecode_iris_sema::analyze(&parsed);
let code = builder_code(&parsed, &analysis, Language::Rust)?;
```

## Handles

`view` takes the success schema of a spec that `iris check` accepts, the shape
of every successful read, and `view::handles` gives one `HandleSpec` per field
of a result. A handle is named by its result path, joined with `_` in Rust, so
`jobs.steps.duration` is `jobs_steps_duration`. Its depth is the number of
arrays the path crosses, and it is maybe when the schema marks it absent in
some result, as an optional section field is unless a `check present` or
`required` says otherwise. Records and variant arms that one path reaches are
merged: a member below them has one handle, which is maybe when an arm lacks
the member. In `formats/wcnf`, both forms of the file have `formula.clauses`,
so `formula_clauses_literals` reads the literals of either, and
`formula_clauses_weight`, which only the older form has, is maybe. A field
whose arms or definitions disagree on its value type or depth gets a dynamic
handle, and so does a depth above 8. Locals,
parameters and binders are not in results and get no handle. The builder
program, the view and the `iris!` macro of gecode-iris take their handles from
here, so they cannot differ.

## The Rust backend

The program is a complete file that uses `gecode_iris::build`. Its `builder`
function returns the `SpecBuilder` and a `Handles` struct with one field per
handle, and its `main` prints the spec. Statements read like the text:
`jobs: [n] line { ... }` is `b.field("jobs").each(n).line().block(|s| ...)`.
The output passes `rustfmt` and `clippy -D warnings`, with these allowances:

- `builder` allows `clippy::approx_constant` when a float literal is close to a
  constant of `std::f64::consts`, and `clippy::eq_op` when the two operands of
  an operator are the same call-free expression. Both are what the reader spec
  says.
- Iris 1.0 has no numeric promotion, so operands have one type, and an operand
  whose type the builder cannot know statically goes through `.dynamic()`.

Each local gets a snake-case identifier that no keyword, builder function or
other name has, with a numeric suffix when it needs one: `fn` is `fn_2`, and so
is a name that is a closure parameter of the program, such as `b` or `s`. The
handles keep the identifiers of the views. A
`let` that nothing uses is emitted without a binding. A comprehension variable
longer than 8 columns gets a fresh name; the comparison renames binders, so
this changes nothing a spec can observe.

The layout follows rustfmt's widths for lines, calls and chains, and a part
too wide for its place goes into a `let` first. String literals are ASCII, with
everything else as `\u{...}`, because rustfmt measures display columns, and
only in ASCII is a length a width. `tests/rust_layout.rs` sweeps every layout
form across rustfmt's widths at the depths 0, 4 and 7. rustfmt lays out the
body of a closure several times for each closure around it, so the sweep takes
the blocks of a deep program apart, each at its own indentation, and checks
depth 7 that way and depth 4 both ways. Two forms are known to
differ from rustfmt at depth 7, a choice and a comprehension with a long binary
body, and the sweep stops at 36 columns there; the specs at the nesting limits
are not formatted.

## Rust views

`view_code` prints a module of record views and one `pub const` per handle,
such as `pub const jobs_steps_duration: Field<Int, D2> =
Field::declared(&["jobs", "steps", "duration"]);`. `root(&data)` gives a view
of the result with one method per field, which borrows the data; a choice is
an enum with one variant per arm and a `tag()`. A handle's identifier is its
path joined with `_` in snake case, raw where it is a keyword (`r#fn`), and
with a trailing `_` for `self`, `super` and `crate`. One wider than 40 columns,
which keeps the generated lines within rustfmt's simple layouts, keeps its
start and ends in `_` and eight hex digits of an FNV-1a hash of the whole. Two paths of one
identifier, such as a root field `a_b` and the field `b` of a record `a`, are
a `ViewError::HandleName` that names both, and so is a path whose identifier
is `spec` or `root`, which `iris!` gives its own members: no suffix depends on
the order of declaration, and `builder_code` fails the same way. A record
view's accessor has the identifier of its field's handle, by the same rules
applied to the field name alone. Types are the path in upper camel case
(`RootJobsSteps`), ending in eight hex digits of a hash past 60 columns, and a
choice's variants are its tags so (`Self_` for `self`). Two accessors of one
record, two variants of one choice or two types of one name are a
`ViewError::RecordViewName` that names both, never a suffix. The record
views bind only `data_` and `value_`, which no handle is named. `rust_view` gives
the same declarations as data, a `RustView` of the imports and one
`RustHandle` per handle, which `iris!` declares as struct fields.

From `rust/`:

```sh
cargo test --locked -p gecode-iris-gen
cargo test --locked -p gecode-iris --test view_soundness -- --nocapture
cargo test --locked -p gecode-iris --test builder_round_trip -- --nocapture
```

`rust_backend` checks the statements of each production, the imports, the
identifiers and the lint allowances, `rust_view` the handles and the view
text, and `record_views` the views of the record and variant forms.
`view_soundness` reads every case of the 1.0 corpus through generated views
and compares each handle with untyped access. `builder_round_trip` generates a
builder for every distinct spec of `conformance/cases/1.0` that `iris check`
accepts, with its libraries, and for the layout and lint specs of
`iris-gen/tests`. It checks them with rustfmt and Clippy, compiles them in one
program with the spec's views and its `iris!` expansion, whose handles must
agree, runs them, compares what they print with the original through
`compare --version 1.0`, which needs uv, and reads every case through the
built spec as the case expects. It prints `compared C, skipped S, extra E,
differences D`.

## The Python backend

The program is a complete module that imports `gecode_iris.build as ib`, and
`gecode_iris as iris` when it declares a handle. A
frozen `Handles` dataclass has one field per handle, named as the view names
it, its `builder` function returns the `SpecBuilder` and the handles, and
running the module prints the spec. Statements read like the text, as in Rust:
`jobs: [n] line { ... }` is `with b.field("jobs").each(n).line().block() as
jobs:`. The program targets Python 3.10, so line patterns are tuples, never
t-strings. The output passes, unchanged, `ruff format --check`, `ruff check`
with ruff's defaults and the B, I and UP rules (88 columns,
`--target-version py310`), `ty check`, and pyright and mypy in strict mode. It
writes ruff's layout itself, so nothing has to run ruff on it.

- Nested blocks with one statement each join into one `with` of several items,
  as ruff's SIM117 asks. A merged `with` moves its statements out by one level,
  so the program is laid out again until the merges stop changing.
- Python allows 20 nested blocks in one function, and each item of a `with`
  counts. A block deeper than 10 indentation levels becomes a function of its
  own, such as `def block_1(s_9: ib.Scope0[ib.Required]) -> None:`, beside the
  others in `builder`, which takes the block's scope. The arms of an `if` and
  the body of a `type` are functions too, as the builder takes them. Each of
  these functions has the types of what it takes and returns, which also select
  the overloads of `define_type` and `if_`.
- A comprehension body is a lambda when it needs no statement and fits on its
  line, and otherwise a local function that takes the comprehension variable
  and the binders it uses, so lambdas never nest.
- An operand whose Python type would not take the operator goes through
  `.dynamic()`, and a Python number or string on the left of an operator
  through `ib.lit`.

Locals follow the Rust backend's rules with Python's keywords, its soft
keywords (`match`, `case`, `type`, `lazy` and `_`), the names in `builtins` of
Python 3.10 and 3.15, and the program's names (`b`, `ib`, `iris`, `builder`,
`Handles`, numbered names such as `e1` and `block_2`, and E741's `l`, `O` and
`I`): `b` is `b_2`. A local stops at 24 columns; the spelling in the spec stays
whole in the string that the builder prints. A handle is named by its result
path joined with `_`, in snake case, with a `_` after a name that Python has,
such as `print_` or `l_`, and never with a numeric suffix: two
paths of one identifier, such as a root field `a_b` and the field `b` of a
record `a`, and the identifiers `ib` and `iris`, which a module's handles sit
beside, are a `ViewError::HandleName`. A handle that no definition of the
program has the type of, such as a field of a record type that a whole record
reads, is declared by its path through the data API, with
`iris.declared(path, handle type)` and an `iris.*` handle type. String literals are ASCII, with everything else
as `\xNN`, `\uNNNN` or `\UNNNNNNNN`, for the same reason as in Rust.

## Python views

The Python printer writes a module that imports `gecode_iris as iris`, the
data API alone, never the builder, and declares one handle per field of a
result with `iris.declared(path, handle type)`, named as the builder program
names its handles, such as
`jobs_steps_machine = iris.declared(("jobs", "steps", "machine"),
iris.IntField[list[list[int]]])`, with `| None` inside the brackets where the
schema marks the field absent. A depth above 8 and a field without one value
type and depth give `iris.DynField`. A declaration has the three layouts
`ruff format` gives a call of two arguments. The output passes
`ruff format --check`, `ruff check` with B, I and UP, and ty, and its handles
type-check under pyright and mypy.

`tests/python_backend.rs` checks the statements of each production, the
identifiers and the layouts, and `tests/python_view.rs` the text of each
handle type, the identifiers and the layouts of a view. With `IRIS_PYTHON`
naming an interpreter with `gecode_iris` and its lint group installed, such
as `python/.venv` after the `python/` setup in AGENTS.md, from `rust/`:

```sh
IRIS_PYTHON="$PWD/../python/.venv/bin/python" cargo test --locked -p gecode-iris --test python_round_trip -- --ignored --nocapture
IRIS_PYTHON="$PWD/../python/.venv/bin/python" cargo test --locked -p gecode-iris --test python_views -- --ignored --nocapture
```

`python_round_trip` generates a builder for every distinct spec of
`conformance/cases/1.0` and `formats` that `iris check` accepts, with its
libraries, and for the layout and lint specs of `iris-gen/tests`, checks them
with ruff and ty and with pyright and mypy in strict mode, and runs them in one
Python process with the spec's view,
whose handles must agree. It compares what they print with the original through
`compare --version 1.0`, which needs uv, and reads every case through the built
spec as the case expects, comparing every builder and view handle with untyped
access. It prints `compared C, skipped S, extra E, differences D`, with the
counts of case reads and handle entries. Specs at the nesting limits of the
syntax only have their programs checked and run. `python_views` writes a view
of every such spec and of specs that exercise dynamic, absent, escaped and long
handles, checks them with ruff and ty, checks `data[handle]` of every handle
with pyright and mypy in strict mode, and reads each case through its view,
comparing every entry with untyped access, and fails if a view imports
`gecode_iris.build`. It prints `Python views: M modules,
R reads, E entries compared`. Neither test stands for callers: the hand-written
client in [`python/release-check`](../../python/release-check/README.md) checks
fresh views against the names and types it expects.

## The TypeScript backend

The program is a complete ES module that imports `gecode-iris/build`. It
exports a `Handles` interface with one `readonly` entry per handle, such as
`readonly jobs_steps_machine: Field<"int", 2, "required">;`, and
`export function builder(): [SpecBuilder, Handles]`, which returns the
builder and its handles; under `if (import.meta.main)` it prints the spec.
Statements read like the text: `jobs: [n] line { ... }` is
`b.field("jobs").each(n).line().block((s1) => ...)`. The output passes
oxfmt, oxlint with `--type-aware --deny-warnings`, and tsc in strict mode
unchanged, each with the settings of `typescript/`, without a cast or `any`.
When a float literal is close to a constant of `Math` the program starts with
`// oxlint-disable oxc/approx-constant`, since the literal is what the reader
spec says.

- A function is an arrow function whose parameter is numbered by depth: `s1`
  for a block's scope, `a1` for the arms of `sections`, `c1` for a choice,
  `i1` for instances and `r1` for a reader. Its definitions that later
  statements use come back in an object, `return { m, steps };`, bound as
  `const [jobs, o1] = k1.block(...)` and used as `o1.m`, so that no inner
  name hides an outer one, which oxlint's `no-shadow` refuses.
- Functions nested more than 8 deep return nothing, so that nested blocks do
  not return ever more definitions; their handles, and those of fields that
  the program cannot name, such as one computed from a host constant, are
  declared by path, `const h1 = Field.declared({ path: [...], ... })`.
- Operators are methods, `x.plus(1)`, `x.div(2)`, `x.rem(3)`, `x.lt(y)`,
  `v.is("p")`, and the functions are `sum`, `min`, `max`, `size`,
  `distinct`, `present`, `round`, `floor` and `ceil`. A comprehension is
  `over(xs).all((x) => ...)`, with `.filter(...)` for its condition. A
  number or string on the left of an operator goes through `lit`, an int
  beyond the safe integers through `intLit(9007199254740993n)` and a float
  through `floatLit`.
- A pattern is a `p` template whose interpolations are captures and
  `discardCapture(reader)`; it escapes backticks, `${` and backslashes.
- The layout is oxfmt's at width 100: a call goes on one line if it fits,
  and otherwise puts each argument on a line of its own with a trailing
  comma, unless only its last argument, an object, an array or an arrow
  function with a block, breaks. A reader chain with a function is bound to
  `const k1 = ...` first unless it is short, a comprehension goes into
  `const e1 = ...` (and a filtered source into `f1`), and so does a value
  too wide for its place, such as a long string or a type's name. Broken
  type arguments have no trailing comma.

The program has one import, which names each value of `gecode-iris/build`
that it uses and, as `type Field`, the handle type, since oxlint refuses an
unused import.

Identifiers of locals keep the spec's spelling, cut to 24 characters and
without an underscore at either end, which oxlint's `no-underscore-dangle`
refuses. A name that JavaScript reserves, that `gecode-iris/build` exports or
the program uses, such as `b` or `name`, or that another name has gets a
numeric suffix: `in` binds `in2`. A name of the form of the program's
numbered names, such as `e1` or `k`, gets a `v`: `e1v`, `kv`. Handles keep
the identifiers of the views, so the `Handles` object maps them,
`in: in2`, with a computed key for `["__proto__"]`. String literals are
ASCII, in double quotes unless the text has more of them than single quotes,
with everything else as `\uNNNN` escapes of UTF-16 units.

## TypeScript views

The TypeScript printer writes a module that imports only the type
`Handle as $Handle` from `gecode-iris` and exports one object literal per
handle, such as
`export const jobs_steps_machine: $Handle<"int", 2, "required"> = { ... }`
with the fields `path`, `valueType`, `depth` and `presence` on lines of their
own, which is the layout oxfmt keeps. `data.get` takes any object of that
shape, so a view loads no code and works with every entry point of the
package. A depth above 8 is the depth `null` with the value type kept, as the
builder does. A handle's identifier is its path joined with `_`, as in Rust.
One that is a keyword, or that starts or ends with `_`, which oxlint's
`no-underscore-dangle` refuses for a `const`, is declared as `$if`, `$_n` or
`$n_$` and exported through an alias, `export { $if as if }`. Two paths of
one identifier, or a field named `then`, which would make the module
namespace look like a promise to `await import(...)`, are a
`ViewError::HandleName` that names both paths: no suffix depends on the
order of declaration, and `builder_code` fails the same way. A spec without
handles gives a module that re-exports the `Handle` type, since an empty
file, a script and `export {}` all fail oxlint or an import.

`tests/typescript_backend.rs` checks the statements of each production, the
imports, the identifiers, the handle names and the layouts, and
`tests/typescript_view.rs` the view text of each handle type, the aliases,
the depths and the widest lines. After `npm ci` and `npm run build` in
`typescript/`, from `rust/`:

```sh
cargo test --locked -p gecode-iris --test builder_round_trip_typescript -- --ignored --nocapture
cargo test --locked -p gecode-iris --test typescript_views -- --ignored --nocapture
```

The round trip needs Node 22.18 or later and uv. It writes a builder and a
view of every distinct spec of the 1.0 corpus that `iris check` accepts, and
of the layout, operand, name, text and float specs of its own and the limit
specs, to `target/tmp/typescript-round-trip/src`, beside a `tsconfig.json`
that extends the one of `typescript/` and a link to it as `gecode-iris`. It
checks them in batches with oxfmt and oxlint and in one tsc run, and runs
them in one Node process with `typescript/test/round-trip-runner.ts`, which
the package does not ship. The runner compares each program's handles with
its view's and reads every case through the built spec as the case expects;
the round trip compares what the programs print with the original through
`compare --version 1.0`. The limit specs skip oxfmt. The program of 256
nested blocks is only type-checked, in `src/deep`, since Node's type
stripping fails on it and the failure breaks later imports in the process.
It prints `compared C, skipped S, extra E, differences D, case reads R`.

The views test writes the view of every spec of the 1.0 corpus that
`iris check` accepts and of specs that exercise reserved and underscore
names, depths of 9, choices and optional arms, and line widths, and checks
them with oxfmt and oxlint as `typescript/` configures them. One tsc run
accepts them and a program that pins the type of `data.get(handle)` and
`data.get(handle, { bigint: true })` for every handle; the program then reads
each case, compares every entry with untyped access, and checks that every
root field has a handle. It prints `TypeScript views: M modules, R reads, E
entries compared`. Both tests are ignored because they need Node and the
built package; `.github/workflows/typescript.yml` runs them.
`tests/typescript_project/mod.rs` in gecode-iris holds the project setup and
the checks that they share.

## The C++ backend

The program is a complete file that includes `<iris/build.hpp>`. In an
anonymous namespace with `using namespace iris::build`, a `Handles` struct
has one member per handle, named as the view names it, and `builder`
returns the `SpecBuilder` and the `Handles`; `main` prints the spec, or the
error and exit status 1. Statements read like the text, as in Rust: blocks
are lambdas taking `auto &` scopes, which return the variables that later
statements use, as one value or a `std::tuple`, and the statement that calls
one takes them apart with a structured binding after it returns, so no
name of a block shadows one outside under `-Wshadow`. The events are walked
with a loop and a stack of open lambdas, so nothing recurses with the spec.

It targets C++23 and compiles without warnings under the flags of `cpp/`.
The output passes, unchanged, clang-format 22.1.8 with `cpp/.clang-format`
and clang-tidy 22.1.8 with `cpp/.clang-tidy`. It writes clang-format's
layout itself: each statement is kept to the few layouts whose formatting is
plain, of which clang-format takes the one with the fewest lines, and a part
that would not fit moves into an `auto` first. A trailing lambda's body
goes on lines of its own, a string literal too long for any line splits
after spaces into adjacent literals, and a braced list too long for any line
wraps inside its brace, as clang-format wraps them. A line that still does
not fit stands between `// clang-format off` and `// clang-format on`: no
builder of the format library has one.

- A block whose lambdas would nest 8 deep in one function, since compilers
  bound the nesting of brackets, becomes a function before `builder`, such
  as `auto block_1(Scope<3, Presence::Required> &s4)`, when the type of its
  scope is known, and takes the variables it uses from outside as
  parameters: the definitions that the lowered program uses inside the
  block but binds outside it, and the temporaries of the writer.
- An operand that a function or operator refuses goes through
  `.dynamic()`, as Iris 1.0 has no numeric promotion.
- Binders of comprehensions print as the builder's fresh names; the
  comparison renames binders, so this changes nothing a spec can observe.

Identifiers are lower snake case, as clang-tidy's naming check asks, and
ASCII. A local that is a C++ keyword, a macro of the C and POSIX headers or
of compilers, a function of `iris::build`, a name of the program (`b`,
`builder`, `handles`, `main`, `error`, `detail`) or the identifier of
another name gets a numeric suffix, and stops at 24 columns before it. A
handle never gets a numeric suffix: one that is a keyword, a macro or the
namespace `iris` or `std` ends in `_field` (`class` is `class_field`, and
`NULL` is `null`), one wider than 40 columns keeps its start and ends in
`_` and eight hex digits of an FNV-1a hash of the whole, and two paths of
one identifier, such as `aB` and `a_b`, or `class` and `class_field`, are a
`ViewError::HandleName` that names both, from `builder_code` and the view
alike. String literals are ASCII, with every other byte as a three-digit
octal escape, and a string with a NUL is a `std::string_view` literal.

## C++ views

`view_code` with `Language::Cpp` prints a header that includes
`<iris/handle.hpp>` and declares one `inline constexpr` handle per entry of
the success schema, such as
`inline constexpr iris::Field<std::int64_t, 2> jobs_steps_machine{"jobs.steps.machine"};`,
with `iris::Presence::Maybe` for an entry that may be absent and
`iris::dynamic_depth` for a dynamic one. They live in a namespace named
after the file name of the spec's origin, which `view_code_from` takes, so
`job-shop.iris` gives `job_shop::`, a name that starts with a digit gets
`spec_` first, a keyword gets `_view`, and `-` gives `spec`. Templates take
any depth, so every depth up to the dynamic one has a typed handle. A
declaration takes the layout clang-format gives it, and one whose literal is
too wide for every layout stays on one line between `// clang-format off`
and `// clang-format on`.

The C++ round trip needs clang-format 22.1.8, CMake 3.28 or newer, and a C++23
compiler. It generates a builder and a view for every spec of the Rust round
trip, checks them with clang-format and, when `IRIS_CLANG_TIDY` names
clang-tidy 22.1.8, with clang-tidy, builds them against `cpp/` with the
warnings as errors and runs them. Each program checks that every handle of
its `Handles` has the type and path of the view's handle of that name, and
prints its spec. The test compares the printed spec with the original as a
syntax tree and judges every case with the Rust reader on the printed text.
The views test below compares the entries of every handle with untyped
access. CMake
finds the compiler, so `CXX` and `CMAKE_GENERATOR` choose it, and `IRIS_CMAKE`
names CMake. `IRIS_CXX_FLAGS` and `IRIS_EXE_LINKER_FLAGS`, when set, replace
the build's compile and link flags, those of its Debug configuration included.
The views test compiles the views of every spec of `conformance/cases/1.0`
and `formats` that `iris check` accepts and of extra specs for spellings,
depth and widths in one program, pins each `get` type with `static_assert`
and compares every entry with untyped access on each case. From `rust/`, with uv:

```sh
IRIS_CLANG_FORMAT="$(uvx --from clang-format==22.1.8 which clang-format)" \
IRIS_CLANG_TIDY="$(uvx --from clang-tidy==22.1.8 which clang-tidy)" \
  cargo test --locked -p gecode-iris --test builder_round_trip_cpp -- --ignored --nocapture
cargo test --locked -p gecode-iris --test cpp_views -- --ignored --nocapture
cargo test --locked -p gecode-iris-gen --test cpp_backend --test cpp_view
```

On macOS, export `SDKROOT="$(xcrun --show-sdk-path)"` for clang-tidy. The
programs build in shards under `target/tmp/cpp-round-trip`, in one build
directory per compiler and set of flags, so a second run compiles only what
changed. The `builder-round-trip` and `generated-views` tests of `cpp/` run
them with that build's compiler and its compile and link flags, those of its
configuration included, so that the `asan` preset builds the programs under
ASan and UBSan.

## Archived 0.1 API

The sections below describe the backends and printers of the other languages
at revision `e32d9f308c9593116505843ef1f3cb432250cd56`, which their 1.0 tasks
port. See [development checks](../../conformance/gaps/README.md).

## The Java backend

The program is a complete file without a package declaration, which the caller
adds. It holds `final class SpecBuilder`, whose `static Builder specBuilder()`
returns the builder and whose `main` prints the spec. It uses the static
methods of `dev.gecode.iris.build.Iris`, compiles under the flags of `java/`
(`-Xlint:all -Werror`, Error Prone and NullAway) and passes google-java-format
unchanged, as Spotless runs it in `java/`. It writes google-java-format's
layout itself: a call goes on one line if it fits, and otherwise breaks after
its opening parenthesis and puts its arguments on one line, fills lines with
them when each is at most 9 columns, or puts each on a line of its own. An
assignment breaks after `=` first, and a block lambda that is the only argument
stays on the call's line.

- Every handle is a field, such as
  `private static final DynField x = dynamic("x");` or
  `private static final RecordName job = recordName("job", "jobs");`, so that a
  statement may name a handle defined later in the spec. A name that the spec
  never defines is a local `var x = undefined("x");`, and `_` as a name is
  `forward("_", Dyn.class)`.
- Blocks are `Runnable` lambdas. A block whose statements would start beyond
  column 36 becomes a method, such as `private static void block1(IntType t)`,
  that takes each type and undefined name from an enclosing method that it
  uses.
- A type that a statement uses is a local `var t = defineType("t", ...);`.
- An `if` chain is a sequence of statements: `ifThen`, then `elseIf`,
  `otherwise` or `elseReadIf`.
- A comprehension is `sum(over(xs).named("v"), v -> body)`, with `_ ->` when the
  body does not use its variable. A body that does not fit on its line becomes
  a method `private static Expr body1(DynExpr v)` that takes the
  comprehension variable and any outer variables it uses.
- A Java number or string on the left of an operator goes through `lit`, and an
  operand that the types of `dev.gecode.iris.build` refuse goes through
  `.dynamic()`, such as both sides of `1 == "b"`. `gecode.int_max` is
  `Gecode.intMax`. More than three `sections` clauses go in a `List.of`.
- A value too wide for its place goes into `var e1 = ...;`, and a long string
  into a constant `private static final String T1`, split into pieces that each
  fit a line.

Identifiers are lower camel case, as the Google Java style asks: `n_jobs` binds
`nJobs`. A name that is a Java keyword, literal, contextual keyword or `_`, the
program's `args`, or the identifier of another name gets a numeric suffix: `if`
binds `if2`. A name like a temporary gets a `v` first, so `e1` binds `e1v`.
Fields and locals share the suffixes, so `type record` binds `record2`. A name
stops at 24 columns and a comprehension variable at 12; the spelling in the
spec stays whole in the string that the builder prints. String literals are
ASCII, with everything else as `\uNNNN` escapes of UTF-16 units.

The Java round trip needs Java 27, on `PATH` or in `JAVA_HOME`. It writes every
builder in a package of its own under `target/tmp/java-round-trip` and passes
them to the `iris-round-trip` module of `java/`, whose Gradle build checks them
with Spotless, compiles them in one javac run with the runner, and runs the
runner, which writes what each program prints. From `rust/`:

```sh
cargo test --locked -p gecode-iris --test builder_round_trip_java -- --ignored --nocapture
```

Gradle's output goes to `target/tmp/java-round-trip/gradle.log`, which a
failure prints.

## The Kotlin backend

The program is a complete file without a package declaration, which the caller
adds. Its `fun specBuilder(): IrisBuilder<Unit>` returns the builder of
`dev.gecode.iris.kotlin.build`, and its `main` prints the spec. It compiles under
the flags of `java/`, warnings as errors, and passes ktfmt in kotlinlang style
unchanged, as Spotless runs it in `java/`. It writes ktfmt's layout itself: a
call goes on one line if it fits, and otherwise breaks after its opening
parenthesis and puts each argument on a line of its own, with a trailing comma
when there are several; ktfmt never fills a line with arguments. An assignment
breaks after `=` first, and a block is a trailing lambda, `repeat(n) { ... }`.

- Every handle is a top-level property, such as
  `private val x = dynamic("x")` or
  `private val job = recordName("job", "jobs")`, so that a statement may name a
  handle defined later in the spec. A name that the spec never defines is a
  local `val x = undefined("x")`, and `_` as a name is `forwardDynamic("_")`,
  since both are statements of the open scope.
- A block whose statements would start beyond column 36 becomes an extension
  function on the class of its scope, such as
  `private fun DeepScope.block1(t: IntType)`, that takes each type and
  undefined name from an enclosing function that it uses. The arms of
  `sections` stay where they are.
- A type that a statement uses is a local `val t = defineType("t", ...)`.
- An `if` chain is a sequence of statements: `ifThen`, then `elseIf`,
  `otherwise` or `elseReadIf`. An arm's options are named arguments,
  `arm("b", optional = true, last = true)`, and an optional arm with a block is
  `optionalArm`.
- Operators are Kotlin's: `+ - * / %` and unary `-` as operators, comparisons
  and `&& || == !=` as the infix functions `lt`, `and`, `eq` and the others, `!`
  as an operator, `^` as `pow`, and `lo..hi` and `range(lo).below(hi)` as ranges,
since ktfmt 0.64 removes the import of `rangeUntil` that `lo..<hi` needs. Every
  infix call has the same precedence in Kotlin and associates to the left, so
  an infix operand that is itself an infix call goes in parentheses. A record
  field is `x[field]` and an index `x.at(i)`.
- A comprehension is `sum(over(xs).named("v")) { v -> body }`, with `_ ->` when
  the body does not use its variable, and no parameter for a variable named
  `it`, which is the lambda's own. A body that does not fit on its line
  becomes a function `private fun body1(v: DynExpr): Expr` that takes the
  comprehension variable and any outer variables it uses.
- A Kotlin number or string on the left of an operator goes through `lit`, and
  an operand that the types refuse goes through `.dynamic()`, as in Java.
  `gecode.int_max` is `Gecode.intMax`.
- A value too wide for its place goes into `val e1 = ...`, and a long string
  into a constant `private const val T1`, which keeps it whole, as ktfmt does.

The program imports each declaration of `dev.gecode.iris.kotlin.build` that it
names, the operator functions of `%`, unary `-` and `..` among them,
since detekt refuses a wildcard import and ktfmt removes an unused one.

Identifiers are lower camel case. A name that is a Kotlin hard keyword or `_`,
a property of every scope (`depth`, `record`, `session`), or the identifier of
another name gets a numeric suffix: `val` binds `val2`. Temporaries, lengths and
other rules are Java's. String literals are ASCII, with `$` escaped and
everything else as `\uNNNN` escapes of UTF-16 units.

The Kotlin round trip needs Java 27, like the Java one. It writes every builder
in a package of its own under `target/tmp/kotlin-round-trip` and passes them to
the `iris-kotlin-round-trip` module of `java/`, whose Gradle build checks them
with Spotless and detekt, compiles them in one kotlinc run with the runner, and
runs the runner. detekt uses the build's rules, except four that measure the
spec rather than the generated code, such as `MagicNumber`; the module's
`detekt.yml` lists them and says why. From `rust/`:

```sh
cargo test --locked -p gecode-iris --test builder_round_trip_kotlin -- --ignored --nocapture
```

Gradle's output goes to `target/tmp/kotlin-round-trip/gradle.log`.

## Views

`view` turns a spec that `iris check` accepts into a `View`, a list of handles
that belongs to no language, and `view_code` prints it. Each `Handle` holds the
entry's name and its `Access`: `Typed` with a value type, a depth and whether the
entry may be absent, or `Dynamic`. Every fact comes from
`SemanticModel::output_entries`; this crate infers nothing. A typed handle is a
promise that `get` cannot fail on data that a read produces, so an entry is
`Dynamic` unless its facts leave one value type and one depth. `Num` needs each
definition to leave both int and float open, so `x:int x:float` is `Dynamic`.

The Java printer writes a class named after the file name of the spec's origin
in upper camel case, so `dimacs-cnf.iris` gives `DimacsCnf`, without a package
line, which the user adds after the first comment. It declares one
`public static final` handle per entry with the factories of
`dev.gecode.iris.build.Iris`, such as
`public static final IntField<List<long[]>> machine = int2("machine");`, with
`.optional()` and JSpecify's `@Nullable` for an entry that may be absent. The
factories type depths 0 to 3; above, `intN("v", 9)` and its kin read a `Value`.
Identifiers follow the builder program's rules, including the 24-column cut,
without its temporary names, and avoid the keywords, the members every class
has, `spec` and `reader`, which iris-processor adds to its handles class, and
`java`, which would hide the package of the qualified names in that class. A
declaration takes the layout google-java-format gives it. The types of
`java.lang` are qualified, as in `IntField<java.lang.Long>`, so that a class
of the same simple name in the user's package cannot take their place;
google-java-format would remove an import of them. The Kotlin printer writes an
`object` of the same handles, such as
`public val machine: IntField<List<LongArray>> = int2("machine")`, with the
factories of `dev.gecode.iris.kotlin.build`, Kotlin's names for its keywords and
those factories, and the layouts ktfmt gives in kotlinlang style. It imports
the standard library's types that it names, such as `kotlin.Long`, since a
class of the same name in the user's package would take the place of a default
import but not of an explicit one.


`tests/java_view.rs` and `tests/kotlin_view.rs` check the Java and Kotlin
text of each handle type, the class or object name, the identifiers and the
layouts. From `java/`, `./gradlew :iris-views:test` prints the views of every
format and of specs that exercise redefinitions, parameters, absence, reserved
names, a depth of 9 and line widths with the CLI, compiles them with the build's
flags, Error Prone, NullAway, detekt, google-java-format and ktfmt, and compiles
the classes iris-processor writes for the same specs. It pins every handle's type
against the Java library's entries, checks that the processor's handles have
the CLI's identifiers and types, and reads each format case and a case of each
spec through the Java view, the Kotlin view, the processor's handles and its
record, comparing every entry with untyped access. `./gradlew build` runs it.

The round trips print `compared C, skipped S, extra E, differences D`. They
fail on any difference, when compared and skipped specs do not add up to the
corpus, or when fewer than 770 specs are compared. `tests/round_trip/mod.rs` in
gecode-iris holds what they share: the corpus, the extra specs of the layout
and lint rules, and the limit specs.
