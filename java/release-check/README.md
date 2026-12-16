# Java and Kotlin release rehearsal

This checks the JVM release of `PLAN.md` §8.3 and milestone M7.

This standalone consumer checks the packaged `dev.gecode:iris`,
`dev.gecode:iris-kotlin` and `dev.gecode:iris-processor` artifacts. It has no
project dependencies or included builds. Gradle resolves `dev.gecode` only
from the supplied staging repository, including the processor's transitive
dependencies. The processor generates typed handles and a record during javac;
the Java consumer runs them without the processor on its runtime class path.
The Kotlin consumer reads through the builder and extensions.

## Local recipe

Use Java 27 and the repository's pinned Rust toolchain with Cargo on `PATH`.
Start at the repository root. This writes unsigned artifacts and Gradle state
under a new temporary directory, leaving Maven settings, `~/.m2` and existing
Gradle caches alone. The empty Gradle home needs access to Maven Central and
the Gradle plugin portal to download the pinned build tools and dependencies.

```sh
rehearsal=$(mktemp -d)
export GRADLE_USER_HOME="$rehearsal/gradle"
unset ORG_GRADLE_PROJECT_signingInMemoryKey
unset ORG_GRADLE_PROJECT_signingInMemoryKeyPassword
unset ORG_GRADLE_PROJECT_mavenCentralUsername
unset ORG_GRADLE_PROJECT_mavenCentralPassword

scripts/check-repo.sh
python3 -I scripts/versions.py check
python3 -I scripts/versions.py release-check java-v0.1.0
actionlint .github/workflows/java.yml .github/workflows/java-release.yml

cd java
./gradlew --no-daemon build
./gradlew --no-daemon conformance --rerun
./gradlew --no-daemon -Dmaven.repo.local="$rehearsal/maven" publishToMavenLocal

for artifact in iris iris-kotlin iris-processor; do
    base="$rehearsal/maven/dev/gecode/$artifact/0.1.0/$artifact-0.1.0"
    for suffix in .jar -sources.jar -javadoc.jar .pom .module; do
        test -s "$base$suffix" || exit 1
    done
    jar tf "$base.jar"
    jar tf "$base-sources.jar"
    jar tf "$base-javadoc.jar"
done
test -z "$(find "$rehearsal/maven" -name '*.asc' -print)" || exit 1

./gradlew --no-daemon -p release-check \
    -PirisRepository="$rehearsal/maven" -PirisVersion=0.1.0 clean check

cd ../rust
cargo test --locked -p gecode-iris --test builder_round_trip_java -- --ignored --nocapture
cargo test --locked -p gecode-iris --test builder_round_trip_kotlin -- --ignored --nocapture
```

The build includes Javadoc, Dokka, formatting, static checks, all unit and
consumer tests, views, format builders, and all 0.1 conformance cases and
formats. The explicit conformance run forces fresh results. Both consumer
tasks must print a success line. Inspect the staged POMs and module metadata:
all three coordinates must be `0.1.0`, with the MIT license and project, SCM
and developer information; Kotlin depends on Iris and the Kotlin standard
library, and the processor depends on Iris. The jars must contain the module
descriptors for Java and Kotlin and the processor's service registration;
sources and documentation jars must contain the corresponding API files.
Keep the temporary artifacts and output for review. A failed build is not a
successful rehearsal.

## External setup before publication

This recipe neither checks nor changes the Central Portal, DNS, GitHub
environments or secrets. Before an attended publication, the maintainer must
confirm the `dev.gecode` namespace verification, Portal token, signing key and
the required reviewer on the `maven-central` environment described in
[RELEASING.md](../../RELEASING.md#java-and-kotlin). The local run does not
establish that these are configured, or replace the release workflow's Linux,
macOS and Windows checks.

The `0.1.0` section of [the changelog](../CHANGELOG.md) is prepared but
unpublished. Set its release date, update the site's release metadata and
feature markers, and recheck the intended source commit only when preparing
the attended release. This rehearsal creates no tag, signature, upload or
release. Do not run any Maven Central publication task as a dry run.
