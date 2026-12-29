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
    val machine = data["jobs"][0]["steps"][1]["machine"].asLong()  // 1
    val durations = data["jobs"].project("steps", "duration")    // [[4,3],[]]
    val first: IntArray = durations[0].toIntArray()
    val empty = data["jobs"][1]["steps"].asArray().size()         // 0
    val total = durations.leaves().sumOf { it.asLong() }
} catch (failure: IrisException) {
    failure.error().inputSpan()  // the failing token in the input
    failure.error().path()       // such as jobs[0].steps[1].machine
}
```

| Extension | Result |
|---|---|
| `data[name]` | The top-level field `name` of `Data.root()`. |
| `value[name]` | The field of a record. |
| `value[i, j, ...]` | The element that the indices select through nested arrays. |
| `value.asLong()` | The int. |
| `value.asBigInteger()` | The bigint. |
| `value.asDouble()` | The float. |
| `value.asRecord()`, `value.asArray()` | The value as the Java `RecordValue` or `ArrayValue`, whose `names()`, `size()` and typed getters then apply. |
| `value.asVariant()` | The value of a choice as the Java `VariantValue`, whose `tag()` and `record()` give the arm. |
| `value.project(names...)` | The Java projection of a record or an array: the field path selected through arrays, empty rows included, sharing the read's columns. |
| `value.toIntArray()` | A new `IntArray` of an array of ints, or `ArithmeticException` for an int that does not fit an `Int`. |
| `value.toLongArray()` | A new `LongArray` of an array of ints. |
| `value.toDoubleArray()` | A new `DoubleArray` of an array of floats. |
| `value.asSequence()` | The elements of an array, made as the sequence reaches them. |
| `value.leaves()` | The ints and records at any depth, in row order. It keeps its place in a list rather than recursing. |
| `map.toParams()` | `Params` in the map's iteration order. A read refuses parameters until task v1-043. |

Misuse throws what the Java API throws, never `IrisException`:
`IllegalStateException` for a value of another kind, `IllegalArgumentException`
for a missing field and `IndexOutOfBoundsException` for a missing element.
Each read makes its own data, so a later read of the same spec leaves retained
values and views unchanged. `Data.asSequence`, strings and absent
values return with the complete data bindings of task v1-048.

`JobShopTest` reads the opening job shop of `java/iris-consumer` through these
extensions: nested records, the empty job, the projection, both opening
failures with their spans and paths, and a later read.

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
