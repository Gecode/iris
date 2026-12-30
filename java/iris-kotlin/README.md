# iris-kotlin

Kotlin extensions for `dev.gecode:iris`, published as `dev.gecode:iris-kotlin`
(JPMS module `dev.gecode.iris.kotlin`). `PLAN.md` §8.3 describes the module;
milestone M4d builds it.

The module reads Iris 1.0 through `dev.gecode:iris`, so it supports what the
Java library reads, which [its README](../README.md) lists.

```kotlin
import dev.gecode.iris.IrisException
import dev.gecode.iris.Spec
import dev.gecode.iris.kotlin.*

val spec = Spec.parse(source, "jobshop.iris")
try {
    val data = spec.read("2\n2 0 4 1 3\n0\n", "in.txt")
    val n: Int by data                                            // 2
    val machine = data["jobs"][0]["steps"][1]["machine"].asLong()  // 1
    val durations = data["jobs"].project("steps", "duration")    // [[4,3],[]]
    val first: IntArray = durations[0].toIntArray()
    val empty = data["jobs"][1]["steps"].asArray().size()         // 0
    val total = durations.leaves().sumOf { it.asLong() }
} catch (failure: IrisException) {
    failure.error().inputSpan  // the failing token in the input
    failure.error().path       // such as jobs[0].steps[1].machine
}
```

## Extensions

| Extension | Result |
|---|---|
| `data[name]` | The top-level field `name` of `Data.root()`. |
| `value[name]` | The field of a record, or of the arm that a variant read. |
| `value[i, j, ...]` | The element that the indices select through nested arrays and matrices. |
| `val n: Int by data`, `val w: Long by record` | The field that the property names, converted to its type; see [Properties](#properties). |
| `value.orNull()` | The value, or null if it is absent. |
| `value.asLong()`, `asBigInteger()`, `asDouble()`, `asBoolean()`, `asString()` | The int, bigint, float, bool or string. |
| `value.asRecord()`, `asVariant()`, `asArray()`, `asMatrix()` | The value as the Java view, whose `names()`, `tag()`, `size()`, `rows()` and typed getters then apply. |
| `value.project(names...)` | The Java projection of a record, a variant's arm or an array: the field path selected through arrays, empty rows included, sharing the read's columns. |
| `value.toIntArray()` | A new `IntArray` of an array or matrix of ints, or `NarrowingException` with the path of the first int that does not fit an `Int`. |
| `value.toLongArray()`, `toDoubleArray()`, `toBigIntegerArray()` | A new array of an array or matrix of ints, floats or bigints. A matrix gives its cells row by row. |
| `data.asSequence()`, `value.fields()` | The names and values of the fields, in definition order. |
| `value.asSequence()` | The elements of an array or the rows of a matrix, made as the sequence reaches them. |
| `value.leaves()` | What is inside arrays and matrices at any depth, in row order. It keeps its place in a list rather than recursing. |
| `val (tag, arm) = variant` | The tag and the record of the arm that was read. |
| `variant.tagAs<E>()` | The constant of the enum `E` that names the arm; see [Variants](#variants). |
| `schema.decimalPlaces` | The number of places of a decimal, also inside arrays, matrices and optional schemas, or null. |
| `map.toParams()` | `Params` in the map's iteration order, for `ReadOptions.of().withParams(...)`. |
| `library.with(name, int)` | The library with an `Int` constant, such as `Int.MAX_VALUE`, which Kotlin does not widen to the `long` of the Java method. |
| `for ((index, key, rejection) in catalog)` | The components of a `CatalogEntry`. |

Misuse throws what the Java API throws, never `IrisException`:
`IllegalStateException` for a value of another kind or an absent one,
`IllegalArgumentException` for a missing field and `IndexOutOfBoundsException`
for a missing element. Each read makes its own data, so a later read of the
same spec leaves retained values and views unchanged.

### Properties

```kotlin
val capacity: BigDecimal by data   // 100.0, a decimal with its places
val sizes: Value.ArrayValue by data
val best: Long? by data            // null if the section did not occur
```

The type is `Int`, `Long`, `BigInteger`, `BigDecimal`, `Double`, `Boolean`,
`String`, `Value` or one of the views, and nullable for a field that may be
absent. An `Int` that does not fit throws `NarrowingException`. The property has
the name of the field, so a field in snake case is `data["best_bins"].asLong()`
unless the project allows such names. Every use of the property reads the field
again and throws its errors there, not at the declaration. Primitive arrays are
left out, since each use would copy: call `sizes.toIntArray()` once.

### Variants

```kotlin
enum class Cost { HARD, SOFT }

val cost = clause["cost"].asVariant()
when (cost.tagAs<Cost>()) {
    Cost.HARD -> hard.add(literals)
    Cost.SOFT -> soft.add(cost["weight"].asBigInteger() to literals)
}
```

The compiler checks that the `when` covers the enum, and `tagAs` that the enum
covers the arms of the schema, whichever arm was read: an arm without a
constant throws `IllegalArgumentException`. Names match tags ignoring case.

## What to use from Java directly

The rest of [the Java API](../README.md) reads well from Kotlin, so it has no
extension:

```kotlin
val gecode = Library.of("Gecode").with("max_int", Int.MAX_VALUE)
val spec = Spec.parse(source, "jobs.iris", listOf(gecode))
val options = ReadOptions.of()
    .withParams(mapOf("longest" to "100").toParams())
    .withMaxWork(50_000_000)
val data = spec.read(Path("jobs.txt"), options)

spec.read(text, Selector.key("ft06"))
val seeds = spec.readAll(text).map { it["seed"].asLong() }
for ((index, key, rejection) in spec.catalog(text)) {
    if (rejection != null) println("$index $key: ${rejection.code}")
}
```

- `ReadOptions` takes the place of default arguments. It goes with bytes or a
  `Path`, so a string is `text.toByteArray()` with an origin.
- `Instances` and `Catalog` are `Iterable`, so `map`, `filter` and `for` apply,
  and `instances[i]` calls their `get`. All data of one `readAll` shares the
  fields above `instances`.
- The components of the records are properties: `error.inputSpan`,
  `error.path`, `span.line`, `key.value`.
- `Value`, `Schema`, `InstanceKey` and `PathElement` are sealed, so a `when`
  over their kinds needs no `else`. `PathElement.text(path)` writes a path.
- `ResourceStopException` is no `IrisException`: catch it separately.
- `record.getInt(name)`, `array.getInt(i)` and `matrix.getInt(i, j)` read one
  int as an `Int`, and `matrix.rows()` and `columns()` are both known when the
  matrix is empty. There is no `asInt()`, since a single int does not know the
  path that its error should name.
- `toJson()` and `toDzn()` write the data.

`DataTest` covers each kind of value and the properties, and `OperationsTest`
the operations. `JobShopTest` reads the opening job shop of
`java/iris-consumer` through these extensions, and `FormatsTest` the WCNF,
Taillard, bin packing and DIMACS colouring readers of `formats/`; both compare
the result with what the Java consumer builds.

The Java API is `@NullMarked`, and the compiler runs with
`-Xjspecify-annotations=strict`, so Kotlin sees results marked `@Nullable`, such
as `IrisException.span`, as nullable, every other result as non-null, and a
nullability mismatch as an error.
`NullabilityTest` compiles snippets with the module's own compiler arguments to
show this.

## Public API and stability

Until publication the API can change freely; from publication,
[ADR 0025](../../docs/adr/0025-public-contracts.md) sets what holds. The data
are those of the Java library, so
[its contract](../README.md#public-api-and-stability) applies as well, with
these additions:

- Stable at publication: every public extension of the package
  `dev.gecode.iris.kotlin`, with its receiver, parameters, result and their
  nullability; and, for an unchanged reader spec and library declarations, the
  names, types, nullability and nesting of the handles that
  `iris gen --lang kotlin` prints.
- Open to additions: the extensions, and `ErrorCode`, as in Java. A `when` over
  `ErrorCode` needs an `else`. A later extension can have the name of one of
  your own; an explicit import of yours decides between them.
- Not covered: the wording of messages, the layout of generated views, and
  the declarations that are public in bytecode only because an inline function
  calls them.
- Internal: every `internal` declaration, and the packages below
  `dev.gecode.iris.internal`. The compiler refuses the first to every other
  Kotlin module, and the second to a program with a `module-info.java`.
- The builder, `dev.gecode.iris.kotlin.build`, has no stability tier yet. The
  maintainer decides it after the trial recorded in
  [the API inventory](../../docs/api-surface.md#66-kotlin). Generated views name
  nothing of that package: they declare handles as `dev.gecode.iris.Field`, made
  by the factories of Java's `Fields`.
- Copies: `data[name]`, `value[i]`, `project`, `asSequence`, `fields` and
  `leaves` copy nothing. `toIntArray`, `toLongArray`, `toDoubleArray` and
  `toBigIntegerArray` return a new array on each call, and `data[handle]` makes
  its lists and arrays anew. Changing such an array never changes the data.
- Lifetimes: values, properties and sequences stay valid after the `Spec`, later
  reads and the input are gone. Each keeps all the columns of its result in
  memory, so copy out a small part of a large result to release the rest. A
  sequence can be iterated more than once.
- Threads: a spec, a library, options, handles and every result are immutable,
  and threads can share them. Each iterator of a sequence belongs to one thread.
  An `irisSpec` body adds its statements on the thread that runs it.

`ApiTest` pins the signatures of the extensions and of the factories of
handles, nullability included, so a change to them shows in review. The
hand-written client in
[`java/release-check/kotlin-client`](../release-check/README.md) checks the
published artifacts and freshly generated views as a program sees them. Update
both with each intentional change until publication.

## Module

The module has its own `module-info.java`, because `dev.gecode:iris` is a named
module. Without one the jar would be an automatic module, whose name comes from
the file name and which reads everything. The descriptor gives Java and Kotlin
users on the module path a stable name and the exact requirements, and it makes
the Kotlin compiler reject a use of a package `dev.gecode.iris` does not export.
It requires both modules transitively, since signatures here name `Value` and
`Sequence`. `ModuleTest` resolves the built jar.

The module has only two direct dependencies, the Kotlin standard library and
`dev.gecode:iris`. They bring `org.jspecify:jspecify` and
`org.jetbrains:annotations`, which hold only annotations. The task
`checkDependencies`, part of `check`, fails on anything else on the compile or
runtime class path.

## Spec builder

`dev.gecode.iris.kotlin.build` writes reader specs from Kotlin, on the
[Java builder](../README.md) and with its handle classes:

```kotlin
import dev.gecode.iris.kotlin.build.*

private val nJobs = intField("n_jobs")
private val nMachines = intField("n_machines")
private val steps = record2("jobs.steps")
private val machine = int2("jobs.steps.machine")
private val duration = int2("jobs.steps.duration")

val spec = irisSpec {
    comment("#")
    read(nJobs, atLeast(1))
    read(nMachines, atLeast(1))
    read(record1("jobs"), array(nJobs).line()) {
        read(steps, array(nMachines)) {
            read(machine, 0..<nMachines)
            read(duration, atLeast(0))
        }
        check(distinct(machine), "a job uses a machine twice")
    }
}
val machines: List<LongArray> = spec.read(text)[machine]
```

A handle names a field by its result path, as `iris gen --lang kotlin` prints
it, and has the Kotlin type of the read: `optional(intField("best"))` is an
`IntField<Long?>`. `irisBuilder` gives the `Builder`, whose `source()` is the
text of the reader spec and whose `build(libraries)` takes library
declarations.

- **Blocks are last lambdas.** What stands between the field and the block is an
  opening: `read(jobs, array(n).line()) { ... }` is `jobs: [n] line { ... }`, and
  `choice()` and `keyed(n, by = id, from = 1)` make others. A block takes the
  index of `arrayIndexed(n)`, as in `read(jobs, arrayIndexed(n).line()) { i ->
  ... }`. Readers without a block are values, as in Java:
  `read(xs, array(n, int()))`.
- **Each block has the statements of its receiver.** `irisSpec` has a
  `SpecScope`, a record's block a `StatementScope`, `sections` a
  `SectionsScope` with `arm` and `discardArm`, and `choice` a `ChoiceScope` with
  `whenToken`, `whenLine` and `otherwise`. The compiler refuses a statement of an
  outer block. With a labelled receiver it compiles, and fails as a
  `BuildException` at its own line.
- **A helper is an extension** of `StatementScope`. `path(name)` puts a name
  below the open record, so that a helper reads the same fields in different
  records. `IntReader`, `BigIntReader`, `FloatReader` and `StringReader` are the
  types of readers of one value, `count: IntReader` in place of the Java
  builder's `Scalar<ValueKind.Int>`.
- **Operators** are Kotlin's where Kotlin lets them build an expression:
  `+ - * / %`, prefix `-` and `!`, and `..` and `..<` for ranges of ints, bigints
  and floats. `lt le gt ge eq ne and or isTag` are infix functions. All of them
  have one precedence, below arithmetic, so `(x ge 1) and (x le 9)` needs its
  parentheses. `allOf(x ge 1, x le 9)` and `anyOf(...)` do without them. A number can stand on the left of `+ - * / %`, as in
  `2.0 * scale`. A comparison starts with an expression, so a number on its left
  goes through `lit`. An operand can be an `Int` variable. A reader takes a
  `Long`, to which a literal adapts and an `Int` variable does not:
  `atLeast(lit(fewest))`.
- **Values.** `xs.at(i)` is an element and `job[machine]` the field of a record.
  `over(xs).filter { it gt 0 }.sum { it * it }` is `sum(x in xs where x > 0: x * x)`.
- **A check takes its message as an argument**, `check(n gt 0, "no jobs")`.
  Kotlin's own `check(a == b) { "..." }`, which would compare the two handles
  while the spec is built, does not compile in a block, and the error names `eq`.

`data[handle]` is the typed read of `Data` itself, and `data["name"]` the extension
above. `data.getInt(nJobs)` narrows the `Long` of a handle to an `Int`.

A `BuildException`, and the `callSite()` of an `IrisException` from a read, name
the Kotlin line of the statement. A wrapper of your own that should not count as
the caller gets `@TrackCaller`, on its class or, for top-level functions, as
`@file:TrackCaller`.

ktfmt 0.64 removes an explicit import of `rangeUntil`, the function behind
`..<`, as unused. With ktfmt, import `dev.gecode.iris.kotlin.build.*` or write
`atLeast(0).below(n)`.

`Spec.reader`, which reads into records, is for Java records. It takes a
`@JvmRecord data class` only while every component is present in the schema and
named as its field: `@FieldPath` does not apply to a Kotlin property, and a
nullable type such as `String?` leaves no annotation that the reader sees.

The [format builders](../iris-examples/src/main/kotlin/examples) build and read each
of the thirteen formats of `formats/`.
[docs/builders.md](../../docs/builders.md#kotlin) describes the design. The builder has
no stability tier yet.

## Building and testing

In `java/`:

```sh
./gradlew :iris-kotlin:check          # tests, detekt, Dokka and checkDependencies
./gradlew :iris-kotlin:dokkaGenerate  # the API reference, in build/dokka/html
./gradlew :iris-kotlin:spotlessCheck  # ktfmt in kotlinlang style; spotlessApply rewrites
```

The compiler runs in explicit API mode with `allWarningsAsErrors`. detekt uses
`java/detekt.yml` on the default rules, with type resolution, and fails on a
finding of any severity. The versions, and what Kotlin lacks for Java 27, are in
[the Java README](../README.md#pinned-tools).
