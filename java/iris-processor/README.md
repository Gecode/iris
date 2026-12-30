# iris-processor

An annotation processor that writes typed handles and a record for a reader
spec while javac compiles. It is the compile-time counterpart of
`iris gen --lang java`, and is part of the spec builder work of
[`PLAN.md`](../../PLAN.md) §8.3 and the builders brief in
[`docs/builders.md`](../../docs/builders.md).

On a top-level type annotated with `@IrisSpec("path/to/spec.iris")`, the
processor reads the file, checks the reader spec with `dev.gecode:iris`, and
writes two classes beside the type. For a type `Jobshop`, `JobshopHandles`
holds the parsed spec as `spec`, a typed handle for each field of a result,
named and typed as `iris gen --lang java` names and types it, and a
`RecordReader` as `reader`. `JobshopData` is the record that `reader` reads. A
field that holds a record has a record class nested in `JobshopData`, named
after its path:

```java
@IrisSpec("jobshop.iris")
final class Jobshop {}

Data data = JobshopHandles.spec.read(input);
List<long[]> machine = data.get(JobshopHandles.jobsStepsMachine);
JobshopData shop = JobshopHandles.reader.read(input);
long first = shop.jobs().getFirst().steps().getFirst().machine();
```

An invalid spec, or a file the processor cannot read, is a compile error at the
annotation, and so are two paths whose handles would have one name. A spec that
names constants of libraries needs their declarations:
`@IrisSpec(value = "bounded.iris", libraries = "bounded.library")`.

A record whose components take more than 254 parameter slots, where a `long` or
`double` takes two, cannot have a class: a method takes at most 255 slots, and
the constructor spends one on the object it constructs. A nested one is a
`Value.RecordValue`; without `JobshopData` there is no `reader`, with a note,
and the handles class is generated all the same. The generated classes qualify
the types of `java.lang`, so classes such as `Long` or `String` in the annotated
type's package do not take their place, and are laid out as google-java-format
lays them out.

The processor is needed only to compile, and adds no dependency to
`dev.gecode:iris` or to the program: the annotation is kept only in the source,
and the generated classes depend only on `dev.gecode:iris`.

```kotlin
dependencies {
    compileOnly("dev.gecode:iris-processor:0.1.0")
    annotationProcessor("dev.gecode:iris-processor:0.1.0")
}

tasks.compileJava {
    options.compilerArgs.add("-Airis.root=${projectDir}")
    inputs.dir("specs")
}
```

The option `iris.root` names the directory that relative paths start from;
without it, a path starts at the directory of the annotated source file.
Declaring the specs as inputs recompiles when one changes. The processor leaves
`@IrisSpec` unclaimed, so that other processors still see it, and a build with
`-Xlint:all -Werror` adds `-Xlint:-processing`.

The generated classes are public where the annotated type is, and otherwise
visible in its package alone. A named module that uses the annotation reads the
automatic module `dev.gecode.iris.processor` when it compiles, for which
`-Xlint:all -Werror` also needs `-Xlint:-requires-automatic`. One that exports a
package with generated classes passes the library on to its readers:

```java
module com.example.shop {
  requires transitive dev.gecode.iris;
  requires static dev.gecode.iris.processor;

  exports com.example.shop;
}
```

The processor uses only the public API of the library, the schema of the parsed
spec above all. It has no module descriptor, since it runs from the processor
path. Its handles and names port `rust/iris-gen/src/view.rs` and
`rust/iris-gen/src/java/names.rs`; `java/iris-views` compares the two on every
format, and the [Java round trip](../../rust/iris-gen/README.md#java-views) on
the whole corpus.

## Building and testing

From `java/`: `./gradlew :iris-processor:build` compiles the processor, runs
its tests, which compile annotated sources in process with javac and compare
the generated classes with google-java-format's layout of them across the
widths of names, paths, records and spec lines and the depths of entries, up to
where every level of a component's type breaks, and builds its Javadoc with
warnings as errors. `./gradlew :iris-views:test` compiles the processor's
classes for every format beside the views of `iris gen` and reads every input
through both, and `./gradlew :iris-views:spotlessProcessorOutputCheck` checks
those classes with google-java-format through Spotless; `./gradlew build` runs
both.
