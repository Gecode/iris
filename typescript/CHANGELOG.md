# TypeScript changelog

## Unreleased

### Breaking changes

- Line breaks follow the rule of the Specification: a break stands inside
  brackets, after a binary operator, the `:` or `=` of a declaration, `{`, a
  comma or the `|` between labels, and before a check's message or the body of
  an `after` arm, and nowhere else. A string that holds NUL fails dzn export
  with the new code `E-EXPORT-VALUE`.
- The package reads Iris 1.0, and `languageVersion()` returns `"1.0"`. `Data`
  is the record of a read: `data.get(["jobs", 0, "steps"])` selects a value by
  a path of field names and indices, `data.project([...])` collects a field
  across arrays, records copy into objects in field order, int matrices into
  arrays of rows, whose rows and cells a path's indices also select, and
  booleans into `boolean`. `Data.entries`, `Data.entry`, `Data.size`,
  `Data.int`, `Data.ints`, `Data.bigInt`, `Data.bigInts`, `Data.float`,
  `Data.floats`, `Data.string`, `Data.strings`, `Data.value`, the `Entry`,
  `ValueType` and `Location` types and float values are gone.
- `toJSON()` returns a JSON value instead of text, so `JSON.stringify` writes
  a read, its instances, a catalog or an error once, as structured JSON
  instead of a JSON string that holds the document. `Data.toJSON()` returns
  the plain JSON value of the root record: ints as `number`, throwing
  `NarrowingError` with the path of one beyond `Number.MAX_SAFE_INTEGER`,
  bigints as strings, matrices as arrays of rows, and a variant's tag as
  `$tag` first. `Instances.toJSON()` returns the value of each instance,
  with the instance's index first in a `NarrowingError` path, and
  `Catalog.toJSON()` and `IrisError.toJSON()` their canonical documents as
  plain objects, with an int key of a catalog as an int of `Data.toJSON()`.
  The text that `toJSON()` returned is now
  `toCanonicalJSON()`, and the new `Data.toPlainJSON()` and
  `Instances.toPlainJSON()` write plain JSON text with every int exact.
- `RecordValue` and `BigIntRecordValue` type the `$tag` of a variant's arm
  as `string`, where it had the type of any field.
- `IrisError` has `inputSpan` and `specSpan` (`Span`, with byte offsets, line,
  column and origin), `path` with field names and indices, `instance`, and
  `context` as a list of `Witness` values, in place of `inputLocation`,
  `specLocation`, `recordPath` and the context string.
- The package writes the canonical document from the copied record, so it no
  longer calls into WebAssembly. `Data.toDzn` is gone: the copied record keeps no
  handle into the module, so the new `Spec.dzn(input, origin, options)` reads
  one instance, with the options of `read`, and returns the dzn text of the
  Specification's export, rendered in Rust; a schema without a dzn form
  throws `E-EXPORT-SCHEMA`.
- `gecode-iris/build` builds Iris 1.0 reader specs. Statements read like
  the text: `b.field("jobs").each(n).line().block((s) => ...)` is
  `jobs: [n] line { ... }`, with the prefixes `each`, `eachAs`, `open`,
  `until`, `untilNumber`, `untilBlank` and `line`, the finishes `read`,
  `block`, `keyed`, `choice` and `if`, and `discard`, `compute`, `let` (a
  `Local`, which has no handle), `defineType`, `capture`, `line`,
  `lineBlock`, `lineOf`, `check`, `checkAt`, `required`, `sections` with
  fluent arms (`a.arm(name, labels).optional().read(...)`, `readOr`,
  `after`, `requiredWhen`, `many`, `a.discard(labels)`), `instances`,
  `param` and `paramOr`. Readers are functions, such as `int()`,
  `range(1).below(n)`, `floatRange`, `bigintRange`, `decimal`, `oneOf`,
  `charsOf`, `matrix` and `ty`; `lit`, `intLit` and `floatLit` make
  literal operands, and `div` and `rem` are methods. `spec(body, options)`
  returns `[Spec, handles]`, and `build({ libraries })` takes libraries.
  The builder's `read`, `list`, `set`, `forward`, `repeat` and the other
  0.1 statements, and their types, are gone.
- A `Handle` is `{ path, valueType, depth, presence }`, the path of field
  names from the root record in place of `name`; its depth is the number
  of arrays the path crosses, its value types are `"int"`, `"bigint"`,
  `"float"`, `"bool"`, `"string"`, `"record"`, the matrix types and
  `"dyn"`, and its presence comes from the success schema. `data.get(handle)`
  returns `T | null` at array positions that can be absent and `undefined`
  for a `"maybe"` field that is absent; `build()` checks every handle a
  builder returned against the schema and throws `BuildError` of kind
  `"handle"` or `"presence"` at the call that made it.
- `iris gen --lang typescript` prints 1.0 views named by the result path
  joined with `_`, `jobs_steps_machine`, exported through an alias for a
  reserved word, and `iris gen builder --lang typescript` prints 1.0
  builder programs. A field named `then`, or two paths of one name, is an
  error in place of a numeric suffix. To migrate, rewrite builders with the
  1.0 statements, or generate them, and rename handles to their paths.
- In the builder a section arm takes every reader that the language gives it:
  `a.arm("xs", ["X"]).inline((r) => r.each(n).read(int()))` is
  `xs: "X" [n] int`, and a scalar, a matrix, `raw()`, `chars()` or a named
  reader goes through `.read(...)`. The payload of `.keyed(low, high)` does the
  same, and a discarded arm has `.inline`, `.after` and `.keyed`, which it
  lacked although `iris gen builder` printed the last two.
- The format builders in `examples/` build the Iris 1.0 readers of
  `formats/`: each exports a function that takes a `SpecBuilder` and returns
  handles, such as `jobshop(b)`, in place of one that returned a built spec.
- `Spec.parse` takes `{ libraries }`, an iterable of `Library` objects
  registered in order before the spec's names resolve, whose constants the
  spec uses through qualified names such as `Gecode.max_int`.
  `Library.parse(text, origin)` reads a portable declaration, as
  `iris read --library` does, and `Library.fromConstants(namespace,
  constants)` builds a typed table from values tagged with their Iris type,
  such as `{ type: "int", value: 300n }`. `spec.libraries` returns them.
- `Spec.catalog` returns a `Catalog` of `CatalogEntry` objects, each with its
  `index`, `key` and `rejection`, an `IrisError` or `null`, in place of a
  `Data`. The new `Spec.readAll` returns every instance as `Instances`, and
  `spec.read` selects one instance with `{ selector: { index } }` or
  `{ selector: { key } }`.
- `Data` reads `bigint` values and the variants of `choice` readers. A
  bigint copies into an integer as an int does, `number` unless
  `{ bigint: true }` is given, and JSON writes it as a string of its
  digits. A variant copies into the object of its selected arm's record with
  the arm's tag as `$tag` first, so `$tag` discriminates the arms. A path
  step `"$tag"` selects the tag, a field that only another arm declares
  throws `RangeError`, and a projection passes only through a variant of one
  arm.
- An integer that does not fit `number` throws `NarrowingError`, a
  `RangeError` with the exact `value`, the `target`, its `min` and `max` and
  the `path` of the value from the root record, in place of a plain
  `RangeError`. Its message shows the first and last 20 digits of a value
  of more than 80, with the digit count.
- A source, input or result too large for the reader or the transfer
  format's 32-bit counts throws `ResourceStop` with the reason `"size"`, in
  place of `RangeError`.
- `IrisError` has `errorClass`, the class the Specification registers for
  its code, such as `"check"`.
- `read`, `readAll`, `catalog` and `dzn` take `maxWork`, a work budget, and
  `signal`, an `AbortSignal` that the package checks on entry. A spent
  budget or an aborted signal throws `ResourceStop` with the reason
  `"work"` or `"cancelled"`, which is not an `IrisError`.
- `data.root` is the root record as a read-only `RecordView`, whose fields
  give ints, decimals and bigints as `bigint`, records and arms as
  `RecordView`, arrays as `ArrayView` and matrices as `MatrixView`, without
  copying. `fields`, `tag`, `schemaOf`, `toPlain` and `narrow` work on views.
  Matrices of floats, decimals and bigints keep their shape, also with no
  rows, and `MatrixView.toTypedArray` narrows the cells to a typed array.
- `data.column(names)` and `ArrayView.column(names)` gather the leaves of a
  projection into a `Column` of typed arrays with offsets, a shape when it
  is regular and a mask of present leaves; `toTypedArray(target, { fill })`
  narrows them, with the path of the first value that does not fit.
- `data.schema`, `spec.schema`, `spec.keySchema` and `instances.schema` give
  the schema as `Schema` objects, and `schemaJSON` writes one as the
  canonical document does.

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

- The views that `iris gen --lang typescript` prints give a required handle
  to an entry that an `if` defines on every path through it, such as `x`
  after `if !defined(x) {let x = 0}`, where the handle used to allow
  `undefined`.

- In `gecode-iris/build`, a `param` whose default is a bare handle of depth 0,
  outside every repeat, keeps depth 0, so its handle has the type that
  `iris gen --lang typescript` gives. Before, its handle had an open depth.
  Literal and scalar-expression defaults already kept the scope's depth.
- Release WebAssembly memory after `Spec.parse`, `Data.toJSON()` and
  `Data.toDzn()`, as after `read` and `catalog`: when memory exceeds 64 MiB
  after any call, the package replaces the instance. Rendering large data no
  longer keeps memory until the next read.

- Document that `Data.toDzn()` quotes an entry name that is not an identifier
  and throws for one that MiniZinc cannot quote. This follows a fix in the
  Rust renderer for data a host builds; a read gives only Iris names, so read
  data is unchanged.
- The package includes `THIRD-PARTY-NOTICES.txt`, with the licences of the
  Rust crates compiled into the WebAssembly module.
- A subnormal float, or one that underflows to zero, is a valid library
  constant, builder literal and reader-spec literal, as the README states:
  `Library.fromConstants` with `{ type: "float", value: 5e-324 }` and
  `floatLit(5e-324)` no longer throw `E-SOURCE-NUMBER`. A reader spec nested
  deeper than the Rust front end follows makes `Spec.parse` throw
  `ResourceStop` rather than trap.
- `gecode-iris/build` accepts a choice whose arms give one field different
  value types or depths: `build()` checks a handle against the arm it was made
  in, where it refused the handle of every such field. The new
  `Field.anyDepth()` leaves the depth to the data, as `dynamic()` leaves the
  value type, and either reads the field of whichever arm was selected. A
  field below a record of one arm is absent where the selected arm has another
  value in its place.
- The spec builder checks every name a function or method takes: `name`,
  both parts of `library`, `is`, each part of `member`, a binder of
  `over(...).named` and the key field of `keyed`. Text that is not an Iris
  name, or is `_`, fails `build()` with a printable error at the call,
  where it used to be printed into the spec as written.
- The ints a reader takes, `asIndicesFrom`, `untilNumber` and the base of
  `keyed`, are `number | bigint`. A `number` beyond the safe integers or a
  fraction fails `build()` at the call, and `iris gen builder --lang
  typescript` writes a bigint literal such as `9007199254740993n` for an int
  beyond the safe integers, whose digits a `number` literal lost. The places
  of `decimal` are checked in the same way, and `untilBigint` takes digits
  only.
- `Spec.parse` throws `ResourceStop` with the new reason `"nesting"` and the
  location for a reader spec that nests more than 256 levels deep.
- `Spec.source` is the text that a reader spec was parsed from.
- `Instances.at` and `Catalog.at` throw `TypeError` for an index that is not
  an integer, where they took a fraction's integer part and `NaN` as 0.
- A `RangeError` from a JavaScript engine whose stack runs out inside the
  WebAssembly module is a trap: it throws `IrisInternalError` and the
  package replaces the instance, which it used to leave broken.
- The WebAssembly module is linked with an 8 MiB stack in place of 1 MiB,
  so a spec of 256 nested blocks reads instead of trapping. Every form of
  reader and expression nests up to 256 levels deep.
- The conformance driver's message for `catalog --format dzn` is the Rust
  driver's.
- `readOr` on a sections arm, keyed or not, returns a handle with the presence
  of the block that holds the sections: `"maybe"` inside a choice arm or an
  optional section, where it was `"required"` and `build()` refused a field
  that another arm of the choice lacks. Pass the handle of a field that every
  arm has to `required`. `KeyedArm` has that presence as its second type
  parameter.
- A view and a builder program have one handle for a field that several arms
  of a choice reach by one path, also below an array that each arm has: the
  WCNF view reads the clauses of either form with precise handles, where
  `formula_clauses` was one dynamic handle.
- The spans of an error document name their origin, the name that the reader
  spec, library or input was given; `origin` used to be null.
- A catalog builds the `IrisError` of a rejection when it is first looked at, so
  a catalog of many rejected instances takes less than half the time.

## 0.1.0 - 2026-11-08

- Add the `gecode-iris` package, which runs the Rust reference implementation
  through WebAssembly and adds no reader behavior of its own.
- Support Node 22.12 and later, browsers, and workerd and other edge runtimes. The
  package is ESM only and ships its declarations.
- Add the spec builder, `gecode-iris/build`, which builds reader specs in
  TypeScript with typed handles, callback blocks and `p` tagged-template
  patterns, and names the caller's line in its errors and in the errors of
  reading a built spec. `data.get(handle)` reads an entry with the handle's
  type, and `IrisError` gains `callSite`.
- Add a builder for each format of the format library to the examples, and
  typed handles for `.iris` specs through `iris gen --lang typescript`, which
  prints a module of `Handle` object literals.

Rust 0.1.0 (`rust-v0.1.0`, commit `1e60202`) and this release (`e8db718`)
were built from different Rust sources; the reader behavior is the same.
`git diff rust-v0.1.0 typescript-v0.1.0 -- rust/` shows the difference:

- `iris-js` adds a `statement` field to the envelope of a language error, the
  offset of the statement that owns it, taken from gecode-iris-core's new
  `Error::owner`. The spec builder maps it to the caller's line.
- `iris gen --lang typescript`, named above, is not in the `iris` of Rust
  0.1.0, which has only `iris gen builder --lang rust`. Install `iris` from
  a later Rust release, or build it from this release's commit.
- gecode-iris-build rejects a second `record_as` on one repeat, prints the
  expressions in a typed capture's type, and has `Host::ex`. These change
  only the Rust builder; `gecode-iris/build` is separate.
