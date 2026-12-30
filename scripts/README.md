# Repository scripts

These scripts support the repository foundations (M0), the layout in
`PLAN.md` §5, and the Gecode reference used by §6.1 and §7.3.

## Check repository conventions

Run `./scripts/check-repo.sh` from any directory. It requires Bash (3.2 or
newer), Git, Python 3.11 or newer, and standard tools including awk, and
works without network access on macOS and Linux. The repository workflow runs it on pushes and
pull requests.

The script checks the required files (`README.md`, `LICENSE`, `AGENTS.md`,
`CONTEXT.md`, `PLAN.md`, and `docs/adr/README.md`), name spelling in tracked
text files, machine-specific paths in tracked Markdown, stale release claims,
action pins in GitHub workflows,
relative links in tracked `.md` files, and the case counts that documents state.
`scripts/case-counts.py` counts the cases in `conformance/cases/0.1` and
`formats/` by the discovery rule of the [conformance README](../conformance/README.md#case-files-and-discovery),
compares them with each count claim it lists, and prints each wrong one.
The 0.1 claims include the 49 format cases of the saved revision
`e32d9f308c9593116505843ef1f3cb432250cd56`, which the script keeps as
constants and checks against the ledger `conformance/cases/1.0/from-0.1.toml`;
the claims about the format library count the live 1.0 `formats/`.
It counts the cases of each porting batch in
[conformance/PORTING.md](../conformance/PORTING.md) from that document's
mapping table, by outcome, operation and area, and the rule rows of
[conformance/COVERAGE.md](../conformance/COVERAGE.md) by their last column;
`python3 -I scripts/case-counts.py --print` prints the counts. A new count in a
document needs a claim in that list. In the dated review records of
PORTING.md and COVERAGE.md, a count of cases that still exist is checked;
a count that only described the tree at review time, such as the smoke
cases a validation run included, is written without a number. Quoted
`Summary:` lines of test runs stay as recorded.
The path check fails on any tracked `.md` or `.mdx` file that names an absolute
path in the agents' scratch directory `iris-zdev` under `/tmp`, or in a user's
home directory under `/Users` or `/home`, so that every command
works on a fresh machine. Its only exception, in `path_exceptions`, is the
example Gecode checkout path in `AGENTS.md`.
The stale release check fails on any phrase in `stale_phrases`, removed
because it contradicted the release state; changelogs are exempt.
The action pin check parses the tracked `.yml` and `.yaml` files under
`.github/` with Ruby's YAML library, which ships with Ruby on macOS and on
GitHub's Ubuntu runners. It finds every `uses` key in any form of mapping,
ignoring text inside scalars and comments, and fails on a file it cannot parse
and on every reference that is not local
(`./...`) or names a full 40-character commit (`owner/repo@SHA`, with the
version in a trailing comment by convention). Tags, branches, short SHAs and
`docker://` references fail. Dependabot (`.github/dependabot.yml`) proposes
new pins; the pins of the cargo-dist workflow `rust-v-release.yml` live in
`dist-workspace.toml` instead, so update them there and run
`dist generate --mode ci` from `rust/`. It reports all
violations with file names and line numbers where available, then exits
non-zero if any check fails. Untracked files, including `.zdev/` and
`.cache/`, are excluded naturally by Git; the script does not read them.
New files enter these checks once tracked (including intent-to-add files).

The name check uses `git grep -I -nw` to find the whole word in capitals,
skipping binary files. `name_exceptions` in the script is an empty list of
`path:pattern` exceptions: an exact repository-relative path and an extended
regular expression matching an allowed line.

Markdown links follow these conventions:

- Inline links and images are checked relative to the containing Markdown
  file. Destinations may use angle brackets, escaped punctuation, balanced
  parentheses, percent encoding, and an optional title.
- Fragments (`#...`) and query strings (`?...`) are removed before checking
  the path. Fragment-only links are skipped; heading anchors are not checked.
  The target may be an existing file or directory, whether tracked or not.
- Absolute URLs (including `mailto:` and other URI schemes) and paths
  beginning with `/` are skipped. No network requests are made.
- Code spans (including matching runs of multiple backticks) and fenced
  code blocks (backticks or tildes) are skipped. Code spans end at paragraph
  or block boundaries. Fences may appear in block quotes and space-indented
  lists; their indentation is measured within the container.
- Reference-style links are checked at their `[label]: destination`
  definitions, including definitions whose destination is on the next line.
  This covers full, collapsed, and shortcut references and also checks unused
  definitions. Undefined bracketed labels are plain text, not link errors.

This is a pragmatic CommonMark subset. HTML blocks, indented code blocks,
tab-indented containers, block quotes inside lists, and reference definitions
inside containers are not supported.

## Check the reader specs against the grammar

From any directory, with uv on `PATH`:

```bash
uv run --with lark==1.3.1 python -I scripts/spec-grammar.py
```

The script parses every tracked Iris 1.0 `.iris` file with
[`spec/1.0/grammar.lark`](../spec/1.0/grammar.lark), as a reader spec or as a
library declaration, and prints each one that the grammar rejects. It uses the
recognizer of `iris-conformance check-grammar`, which checks the conformance
cases. `SKIPPED` in the script lists those cases and the roots that still hold
Iris 0.1; an entry that matches no file is an error, so remove a root when it
is ported. The repository workflow runs the script on every push and pull
request.

## Install actionlint

The workflow lint commands in `AGENTS.md` and the component READMEs run
`actionlint` from `PATH`. Install the pinned release with actionlint's
download script, which needs only Bash and curl, into a directory on `PATH`
(here `$HOME/.local/bin`):

```sh
mkdir -p "$HOME/.local/bin"
curl -fsSL https://raw.githubusercontent.com/rhysd/actionlint/v1.7.12/scripts/download-actionlint.bash \
  | bash -s -- 1.7.12 "$HOME/.local/bin"
```

With Go, `go install github.com/rhysd/actionlint/cmd/actionlint@v1.7.12`
installs the same version, and `brew install actionlint` installs the current
one. Version 1.7.7 and older reject the `macos-15-intel` runner label that the
workflows use. Then run `actionlint .github/workflows/NAME.yml`
from the root.

## Build the Gecode reference

From the repository root:

```bash
./scripts/gecode-reference.sh
eval "$(./scripts/gecode-reference.sh --print-env)"
"$GECODE_REFERENCE_INSTANCE_TOOL" -help
```

The build requires Git, CMake 3.21 or newer, a C++17 compiler, and a build
tool. It prefers Ninja when available and otherwise uses CMake's default
generator. It uses the available CPU count; set `CMAKE_BUILD_PARALLEL_LEVEL`
to limit parallel compilation.

The script shallow-fetches the pinned Gecode commit directly from GitHub.
It does not use an existing Gecode checkout. The pin lives near the top of
`gecode-reference.sh` and names the `release-6.5.0` tag's commit.

By default, sources, build output, and installed files are stored under
`<repo>/.cache/gecode/<sha>/{src,build,install}`. Set `IRIS_CACHE_DIR` to use
another cache root (relative paths are relative to the calling directory):

```bash
export IRIS_CACHE_DIR="$HOME/.cache/iris"
./scripts/gecode-reference.sh
eval "$(./scripts/gecode-reference.sh --print-env)"
```

Repeated builds reuse the checkout and rebuild only changed targets.
`--print-env` only checks the installed files and prints shell-quoted
exports; it never fetches, configures, builds, or creates directories. It
exits non-zero with a message if the reference has not been built.

| Export | Value |
|---|---|
| `GECODE_REFERENCE_INSTANCE_TOOL` | Installed `bin/gecode-instance` executable |
| `GECODE_REFERENCE_PREFIX` | Install prefix with `include/`, `lib/`, and `lib/cmake/Gecode/` |
| `GECODE_REFERENCE_SHA` | Full pinned commit SHA |
| `GECODE_REFERENCE_INCLUDE_DIR` | Installed header directory, containing `gecode/instance.hh` |
| `GECODE_REFERENCE_INSTANCE_LIBRARY` | Installed static `lib/libgecodeinstance.a` |

Builds use Release mode and static libraries with runtime search paths
disabled, so running the tool needs no shared-library path setup. The instance
reader needs integer variables, kernel, and support. Set and float variables,
search, minimodel, driver, FlatZinc, examples, tests, Qt/Gist, MPFR, and
CPProfiler are disabled because
the reader and tool do not need them. Only `gecode-instance` and its library
dependencies are built; upstream install rules supply the headers and CMake
package without modifying Gecode sources.

An adapter can use the installed CMake package to link all required static
dependencies: set `CMAKE_PREFIX_PATH` to `GECODE_REFERENCE_PREFIX`, use
`find_package(Gecode CONFIG REQUIRED COMPONENTS instance)`, and link
`Gecode::gecodeinstance`.

## Check and set versions

`python3 -I scripts/versions.py check` reads the version of each component
from every place it is written: the Rust workspace, the internal requirements
between crates and both Cargo lockfiles, `python/Cargo.toml`,
`typescript/package.json` and its lockfile, `java/gradle.properties`, and
`cpp/CMakeLists.txt`. It fails when the copies of one component disagree, or
when Rust, Python and TypeScript, which share one version, differ. The
repository workflow runs it. It needs Python 3.9 or newer and Git, and makes no
network requests.

`set COMPONENT VERSION` rewrites every copy, for `rust`, `python`,
`typescript`, `java`, `cpp`, or `reader` for the first three together, then
runs the check. The lockfile entries it rewrites are the workspace's own
packages, so `--locked` builds keep working without a `cargo update`.

`release-check TAG` checks a `COMPONENT-vVERSION` tag against the source. It
refuses a 0.x tag on a source that reads Iris 1.0 and a 1.x tag on one that
does not, reading the language version from the component's source: Rust's
`LanguageVersion::SUPPORTED` in `rust/iris-syntax/src/lib.rs`, which Python and
TypeScript build in, `Spec::language_version()` in
`cpp/include/iris/spec.hpp` and `Spec.languageVersion()` in Java's `Spec.java`.
For a Python or TypeScript tag it also requires the `rust-vVERSION` tag, and
fails when the Rust sources the package builds in changed since it. The release
workflows run it. [RELEASING.md](../RELEASING.md) describes the procedure.

`python3 -I scripts/test-versions.py` tests `release-check` for every
component in scratch Git repositories, so it creates no tag or commit here,
and checks that each component's source in this checkout states its language
version where the check reads it. The repository workflow runs it. Check the
test with Ruff 0.17.3 (`format --check --line-length 100` and
`check --line-length 100 --select E,F,I,UP,B`) and ty 0.0.96
(`check --python-version 3.11`).

## Compare the re-exported names of the Rust crates

`python3 -I scripts/rust-reexports.py` completes cargo-semver-checks, which
does not follow a `pub use` of another crate. Through the rustdoc JSON of the
published crates it reports each public path that a crate re-exports from
another in its latest release and that this checkout no longer has, or has with
another kind of item. `--features default` compares the default features in
place of every feature, `--exclude NAME` leaves out a crate, and
`--baseline Cargo.toml` compares with another workspace instead of crates.io.
It exits with 100 when a name is missing and the version in `rust/Cargo.toml`
does not allow it. The [semver workflow](../.github/workflows/semver.yml) runs
it; see [RELEASING.md](../RELEASING.md#public-api-changes).

`python3 -I scripts/test-rust-reexports.py` tests it on scratch workspaces with
Cargo and without network access. Check both files with Ruff 0.17.3
(`format --check --line-length 100` and
`check --line-length 100 --select E,F,I,UP,B`) and ty 0.0.96
(`check --python-version 3.11`).

## Check the types in the signatures of gecode-iris

`python3 -I scripts/rust-public-types.py` fails when a public signature of
gecode-iris names a type or trait that a caller cannot name through
gecode-iris: one of `rowan`, or one of an implementation crate that
gecode-iris does not re-export. It reads the rustdoc JSON of gecode-iris and
the workspace crates it depends on, with every feature, and follows the
signatures, generics, public fields, variants and implementations of each
item that a path through gecode-iris names. The standard library, `serde` and
`serde_json` are allowed. Items hidden from the documentation and
`sealed::Sealed` traits are not checked. It prints each reference and exits
with 100. The [semver workflow](../.github/workflows/semver.yml) runs it and
fails.

`python3 -I scripts/test-rust-public-types.py` tests it on scratch workspaces
with Cargo and without network access. Check both files with Ruff and ty as
for the re-exported names above.

## Write the third-party notices

From any directory:

```bash
python3 -I scripts/third-party-notices.py write
python3 -I scripts/third-party-notices.py check
python3 -I scripts/third-party-notices.py check-artifact COMPONENT FILE...
```

`write` runs cargo-about 0.9.3 with [about.toml](about.toml) on the
dependency graph compiled into each component's release artifacts, and writes
the licence texts of the third-party crates to `rust/`, `python/` and
`typescript/THIRD-PARTY-NOTICES.txt`. It takes the CLI targets from
`dist-workspace.toml` and the wheel targets from the Python workflow, leaves
out dev- and build-dependencies, and reads licence files from the fetched
crate sources only, so the output does not depend on a network service.
Both fail when a licence text keeps a template hole such as `<year>` or
`<copyright holders>`, which means cargo-about fell back to the generic text
and lost the crate's copyright line; a `clarify` entry in `about.toml` then
names the crate's own licence file by its checksum.
`check` writes nothing and exits non-zero when a committed file differs from
what `write` would write; the repository workflow runs it. `check-artifact`
exits non-zero unless each zip or tar archive holds the component's notices
file and `LICENSE`, byte for byte identical to the committed ones;
`.gitattributes` keeps those files LF on every checkout, so Windows builds
pack the same bytes. It needs Python 3.11 or
newer; `write` and `check` also need Cargo and `cargo install cargo-about
--locked --version 0.9.3 --features cli`. [RELEASING.md](../RELEASING.md#third-party-notices)
says when to run it.

## Build the C++ release archive

From any directory:

```bash
./scripts/cpp-dist.sh VERSION OUTDIR [REV]
./scripts/check-cpp-dist.sh OUTDIR/iris-cpp-VERSION.tar.gz [WORKDIR]
```

`cpp-dist.sh` writes `iris-cpp-VERSION.tar.gz` and
`iris-cpp-VERSION.tar.gz.sha256` to `OUTDIR`, in the format of `sha256sum`.
It reads the tree of the commit `REV`, `HEAD` by default, and never the
working tree, and fails unless `cpp/CMakeLists.txt` in that commit declares
`project(iris VERSION VERSION ...)`. The archive holds one directory,
`iris-cpp-VERSION/`, with `CHANGELOG.md`, `CMakeLists.txt`, `Doxyfile`,
`README.md`, `cmake/`, `include/` and `src/` from `cpp/`, and the repository's
`LICENSE`. Entries carry the commit's time and modes 644 and 755, and gzip
records no name or time, so one commit gives the same bytes with the same Git
and gzip. It needs Bash, Git 2.42 or newer, gzip, and `sha256sum` or `shasum`.

`check-cpp-dist.sh` checks the archive's name, the checksum file beside it if
there is one, and that the archive holds that one directory. It then
configures, builds and installs the archive as a top-level project with
warnings as errors, and checks through `cpp/tests/consumer-install.cmake` that
the install holds `share/doc/iris/LICENSE` and `lib/pkgconfig/iris.pc`, and
builds and runs `cpp/tests/consumer/main.cpp` with the flags of `iris.pc` when
pkg-config or pkgconf is on `PATH`, saying that it skips this otherwise. It
then builds and runs `cpp/tests/consumer` against the installed
package, builds and runs `cpp/tests/jobshop-consumer` against it, which
fails to configure unless the package holds a static library without
dependencies, builds the ports of Gecode's examples in
`cpp/tests/gecode_examples` against it and runs their tests on the cases of
`formats/` in the checkout, and builds and runs `cpp/tests/consumer` again through
FetchContent of the archive by `file://` URL and SHA-256 hash. It uses
`cmake` (3.28 or newer) and `ninja` from `PATH` and the compiler that `CXX`
names, works in a temporary directory that it removes unless `WORKDIR` is
given, and exits non-zero at the first failure. The C++ release workflow runs both scripts.

## Build the conformance suite archive

The scripts need Python 3.11+ and Git. From the repository root:

```sh
python3 -I scripts/conformance-dist.py VERSION OUTDIR [REV]
python3 -I scripts/check-conformance-dist.py OUTDIR/iris-conformance-VERSION.tar.gz DRIVER \
  [--runner PATH] [--driver-id ID] [--skip PATTERN]...
```

`REV` defaults to `HEAD` and resolves once to a commit. The builder reads raw
Git blobs, never working-tree payloads, and requires both `suite.toml` files
in that commit to declare Iris 0.1 and VERSION. Since `formats/` reads Iris
1.0, that is a commit up to `e32d9f308c9593116505843ef1f3cb432250cd56`; the
historical conformance workflow runs these scripts there. It packages the frozen core
and format cases, resolves file symlinks within that revision, and includes
the three 0.1 schemas, case format, driver protocol and licences. The root
manifest records the source commit, suite version, total and operation counts.
Core paths map to `cases/`; `formats/<format>/cases/<case>` maps to
`cases/formats/<format>/<case>`. Nested manifests are rejected.

The archive has sorted members, fixed owners and modes, the commit timestamp,
and gzip without a filename or timestamp. Identical commits produce identical
bytes. The adjacent `.sha256` names the archive. The checker requires this
checksum before extraction into a temporary directory outside the checkout.
It checks the complete mapped file inventory and bytes against the recorded
Git revision, then runs the existing runner on the archive and both original
roots. Every normalized case identity and classification must agree.

DRIVER is a shell-quoted command beginning with an absolute executable path.
`--runner` names the built `iris-conformance` executable, defaulting to
`rust/target/debug/iris-conformance`. The checker needs the source commit in
local Git; standalone consumers need only the extracted suite and a 0.x CLI.
The CLI command is `iris conformance DRIVER cases`, with positional DRIVER.

Local dry run, without tags or uploads, in a checkout of the saved revision
`e32d9f308c9593116505843ef1f3cb432250cd56`. The checker runs the cases with that checkout's 0.1 driver; the live
Rust driver reads Iris 1.0 and fails them with `E-CALL-VERSION`:

```sh
(cd rust && cargo build --locked -p gecode-iris-conformance -p iris-driver)
suite_dist=$(mktemp -d)
python3 -I scripts/conformance-dist.py 0.1.0 "$suite_dist" HEAD
python3 -I scripts/check-conformance-dist.py "$suite_dist/iris-conformance-0.1.0.tar.gz" \
  "\"$PWD/rust/target/debug/iris-driver\""
python3 -I scripts/test-conformance-dist.py
```

The focused integration test checks deterministic bytes, counts, dereferenced
reader specs, missing inputs or symlink targets, missing or wrong manifests,
a requested version mismatch, and missing or corrupt checksums and payloads.
It uses temporary artifacts and never stages files or creates commits. Its
optional `--revision`, `--runner` and `--driver` select local test inputs.
Check the scripts with Ruff 0.17.3 (`format --check --line-length 100` and
`check --line-length 100 --select E,F,I,UP,B`) and ty 0.0.96
(`check --python-version 3.11`), passing `scripts/*conformance-dist.py`.
The conformance workflow runs these checks and verifies the archive with
Rust and Gecode, retaining the existing live-root checks.
[RELEASING.md](../RELEASING.md#conformance-suite) describes the tag workflow.

## Check the ledger

The ledger `conformance/cases/1.0/from-0.1.toml` accounts for each case of
`conformance/cases/0.1` and each format case of the saved 0.1 revision.
From anywhere in the checkout, with Git and Cargo:

```sh
scripts/check-ledger.sh [REV]
```

`REV` defaults to `e32d9f308c9593116505843ef1f3cb432250cd56` and must be in
local Git. The script fails if `conformance/cases/0.1` or `spec/0.1` in the
working tree differs from `REV`, including a file that `REV` lacks. It
extracts that revision's `formats/` with `git archive`, pairs it with the
frozen `conformance/cases/0.1`, and runs `iris-conformance check-ledger`
against `conformance/cases/1.0` and the live `formats/`, by the rules of the
[accounting contract](../conformance/README.md#accounting-for-the-01-corpus).
The conformance workflow runs it on Linux.

## Benchmark the readers

`scripts/reader-benchmark.py` measures the Iris 1.0 readers of every language,
and the saved Iris 0.1 readers of Rust and C++, on DIMACS CNF, ragged jobs and
catalogs of doubling sizes. From the root, with uv:

```bash
scripts/reader-benchmark.py build BUILD --cmake "uvx --from cmake==4.4.4 cmake"
scripts/reader-benchmark.py run NAME BUILD/programs.json --results RESULTS
scripts/reader-benchmark.py analyze RESULTS/NAME --json NAME.json
```

`build` makes the phase programs, which are `rust/benches/reader`,
`cpp/bench`, `java/iris-bench`, `python/bench/reader.py` and
`typescript/bench/reader.ts`; `--programs` selects some of them. A build of a
0.1 program exports the saved revision into `BUILD` with `git archive`. Each
program takes `SPEC INPUT OPERATION PHASE MODE` and runs one phase of one
operation: preparing the reader spec, reading, summing the columns, summing
them through typed handles, writing JSON or dzn, or failing on an error at the
start or the end of the input.

`run` generates the inputs with fixed seeds and requires the expected data of
every program before it measures: the sum of the columns, the JSON as a value,
the place and code of each error, and the same bytes of dzn from every
language. It then measures each phase in processes of its own, timing with an
executable that counts nothing. Each measurement goes to a file as soon as it
is done, so the same command continues an interrupted run, and it refuses a
name whose sizes, samples, rounds, programs or script differ. `analyze` prints
the tables of a finished run or of the JSON file of one. [The reader
measurements](../docs/1.0-reader-performance.md) say what the phases mean in
each language. Read the resident memory of a run on macOS only: Linux starts
the peak of a process at that of the script that started it.

`python3 -I scripts/test-reader-benchmark.py TIMED COUNTED` tests the script
on tiny workloads with the two phase programs of a 1.0 reader: that a run
resumes, that it refuses a changed configuration and wrong results, and that
`analyze` reads what it wrote. `ctest` runs it as `reader-benchmark` with the
C++ programs. Check both scripts with Ruff 0.17.3 (`format --check
--line-length 100` and `check --line-length 100 --select E,F,I,UP,B`) and ty
0.0.96 (`check --python-version 3.11`).

## Benchmark the C++ library against Gecode

The benchmark compares the Iris 0.1 C++ library with Gecode 6.5.0. The live
C++ library reads Iris 1.0, which Gecode does not, and has no `bench` preset,
so run the script from a checkout of
`e32d9f308c9593116505843ef1f3cb432250cd56`. [The benchmark of the
readers](#benchmark-the-readers) measures the 1.0 library. From any directory
of that checkout:

```bash
python3 -I scripts/cpp-gecode-benchmark.py OUTDIR [--max-load LOAD]
```

The script builds the `bench` preset of `cpp/` (a release build of
`iris-summary` and `iris-driver`), the Gecode reference and its conformance
adapter, generates the Rust benchmark's 100 MB DIMACS file into `OUTDIR` once,
and checks that both sides write the same canonical JSON and the same summary
for every input. It then times `iris-summary` against
`gecode-instance -summary` with Hyperfine, which records the wall-clock time
and peak resident set size of every run, writes the exports and
`results.json` to `OUTDIR`, and prints a table of medians. `--max-load` waits
before each round, at most `--max-wait` seconds (1800 by default), for the
1-minute load average to fall to `LOAD`; `--only dimacs` or `--only formats`
times one kind of input; `--rounds`, `--runs`, `--warmup` and `--repeat` set
the sampling. It needs Python 3.11 or newer, Git, CMake 3.28 or newer
(`IRIS_CMAKE` names it when the `cmake` on `PATH` is older; the Gecode
reference uses the one on `PATH`), Ninja, a C++23 compiler and Hyperfine 2.
The saved revision's `cpp/README.md` describes the method and records the
result.

## Report a failed assurance run

```bash
python3 -I scripts/assurance-report.py --run-url URL --commit SHA \
  --jobs NEEDS_JSON --artifacts DIR --artifact-ids JSONL
```

The [assurance workflow](../.github/workflows/assurance.yml) runs this when
a job fails, and posts the Markdown it prints as the issue or comment. `DIR`
holds the run's artifacts, one per subdirectory, as `actions/download-artifact`
writes them; `JSONL` lists the run's artifacts as `{"name": ..., "id": ...}`
lines, from which the script links each one; and `NEEDS_JSON` is the
workflow's `needs` context, from which it lists each job's result. It inlines
each artifact's files with bytes outside printable ASCII as `\xNN`, which
`codecs.escape_decode` reverses, shows the head and tail of a file over
1024 bytes, puts a differential run's reduced case before the original one,
only counts libFuzzer's slow-unit reports, and stops before
GitHub's limit on the length of an issue. It needs Python 3.10 or newer.

## Generate the wide-character tables

From any directory:

```bash
python3 -I scripts/east-asian-width.py [--check] [EastAsianWidth.txt]
```

Error excerpts place their caret by display cells, and a character whose
East_Asian_Width is W or F takes two. The script writes the ranges of those
characters from one copy of Unicode's `EastAsianWidth.txt` to both
`rust/iris-syntax/src/excerpt/wide.rs` and `cpp/src/wide.hpp`, so the Rust
and C++ implementations count the same cells. It pins Unicode 17.0.0: without
a path it downloads that version's file, and with or without one it fails
unless the file has that version's SHA-256. `--check` writes nothing and
exits non-zero when a committed table differs from what the script would
write. Moving to a new Unicode version means changing `UNICODE_VERSION` and
`SOURCE_SHA256` in the script and running it. The test
`repository_wide_tables` of gecode-iris-syntax checks that the two committed
tables hold the same ranges and name the same version.
