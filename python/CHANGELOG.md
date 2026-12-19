# Python changelog

## Unreleased

### Breaking changes

- The package reads Iris 1.0, and `LANGUAGE_VERSION` is `"1.0"`. `Data` is
  the record of a read: `data["jobs", 0, "steps"]` selects a value by a path
  of field names and indices, `data.project(...)` collects a field across
  arrays, records copy into `dict`s in field order, int matrices into lists
  of rows, whose rows and cells a path's indices also select, and booleans
  into `bool`. `Data.entries`, `Data.ints`, `Data.array`, the `Entry` type and
  float values are gone. `Error.path` holds field names and indices, and the
  new `Error.input_span` and `Error.spec_span` give byte ranges.
  `Data.to_dzn` renders the record as the Specification's dzn export and
  raises a `gecode_iris.Error` with code `E-EXPORT-SCHEMA` or
  `E-EXPORT-NAME` when the schema has no dzn form, and the spec builder
  still writes Iris 0.1.
- `Spec.parse` and `Spec.load` take `libraries=`, a sequence of
  `(text, origin)` pairs, each a portable library declaration registered in
  the order given, whose constants the spec uses through qualified names
  such as `Gecode.max_int`. `Spec.read` passes `params=` to the spec's
  `param` declarations; the default of a missing parameter is evaluated
  once, in declaration order, before any input is read.
- `Spec.catalog` returns a `Catalog` of `CatalogEntry` objects, each with
  its `index`, `key` and `rejection`, a `gecode_iris.Error` or `None`, in
  place of a `Data`. The new `Spec.read_all` returns every instance as an
  `Instances` sequence of `Data`, `Spec.read` selects one instance with
  `index=` or `key=`, and `Error.instance` names the instance an error was
  found in.
- `Data` reads `bigint` values and the variants of `choice` readers. A
  bigint copies into an exact `int` of any size, beyond Python's limit on
  converting long digit strings too. A variant copies into the `dict` of its
  selected arm's record with the arm's tag at `"$tag"` first, as in the
  canonical JSON document. `data[..., "$tag"]` selects the tag, and a field
  that only another arm declares, or a projection through a variant of more
  than one arm, raises `KeyError`.

- The views that `iris gen --lang python` prints give a required handle to an
  entry that an `if` defines on every path through it, such as `x` after
  `if !defined(x) {let x = 0}`, where the handle used to allow `None`.

- In `gecode_iris.build`, a `param` whose default is a bare handle of depth 0,
  outside every repeat, keeps depth 0, so its handle has the type that
  `iris gen --lang python` gives. Before, its handle had an open depth.
  Literal and scalar-expression defaults already kept the scope's depth.
- Add `Error.input_location`, `Error.spec_location` and `Error.context`, and
  the `Location` type with `origin`, `line` and `column`, so that an error
  carries both its input location and its reader spec location, as in Rust,
  TypeScript, C++ and Java. `line`, `column` and `origin` are unchanged.
- Document that `Data.to_dzn` quotes an entry name that is not an identifier
  and raises `RuntimeError` for one that MiniZinc cannot quote. This follows a
  fix in the Rust renderer for data a host builds; a read gives only Iris
  names, so read data is unchanged.
- Convert arrays of any depth to Python objects without native recursion.
  `data[name]`, `Data.to_dict` and `Data.array` used one native stack frame
  per array level, so an array of 1,000 dimensions crashed a thread with a
  64 KiB stack. The values and their types are unchanged. With numpy, an array
  deeper than numpy allows still raises numpy's `ValueError`.
- The wheels and the source distribution include `THIRD-PARTY-NOTICES.txt`,
  with the licences of the Rust crates compiled into the extension.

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
