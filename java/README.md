# java

The pure-Java library `dev.gecode:iris` (Java 27, module `dev.gecode.iris`),
its Kotlin extensions `dev.gecode:iris-kotlin`, its conformance driver, and a
consumer of its public API. `PLAN.md` §8.3
describes them; milestone M4d builds them.

The library reads Iris 1.0 only. `Spec.languageVersion()` returns `"1.0"`.
It reads what the opening job shop, DIMACS CNF, PSPLIB, QAPLIB, tours with
time windows, Nonogram, DIMACS colouring, TSPLIB, CVRPLIB, WCNF, Sudoku, bin
packing and the multi-instance job shop and Taillard files need:

- int scalars, ranges and adjusted ranges, `bigint` and its ranges, `float`
  and its ranges, exact `decimal` numbers, `word`, `rest` and `raw` strings, records, named readers,
  discarded reads, and conditional readers with `if`;
- arrays with a count, with an index name, open to the end of a line or the
  input, up to a blank line, and up to a sentinel;
- matrices of numbers in free, `strict` and `wrapped` rows, and square ones
  packed as a triangle with `layouts` and `layout`;
- `sections` to the end of the input or to a line that ends them, with several
  labels for one section, sections after a heading line, `optional`,
  `required when` and `many` sections, defaults, sparse arrays with
  `keyed`, and dense arrays of rows in any order with `keyed` and `by`;
- `line`, `line of`, `expect` and line patterns with captures;
- `choice` between patterns for a token or for a line, with a fallback, and
  the test `is` of the arm that was read;
- rows of characters with `chars`, as strings or as indices into an alphabet;
- `instances`, up to the end of the input or with a count, with fields shared
  by all instances and an optional `key`;
- the settings `format`, `comment`, `stop`, `separators` and
  `ignore blank lines`, and `skip blank lines`;
- `param` with a default, and the constants of supplied libraries;
- `let` and computed values with checked int and float arithmetic, exact
  addition and subtraction of bigints,
  comparisons and boolean operators, `size`, `distinct`, `sum`, `min`, `max`,
  `all` and `any`, `floor`, `ceil` and `round`, `present` and `flatten`,
  checks with an explicit `at` location, and projections through arrays.

It reads input into owned values and reports each failure with its spans in
the reader spec and the input, and a failed check also with the witness and
context that the Specification selects. That is the whole language: every
case of `conformance/cases/1.0` and `formats/` passes.

```java
import dev.gecode.iris.Data;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;

Spec spec = Spec.parse("""
    n: 1..
    jobs: [n] line {
      m: 0..
      steps: [m] {
        machine: 0..<m
        duration: 0..
      }
      check distinct(steps.machine) "machine used twice"
    }
    """, "jobshop.iris");
try {
  Data data = spec.read("2\n2 0 4 1 3\n0\n", "in.txt");
  Value.RecordValue first = data.root().getArray("jobs").getRecord(0);
  long machine = first.getArray("steps").getRecord(1).getLong("machine");  // 1
  Value durations = data.root().getArray("jobs").project("steps", "duration");  // [[4, 3], []]
  String document = data.toJson();  // {"iris":"1.0","schema":...,"data":...}
  String text = data.toString();     // {"n":2,"jobs":[...]}, for a person
} catch (IrisException e) {
  e.code();                // ErrorCode.E_CHECK_FAILED, whose text() is "E-CHECK-FAILED"
  e.error().specSpan();    // the check in the reader spec
  e.error().inputSpan();   // the failing token in the input
  e.error().path();        // the result path, such as jobs[0].steps[1].machine
  e.error().toJson();      // the structured error document
}
```

`Spec.schema()` and `Data.schema()` describe the result: `IntSchema`,
`BigIntSchema`, `FloatSchema`, `BoolSchema`, `StringSchema`, `ArraySchema`,
`MatrixSchema`, `RecordSchema`, `VariantSchema` and `OptionalSchema` are the
permitted kinds of the sealed `Schema`, and `IntValue`, `BigIntValue`,
`FloatValue`, `BoolValue`, `StringValue`, `ArrayValue`, `MatrixValue`,
`RecordValue`, `VariantValue` and `AbsentValue` those of the sealed `Value`.
`getLong`, `getBigInteger`, `getDouble`, `getBoolean` and `getString` read a
scalar by name or index, and `getInt` an int that must fit a Java `int`. A
decimal is an int in units of its last place, which
the `places` of its `IntSchema` names: `decimal places 2` reads `1.25` as 125.
A `MatrixValue` gives its `rows()` and `columns()`, a row as an `ArrayValue`,
and its cells row by row as a `long[]`, `BigInteger[]` or `double[]`; it keeps
its width when it has no rows. `toIntArray` of an array or a matrix gives an
`int[]`. It and `getInt` throw `NarrowingException` for an int that does not
fit, with its value and its path from the root record, such as
`jobs[0].steps[1].duration`; the data stays as it was. A choice gives a `VariantValue`, whose `tag()`
names the arm that was read and whose `record()` holds the arm's fields. A
projection passes through the arms: `formula.clauses.cost.weight` has an
absent element for each clause whose arm has no weight, and a field to which
the arms give different types cannot be projected. A section that
did not occur, or a key without a line, is an `AbsentValue`: `isPresent` asks
for it by name or index, and `getLong` and the others throw for it. A value
with a default is always present, and nothing marks that the default supplied
it. `read` also takes bytes and a `Path`, whose text is the origin. Data owns
its values, so a later read of the same spec leaves it unchanged. Asking a
value for something it is not throws `IllegalStateException`,
`IllegalArgumentException` or `IndexOutOfBoundsException`, never
`IrisException`, as that is a mistake in the calling code. A `Span` counts
bytes from zero and gives the line and byte column of its start from one.

A file with several instances needs a `Selector`, or an operation that returns
them all:

```java
Spec spec = Spec.parse("""
    instances key name {
      name: word
      n: 1..
      times: [n] 0..
      check sum(times) > 0 "no work"
    }
    """);
String file = "a 2 3 4\nb 1 0\n";
Data a = spec.read(file, Selector.key("a"));  // or Selector.index(0)
for (CatalogEntry entry : spec.catalog(file)) {
  entry.index();      // 0, then 1
  entry.key();        // StringKey("a"), then StringKey("b")
  entry.rejection();  // null, then the IrisError of the failed check "no work"
}
Instances all = spec.readAll(file);  // throws the rejection of b
```

Each operation reads the whole file first, so an error in any instance fails
it, even if the selected one is complete. A failed check only rejects its
instance: `catalog` lists the rejection, `read` throws it for the selected
instance, and `readAll` throws the first. `read` without a selector accepts a
file with exactly one instance. A selector that finds no instance, or a key that
several have, fails with `E-CALL-SELECTION`, and a key of the wrong type with
`E-CALL-SELECTOR`; `Spec.keySchema()` tells the type. An int key of a decimal
counts units of its last place, as `getLong` does. `Instances` and `Catalog`
are iterable, and their `toJson` writes the documents of the Specification.
`read` and `catalog` keep the data of one instance at a time in memory, and
`readAll` that of all of them. A spec without `instances` has one instance at
index 0, without a key.

### Parameters, libraries and limits

```java
Library gecode = Library.of("Gecode").with("max_int", 2147483646);
Spec spec = Spec.parse("""
    param longest: 0..Gecode.max_int = Gecode.max_int
    n: 0..
    durations: [n] 0..longest
    """, "jobs.iris", List.of(gecode));
ReadOptions options = ReadOptions.of()
    .withParams(Params.of("longest", "100"))
    .withMaxWork(50_000_000);
Data data = spec.read(Path.of("jobs.txt"), options);
data.toDzn();  // "n = 2;\ndurations = [30, 40];\n"
```

A `Library` holds named constants: ints, `BigInteger`s, floats, booleans and
strings. `Library.parse` reads the portable declaration that every Iris
implementation shares, such as `library Gecode` and then `let max_int =
2147483646`, and `declaration()` writes it. A reader spec sees the
libraries that its `Spec.parse` was given. An invalid declaration fails with
`E-LIBRARY-SYNTAX` or `E-LIBRARY-CONSTANT` when the library is parsed. A
library name given twice, or a reserved one, fails with `E-SOURCE-LIBRARY`
from `Spec.parse`, after a syntax error of the reader spec and before its
other errors.

`Params` holds the text of each argument, which the parameter's reader reads as
if it were a token of the input. An unknown name, a value that does not fit, or
a missing value without a default fails with `E-CALL-PARAMETER`. The arguments
and the selector are checked before a `Path` is opened.

`ReadOptions` holds what a caller can set for one read: the parameters and the
maximum of work. `read`, with or without a selector, `readAll` and `catalog`
take it beside the bytes of an input or its path, so a later option adds a
method to `ReadOptions` and no overload to `Spec`.

A small file can ask for far more work than its size suggests, as when it
counts nine quintillion instances that read nothing. `withMaxWork` stops an
operation after that many units, counted over the whole file with its
discarded and rejected instances, and over each rendering of the result to
JSON or dzn. Without it a read has no limit; interrupting the calling
thread also stops it. The units, which the Javadoc of `ReadOptions` lists, are
this library's own, and ten million of them take about a second.

A stop at a limit throws `ResourceStopException`, which is no
`IrisException`: neither the reader spec nor the input is wrong. Limits on the
nesting and size of a reader spec, and on what an array can hold, throw it too.

### dzn

`Data.toDzn()` writes MiniZinc data as the Specification lays it out. Arrays
of scalars, records and matrices become native arrays, nested arrays become a
flat array with offsets, and a choice an array of tags with columns for the
arms. The names follow from the schema, not from the data, so a name that
collides or that MiniZinc reserves fails for every input, with
`E-EXPORT-NAME`. A string with NUL fails with `E-EXPORT-VALUE`. A catalog
has no dzn form.

### Typed handles and records

A handle names a field of the result by its path and reads it at a fixed type,
which NullAway checks for absence too:

```java
import static dev.gecode.iris.Fields.*;

static final Field<List<long[]>> machine = int2("jobs.steps.machine");

List<long[]> machines = data.get(machine);
```

`Fields` has a factory for each type of value: `intField("n")` for one integer,
`int1` to `int3` for arrays of them, `intN(path, depth)` for more arrays, and
the same for the other types. `optional(intField("best"))` is for a field that a
read can leave out as a whole, `optionalInt1` for an array whose elements can be
absent, and `dynamic(path)` for a field of any type.

`iris gen --lang java SPEC` prints a class of handles for a reader spec, and the
annotation `@IrisSpec` of [iris-processor](iris-processor/README.md) writes the
same handles, the parsed spec and matching records while javac compiles.
`spec.reader(Shop.class, MethodHandles.lookup())` reads into your own records,
whose components it checks once against the schema.

### The spec builder

`dev.gecode.iris.build` builds reader specs in Java. The statements are static
methods of `Iris` and add to the block whose lambda is running. `Iris` has the
factories of `Fields` too, whose handles are here also expressions, and the
handles that the statements define are those that read the data.

```java
import static dev.gecode.iris.build.Iris.*;

static final IntField<Long> n = intField("n");
static final IntField<long[]> xs = int1("xs");

Spec spec =
    spec(() -> {
      read(n, atLeast(1));
      read(xs, array(n, intType()));
      check(distinct(xs), "a value appears twice");
    });
long[] values = spec.read("3\n4 1 2\n").get(xs);
```

`builder(body)` gives a `Builder`, whose `source()` is the text of the reader
spec and whose `build(libraries)` takes library declarations. A
`BuildException` names the line of the call at fault, and so does the
`callSite()` of an `IrisException` from a read. `intParam("k")` and its kin are
parameters, which `Params.of().with(k, 3L)` binds to typed values.
[docs/builders.md](../docs/builders.md#java) describes the design, and
`iris gen builder --lang java SPEC` prints a builder program for an existing
spec. The builder has no stability tier yet.

## Public API and stability

Until publication the API can change freely; from publication,
[ADR 0025](../docs/adr/0025-public-contracts.md) sets what holds.

- Stable at publication: every public type of the package `dev.gecode.iris`
  with its documented behavior; the annotation `@IrisSpec` and its option
  `iris.root`; and, for an unchanged reader spec and library declarations, the
  names, types, nesting and presence of the handles that
  `iris gen --lang java` prints and of the handles, record components and
  accessors that `@IrisSpec` generates.
- Open to additions: `ErrorCode`, since a later language version can add
  codes. A `switch` over it needs a `default` branch.
- Not covered: the wording of messages, `toString()` where its Javadoc promises
  no text, the units of `ReadOptions.withMaxWork`, and the layout and private
  members of generated classes. Do not extend `Field` or `Param`; their
  constructors are for the library.
- Internal: every package below `dev.gecode.iris.internal`. The module does not
  export them. On the class path nothing stops a program from calling them,
  which is unsupported.
- The builder, `dev.gecode.iris.build`, has no stability tier yet. The
  maintainer decides it after the trial recorded in
  [the API inventory](../docs/api-surface.md#65-java). Generated views and the
  classes of `@IrisSpec` name nothing of that package.
- Copies: a `Value` is a view of the columns of its result and copies nothing,
  and neither does `project`. `toLongArray`, `toIntArray`, `toDoubleArray` and
  `toBigIntegerArray` return a new array on each call, and `data.get(handle)`
  makes its lists and arrays anew. Changing such an array never changes the
  data. The lists are unmodifiable. A `RecordReader` copies everything into
  the program's own records.
- Lifetimes: a `Data`, `Instances`, `Catalog` or value stays valid after its
  `Spec`, later reads and the input are gone. A value keeps all the columns of
  its result in memory, so copy out a small part of a large result to release
  the rest. A read with a `Selector` keeps one instance.
- Threads: `Spec`, `Library`, `ReadOptions`, `Params`, `RecordReader`, handles
  and every result are immutable and can be shared between threads. A
  `Builder` body adds its statements on the thread that runs it.

`release-check/` holds hand-written Java and Kotlin clients of these contracts,
separate from the generators' tests. They compile against freshly generated
views and classes of fixed reader specs, and run on the artifacts of a local
Maven repository. Update them with each intentional change to the contract
until publication; see [their README](release-check/README.md).

## Performance

`iris-bench` is the Java phase program of
[`scripts/reader-benchmark.py`](../scripts/README.md#benchmark-the-readers),
which measures preparation, reading, access and rendering for every language.
[The reader measurements](../docs/1.0-reader-performance.md) record the
results. The module is not published.

## Iris 0.1 modules

Every module of the build uses the 1.0 API.
[`conformance/gaps/java-tests.json`](../conformance/gaps/java-tests.json)
lists the removed test methods, with the task that ports each.
`TestInventoryTest` fails when a module is neither built nor listed. The saved
revision `e32d9f308c9593116505843ef1f3cb432250cd56` holds the 0.1 sources and
this README as it described them; the historical job of
[`java.yml`](../.github/workflows/java.yml) builds and tests them there.

## Using it from another project

`dev.gecode:iris` is not on Maven Central yet. A `java-vVERSION` tag will
publish it there, as [RELEASING.md](../RELEASING.md#java-and-kotlin) describes,
and then `mavenLocal()` is no longer needed. Until then, install it in the
local Maven repository to use it from another project:

```sh
./gradlew publishToMavenLocal
```

A Gradle project then needs Java 27 and these lines:

```kotlin
repositories {
    mavenLocal()
    mavenCentral()
}

java { toolchain { languageVersion = JavaLanguageVersion.of(27) } }

dependencies {
    implementation("dev.gecode:iris:0.1.0")
}
```

A Maven project adds this dependency and sets `maven.compiler.release` to 27:

```xml
<dependency>
  <groupId>dev.gecode</groupId>
  <artifactId>iris</artifactId>
  <version>0.1.0</version>
</dependency>
```

`iris-consumer` uses the library through its module descriptor alone, as such
a project does.

## Layout

| Path | Contents |
|---|---|
| `iris/` | The library. `dev.gecode.iris` and the spec builder `dev.gecode.iris.build` are exported. `dev.gecode.iris.internal.syntax` holds the lexer and parser, `dev.gecode.iris.internal.prepare` turns a parsed spec into a read plan, and `dev.gecode.iris.internal.read` executes it into columns. |
| `iris-driver/` | The conformance driver, which is not published. It reads 1.0 `parse`, `read`, `read_all`, `catalog` and `dzn` requests, with `--params`, `--library FILE` for each library in order and, for `read` and `dzn`, a `--selector` in JSON, and answers `E-CALL-VERSION` for any other language version. A resource stop, or a file that it cannot read, exits with status 3 and writes a stop document; a read stops after ten million units of work. A malformed selector and `catalog --format dzn` exit with status 2, the latter since catalog data has no dzn form. The JVM decodes arguments in the locale's encoding before `main` runs. Outside a UTF-8 locale on Linux, the driver reads the `--params` bytes from `/proc/self/cmdline`, and the POSIX start script `bin/iris-driver` runs the JVM with `LC_CTYPE` as `C.UTF-8` when the locale's character map is ASCII (`src/launcher/locale.sh`), so paths spelled in UTF-8 open as the Rust driver opens them. |
| `iris-kotlin/` | The Kotlin extensions, which read Iris 1.0 through `dev.gecode:iris`: paths, projections and bulk conversions of `Value`, null for an absent one, enums for the arms of a choice, delegated properties and destructuring. Its `JobShopTest` reads the opening job shop of `iris-consumer` from Kotlin, and its `FormatsTest` four readers of `formats/`. Its spec builder `dev.gecode.iris.kotlin.build` sits on the Java one, and `iris gen --lang kotlin` prints views for it. See [iris-kotlin/README.md](iris-kotlin/README.md). |
| `iris-consumer/` | A consumer of the public API, which is not published. `JobShop` reads the opening job shop reader into its own records, and its tests cover both routes through the data, empty rows, failures with their spans and a later read. `Cnf` and `Psplib` copy DIMACS CNF clauses and PSPLIB projects into records; their tests read the examples of the Specification from `conformance/cases/1.0/spec-examples` and check the schema, a short successor row and a huge discarded count. `Qaplib` and `TspTw` copy matrices and time windows, and their tests check a wrapped row, a short one and a reversed window. `Nonogram` and `Colouring` copy clues and graphs from sections, and their tests check label aliases, a clue that does not fit, a default weight and an absent one, and a repeated key. `Tsplib` and `Cvrplib` copy distances, from a packed matrix or worked out from coordinates, and demands in the order of their nodes, and their tests check a layout that comes too late, a missing matrix, demand rows in reverse and a depot with a demand. `Wcnf` copies the clauses of both WCNF forms, and its tests check a sum beyond 64 bits and a first form that never falls back to the second. `Taillard` reads flow shops and job shops by their headers, and its tests check each matrix layout, the other axis against a strict matrix and a repeated machine. `JobShop`, `Taillard`, `Sudoku` and `BinPacking` also read whole files of the format library in `formats/`, and their tests check selection by index and key, a repeated seed, a rejected instance before a truncated one, sizes in exact tenths, and that a selection keeps one instance in memory. One more test bounds the job shop by a library and a parameter, exports it as dzn and stops at a maximum of work. The tests run with a 64 MiB heap. |
| `iris-examples/` | Example programs, which are not published. For each of the thirteen formats of `formats/`, a `Build` class in Java and a `Build` file in Kotlin build its reader spec by hand and read sample files through its handles or, in Java, into records; `Read`, `Access`, `Instances`, `Output`, `Errors` and `Jobshop`, which uses `@IrisSpec`, show the rest of the Java API, `Read.kt`, `Extensions.kt` and `Errors.kt` the Kotlin extensions, and a `view.sh` for each language prints a view. `ExamplesTest` runs each from the repository root against its `.out` file, and `FormatBuildersTest` runs every format case through each builder of both languages and compares the built texts with the reader specs. |
| `iris-processor/` | The annotation processor of `@IrisSpec`. See [iris-processor/README.md](iris-processor/README.md). |
| `iris-views/` | Tests of generated Java and Kotlin views, not published. The build prints both views of every format in `formats/` and of the specs in `specs/`, and of specs that sweep the line widths, with the `iris` command, and compiles them and the annotation processor's classes with every check, in packages that have classes named like the types that views use. `ViewsTest` compares the handles of all three and reads every input through each handle and record. |
| `iris-round-trip/` | The runner of the Java builder round trip, not published, which the Rust test `builder_round_trip_java` drives over the 1.0 corpus. |
| `iris-kotlin-round-trip/` | The same for Kotlin, driven by `builder_round_trip_kotlin`. It loads the Kotlin programs and takes the type and nullability of each handle from Kotlin's reflection; `Runner` of `iris-round-trip` does the rest. |
| `release-check/` | A Gradle build of its own that checks the published artifacts with hand-written Java and Kotlin clients. See [release-check/README.md](release-check/README.md). |
| `build-logic/` | The convention plugins `iris.java-conventions`, shared by the modules, `iris.kotlin-conventions`, `iris.kotlin-docs` for Dokka, and `iris.published` for the published modules: their POM metadata, sources and javadoc jars, signing and the Central Portal through the vanniktech Maven publish plugin. |
| `gradle/libs.versions.toml` | The pinned versions. |
| `CHANGELOG.md` | The changes of each release of the published modules. |
| `detekt.yml` | The detekt configuration of the Kotlin modules. |

Preparation turns the tree of a reader spec into the actions, readers and
expressions of `Plan`, which name columns and slots by number, and the shape
of the result in `Shape`. `Executor` runs the actions over the lines of the
input, and `Evaluator` the expressions. `Library` keeps a `Declaration`, whose
constants preparation puts into the plan. `Work` counts the units of one
operation. `Dzn` plans the names and columns of an export from the schema and
then writes the values. To
add a form, parse it into a node of `Ast`, prepare that node, and execute the
plan node it yields. A value is found again through a `Place`, its shape and
row, from which `Paths` derives the result path only when a check fails.

Preparation finds names, tags, fields, facts, labels and prefixes through
indexes, so its time stays near linear in the size of a reader spec.
`FactList` keeps what checks and tests establish and finds the tightest bounds
of an integer, `Decision` holds what a condition decides from it without
recursion, and `ChosenArms` and `VariantArms` hold the fields that several arms
share. `Prefixes` holds the sorted leading text of
labels and patterns. Reading walks it once to find the header of a line, or the
branches of a choice with more than eight that an item can match.

A reader spec may nest 256 levels deep, by the rule that all readers share
([conformance/README.md](../conformance/README.md#nesting)). `Nesting` holds
the maximum. The parser counts the levels of the text, and preparation those
around each use of a named reader too. Uses of named readers may expand to
262144 readers. More of either is a `ResourceStopException`. `Spec.parse` and
`Spec.read` run on a shared pool of threads with 4 MiB stacks (`LargeStack`),
which hold that nesting. The pool has one thread
per available processor, as the work never blocks; further calls wait for a
thread. A caller interrupted before or while it waits stops and throws
`CancellationException` with its interrupt status set. The abandoned work stops
at its next check: once per token, statement and reader, action, array element
and input line.

## Building and testing

The build needs Java 27 as `java` on `PATH` or in `JAVA_HOME`, and stable Rust
with `cargo` on `PATH`, since the conformance test runs the Rust runner. The
format builders' test also needs `uv`, with which the runner compares reader
specs as syntax trees. The build fails rather than skips without either.

```sh
./gradlew build          # compile, spotlessCheck, all tests, conformance, and javadoc
./gradlew spotlessApply  # rewrite the Java sources
./gradlew conformance    # every draft and format case, through the installed driver
./gradlew :iris:javadoc  # the API reference, in iris/build/docs/javadoc
./gradlew :iris-consumer:test  # the formats through the public API
./gradlew :iris-examples:test  # the format builders on every format case, and the examples
./gradlew :iris-kotlin:check   # the Kotlin extensions, with detekt, Dokka and their dependencies
./gradlew :iris:test --tests dev.gecode.iris.OpeningJobShopTest
./gradlew :iris:test --tests 'dev.gecode.iris.build.*'  # the spec builder's checks and text
```

`-Xlint:all -Werror` applies to main and test sources. Error Prone and NullAway
run inside `compileJava`, so they have no task of their own: any Error Prone
warning fails the build through `-Werror`, and NullAway reports at error level
for `@NullMarked` code, which is all of `dev.gecode.iris`. NullAway runs in
JSpecify mode.

`:iris:javadoc` documents only the exported packages and fails on any warning, a
missing comment included. The build runs it through `check`. `ApiTest` checks the
module descriptor, that public signatures name no internal type, the sealed
kinds of `Schema` and `Value`, and the error fields. `ErrorCodeTest` compares
`ErrorCode` with the draft registry in `spec/1.0/errors.md`.

`./gradlew conformance` runs every case in `conformance/cases/1.0` and
`formats` with the installed driver's classes through the Rust runner. All
must pass, since [`conformance/gaps/java.json`](../conformance/gaps/README.md)
has no entries, and the 272 cases of
[`docs/1.0-reader-cases.md`](../docs/1.0-reader-cases.md) and `read/` must be
among them. It prints the counts in the form `Java conformance: N cases, N
passed`. It also reads 200,000
floats in Java and Rust and compares the digits that each prints;
`-PirisFloatValues=N` sets another number. `./gradlew test`
leaves it out and `./gradlew build` runs it once. Add `--rerun` to repeat it
when nothing changed.

`NestingTest` reads every form of
[`conformance/nesting.toml`](../conformance/README.md#nesting) at the 256
levels of the maximum and checks that one more level is a resource stop.
`ScalingTest` checks that the time of preparation and the work of finding
headers and branches stay near linear in the size of a reader spec, with the
errors, matches and facts of the indexes behind that.

`DznTest` loads the dzn of nested offsets, choices, big integers and floats in
small models when `IRIS_MINIZINC` names a MiniZinc executable, and skips that
without it:

```sh
IRIS_MINIZINC="$(command -v minizinc)" ./gradlew :iris:test --tests dev.gecode.iris.DznTest
```

By hand from the root, after `./gradlew :iris-driver:installDist` in `java/`:

```sh
(cd rust && cargo run --locked -p gecode-iris-conformance -- run --version 1.0 --driver "\"$PWD/../java/iris-driver/build/install/iris-driver/bin/iris-driver\"" ../conformance/cases/1.0)
```

This form needs a Unix shell script; see [Windows](#windows). A JVM starts for
each request. The start script's `-XX:TieredStopAtLevel=1`, `-XX:+UseSerialGC`
and `-XX:-UsePerfData` bring a start to about 0.13 seconds. The start script
reads `JAVA_OPTS` and `IRIS_DRIVER_OPTS`.

A second start script, `iris-driver-serve`, answers many requests in one JVM. It
is for differential runs alone and no part of the driver protocol: it reads the
arguments of each request as a line with a JSON array, and writes a line with the
JSON members `status`, `stdout` and `stderr`. From `rust/`, after building the
Rust driver in release mode:

```sh
cargo run --release --locked -p gecode-iris-conformance -- differential --version 1.0 \
  --driver "\"$PWD/target/release/iris-driver\"" \
  --server "\"$PWD/../java/iris-driver/build/install/iris-driver/bin/iris-driver-serve\"" \
  --duration 60 --jobs 4 --keep /tmp/iris-differential \
  ../conformance/cases/1.0 ../formats
```

## Continuous integration

[`java.yml`](../.github/workflows/java.yml) runs `./gradlew build` on Ubuntu,
macOS and Windows with Temurin 27 and stable Rust. Its historical job checks
out the saved revision on Ubuntu, runs that revision's `./gradlew build` and
checks `conformance/results/java.json` against its 0.1 cases. One more job runs
the [Java round trip](../rust/iris-gen/README.md#java-views), another the
[Kotlin one](../rust/iris-gen/README.md#kotlin-views), and the `client` job the
[release check](release-check/README.md) on Ubuntu. It runs on branch
pushes and pull requests when `java/`, `conformance/`, the reader-case table,
the error registry, `rust/` or the workflow changes, and it uploads the test
reports of a failed build. A `java-vVERSION` tag runs it through
[`java-release.yml`](../.github/workflows/java-release.yml), which then
publishes the built modules to Maven Central. Lint both from the root with
[actionlint](../scripts/README.md#install-actionlint):

```sh
actionlint .github/workflows/java.yml .github/workflows/java-release.yml
```

The scheduled [`assurance.yml`](../.github/workflows/assurance.yml) compares the
live Java and Rust drivers on generated and mutated 1.0 cases for half an hour on
Ubuntu. It also compares the saved 0.1 drivers for five minutes, through the
[Java 0.1 action](../.github/actions/java-0.1/action.yml). It reports a
difference, with its reduced case, in an issue.

### Windows

As of 2026-11-05 no run of the workflow has been observed on any platform, so
nothing below has run on Windows. It comes from reading the sources of the runner,
the Rust standard library and the JDK launcher.

- **Line endings.** The cases compare bytes, so the job sets `core.autocrlf` to
  `false` before checkout, as `cpp.yml` and `python.yml` do. Spotless asks for LF
  on every platform; by default it would ask for CRLF there.
- **The driver command.** `ConformanceSuite` starts `java` with the installed
  `lib/*` on the class path instead of `bin/iris-driver.bat`. Every `params.json`
  ends in a newline, and Rust refuses to pass a newline to a batch file. So the by-hand
  command above cannot use the batch launcher either. The conformance task runs
  the same command on every platform, so what passes here is what runs there.
- **Verbatim paths.** The runner canonicalizes paths, which gives `\\?\D:\...` on
  Windows. `Path.of` reads that prefix on Java 27, for drives and UNC shares alike,
  so the driver opens these paths as they are. The runner's report spells them with
  forward slashes, and `ConformanceSuite` restores the backslashes.
- **Non-ASCII `--params`.** `java.exe` reads its command line in the ANSI code page,
  and changing that takes a reboot. `chcp` sets only the console's code page and
  `-Dfile.encoding` applies after the arguments are decoded, so neither helps. On a runner with code page 1252,
  `sun.jnu.encoding` is `Cp1252`, and the driver refuses `é` with exit status 3.
  It cannot see `😀`, which the code page has already turned into `??`, and the
  value read is wrong. Either way such a case fails instead of passing. A new case should spell such a value with JSON escapes, which work
  everywhere. `theLauncherOpensUtf8PathsInTheCLocale` runs only on Linux and
  macOS.

## Pinned tools

Gradle 9.8.2 (wrapper), Spotless 8.11.0 with google-java-format 2.0.0, Error
Prone 2.52.0, NullAway 0.14.3, JSpecify 1.0.1, JUnit 5.14.4, Kotlin 2.4.21, ktfmt
0.64, detekt 2.0.0-alpha.6 and Dokka 2.2.0.

### Java 27 gaps

As of 2026-11-04 every tool runs on Java 27, and no check is off. The Kotlin
compiler inside Gradle has no JVM 27 target, so compiling `build-logic` warns
and targets JVM 26; this affects only the build logic. Gradle may also print
`Did not receive connection preamble within 10s` during a `--no-daemon` run,
which is noise unless the build fails.

The module `iris-kotlin` has the same gap. Kotlin 2.4.21 has no JVM 27 target, so its
classes target JVM 26 (class file version 70), while `module-info.class` and
`dev.gecode:iris` are version 71. The build turns off the Gradle plugin's check
that the Java and Kotlin targets match. The module still needs Java 27, as
`dev.gecode:iris` does. The compiler reads the Java 27 classes and the
`module-info` of `dev.gecode.iris`, and rejects a use of a package that module
does not export.

detekt has no stable release for Kotlin 2.4: the 1.x line stops at 1.23.8, so
`2.0.0-alpha.6`, the newest release, is pinned. It is built against Kotlin
2.4.10 and analyzes this code, with type resolution, without complaint.

Dokka 2.2.0, the newest stable release, runs on Java 27 with Kotlin 2.4.21 without
a warning. It cannot resolve the types of `dev.gecode:iris`, which it leaves
unlinked; `site/scripts/prepare-java-api.mjs` links them to the Javadoc pages. It
stays in its own Gradle configurations, so it is not on the compile or runtime
class path that `checkDependencies` checks, nor in the published POM.
