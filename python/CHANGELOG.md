# Python changelog

## Unreleased

### Breaking changes

- The `iris` console script prints a stop at a limit and a file that cannot be
  read as a stop document with `--error-format json`, where it printed text.
- Line breaks follow the rule of the Specification: a break stands inside
  brackets, after a binary operator, the `:` or `=` of a declaration, `{`, a
  comma or the `|` between labels, and before a check's message or the body of
  an `after` arm, and nowhere else. A string that holds NUL fails dzn export
  with the new code `E-EXPORT-VALUE`.
- The `iris` console script has the commands of the Rust CLI for Iris 1.0:
  `iris read --index N`, `--key K` and `--all`, `iris list --json`,
  `--library FILE` for `check`, `read`, `list` and `gen`, and the limits
  `--max-work` and `--max-file-bytes`. A `--param` name given twice is a
  usage error (exit 2), and `iris list --dzn` is removed. A result that cannot
  be written, as when standard output is closed, exits 1, where `iris check`
  used to panic with status 101.
- The package reads Iris 1.0, and `LANGUAGE_VERSION` is `"1.0"`. A read
  gives `Data`, a view of its root record that copies nothing: `data.jobs`
  and `data["jobs"]` give a field, `data["jobs", 0, "steps"]` the value at a
  path of field names and indices, a record or the selected arm of a variant
  is a `Record` view, an array an `Array` view and a matrix a `Matrix` view
  with `shape` and `strides`. Views stay valid after the `Spec` and later
  reads are gone, and threads can share them. An absent optional field is
  `None` as an attribute, and mapping access raises `KeyError` for it.
  `to_python(view)`, `data.to_dict()`, `array.to_list()`, `matrix.to_list()`
  and `data.project(...)` copy into plain values, a record into a `dict` in
  field order and a variant into its arm's `dict` with the tag at `"$tag"`
  first. The module functions `fields`, `tag`, `schema_of` and `to_python`
  inspect views, so a field may be named `items` or `schema`; `Value`
  describes a view's values and `PlainValue` the copies. `Data.entries`,
  `Data.ints`, `Data.array` and the `Entry` type are gone. Access errors are
  `AttributeError`, `KeyError`, `IndexError` and `TypeError` naming the path
  reached.
- `Data` reads `bigint` values, exact decimals as `int`s in their stored
  units, floats, booleans, matrices of ints, decimals, bigints and floats,
  and the variants of `choice` readers. A bigint is an exact `int` of any
  size, beyond Python's limit on converting long digit strings too.
- `data.column(*names)` and `array.column(*names)` gather the leaves of a
  path in one pass with the GIL released into a `Column`, with `kind`,
  `places`, `rank`, flat `values`, `offsets` for ragged rows, `shape`,
  `strides` and `mask`. With numpy, `column.to_numpy(dtype=None, *,
  fill=None)`, `array.to_numpy()` and `matrix.to_numpy()` copy once into a
  numpy array. `dtype` narrows ints and bigints to `"int8"` to `"uint64"` or
  a numpy type after checking every value, and `narrow(view, key, target)`
  checks one int; a value that does not fit raises the new
  `NarrowingError`, an `OverflowError` with its `path`, `value`, `target`,
  `min` and `max`.
- `Schema` describes the type of a value: `spec.schema`, `spec.key_schema`,
  `Instances.schema`, `Data.schema` and `schema_of(view)` give it, with
  `kind`, `places`, `element`, `fields`, `arms` and `to_json()`.
- `Data.to_dzn` renders the record as the Specification's dzn export and
  raises a `gecode_iris.Error` with code `E-EXPORT-SCHEMA` or
  `E-EXPORT-NAME` when the schema has no dzn form. The spec builder still
  writes Iris 0.1.
- `Spec.parse` and `Spec.load` take `libraries=`, an iterable of `Library`
  objects registered in the order given, whose constants the spec uses
  through qualified names such as `Gecode.max_int`. `Library(namespace,
  constants)` builds a typed table from a mapping or `(name, value)` pairs,
  with `BigInt(value)` marking an Iris `bigint` of any size;
  `Library.parse(text, origin)` reads a portable declaration. A library has
  `namespace`, `origin`, `declaration` and `constants`. `spec.libraries`
  gives them back.
  `Spec.read` passes `params=` to the spec's `param` declarations as
  strings; the default of a missing parameter is evaluated once, in
  declaration order, before any input is read.
- `Spec.catalog` returns a `Catalog` of `CatalogEntry` objects, each with
  its `index`, `key` and `rejection`, a `gecode_iris.Error` or `None`, in
  place of a `Data`. The new `Spec.read_all` returns every instance as an
  `Instances` sequence of `Data`, `Spec.read` selects one instance with
  `index=` or `key=`, and `Error.instance` names the instance an error was
  found in.
- `read`, `read_all`, `catalog` and `Data.to_dzn` take `max_work=` and
  `cancellation=`, a `CancellationToken` whose `cancel()` stops an operation
  from any thread. A stop, and an input or spec too large to read, raise the
  new `ResourceStop` with `reason` `"work"`, `"cancelled"` or `"size"`, in
  place of the `ValueError` for a source that was too large.
- `Error.path` holds field names and indices. Add `Error.input_span` and
  `Error.spec_span`, byte ranges; `Error.input_location`,
  `Error.spec_location` and the `Location` type with `origin`, `line` and
  `column`, so that an error carries both its input location and its reader
  spec location, as in Rust, TypeScript, C++ and Java; `Error.error_class`,
  such as `"check"`; and `Error.context`, a tuple of `Witness(path,
  input_span, input_location)` around a failed check's witness. `line`,
  `column` and `origin` are unchanged. Errors, resource stops and narrowing
  errors pickle.

- `gecode_iris.build` builds Iris 1.0 reader specs and follows the 1.0 Rust
  builder statement for statement: `b.field("jobs").each(n).line().block()`,
  entered with `with`, is `jobs: [n] line { ... }`, with `read`, `pattern`,
  `keyed`, `choice`, `if_`, `sections(...)` with `arm` and `discard`,
  `instances`, `let`, `compute`, `capture`, `check` and `required`. A
  `with` gives `Scope0` to `Scope8`, after the arrays above it, or
  `ScopeN`; a handle such as `IntField[list[int | None]]` is named by its
  result path and typed by what `data[handle]` returns, and `build()`
  checks every handle against the success schema, raising `BuildError` of
  kind `"handle"` or `"presence"` at the call that made it. Expressions have
  one value type; `.dynamic()` leaves it to `build()`. Iris `/` and `%` are
  `ib.div` and `ib.rem`, `x is tag` is `x.is_("tag")`, a record field is
  `get(handle)` or `member(name)`, `ib.over(...)` builds comprehensions and
  `ib.library(...)` library constants. `data[handle]` raises `TypeError`
  when the handle does not match the field and `KeyError` when the field is
  absent. The handle classes, `Field` and `IntField` to `DynField`, and
  `declared(path, handle type)`, which takes a result path, a tuple of field
  names, belong to `gecode_iris`, so `iris.declared` replaces
  `ib.declared`; the builder's handles derive from them. The 0.1
  statements, `forward`, `set`, `ib.bind`, `data.ints(handle, ...)`,
  `data.array(handle, ...)` and the `gecode_iris.build.gecode` module are
  gone. `iris gen builder --lang python` and `iris gen --lang python` print
  1.0 builders and views, whose handles are named by their result paths,
  `jobs_steps_machine` for `jobs.steps.machine`; a view imports `gecode_iris` as `iris` and never
  the builder. Two paths of one name, or the name `ib` or `iris`, are an
  error in place of a numeric suffix. To migrate, rewrite builders with the
  1.0 statements, or generate them with `iris gen builder --lang python`,
  and rename handles to their paths.
- In the builder a section arm takes every reader that the language gives it:
  `arms.arm("xs", "X").inline().each(n).read(ib.int_)` is `xs: "X" [n] int`,
  and a scalar, a matrix, `ib.raw`, `ib.chars` or a named reader goes through
  `.read(...)`. The payload of `.keyed(low, high)` does the same, and a
  discarded arm has `.inline()`, `.after()` and `.keyed(...)`, which it lacked
  although `iris gen builder` printed the last two.

- After `check n > 0` an arm `required when n > 0` is required in the result
  schema and has a required handle in generated views. A check's comparison
  of an int, a bigint or a `size` with a literal bounds it, and bounds
  combine through `!`, `&&` and `||`.
- Of facts that contradict each other, as in `check k < 3 && k > 5` or
  `check v is a` before `check v is b`, the first one decides the later
  conditions and the arm of v in the schema. The schema used to show v
  without any arm, although no result can pass both checks.
- Facts that checks establish one after another count together. After
  `check present(x)` and `check n > 0`, an arm `required when present(x) && n > 0`
  is required in the result schema, as after one check of both, and so is an arm
  whose condition names another arm that a check makes required.
- A fact about `rows[0]` serves later conditions and expressions. After
  `check rows[0] is cap`, `rows[0].limit` has the type that the arm `cap` gives
  it, `required when rows[0] is cap` is known true, and a computed field that
  names the element shows its arm. The type of the array's elements stays as
  it is.
- A use of an earlier section arm that can be absent or repeat is reported at
  its place in source order. Any other error in the sections used to come
  before it. In a type definition that nothing uses, it used to be
  accepted, and a valid use there did not make the arm a prerequisite.

- The views that `iris gen --lang python` prints give a required handle to an
  entry that an `if` defines on every path through it, such as `x` after
  `if !defined(x) {let x = 0}`, where the handle used to allow `None`.

- In `gecode_iris.build`, a `param` whose default is a bare handle of depth 0,
  outside every repeat, keeps depth 0, so its handle has the type that
  `iris gen --lang python` gives. Before, its handle had an open depth.
  Literal and scalar-expression defaults already kept the scope's depth.
- Document that `Data.to_dzn` quotes an entry name that is not an identifier
  and raises `RuntimeError` for one that MiniZinc cannot quote. This follows a
  fix in the Rust renderer for data a host builds; a read gives only Iris
  names, so read data is unchanged.
- Copy values of any depth to Python objects without native recursion.
  The 0.1 `data[name]`, `Data.to_dict` and `Data.array` used one native
  stack frame per array level, so an array of 1,000 dimensions crashed a
  thread with a 64 KiB stack.
- The wheels and the source distribution include `THIRD-PARTY-NOTICES.txt`,
  with the licences of the Rust crates compiled into the extension.
- A subnormal float, or one that underflows to zero, is a valid library
  constant, builder literal and reader-spec literal, as the README states:
  `Library("G", {"f": 5e-324})` and `b.check(f != 5e-324, ...)` no longer
  raise `E-SOURCE-NUMBER`. A reader spec nested more than 256 levels
  deep makes `Spec.parse` raise `ResourceStop`, with the reason
  `"nesting"` and the location, rather than crash the process.
- The ints a reader of the builder takes, `decimal`, `as_indices_from`,
  `until_number` and the base of `keyed`, raise `TypeError` for a float, a
  string or a bool, where they took a float's integer part, and
  `until_bigint` takes digits only.
- The spec builder checks every name a function or method takes: `name`,
  both parts of `library`, `is_`, each part of `member`, a binder of
  `over(...).named` and the key field of `keyed`. Text that is not an Iris
  name, or is `_`, fails `build()` with a printable error at the call,
  where it used to be printed into the spec as written; a name that is not
  a `str` raises `TypeError`.
- A slice of a `Matrix` view is a list of its rows, as a slice of an
  `Array` is a list of its elements: `matrix[1:3]` gives rows 1 and 2.
- `Schema` compares and hashes without recursion, so schemas of any depth
  can be compared.
- A `Spec` holds the parsed spec and shares it between threads, where it
  used to parse its source again for each read.
- `Spec.source` is the text that a reader spec was parsed from.
- `gecode_iris.build` accepts a choice whose arms give one field different
  value types or depths: `build()` checks a handle against the arm it was made
  in, where it refused the handle of every such field. `dynamic()` of a handle
  now returns a `DynField`, which `data[handle]` takes, and which reads the
  field of whichever arm was selected; it returned an expression. A field below
  a record of one arm is absent where the selected arm has another value in its
  place.
- A view and a builder program have one handle for a field that several arms
  of a choice reach by one path, also below an array that each arm has: the
  WCNF view reads the clauses of either form with precise handles, where
  `formula_clauses` was one dynamic handle.
- The helper functions of a program from `iris gen builder --lang python` have
  annotations, so pyright and mypy accept the program in strict mode.
- The spans of an error document name their origin, the name that the reader
  spec, library or input was given; `origin` used to be null.
- A catalog builds the `Error` of a rejection when it is first asked for, so a
  catalog of many rejected instances takes about a seventh of the time.

## 0.1.0 - 2026-11-08

- Add the `gecode-iris` package, imported as `gecode_iris`, which binds the Rust
  reference implementation with PyO3 and adds no reader behavior of its own.
- Ship abi3 wheels for Python 3.10 and later on Linux (manylinux and musllinux,
  x86-64 and AArch64), macOS (Arm and Intel) and Windows (x86-64), and a source
  distribution.
- Add type stubs, optional numpy array access, and the `iris` console script.
- Add `gecode_iris.build`, which builds any Iris 0.1 reader spec from Python
  code with typed handles: blocks are `with` statements, line patterns are
  t-strings on Python 3.14 and later and tuples on every version, and builder
  errors name the caller's line.

Rust 0.1.0 (`rust-v0.1.0`, commit `1e60202`) and this release (`e8db718`)
were built from different Rust sources; the reader behavior is the same.
`git diff rust-v0.1.0 python-v0.1.0 -- rust/` shows the difference:

- The `iris` console script has `iris gen --lang LANG SPEC`, which prints
  typed handles, and `iris gen builder --lang LANG SPEC` for Rust, Python,
  C++, Java, Kotlin and TypeScript. The `iris` of Rust 0.1.0 has only
  `iris gen builder --lang rust`.
- gecode-iris-core has `Error::owner`, which the package uses to find the
  call site of an error in a built spec.
- gecode-iris-build rejects a second `record_as` on one repeat, prints the
  expressions in a typed capture's type, and has `Host::ex`. These change
  only the Rust builder; `gecode_iris.build` is separate.
- Let `data[handle]`, `handle in data`, `Data.ints` and `Data.array` take a
  builder handle, typed by the handle, and add `Error.call_site` and
  `CallSite` for errors while reading a built spec.
- Type the `layout` option of `gecode_iris.build` reading types as any operand,
  so that a matrix layout name such as `"LOWER_COL"` type-checks.
