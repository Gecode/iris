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
- `let` and computed values with checked int and float arithmetic, exact
  addition and subtraction of bigints,
  comparisons and boolean operators, `size`, `distinct`, `sum`, `min`, `max`,
  `all` and `any`, `floor`, `ceil` and `round`, `present` and `flatten`,
  checks with an explicit `at` location, and projections through arrays.

It reads input into owned values and reports each failure with its spans in
the reader spec and the input, and a failed check also with the witness and
context that the Specification selects. A later form is refused with
`UnsupportedOperationException`, whose message names the task that implements
it. Parameters, libraries and dzn export name task v1-043.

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
} catch (IrisException e) {
  e.code();                // ErrorCode.E_CHECK_FAILED, whose code() is "E-CHECK-FAILED"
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
scalar by name or index. A decimal is an int in units of its last place, which
the `places` of its `IntSchema` names: `decimal places 2` reads `1.25` as 125.
A `MatrixValue` gives its `rows()` and `columns()`, a row as an `ArrayValue`,
and its cells row by row as a `long[]`, `BigInteger[]` or `double[]`; it keeps
its width when it has no rows. A choice gives a `VariantValue`, whose `tag()`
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

A file can count far more instances than it holds when each reads nothing.
There is no limit for that: interrupt the calling thread to stop the read.

The spec builder in `dev.gecode.iris.build` still prints Iris 0.1. Its checks
run, and its `spec` and `build` methods then throw
`UnsupportedOperationException` until builders write Iris 1.0 (task v1-046).
Typed handles through `Data.get(Field)` wait for the same task.

## Iris 0.1 modules

The annotation processor, the generated views, the builder round trips, the guide examples and the benchmarks still use the 0.1
API. `settings.gradle.kts` leaves them out of the build, and
[`conformance/gaps/java-tests.json`](../conformance/gaps/java-tests.json)
lists them, and the removed test files and methods, with the task that ports
each. `TestInventoryTest` fails when a module is neither built nor listed. The
saved revision `e32d9f308c9593116505843ef1f3cb432250cd56` holds their sources
and this README as it described them; the historical jobs of
[`java.yml`](../.github/workflows/java.yml) build and test them there.
The [release rehearsal](release-check/README.md) also consumes the 0.1
artifacts of all three published modules, so run it from that revision.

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
| `iris-driver/` | The conformance driver, which is not published. It reads 1.0 `parse`, `read`, `read_all` and `catalog` requests, a `read` with a `--selector` in JSON, and answers `E-CALL-VERSION` for any other language version. A resource stop, or a file that it cannot read, exits with status 3 and writes a stop document. A later form, libraries, parameters and `dzn` exit with status 2 and name their task on standard error; a malformed selector and `catalog --format dzn` exit with status 2 for good, the latter since catalog data has no dzn form. The JVM decodes arguments in the locale's encoding before `main` runs. Outside a UTF-8 locale on Linux, the driver reads the `--params` bytes from `/proc/self/cmdline`, and the POSIX start script `bin/iris-driver` runs the JVM with `LC_CTYPE` as `C.UTF-8` when the locale's character map is ASCII (`src/launcher/locale.sh`), so paths spelled in UTF-8 open as the Rust driver opens them. |
| `iris-kotlin/` | The Kotlin extensions, which read Iris 1.0 through `dev.gecode:iris`: paths, projections and bulk conversions of `Value`. Its `JobShopTest` reads the opening job shop of `iris-consumer` from Kotlin. Its spec builder still prints Iris 0.1 and refuses to build until task v1-046. See [iris-kotlin/README.md](iris-kotlin/README.md). |
| `iris-consumer/` | A consumer of the public API, which is not published. `JobShop` reads the opening job shop reader into its own records, and its tests cover both routes through the data, empty rows, failures with their spans and a later read. `Cnf` and `Psplib` copy DIMACS CNF clauses and PSPLIB projects into records; their tests read the examples of the Specification from `conformance/cases/1.0/spec-examples` and check the schema, a short successor row and a huge discarded count. `Qaplib` and `TspTw` copy matrices and time windows, and their tests check a wrapped row, a short one and a reversed window. `Nonogram` and `Colouring` copy clues and graphs from sections, and their tests check label aliases, a clue that does not fit, a default weight and an absent one, and a repeated key. `Tsplib` and `Cvrplib` copy distances, from a packed matrix or worked out from coordinates, and demands in the order of their nodes, and their tests check a layout that comes too late, a missing matrix, demand rows in reverse and a depot with a demand. `Wcnf` copies the clauses of both WCNF forms, and its tests check a sum beyond 64 bits and a first form that never falls back to the second. `Taillard` reads flow shops and job shops by their headers, and its tests check each matrix layout, the other axis against a strict matrix and a repeated machine. `JobShop`, `Taillard`, `Sudoku` and `BinPacking` also read whole files of the format library in `formats/`, and their tests check selection by index and key, a repeated seed, a rejected instance before a truncated one, sizes in exact tenths, and that a selection keeps one instance in memory. The tests run with a 64 MiB heap. |
| `build-logic/` | The convention plugins `iris.java-conventions`, shared by the modules, `iris.kotlin-conventions`, `iris.kotlin-docs` for Dokka, and `iris.published` for the published modules: their POM metadata, sources and javadoc jars, signing and the Central Portal through the vanniktech Maven publish plugin. |
| `gradle/libs.versions.toml` | The pinned versions. |
| `CHANGELOG.md` | The changes of each release of the published modules. |
| `detekt.yml` | The detekt configuration of the Kotlin modules. |

Preparation turns the tree of a reader spec into the actions, readers and
expressions of `Plan`, which name columns and slots by number, and the shape
of the result in `Shape`. `Executor` runs the actions over the lines of the
input, and `Evaluator` the expressions. A form that a later task reads is a
`Pending` node of the tree with its `Step`, so the parser accepts the whole
grammar, and preparation refuses the first pending form in source order. To
add a form, parse it into a node of `Ast`, prepare that node, and execute the
plan node it yields. A value is found again through a `Place`, its shape and
row, from which `Paths` derives the result path only when a check fails.

A reader spec may nest readers, blocks and expressions 256 deep, with the
definitions of its named readers in place of their names, and a chain of
operators nests one level for each. Uses of named readers may expand to
262144 readers. More of either is a resource stop, an `IllegalStateException`
and never an `IrisException`. `Spec.parse` and `Spec.read` run on a shared
pool of threads with 4 MiB stacks (`LargeStack`), which hold that nesting. The
pool has one thread
per available processor, as the work never blocks; further calls wait for a
thread. A caller interrupted before or while it waits stops and throws
`CancellationException` with its interrupt status set. The abandoned work stops
at its next check: once per token, statement and reader, action, array element
and input line.

## Building and testing

The build needs Java 27 as `java` on `PATH` or in `JAVA_HOME`, and stable Rust
with `cargo` on `PATH`, since the conformance test runs the Rust runner. It
fails rather than skips without `cargo`.

```sh
./gradlew build          # compile, spotlessCheck, all tests, conformance, and javadoc
./gradlew spotlessApply  # rewrite the Java sources
./gradlew conformance    # every draft case, through the installed driver
./gradlew :iris:javadoc  # the API reference, in iris/build/docs/javadoc
./gradlew :iris-consumer:test  # the formats through the public API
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

`./gradlew conformance` runs every case in `conformance/cases/1.0` with the
installed driver's classes through the Rust runner and checks the development
accounting of [`conformance/gaps/java.json`](../conformance/gaps/README.md).
The 246 cases of the opening job shop, DIMACS CNF and PSPLIB, QAPLIB and time
windows, Nonogram and DIMACS colouring, TSPLIB and CVRPLIB, WCNF and ordered
choices, and whole files and instances in
[`docs/1.0-reader-cases.md`](../docs/1.0-reader-cases.md), with the two in
`read/`, must pass, and so must every other case without an entry. A case with
an entry must fail as the entry says.
It prints the counts in the form `Development accounting N executed, P
passed, U unfinished. This is not a conformance pass.` It also reads 200,000
floats in Java and Rust and compares the digits that each prints;
`-PirisFloatValues=N` sets another number. `./gradlew test`
leaves it out and `./gradlew build` runs it once. Add `--rerun` to repeat it
when nothing changed.

By hand from the root, after `./gradlew :iris-driver:installDist` in `java/`:

```sh
(cd rust && cargo run --locked -p gecode-iris-conformance -- run --version 1.0 --driver "\"$PWD/../java/iris-driver/build/install/iris-driver/bin/iris-driver\"" ../conformance/cases/1.0)
```

This form needs a Unix shell script; see [Windows](#windows). The driver has no
persistent mode, so a JVM starts for each request. The start script's
`-XX:TieredStopAtLevel=1`, `-XX:+UseSerialGC` and `-XX:-UsePerfData` bring a
start to about 0.13 seconds. The start script reads `JAVA_OPTS` and
`IRIS_DRIVER_OPTS`.

## Continuous integration

[`java.yml`](../.github/workflows/java.yml) runs `./gradlew build` on Ubuntu,
macOS and Windows with Temurin 27 and stable Rust. Its historical job checks
out the saved revision on Ubuntu, runs that revision's `./gradlew build` and
checks `conformance/results/java.json` against its 0.1 cases, and its builder
round-trip job runs the saved Java and Kotlin round trips. It runs on branch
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
saved 0.1 Java driver with the saved Rust driver for five minutes on Ubuntu,
through the [Java 0.1 action](../.github/actions/java-0.1/action.yml), and
reports a difference, with its reduced case, in an issue.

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
  value read is wrong. Either way such a case fails instead of passing. The
  driver refuses parameters until task v1-043, so the suite does not reach this
  yet. A new case should spell such a value with JSON escapes, which work
  everywhere. `theLauncherOpensUtf8PathsInTheCLocale` runs only on Linux and
  macOS.

## Pinned tools

Gradle 9.8.2 (wrapper), Spotless 8.11.0 with google-java-format 2.0.0, Error
Prone 2.52.0, NullAway 0.14.3, JSpecify 1.0.1, JUnit 5.14.4, Kotlin 2.4.21, ktfmt
0.64, detekt 2.0.0-alpha.6, Dokka 2.2.0 and JMH 1.37.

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
