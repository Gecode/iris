# Java and Kotlin release check

This checks the published contract of `dev.gecode:iris`,
`dev.gecode:iris-processor` and `dev.gecode:iris-kotlin` as a program sees it:
the documented reading, data and error API, the views that `iris gen` writes for
Java and Kotlin and the classes that `@IrisSpec` generates. It is the Java
counterpart of [`python/release-check`](../../python/release-check/README.md),
[`typescript/release-check`](../../typescript/release-check/README.md) and
[`cpp/tests/release-client`](../../cpp/tests/release-client/README.md).

It is a Gradle build of its own, with no project of `java/` in it. It finds
`dev.gecode` only in the Maven repository that `irisRepository` names, so it
compiles and runs against the jars, POMs and module metadata that a release
would upload.

`java-client/` is written by hand, as a named module. `Contract.java` lists

- the packages that the module exports and every public type of
  `dev.gecode.iris`, which must be exactly those of the jar;
- each handle of the generated classes, with its name, path, type and
  presence, and no others; and
- each component of the generated records, with its type and nesting.

The other sources read fixed inputs through the views, the processor's handles
and records and untyped access alike, and compare the results. They cover the
opening job shop bounded by a `Gecode` library with an empty job, projections,
retained results and copies, bulk narrowing, a suite selected by key and by
index, every instance and the catalog, matrices, WCNF big integers and the
fields that one arm lacks, errors with their spans and paths, a maximum of
work, reads on several threads, and a `switch` over the error codes, which can
grow. The client compiles with `-Xlint:all -Werror`, Error Prone and NullAway
in JSpecify mode, so presence that differs from what the client wrote fails to
compile. It runs once on the module path and once from the class path.

`kotlin-client/` is written by hand too, as a named module that requires
`dev.gecode.iris.kotlin`. `Contract.kt` lists

- each extension of `iris-kotlin`, with the receiver, parameters and result
  that a program relies on and the class that a compiled one names, and no
  others; and
- each handle of the views that `iris gen --lang kotlin` writes, with its name,
  path, type and nullability at every level, and no others.

The types stand in the source, and the classes of handles are final and
invariant, so another type or nullability does not compile. The other files
read the inputs of the Java client through the Kotlin views, the Java ones,
delegated properties, the extensions and the Java API. For each handle of a
view, `sameByName` compares what it reads with a walk along its path by name.
They cover the same ground as the Java client: libraries, an empty job in
projections, retained results and copies, narrowing with the first path that
does not fit, keys against indices, the catalog, matrices, WCNF, errors with
their spans, a maximum of work and threads. The client compiles with warnings
as errors and runs on the module path and from the class path. No class of
`@IrisSpec` takes part, so the Kotlin views are checked without the processor.

`Builder.kt` builds the opening job shop with `dev.gecode.iris.kotlin.build`,
compares its data with those of the text and checks that a failed check names
that file. The builder has no stability tier, so that part records a use and
promises nothing.

`specs/` holds the check's own copies of the reader specs, their inputs and the
library declaration, so a change to `formats/` cannot silently change the
contract.

This check is separate from the tests of the generators (`iris-gen` and
`iris-processor`), from `iris-views` and from the round trips. Those compare
the generators with themselves; this one compares them with what programs
wrote. Until publication, update the clients with each intentional change of
the API or the generated interfaces. After publication a failure here is a
breaking change.

## Recipe

In `java/`, with Java 27 and the repository's Rust toolchain:

```sh
./gradlew -Dmaven.repo.local="$PWD/build/release-check/maven" publishToMavenLocal
./gradlew -p release-check check
```

The first command writes unsigned artifacts below `build/` and leaves
`~/.m2` alone. The second one prints the views of `specs/` with `iris`, built
by Cargo or named by `IRIS_EXECUTABLE`, checks the format of the sources,
compiles both clients and runs them. `-PirisRepository=DIR` names another
repository and `-PirisVersion=VERSION` another version than that of
`../gradle.properties`. After a change of the library, run both commands.
The `client` job of `.github/workflows/java.yml` runs them on Ubuntu.

## Release rehearsal

Before a release, run the check against artifacts that no earlier build
touched. This writes the artifacts and Gradle's state below a new temporary
directory, leaving Maven settings, `~/.m2` and existing Gradle caches alone.
The empty Gradle home needs access to Maven Central and the Gradle plugin
portal. Start at the repository root:

```sh
version=$(sed -n 's/^version=//p' java/gradle.properties)
rehearsal=$(mktemp -d)
export GRADLE_USER_HOME="$rehearsal/gradle"
unset ORG_GRADLE_PROJECT_signingInMemoryKey
unset ORG_GRADLE_PROJECT_signingInMemoryKeyPassword
unset ORG_GRADLE_PROJECT_mavenCentralUsername
unset ORG_GRADLE_PROJECT_mavenCentralPassword

scripts/check-repo.sh
python3 -I scripts/versions.py check
python3 -I scripts/versions.py release-check "java-v$version"
actionlint .github/workflows/java.yml .github/workflows/java-release.yml

cd java
./gradlew --no-daemon build
./gradlew --no-daemon conformance --rerun
./gradlew --no-daemon -Dmaven.repo.local="$rehearsal/maven" publishToMavenLocal

for artifact in iris iris-kotlin iris-processor; do
    base="$rehearsal/maven/dev/gecode/$artifact/$version/$artifact-$version"
    for suffix in .jar -sources.jar -javadoc.jar .pom .module; do
        test -s "$base$suffix" || exit 1
    done
    jar tf "$base.jar"
    jar tf "$base-sources.jar"
    jar tf "$base-javadoc.jar"
done
test -z "$(find "$rehearsal/maven" -name '*.asc' -print)" || exit 1

./gradlew --no-daemon -p release-check \
    -PirisRepository="$rehearsal/maven" -PirisVersion="$version" clean check

cd ../rust
cargo test --locked -p gecode-iris --test builder_round_trip_java -- --ignored --nocapture
cargo test --locked -p gecode-iris --test builder_round_trip_kotlin -- --ignored --nocapture
```

`versions.py release-check` refuses a 0.x version on this source, which reads
Iris 1.0, so the rehearsal passes only after the version is set for the
release. Inspect the staged POMs and module metadata: all three coordinates
must have the release's version, with the MIT license and project, SCM and
developer information; Kotlin depends on Iris and the Kotlin standard library,
and the processor depends on Iris. The jars must contain the module
descriptors of Java and Kotlin and the processor's service registration;
sources and documentation jars must contain the corresponding API files. Keep
the temporary artifacts and output for review. A failed build is not a
successful rehearsal.

Java and Kotlin 0.1.0, which can only be released from the saved revision that
[RELEASING.md](../../RELEASING.md#java-and-kotlin) names, have the rehearsal of
that revision.

## External setup before publication

This recipe neither checks nor changes the Central Portal, DNS, GitHub
environments or secrets. Before an attended publication, the maintainer must
confirm the `dev.gecode` namespace verification, Portal token, signing key and
the required reviewer on the `maven-central` environment described in
[RELEASING.md](../../RELEASING.md#java-and-kotlin). The local run does not
establish that these are configured, or replace the release workflow's Linux,
macOS and Windows checks.

Set the changelog's release date, update the site's release metadata and
feature markers, and recheck the intended source commit only when preparing
the attended release. This rehearsal creates no tag, signature, upload or
release. Do not run any Maven Central publication task as a dry run.
