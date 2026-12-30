# Releasing Iris

Every publication needs explicit user authorization, including branch and tag
pushes, registry uploads, GitHub releases, and site deployments. Preparing or
checking a release does not grant that authorization. Confirm the repository,
component, version, and source commit before publishing; push only the intended
tag, never all local tags.

## Versions and preparation

Package versions are independent of language versions and of other components.
[PLAN.md §9](PLAN.md#9-engineering-practices) defines versioning and component
tags; [§11](PLAN.md#11-milestones) defines the release milestones.

| Component | Tag | Current release support |
|---|---|---|
| Rust crates and CLI binaries | `rust-vVERSION` | Released: 0.1.0 on crates.io and GitHub; the crates.io workflow needs the trusted publishing setup below |
| Python | `python-vVERSION` | Released: 0.1.0 on PyPI |
| TypeScript | `typescript-vVERSION` | Released: 0.1.0 on npm; trusted publishing is set up after the first release, below |
| Java and Kotlin | `java-vVERSION` | Not released. 0.1.0 can only be tagged at the saved revision `e32d9f308c9593116505843ef1f3cb432250cd56`; the live `java/` reads part of Iris 1.0 and is not releasable before v1-082. The release workflow needs the Maven Central setup below |
| C++ | `cpp-vVERSION` | Released: 0.1.0 as a source archive on GitHub; vcpkg and Conan planned |
| Conformance suite | `conformance-vVERSION` | Frozen 0.1 archive and checksum; local rehearsal below |
| JetBrains plugin | `jetbrains-vVERSION` | Plugin built and verified; Marketplace publication planned for M7 |
| VS Code extension | `vscode-vVERSION` | Built and tested as a local `.vsix`; Marketplace and Open VSX publication planned |
| Documentation site | No version tag; deploys from `main` | Deploys to iris.gecode.dev from a push to `main` that touches a path the [site workflow](.github/workflows/site.yml) watches, once its build and checks pass, and only when the `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` secrets are set |

The Rust crates and the Python and TypeScript packages share one version,
because the packages build in the Rust crates from the same commit. Release the
three together: when a change touches Rust code the packages build in, tag
`rust-vVERSION` before or at the same commit as `python-vVERSION` and
`typescript-vVERSION`. The Python and TypeScript workflows refuse a tag when
the Rust sources they build in changed since `rust-vVERSION`. Java and C++
version independently.

Packages are 0.x while they read Iris 0.1 and 1.x once they read Iris 1.0
([PLAN.md §9](PLAN.md#9-engineering-practices)). Every component on `main`
reads Iris 1.0, so `main` cannot make a 0.x release, and it makes no 1.x
release before the rehearsal of every 1.0 component in v1-082. The one 0.x
release left is Java and Kotlin 0.1.0
([ADR 0019](docs/adr/0019-reading-0-1-after-1-0.md)), and it can only be
tagged at the saved revision `e32d9f308c9593116505843ef1f3cb432250cd56`, whose
`java/` reads Iris 0.1. No 0.x maintenance branch is kept. `release-check` enforces this: it refuses a 0.x tag on a source
that reads Iris 1.0 and a 1.x tag on one that does not, reading the language
version from the tagged component's source (Rust's `LanguageVersion::SUPPORTED`,
which Python and TypeScript build in, C++'s `Spec::language_version()` and
Java's `Spec.languageVersion()`). Every release workflow runs it before it
publishes anything; for a `rust-v` tag, the crates.io workflow runs
it and so does the [notices check](.github/workflows/rust-release-notices.yml)
that the binary release waits for.

Set versions with [scripts/versions.py](scripts/versions.py), which rewrites
every manifest, internal requirement, and lockfile entry, then checks them:

```sh
python3 -I scripts/versions.py set reader 1.0.0   # rust, python and typescript
python3 -I scripts/versions.py set java 1.0.0     # or cpp, or one reader component
python3 -I scripts/versions.py check              # also run by the repository workflow
python3 -I scripts/versions.py release-check python-v1.0.0
```

For the affected component, update its changelog and current installation and
API links together with its versions. Keep historical measurements at their recorded versions. Maintain an
`Unreleased` section in each releasable component's changelog; Rust's is
[rust/CHANGELOG.md](rust/CHANGELOG.md). Move its entries into a versioned section
when preparing that release. Changelog generation from conventional commit
scopes is planned in §9; it is not wired up now.

The site deploys from `main`, so its guides mark each feature that no release
has yet with a marker that names the first release to have it
([site/README.md](site/README.md#unreleased-features)). In the release commit,
remove the markers of the features the release ships. In
[site/src/data/releases.json](site/src/data/releases.json), set the
component's `released` to the new version and its `next` to the version after
it, or to `null` while that version is not decided. For a `rust-v` or
`python-v` tag, also record the release's command line from `site/` with
`node scripts/record-cli-release.mjs TAG HEAD`. Once the tag exists,
`npm run check:releases` fails until both are done.

Use the existing component checks and successful CI as release evidence.
Build and publication commands belong in the component guides below.

## Third-party notices

The CLI archives, the wheels and the npm package compile in third-party Rust
crates, so each carries the project's `LICENSE` and a `THIRD-PARTY-NOTICES.txt`
with the licence texts of those crates. The files are checked in:
[rust/THIRD-PARTY-NOTICES.txt](rust/THIRD-PARTY-NOTICES.txt) for the CLI
archives, [python/THIRD-PARTY-NOTICES.txt](python/THIRD-PARTY-NOTICES.txt) for
the wheels and the source distribution, and
[typescript/THIRD-PARTY-NOTICES.txt](typescript/THIRD-PARTY-NOTICES.txt) for
the WebAssembly module in the npm package. Each covers the normal dependencies
of `gecode-iris-cli`, the Python crate, or `iris-js`, for the targets that
component releases. Regenerate them after any change to the dependencies or a
Cargo lockfile, with cargo-about from the repository root:

```sh
cargo install cargo-about --locked --version 0.9.3 --features cli
python3 -I scripts/third-party-notices.py write
python3 -I scripts/third-party-notices.py check
```

[scripts/about.toml](scripts/about.toml) lists the licences the crates may
use; a crate under any other licence makes `write` fail until the licence has
been checked and added. Where cargo-about does not recognize a crate's licence
file and would print the generic text without the crate's copyright line,
`about.toml` clarifies which file to use; `write` and `check` fail on a text
that still has a template hole such as `<year>`. The repository workflow runs
`check`, which fails when a file is out of date.

`check-artifact COMPONENT FILE...` checks that each built archive, wheel,
source distribution or tarball holds both files, byte for byte identical to
the checked-in ones. [.gitattributes](.gitattributes) checks out `LICENSE` and
the notices files with LF line endings everywhere, so the Windows wheel and
CLI archive pack the same bytes as the other platforms. The Rust release workflow runs it on every archive before it creates the
release, through
[rust-release-notices.yml](.github/workflows/rust-release-notices.yml), and
the Python and TypeScript workflows run it on every file their release
workflows publish:

```sh
python3 -I scripts/third-party-notices.py check-artifact rust target/distrib/rust-aarch64-apple-darwin.tar.gz
python3 -I scripts/third-party-notices.py check-artifact python python/target/wheels/*.whl
python3 -I scripts/third-party-notices.py check-artifact typescript gecode-iris-*.tgz
```

## Dependencies and the Rust toolchain

### Advisories and licences

The [dependencies workflow](.github/workflows/dependencies.yml) runs
cargo-deny 0.20.2 with [deny.toml](deny.toml) over each Cargo workspace and its
own lock file, `rust/` and `python/`, on every push and pull request that
changes a lock file, a manifest, `deny.toml` or the toolchain pin, and weekly,
since an advisory can appear without a change here. It fails on a
known advisory or a yanked crate, a licence outside the allowed set, or a
crate from anywhere but crates.io; duplicate versions and wildcard
requirements are only warnings. The allowed licences are the set that
[scripts/about.toml](scripts/about.toml) accepts for the notices, and
`scripts/check-repo.sh` checks that the two lists agree. Build dependencies,
which the notices leave out, may have a licence outside the set only through a
`[licenses] exceptions` entry that names the crate. Run the checks locally
from the repository root:

```sh
cargo install cargo-deny --locked --version 0.20.2
cargo deny --locked --manifest-path rust/Cargo.toml check
cargo deny --locked --manifest-path python/Cargo.toml check
```

When an advisory hits, update or replace the crate. If neither is possible yet,
and the advisory does not affect Iris, add its ID to `[advisories] ignore` with
a reason and a comment naming the date by which to look at it again. The fuzz
crate in `rust/fuzz` runs on nightly, ships in no artifact, and is not checked.

`npm audit` is clean in `typescript/`, `editors/vscode/`, `editors/textmate/`
and `tree-sitter-iris/`. In `site/` it reports the advisories of css-select,
css-what and domutils, which Astro reaches only through svgo 4.1.0, and no
svgo release has moved past them. They do not affect Iris: Astro runs svgo only
with its experimental SVG optimizer, which `site/astro.config.mjs` does not
enable, the site has no SVG files but its own, and neither package is in what
the build deploys. Look at this again when Astro takes a later svgo. The
`overrides` of `glob` and `minimatch` in `site/package.json` and
`editors/vscode/package.json` hold those packages at releases without
advisories; remove each when the packages that need it have moved.

### Update proposals

[Dependabot](.github/dependabot.yml) proposes updates weekly for the pinned
workflow actions, the three Cargo workspaces (`rust/`, `rust/fuzz`, `python/`),
the npm packages of `typescript/`, `site/` and `editors/textmate/`, the
Python pins in `python/pyproject.toml`, and the Gradle builds of `java/` and
`editors/jetbrains/`. Each directory's updates arrive grouped in one pull
request, two weeks after their release; security updates come at once. The
release workflow generated by cargo-dist is excluded: update its action pins
in `dist-workspace.toml` and regenerate it as in
[Release binaries](rust/README.md#release-binaries).

A Cargo pull request changes a `Cargo.lock`, so the repository workflow's
notices check fails until the notices are regenerated. Check out the pull
request's branch, run `python3 -I scripts/third-party-notices.py write` as in
[Third-party notices](#third-party-notices), review the licence changes, and
push the result to the branch before merging. Nothing commits to these
branches automatically.

### Rust toolchain

[rust-toolchain.toml](rust-toolchain.toml) at the repository root pins the
stable Rust release, with rustfmt, Clippy and the `wasm32-unknown-unknown`
target, for every cargo command in the repository. rustup reads it from the
current directory or a parent, so it covers `rust/`, `python/`, the builds that
the C++, Java, TypeScript and site tooling start, the wheels that
maturin-action builds, and the release binaries that cargo-dist builds. CI jobs
install it through the local
[rust-toolchain action](.github/actions/rust-toolchain/action.yml), which also
makes it the default toolchain. Two kinds of job name their own toolchain,
which overrides the file: the minimum supported Rust version job runs
`cargo +VERSION` with the `rust-version` of `rust/Cargo.toml`, and the fuzz
jobs run `cargo +nightly`.

Move the pin by hand, to the newest stable release that is at least two weeks
old (the [release history](https://releases.rs) lists the dates):

1. Set `channel` in `rust-toolchain.toml` to the full version, such as `1.99.1`.
2. From `rust/`, run the workspace's formatting, Clippy and test commands from
   [AGENTS.md](AGENTS.md); new lints and changed compiler messages show up
   here. Bless the compile-fail snapshots with `TRYBUILD=overwrite` when only
   the compiler's wording changed.
3. Run `cargo fmt --manifest-path python/Cargo.toml --all -- --check` and
   `cargo clippy --manifest-path python/Cargo.toml --all-targets --locked -- -D warnings`
   from the root.
4. Run the semver checks of [Public API changes](#public-api-changes), which
   read the new compiler's rustdoc JSON.
5. Commit the change on its own, so CI checks every component with the new
   compiler.

## Rust

Follow [rust/README.md](rust/README.md) for development checks, API stability,
MSRV, and publication preparation. The dependency order is `gecode-iris-syntax`, `gecode-iris-sema`,
`gecode-iris-core`, `gecode-iris-gen`, `gecode-iris-macros`, `gecode-iris-build`,
`gecode-iris`, `gecode-iris-conformance`, `gecode-iris-lsp`, then `gecode-iris-cli`.
The independent `gecode-iris-conformance` runner can go anywhere before `gecode-iris-cli`.
The M5 browser crate `iris-wasm` stays unpublished and does not enter CLI
archives. If enabled for publication later, it follows `gecode-iris-syntax`,
`gecode-iris-sema` and `gecode-iris-core`. The `iris-driver` conformance driver and
the nightly fuzz crate stay unpublished.

Check a release from `rust/` on a clean checkout of the source commit. This
packages every publishable crate and builds each from its archive, and uploads
nothing:

```sh
cargo publish --dry-run --workspace --locked
```

An authorized publication runs the same command without `--dry-run`, after
`cargo login` with a crates.io token. Cargo publishes in dependency order and
waits for each crate to reach the index. crates.io limits how fast new crate names
can be created, so the first publication can stop partway with a 429 response.
Wait for the time it names, then publish the remaining crates with
`cargo publish --locked -p NAME ...`, as in
[Recover after partial publication](#recover-after-partial-publication).

From 0.1.1 on, the authorized `rust-vVERSION` tag also starts the
[crates.io workflow](.github/workflows/rust-publish.yml). It runs the release
check, packages and builds every publishable crate with the dry run above, and
after approval in the `crates-io` environment publishes them through trusted
publishing, with no stored token. Set this up once: on crates.io, add a trusted
publisher to each of the ten crates with owner `Gecode`, repository `iris`,
workflow `rust-publish.yml` and environment `crates-io`; on GitHub, create the
`crates-io` environment with a required reviewer. A new crate still needs its
first version published by hand.

The operational binary path is [Release binaries](rust/README.md#release-binaries):
use its local cargo-dist checks before an authorized `rust-vVERSION` tag push.
That push triggers the [release workflow](.github/workflows/rust-v-release.yml),
which builds and publishes `iris` archives, checksums, and installers to a
GitHub release. [dist-workspace.toml](dist-workspace.toml) owns the target and
installer selection. There is no Homebrew tap, so releases ship no formula.

### Public API changes

The [semver workflow](.github/workflows/semver.yml) runs cargo-semver-checks
0.51.0 on every branch push and pull request that touches a published crate in
`rust/`, the toolchain pin, the workflow or its script; for a release tag,
`rust-publish.yml` calls it. It compares the public API of each crate that cargo publishes
from `rust/` with the newest release of that crate on crates.io that is not
newer than the version in `rust/Cargo.toml`. That version also sets what the
check allows: the released version or a patch bump such as 0.1.1 allows only
compatible changes, and a minor bump such as 0.2.0 allows any change, since
before 1.0 a minor release may break the API ([rust/README.md](rust/README.md#api-stability)).
It checks each crate twice, with every feature and with only the default ones,
so an item that moves behind a feature is reported too. The tool cannot
compare a procedural macro crate, so `gecode-iris-macros` is not checked
directly: users reach its `iris` and `pattern` macros only through the
declarative `iris!` of gecode-iris and `pattern!` of gecode-iris-build, which
are checked with those crates, and its own items sit in their hidden
`__private` modules.

The tool does not follow a `pub use` of another crate either, and most of
gecode-iris's API is re-exported from gecode-iris-core and gecode-iris-build.
The workflow therefore also runs
[scripts/rust-reexports.py](scripts/rust-reexports.py), with the same releases,
versions and features. It reports each public path that a published crate
re-exported from another and that no longer names an item of the same kind;
the item itself is compared by cargo-semver-checks in the crate that defines
it. The crates that are not published (`iris-driver`, `iris-wasm`, `iris-js`, the Python crate and
the fuzz crate) are not checked.

On a push or pull request the workflow reports an incompatible change and does
not fail: it lists the change in the job summary and adds a warning to the run.
`main` collects breaking changes for the next release, and the version that
allows them is set only when that release is prepared. The workflow fails only
when a comparison cannot finish, for example for a new crate with no release on
crates.io yet; add `--exclude NAME` to the workflow's runs of both tools until
its first version is published by hand.

The workflow also runs
[scripts/rust-public-types.py](scripts/rust-public-types.py), which fails on
every branch when a public signature of gecode-iris names a type of `rowan` or
of an implementation crate that gecode-iris does not re-export.

The [crates.io workflow](.github/workflows/rust-publish.yml) runs the same
check as a gate before it publishes, and fails when the tagged version is too
low for the changes. The [binary release](.github/workflows/rust-v-release.yml)
starts from the same tag without that gate (it runs only the release check), so
run the check on the release commit before tagging, from `rust/`:

```sh
cargo install cargo-semver-checks --locked --version 0.51.0
cargo semver-checks --workspace --all-features
cargo semver-checks --workspace --default-features
python3 -I ../scripts/rust-reexports.py --features all
python3 -I ../scripts/rust-reexports.py --features default
```

Both tools exit with status 100 when they find an incompatible change that the
version does not allow. cargo-semver-checks exits with 101, and the script with
another status, when it cannot finish.

To make an intended break:

1. Make the change and describe it, with its migration, under `Breaking
   changes` in the `Unreleased` section of [rust/CHANGELOG.md](rust/CHANGELOG.md).
2. Check that the warning of the semver workflow names nothing that the entry
   leaves out. Leave the version alone.
3. When preparing the release, give it the next minor version (0.2.0 after
   0.1.x) whenever `Unreleased` has a breaking change, with
   `python3 -I scripts/versions.py set reader VERSION`, and set the Rust
   `next` in [site/src/data/releases.json](site/src/data/releases.json) to
   match. The check then passes on the release commit and in the crates.io
   workflow.

The changelog, not the check, decides the version. cargo-semver-checks reports
only the breaks its lints describe: it cannot see a change to a procedural
macro's expansion, and it misses many changed types. On `main` after 0.1.0 it
reports nothing, although `Unreleased` lists two breaking changes, the
expansion of `iris!` and gecode-iris-syntax's own `SyntaxNode`, `SyntaxToken`
and `SyntaxElement` types. A patch release therefore needs an `Unreleased`
section without breaking changes as well as a passing check.

Each cargo-semver-checks release reads the rustdoc JSON of a range of Rust
releases. When the [Rust toolchain](#rust-toolchain) pin moves, run the check
above; if it reports an unsupported rustdoc format, move
`CARGO_SEMVER_CHECKS_VERSION` in the semver workflow and the version in this
section to a cargo-semver-checks release that reads it.

## Python

An authorized `python-vVERSION` tag starts the
[release workflow](.github/workflows/python-release.yml). It checks that the tag
names the version in `python/Cargo.toml`, runs the whole
[Python workflow](.github/workflows/python.yml) (lint, every wheel, the source
distribution, conformance, and the
[release check](python/release-check/README.md) of the public API against
freshly generated views) and uploads those exact files to PyPI, through trusted
publishing with no stored token. The PyPI trusted publisher and the `pypi`
environment with its required reviewer are set up.

## TypeScript

An authorized `typescript-vVERSION` tag starts the
[release workflow](.github/workflows/typescript-release.yml). It checks that the
tag names the version in `typescript/package.json`, runs the whole
[TypeScript workflow](.github/workflows/typescript.yml) and publishes the tarball
that workflow packed, with provenance. That workflow's `client` job runs the
[release check](typescript/release-check/README.md), a hand-written client of
the packed package and of fresh views. After publication, a change that fails
it is a breaking change.

npm trusted publishing is configured on a package that already exists. The
first release, 0.1.0, was published by hand from the tarball its release run
built: that run's publish step named the tarball without `./`, so npm read the
path as a GitHub repository. Before the next release, add a trusted publisher to
`gecode-iris` on npmjs.com with owner `Gecode`, repository `iris`, workflow
`typescript-release.yml` and environment `npm`, then delete the `NPM_TOKEN`
secret of the `npm` environment. npm 11.5.1 and later use trusted publishing
whenever it is configured, and the workflow checks the npm version.

## C++

An authorized `cpp-vVERSION` tag starts the
[release workflow](.github/workflows/cpp-release.yml). It checks that the tag
names the version in `project(iris VERSION ...)` of `cpp/CMakeLists.txt` and
that [cpp/CHANGELOG.md](cpp/CHANGELOG.md) has a section for that version, runs
the whole [C++ workflow](.github/workflows/cpp.yml), and builds the source
archive `iris-cpp-VERSION.tar.gz` and its checksum
`iris-cpp-VERSION.tar.gz.sha256` with `scripts/cpp-dist.sh`. It then builds the
archive as a project of its own, installs it, checks that the install holds the
license and `iris.pc`, and builds a consumer against the installed package,
through pkg-config, and through FetchContent of the archive by URL and hash, and
the ports of Gecode's examples against the installed package. Last,
it creates the GitHub release for the tag with both files, and with the
changelog section as its notes. [cpp/README.md](cpp/README.md#install-and-use)
says what the archive holds and how projects use it. The release check of the
API is ctest's `release-client`, a hand-written client built against the
installed package and fresh views (see
[cpp/README.md](cpp/README.md#public-api-and-stability)); after publication, a
change that breaks it is a breaking change.

To prepare a release, set the version in `cpp/CMakeLists.txt`, move the
changelog's `Unreleased` entries into a `## VERSION - DATE` section, and check
the archive on the source commit:

```sh
scripts/cpp-dist.sh VERSION /tmp/iris-dist
scripts/check-cpp-dist.sh /tmp/iris-dist/iris-cpp-VERSION.tar.gz
```

An authorized release then pushes the tag alone:

```sh
git tag -a cpp-vVERSION -m "Iris C++ VERSION" COMMIT
git push origin cpp-vVERSION
```

Set this up once before the first tag: create the `github-release` environment
on GitHub with a required reviewer, so that a tag alone cannot publish. The
release job uses the workflow's own token with `contents: write`, so it needs no
secret. A vcpkg port and a Conan recipe come later.

## Conformance suite

Suite versions follow [ADR 0020 §5](docs/adr/0020-conformance-cases-and-error-codes-across-versions.md#5-the-suite-has-its-own-version-and-archive).
They are independent of package versions: `MAJOR.MINOR` names the language
and PATCH counts suite releases. The archive builder currently supports the
frozen 0.1 suite only. Choose a commit whose `conformance/cases/0.1/suite.toml`
and `formats/suite.toml` both name the requested version. The format library
now reads 1.0, so use the saved revision
`e32d9f308c9593116505843ef1f3cb432250cd56` rather than the live tree.

Rehearse the [archive build and verification](scripts/README.md#build-the-conformance-suite-archive)
locally before publication. In a checkout of that revision, build the runner
and Rust driver, then:

```sh
suite_dist=$(mktemp -d)
python3 -I scripts/conformance-dist.py 0.1.0 "$suite_dist" HEAD
python3 -I scripts/check-conformance-dist.py "$suite_dist/iris-conformance-0.1.0.tar.gz" \
  "\"$PWD/rust/target/debug/iris-driver\""
python3 -I scripts/test-conformance-dist.py
actionlint .github/workflows/conformance-release.yml .github/workflows/conformance.yml
```

Repeat the checker with the pinned Gecode adapter and
`--driver-id gecode-6.5.0-599f977b7855`; on Linux add the existing platform
skips documented by the adapter. The checker requires the SHA-256 sidecar,
extracts outside the checkout, checks every fixture byte against Git, and
compares every mapped case and classification with both original roots.
Keep both artifacts for the adapter after the live language switch.

Only after explicit publication authorization, tag the verified source commit
`conformance-v0.1.0` and push that one tag. The
[release workflow](.github/workflows/conformance-release.yml) checks the tag
version against both source manifests through the builder, builds the runner
and driver, and verifies the archive. Its `github-release` environment must
require maintainer approval. The protected release job attaches only
`iris-conformance-VERSION.tar.gz` and its `.sha256` to the GitHub release.
The dry run above creates no tag, upload, release or deployment.

## Java and Kotlin

Java and Kotlin are not released yet. The live `java/` reads Iris 1.0, but its
Kotlin builder and views still have the 0.1 API, and it is not releasable
before v1-082.
Java and Kotlin 0.1.0 can only be tagged at the saved revision
`e32d9f308c9593116505843ef1f3cb432250cd56`, whose `java/` reads Iris 0.1 and
whose workflow and release rehearsal are the ones this section describes.

An authorized `java-vVERSION` tag starts the
[release workflow](.github/workflows/java-release.yml). It checks that the tag
names the version in `java/gradle.properties` and, on `main`, that the tag's
major version matches the language the source reads, runs the whole
[Java workflow](.github/workflows/java.yml) on Linux, macOS and Windows, and then
publishes `dev.gecode:iris`, `dev.gecode:iris-kotlin` and
`dev.gecode:iris-processor` to Maven Central through the Central Portal. The
publish job builds each jar with its sources and javadoc jars, signs them, and
runs `./gradlew publishAndReleaseToMavenCentral`, which uploads one deployment and
waits until the Portal has validated it. The Portal then releases it, which can
take a while to reach Maven Central. No other Gradle module is published.

Check a release locally from `java/`: `./gradlew publishToMavenLocal` writes
each artifact's jar, sources jar, javadoc jar, POM and Gradle module file to the
local Maven repository and uploads nothing. The files are unsigned unless a key
is set as below. `./gradlew publishToMavenCentral` does upload, a deployment that
waits for a manual release in the Portal, so it needs the same authorization as a
tag.

The [release check](java/release-check/README.md), which the `client` job of
the Java workflow runs, compiles and runs hand-written Java and Kotlin clients
against the artifacts of a local Maven repository, with views and `@IrisSpec`
classes generated for fixed reader specs, without installing Iris in the user's
Maven repository or resolving it from project sources. Its README has the
recipe of an unsigned rehearsal, and lists the external setup that the
maintainer must confirm separately.

Set this up once before the first tag:

1. Create an account on the [Central Portal](https://central.sonatype.com) and
   register the namespace `dev.gecode`. The Portal shows a verification key;
   add it as a DNS TXT record on `gecode.dev` and verify the namespace.
2. Generate a Portal user token and store its username and password as the
   `MAVEN_CENTRAL_USERNAME` and `MAVEN_CENTRAL_PASSWORD` secrets of the GitHub
   `maven-central` environment, which exists with a required reviewer so that a
   tag alone cannot publish.
3. Done: the signing key `Gecode Iris <iris@gecode.dev>`, fingerprint
   `3414 4DF8 320C 6D83 F23A  B876 5A56 2D4D C94A 6A31` (RSA 4096, no expiry),
   is on `keys.openpgp.org` and `keyserver.ubuntu.com`, where Maven Central
   looks for it. Its ASCII-armored secret key is the environment's `SIGNING_KEY`
   secret and its passphrase is `SIGNING_KEY_PASSWORD`; the maintainer keeps
   copies and the revocation certificate. To replace it, create a new key,
   upload its public key, and replace both secrets.

The workflow passes these to Gradle as the `mavenCentralUsername`,
`mavenCentralPassword`, `signingInMemoryKey` and `signingInMemoryKeyPassword`
properties. Without a key, an upload to Maven Central fails before it starts.
A version released to Maven Central can never be replaced, so a fix after that
needs a new version and tag, as in
[Recover after partial publication](#recover-after-partial-publication).

## Documentation and future packages

Follow [site/PUBLISHING.md](site/PUBLISHING.md) for production setup, deployment
to `iris.gecode.dev`, verification, and rollback. Matching pushes to `main`
deploy automatically once the secrets are configured, so authorization for
such a push must cover the deployment. A configured workflow or a local dry
run does not establish that production is live.

The [JetBrains](editors/jetbrains/README.md) guide describes a component that
has not been released. Before its first release, add a component changelog and
registry procedure. Its version need not match Rust's.

## Recover after partial publication

Check which uploads succeeded before retrying. For crates.io, keep uploaded
versions and resume only the missing crates in dependency order. A correction
to published contents needs a new package version.

For binary releases, inspect the failed workflow and any existing GitHub
release and assets. Retry failed jobs only when doing so preserves already
published artifacts. Do not move a published tag or replace public assets;
use a new version and tag if a source or workflow fix is needed. The current
workflow is tag-triggered and has no manual channel-selection mode.

Recover the site through its [rollback procedure](site/PUBLISHING.md#roll-back).
Retry only the affected component, retain successful publications, and report
the versions and public URLs that succeeded and what remains. Recovery
publications also need explicit user authorization.
