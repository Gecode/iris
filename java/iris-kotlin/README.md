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

`dev.gecode.iris.kotlin.build` is a type-safe builder over the Java builder
`dev.gecode.iris.build`, with lambdas with receivers marked `@DslMarker`.
The Java builder still prints Iris 0.1: its checks run, and `build()` and
`irisSpec` then throw `UnsupportedOperationException` until builders write
Iris 1.0 (task v1-046). The tests that build or read through it return with
task v1-049, and `java/iris-views` and `java/iris-examples` with the tasks
that `conformance/gaps/java-tests.json` names.
This section describes the builder as it was for Iris 0.1:

```kotlin
import dev.gecode.iris.kotlin.build.*

val (spec, handles) =
    irisSpec("pairs") {
        val n = read("n", atLeast(0))
        val (a, b) = repeat(n) { read("a", int()) to read("b", int()) }
        check(sum(a) le 100, "the a column is too large")
        Triple(n, a, b)
    }
val (n, a, b) = handles
val data = spec.read("2 1 2 3 4")
val first: LongArray = data[a]
```

Each block's receiver has a class for its depth and optionality, `Scope0` to
`Scope3`, `OptionalScope0` to `OptionalScope3` and `DeepScope` beyond, so a read
returns a handle of the exact view type, such as `IntField<LongArray>` in a
`repeat`. The operators are Kotlin's where they mean the same as in Iris: `+`,
`-`, `*`, `/`, `%`, unary `-` and `!`, and the ranges `lo..hi` and `lo..<hi`.
Comparisons and logic are the infix functions `lt`, `le`, `gt`, `ge`, `eq`,
`ne`, `and` and `or`. `x[field]` is a record's field and `x.at(i)` an index.
Captures are delegated properties, `val n by capture(int())`. A definition
that takes a name, such as `read("n", int())`, `let`, `param` or a capture,
declares it, so a name that the builder has already declared is an error, as
for a helper called twice with one name; redefinition goes through the handle,
as in `read(n, float())`. A helper takes the scope as a context parameter. `irisBuilder` returns the text and the
handles without parsing, and `build()` parses. Every statement calls the Java
builder, so the checks and their errors are Java's, and an error names the
caller's line in Kotlin. `forwardInt`, `forwardDynamic`, `undefined`, `dynamic`
and `.dynamic()` are the dynamic forms.
[docs/builders.md](../../docs/builders.md#kotlin) has the full example.

`iris gen builder --lang kotlin SPEC` prints a program that builds a text spec
with this builder, and `iris gen --lang kotlin SPEC` prints an object with a
typed handle for each entry of a text spec, such as
`public val machine: IntField<List<LongArray>> = int2("machine")`, read as
`data[Jobshop.machine]`. The factories it calls, `int0` to `int3`, `intN`,
`dynamic` and their kin, are in this package. `java/iris-views` compiles the
objects of every format and reads each case through them.

`java/iris-examples` has a builder for each format in `formats/`, in
`src/main/kotlin/examples`, beside the Java ones; `FormatBuildersTest` reads
every case of each format through them.

The kotlinx.serialization decoder of §8.3 comes later.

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
