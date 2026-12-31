# Java and Kotlin changelog

## Unreleased

- Reads and exports take less time. The elements of an array share the bounds
  that no element can change, evaluated once and charged once. `toJson()` and
  `toDzn()` write arrays of ints from their column.
- A checked type follows a value further. A computed field whose expression is
  a path has the type that the checks of its record leave, whether they stand
  before or after it: after `x = v.limit` and `check present(x)`, x is required
  too. A comparison of `size(xs)` establishes that xs is present. A fact about
  every element holds for `rows[0]`, and `rows.x[0]` is the path `rows[0].x`.
- Without `after` a section arm, and the payload of a keyed arm, takes any
  reader that `line` accepts, so `xs: "X" [] int` reads the rest of the label's
  line. A `line` or a dense `keyed` there is an error, and only a scalar has a
  `default`.
- A record starts at the first token that it reads, an array or matrix at its
  first element that has input, and a row of a matrix at its first such cell.
  A record read by a pattern without captures starts where the previous token
  ended.
  A failed check without a better witness points there.
- The `at` path of a check does not know what the condition tests, so
  `check x is a at x.w` is a type error where the arms differ on `w`.
- A tag of a choice cannot be `_`.
- A name that denotes no scalar reader is the span of the type error where a
  matrix element or a parameter needs one.
- `Fields` in `dev.gecode.iris` has the factories of the handles that read data.
  Generated Java and Kotlin views and the classes of `@IrisSpec` declare their
  handles with it, as in
  `Field<List<long[]>> jobsStepsMachine = int2("jobs.steps.machine")`, and name
  nothing of `dev.gecode.iris.build`. The builder keeps its handle classes and
  its factories of the same names. `Values`, which the handles of any depth
  read, moved from `dev.gecode.iris.build` to `dev.gecode.iris` and is an
  interface.
- `Data.toString()` returns the canonical JSON of the result record, as the
  `toString()` of a `Value` does.
- `under("nodes")` gives the factories of handles below a path in the Java and
  Kotlin builders: `under("nodes").float1("x")` is `float1("nodes.x")`.
- `arrayIndexed(n)` in the Kotlin builder is an opening whose block takes the
  index: `read(jobs, arrayIndexed(n).line()) { i -> ... }`.
- `allOf(a, b, c)` and `anyOf(a, b, c)` in the Kotlin builder are `a && b && c`
  and `a || b || c`, without the parentheses that `and` and `or` need.
- A number can stand on the left of `+ - * / %` in the Kotlin builder:
  `1_000_000 / width` used to need `lit(1_000_000)`.
- Operators and comparisons of the Kotlin builder take an `Int` variable on
  either side of an operator and on the right of a comparison, and so does
  `lit`.
- `IntReader`, `BigIntReader`, `FloatReader` and `StringReader` in
  `dev.gecode.iris.kotlin.build` are aliases for the readers of one value that a
  helper takes, such as `Scalar<ValueKind.Int>`.
- The package of the Java builder has `@CheckReturnValue`, so Error Prone
  reports a reader, an expression or a handle that nothing uses, such as
  `array(3, intType());` without `read` around it.
- In the Java builder a statement, an arm, `line` and the arrays of records take
  the body of a record itself: `read(jobs, array(n, line(() -> { ... })))`.
  `block(() -> { ... })` stays for a lambda or an `ifThenElse` that returns the
  reader.
- `after` marks the label of an arm, as in the text of the reader spec:
  `arm(rows, after("rows"), array(height, line(intType())))`. It used to wrap the
  reader. A default or `keyed` over a range after such a label does not compile.
- Without `after` an arm of the Java and Kotlin builders takes every reader for
  the rest of the label's line, and so does `keyed` over a range, whose
  payload has the new type `KeyedPayload`. An arm of the Kotlin builder takes
  the openings that `read` takes: `arm(boxes, "BOX", openArray()) { ... }`.
- Kotlin's own `check(condition)` and `check(condition) { message }` do not
  compile inside a block of the Kotlin builder. They used to compare handles
  while the reader spec was built and to add nothing to it.
- `dev.gecode:iris-processor` has a module descriptor, so a named module that
  uses `@IrisSpec` compiles with `-Xlint:all -Werror` without
  `-Xlint:-requires-automatic`.
- The factories of handles for single values have plain names, `intField("n")`
  and `stringField("name")`, and digits count arrays only, as in `int2`.
  `optional(handle)` makes a handle of a field that is absent only as a whole:
  `optional(float1("nodes.x"))` reads a nullable `double[]`. The factories
  `optionalInt1` to `optionalInt3` and their kin stay for arrays whose elements
  can be absent, and `optionalInt0` and its kin are gone. Generated views and
  the annotation processor write the same forms.
- `Data.getInt` in Kotlin takes any `Field<Long>` in place of an
  `IntField<Long>`, so that no extension of the data names the package of the
  spec builder.
- `IrisError` has the component `callSite`, the statement of a spec builder
  that the error belongs to, so a rejection in a `Catalog` has it as well as
  an `IrisException`. The canonical document leaves it out, and the
  constructor without it stays.
- A null handle or expression, passed to a statement of the spec builder, to
  `Data.get` or to `Params.with`, throws a `NullPointerException` that says to
  declare handles above the reader spec that uses them. A static handle is
  null until its initializer has run.
- `Spec.source()` returns the text of a reader spec, parsed or built.
- `RecordReader.read` takes a `Selector` in the forms that `Spec.read` has,
  and `RecordReader.readAll` returns the records of every instance as a list.
- `ErrorCode` and `ErrorClass` print as error documents spell them:
  `toString()` returns `text()`, such as `E-CHECK-FAILED` and `check`.
- After `check n > 0` an arm `required when n > 0` is required in the schema.
  A check's comparison of an int, a bigint or a `size` with a literal bounds
  it, and bounds combine through `!`, `&&` and `||`. Only literals give
  bounds: the range of a reader and another value decide nothing. `-(5)`
  counts as a literal, as `-5` does.
- Of facts that contradict each other, as in `check k < 3 && k > 5` or
  `check v is a` before `check v is b`, the first one decides the later
  conditions and the arm of v in the schema. The schema used to keep
  the last arm, although no result can pass both checks.
- Facts that checks establish one after another count together. After
  `check present(x)` and `check n > 0`, an arm `required when present(x) && n > 0`
  is required in the schema, as after one check of both, and so is an arm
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
- `ErrorCode` has `E_EXPORT_VALUE`, the code of a string that holds NUL in a
  dzn export.
- `dev.gecode:iris` reads Iris 1.0 only, and `Spec.languageVersion()` returns
  `"1.0"`. It prepares and reads the opening subset: int scalars and ranges,
  records, counted arrays, `line` readers, checks with comparisons and
  `distinct`, and projections. `Spec.schema()`, `Data.schema()` and
  `Data.root()` expose the result through the sealed `Schema` and `Value`,
  and `Data.toJson()` writes the canonical document. `IrisException` carries
  an `IrisError` with the registered `ErrorCode`, its `ErrorClass`, the spec
  and input `Span`s, the result path, the instance and the context. The 0.1
  data API and budgets are removed.
- `dev.gecode.iris.build` writes Iris 1.0. Statements are static methods of
  `Iris`, readers are values that nest, as in `read(xs, array(n, intType()))`,
  and a handle names a field by its result path, as in
  `int2("jobs.steps.machine")`. `build()` checks each handle's type, depth and
  presence against the schema. Choices, sections, instances, matrices,
  libraries, big integers and decimals are new. Typed parameters, such as
  `intParam("k")`, bind through `Params.with`, and `Builder.build(libraries)`
  takes library declarations. The 0.1 statements, `forward`, `undefined`,
  record names and `num` handles are removed.
- `dev.gecode.iris.kotlin.build` writes Iris 1.0 on the Java builder. A block is
  the last lambda of its statement, as in
  `read(jobs, array(n).line()) { ... }`, with the statements of its receiver;
  ranges and arithmetic are operators, and comparisons and `and` and `or` infix
  functions. The 0.1 layer with its delegated fields and scopes by depth is
  removed. `Data.getInt(field)` narrows an int field. `iris gen builder --lang
  kotlin` prints a builder program of a 1.0 spec, and `iris gen --lang kotlin`
  an object of its handles, named after their result paths.
- `OpenBlock` in `dev.gecode.iris.build` lets a layer over the builder fail for a
  statement of a block that is not the innermost open one, as the Kotlin one
  does.
- `Spec.reader` makes a `RecordReader` that reads into records, with nested
  records for record fields. `@FieldPath` names the field of a component and
  replaces `@Entry`.
- `dev.gecode:iris-processor` reads Iris 1.0. Its handles are named after result
  paths, its record nests a record class for each record field, and
  `@IrisSpec(libraries = ...)` names library declarations.
- `dev.gecode:iris` reads DIMACS CNF and PSPLIB: adjusted ranges, `word`,
  `rest` and `raw` strings, open arrays and arrays ended by a blank line or a
  sentinel, line patterns with captures, `expect`, `line of`,
  `skip blank lines`, the `format`, `comment`, `stop`, `separators` and
  `ignore blank lines` settings, named readers, discarded reads, `let` and
  computed values, checked integer arithmetic, the aggregates `size`,
  `distinct`, `sum`, `min`, `max`, `all` and `any`, `where` filters on `sum`,
  `all` and `any`, and `iris.min_int` and `iris.max_int`. A failed check
  names the witness and context the Specification selects.
  `Schema` gains `BoolSchema` and `StringSchema`, `Value` gains `BoolValue`
  and `StringValue`, and `RecordValue` and `ArrayValue` gain `getBoolean` and
  `getString`.
- `dev.gecode:iris` reads QAPLIB and tours with time windows: matrices of ints
  in free, `strict` and `wrapped` rows, matrices and their rows in
  expressions, and checks with an explicit `at` location. `Schema` gains
  `MatrixSchema` and `Value` gains `MatrixValue`, which keeps the width of a
  matrix without rows, and `RecordValue` and `ArrayValue` gain `getMatrix`.
- `dev.gecode:iris` reads Nonogram and DIMACS colouring: `sections` with
  labels and their aliases, sections after a heading line, `optional`,
  `required when` and `many` sections, defaults, sparse arrays with `keyed`,
  and `present` and `flatten` in expressions. `Schema` gains `OptionalSchema`
  and `Value` gains `AbsentValue`, and `RecordValue` and `ArrayValue` gain
  `isPresent`. The canonical document leaves out an absent field and writes
  an absent element as `null`.
- `dev.gecode:iris` reads TSPLIB and CVRPLIB: `float`, exact `decimal`
  numbers, ranges of floats, float arithmetic that must stay finite, `floor`,
  `ceil` and `round`, conditional readers with `if`, dense arrays of `keyed`
  rows in any order, and packed matrices with `layouts` and `layout`. `Schema`
  gains `FloatSchema` and `Value` gains `FloatValue`; `RecordValue`,
  `ArrayValue` and `MatrixValue` gain `getDouble`, and the last two
  `toDoubleArray`. `IntSchema` has the component `places`, the number of
  decimal places of a decimal, and `IntSchema.INSTANCE` is the schema of an
  int.
- `dev.gecode:iris` reads WCNF and the headers of Taillard's instances:
  `choice` with patterns for a token or a line and a fallback, tag tests with
  `is`, and `bigint`, whose values are exact at any size. `Schema` gains
  `VariantSchema`, `ArmSchema` and `BigIntSchema`, and `Value` gains
  `VariantValue`, with the `tag` and `record` of the arm that was read, and
  `BigIntValue`. `RecordValue` and `ArrayValue` gain `getVariant` and
  `getBigInteger`, `MatrixValue` gains `getBigInteger`, and arrays and
  matrices `toBigIntegerArray`. A projection passes through the arms of a
  choice, and an arm without the field gives an absent value.
- `dev.gecode:iris` reads files with several instances and rows of characters:
  `instances` with or without a count and a `key`, and `chars` as strings or
  as indices into an alphabet, which reads the job shop, Sudoku, bin packing
  and Taillard files of the format library. `Spec.read` takes a `Selector`, an
  index or an `InstanceKey`; `Spec.readAll` returns `Instances`, and
  `Spec.catalog` a `Catalog` whose `CatalogEntry` has the index, the key and
  the rejection of an instance. `Spec.keySchema` gives the type of the key.
- `dev.gecode:iris` reads all of Iris 1.0. `param` declares a parameter with
  an optional default, and `Spec.parse` takes a list of `Library` values, whose
  constants a reader spec names as in `Gecode.max_int`. `Library.parse` reads
  a portable declaration and `Library.of(name).with(constant, value)` builds
  one.
- `ReadOptions` holds the `Params` of a read and the maximum of work that
  `withMaxWork` sets. It replaces the overloads of `read`, `readAll` and
  `catalog` that took `Params`. The maximum counts the whole operation,
  discarded instances and the rendering of the result included.
- A stop at a limit throws the new `ResourceStopException`, which is no
  `IrisException`. It replaces the `IllegalStateException` of a reader spec
  that nests too deeply or expands too far, and of an array that is too long.
- `RecordValue`, `ArrayValue` and `MatrixValue` have `getInt`, and the last two
  `toIntArray`. An int that does not fit a Java `int` throws the new
  `NarrowingException`, an `ArithmeticException` with the int and its path from
  the root record.
- `Data.toDzn()` writes MiniZinc data with the names and layout that the
  Specification derives from the schema.
- `Spec.read(Path)`, `readAll(Path)` and `catalog(Path)` check the parameters
  and the selector before they open the file.
- An option word such as `strict` or `default` directly after `..<` or a
  leading `..` is a syntax error, as it is after `0..`.
- A check of a local condition, such as `let b = m[i][j] > 0`, reports the
  values that select its witness, here `i` and `j`, as context. A computed
  subscript adds each input value that it uses, so `check xs[n - 1] > 5`
  names `n`.
- A failed check whose `at` path names a field of another arm than the value
  has, as in `check y is a at y.w`, reports that absent field of the current
  record. It could name a field of another record, or subscript its array.
- The driver reads 1.0 `parse`, `read`, `read_all`, `catalog` and `dzn`
  requests, with `--params`, `--library` and `--selector`, and answers
  `E-CALL-VERSION` for any other language version. `catalog --format dzn` is
  misuse, since catalog data has no dzn form. It writes the stop document for
  a resource stop and for a file that it
  cannot read, with exit status 3.
- A reader spec whose readers or expressions stand inside more than 256
  levels, with its named readers expanded, is a resource stop
  without a `StackOverflowError` behind it. So is one
  whose named readers expand to more than 262144 readers. The levels are those
  of the Rust, C++, Python and TypeScript readers, so all five accept the same
  nesting.
- Preparation takes time near linear in the arms, branches, labels, names,
  named tests and comment prefixes of a reader spec: a choice of 4,000 branches
  with a check on each took eight seconds and takes 53 ms. A chain of
  tests that each use the one before twice no longer doubles the time per
  test. A section header is found by one walk of its line, and a branch of a
  choice with more than eight by one walk of the text that its pattern starts
  with. The work charged for both bounds the bytes compared.
- An invalid character or string anywhere in a reader spec comes before a
  syntax error, the first of them in the source, NUL included, and a syntax
  error before every other error. The others are reported in source order,
  numbers and patterns included: the error of an earlier statement comes
  before one that a later statement puts into the definition of a named
  reader.
- A line break may stand where a statement cannot be complete: inside
  parentheses and brackets, after an operator, after the `:` or `=` of a
  declaration, and before the message of a check. Elsewhere it ends the
  statement.
- A vertical tab or form feed in a comment is `E-SOURCE-CHARACTER`, as NUL is.
- `dev.gecode:iris-kotlin` reads Iris 1.0 through `dev.gecode:iris`. Its
  extensions follow paths with `data[name]`, `value[name]` and
  `value[i, j, ...]`, and add `asLong`, `asRecord`, `asArray` and `project`
  for every `Value`; `toIntArray`, `toLongArray`, `asSequence` and `leaves`
  take arrays of the 1.0 values, `asDouble` reads a float, `toDoubleArray`
  takes an array of floats, `asBigInteger` reads a bigint and `asVariant` the
  value of a choice. Its spec builder is removed until it writes Iris 1.0.
- `dev.gecode:iris-kotlin` covers all data and operations of the Java library.
  `asBoolean`, `asString` and `asMatrix` complete the kinds, `orNull` turns an
  absent value into null, and paths, projections, bulk conversions and `leaves`
  go through matrices and the arm of a variant. `toBigIntegerArray` is new, and
  `toIntArray` throws `NarrowingException` with the path. `val n: Int by data`
  reads the field that a property names, a decimal as a `BigDecimal` too.
  `tagAs` gives the arm of a choice as an enum constant, and `VariantValue` and
  `CatalogEntry` can be destructured. `Data.asSequence` and `Value.fields` give
  pairs of names and values, `Schema.decimalPlaces` the places of a decimal, and
  `Library.with` takes an `Int`.

## 0.1.0 (unpublished)

- `Spec.languageVersion()` reports the package's supported language, currently
  `"0.1"`, to Java and Kotlin callers. The driver and canonical JSON use it.
  Unsupported driver versions report both the requested and supported versions
  before loading files, with exit status 2 and empty stdout.

- An entry that an `if` defines on every path through it is required in the
  output entries behind `@IrisSpec` handles and `Spec.reader` records, as in
  `iris gen`: a branch defines a name when its condition proves `defined(x)`
  through `!`, `&&`, `||` and parentheses, or when its body defines it on
  every path. After `if !defined(x) {let x = 0}`, `x` is required, where it
  used to be possibly absent.

- The `UncheckedIOException` of `Spec.read(Path)`, `Spec.catalog(Path)` and
  `RecordReader.read(Path)` names the file in its message, which the
  underlying `IOException` does not always do, as for a directory.
- An error message quotes at most the first 100 bytes of each input token or
  value, reader-spec token, name, pattern, literal and check text it names,
  followed by `...` when cut, and lists at most six record fields or repeat
  terminators, as the Rust and C++ implementations do, so its text, and the
  catalog's summary of a rejection, has a bounded length whatever the input's
  or reader spec's.
- The unexpected-symbol error of an alphabet joins only the quoted start of
  the alphabet and its blank, so it allocates a bounded amount however large
  the alphabet is.
- Run deep work on at most one large-stack thread per available processor
  instead of one per concurrent call; further calls wait for a thread. A caller
  of `Spec.parse`, `read`, `catalog` or `reader` that is interrupted before or
  while it waits now throws `CancellationException` with its interrupt status
  set, and its work stops, where it used to wait for the work to finish.
- Make `Data.toDzn()` quote an entry name that is not an identifier, and throw
  `IllegalArgumentException` for a name that MiniZinc cannot quote (empty, or
  with an apostrophe, line feed, carriage return, or NUL), as the Rust
  renderer does. A read gives only Iris names, so read data is unchanged.
- Add `dev.gecode:iris`, a native Java 27 implementation of Iris 0.1 in the
  module `dev.gecode.iris`, with no dependency but the JSpecify annotations. It
  parses and checks reader specs, reads input into columnar data under the work
  budgets of the Specification, lists the instances of an input, and writes JSON
  and dzn. Values and errors are sealed, and the whole API is `@NullMarked`.
- Read data into records through `Spec.reader`, which checks the record's
  components against the spec's entries once, when the reader is created.
- Add the spec builder, `dev.gecode.iris.build`, which builds any Iris 0.1
  reader spec from Java code with typed handles, names the caller's line in its
  errors and in the errors of reading a built spec, and reads entries with
  `Data.get(Field<V>)` as the handle's Java type.
- Add `dev.gecode:iris-kotlin`, in the module `dev.gecode.iris.kotlin`, with
  operator `get`, primitive array and `Sequence` extensions, `Params` from a
  map, and a builder DSL. It depends only on `dev.gecode:iris` and the Kotlin
  standard library.
- Add `dev.gecode:iris-processor`, an annotation processor that writes typed
  handles and a record for an `@IrisSpec` reader spec while javac compiles, the
  compile-time counterpart of `iris gen --lang java`.
- Publish all three to Maven Central from a `java-vVERSION` tag, signed and with
  sources and javadoc jars.
