# rust

Development now targets Iris 1.0. Start with the
[implementation sequence](../docs/1.0-implementation.md) and
[development checks](../conformance/gaps/README.md). The live reader passes
the 1.0 suite through preparation, reading, borrowed record access and Rust
view generation. The `iris` command checks, reads, lists, formats and
generates from 1.0 reader specs, with instance selection, read-all,
libraries, parameters and finite limits; the
[gecode-iris-cli README](iris-cli/README.md#reading-input) describes them.
The live `iris list` has no `--dzn`, since Iris 1.0 gives catalog data no dzn
form. The Rust spec builder, `iris gen builder --lang rust`,
`iris gen --lang rust` and `iris!` build and generate Iris 1.0; their checks
are in the [gecode-iris-build](iris-build/README.md),
[gecode-iris-gen](iris-gen/README.md) and
[gecode-iris-macros](iris-macros/README.md) READMEs. The descriptions of the
complete 0.1 tools below remain useful for the saved historical revision while
their ports are in progress.


The Cargo workspace contains the standalone `gecode-iris-conformance` runner
(milestone M2), and four implementation crates for Iris 0.1 (milestone M3):
[gecode-iris-syntax](iris-syntax/README.md) owns source validation, the lossless
parser, and formatting; [gecode-iris-sema](iris-sema/README.md) owns parse-time
validity, resolution, and conservative value facts;
[gecode-iris-core](iris-core/README.md) reads scalar and array input, executes
repeats, index statements, line operations and sections, evaluates expressions,
and owns column data, canonical JSON, and dzn output;
[gecode-iris-cli](iris-cli/README.md) provides `iris check SPEC`, `iris read SPEC
FILE... [--summary|--json|--dzn] [--param NAME=VALUE]`, `iris list SPEC FILE...`,
`iris fmt PATH...`, `iris conformance DRIVER [ROOTS...]`, `iris --version`, and
the `iris-driver parse|read|catalog|dzn` conformance commands.
The runner uses the [conformance protocol](../conformance/README.md) and has no
dependency on implementation crates.

[gecode-iris-lsp](iris-lsp/README.md) provides `iris lsp`, the stdio language server
with parse and resolution diagnostics (milestone M4b).

[gecode-iris](gecode-iris/README.md) re-exports the public `gecode-iris-core` API and
provides the `iris!` macro, which checks a reader spec at compile time and
gives its typed handles. Its package name is `gecode-iris`; Rust imports it as
`gecode_iris`. The macro's implementation crate,
[gecode-iris-macros](iris-macros/README.md), depends on `gecode-iris-syntax`,
`gecode-iris-sema` and `gecode-iris-gen` but not on `gecode-iris-core`.
[gecode-iris-build](iris-build/README.md), re-exported as `gecode_iris::build`, builds
reader specs in Rust with typed handles.
[gecode-iris-gen](iris-gen/README.md) prints a builder program or typed handles for a
reader spec, which `iris gen builder` and `iris gen` expose; it depends on
`gecode-iris-syntax` and `gecode-iris-sema` only.
The ten `gecode-iris` crates are on crates.io, and
[RELEASING.md](../RELEASING.md#rust) holds the publication procedure. The order is
`gecode-iris-syntax`, `gecode-iris-sema`, `gecode-iris-core`, `gecode-iris-gen`,
`gecode-iris-macros`, `gecode-iris-build`, `gecode-iris`, `gecode-iris-conformance`,
`gecode-iris-lsp`, then `gecode-iris-cli`. The standalone `gecode-iris-conformance`
runner can be published at any point before `gecode-iris-cli`; it has no
implementation dependencies. Each crate's `LICENSE` is a symbolic link to the
repository's, which `cargo package` turns into a file. The
[iris-driver](iris-driver/README.md) conformance driver and the separate nightly
fuzz crate stay unpublished. Crate directories keep the short `iris-` names.
[iris-wasm](iris-wasm/README.md) exposes the in-memory reader, checker and
formatter to the browser playground (M5, PLAN.md §8.10). Its string-only API
keeps canonical output and signed 64-bit integers exact. It stays unpublished;
if enabled later, it follows `gecode-iris-syntax`, `gecode-iris-sema` and `gecode-iris-core` in
publication order. [iris-js](iris-js/README.md) is the unpublished
WebAssembly boundary of the npm package in `typescript/` (M4f, PLAN.md §8.16).
It parses a spec once into a handle, returns data in a binary layout that
JavaScript copies, and renders JSON and dzn through gecode-iris-core on request.
[PLAN.md §4.2](../PLAN.md#42-the-rust-reference-implementation-is-layered)
describes the layers; §8.1, §8.7, §8.12 and §8.13 describe the crates. Milestones
M3, M4b and M4e cover the core/CLI, language server and formatter. M6b decided on
no linter for now.

The minimum supported Rust version (MSRV) is **1.88**. The existing source uses
let chains, which require Rust 1.88; the workspace builds and tests with 1.88.0.
CI reads `rust-version` from the workspace manifest for its MSRV build and test
job, alongside the checks with the pinned toolchain. MSRV increases accompany
minor package releases.
The separate nightly fuzz crate is outside this guarantee.

The repository's `rust-toolchain.toml` pins the stable release that CI and the
release builds use, with rustfmt, Clippy and the `wasm32-unknown-unknown`
target; rustup installs it on the first cargo command. Python 3 is required
only for the canned driver in process tests. From this directory:

```sh
cargo build --workspace --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
cargo test --locked -p gecode-iris-syntax --features editorconfig
cargo test --locked -p gecode-iris --doc
cargo test --locked -p gecode-iris-cli --test complete
```

The `iris!` macro has its own checks. `macro_errors` compares compile errors
with trybuild snapshots, and `macro_handles` checks typed reads through the
handle fields and compile errors for misused ones (bless both with
`TRYBUILD=overwrite`). The builder round trip below compiles every accepted
conformance spec through the macro, from its file and inline, and compares its
reads with `Spec::parse`:

```sh
cargo test --locked -p gecode-iris-macros
cargo test --locked -p gecode-iris --test macro_errors --test macro_handles
cargo test --locked -p gecode-iris-build
cargo test --locked -p gecode-iris --test build_jobshop --test build_corpus --test build_types
```

The builder generator and its round trip, from `rust/`:

```sh
cargo run --locked -p gecode-iris-cli -- gen builder --lang rust path/to/spec.iris
cargo test --locked -p gecode-iris-gen
cargo test --locked -p gecode-iris-cli --test gen
cargo test --locked -p gecode-iris-conformance compare
cargo run --locked -p gecode-iris-conformance -- compare left.iris right.iris
cargo test --locked -p gecode-iris --test builder_round_trip -- --nocapture
```

The round trip generates a builder for every `.iris` file under the corpus
roots of `gecode-iris/tests/round_trip/mod.rs` (`conformance/cases/1.0` and `formats`) that
`iris check` accepts, compiles and lints the programs as one project with each
spec's view and `iris!` expansions, runs them, and compares each printed spec
with its original. It reads every case through the expansions, the record views
and every handle and compares them with `Spec::parse` and untyped access. It
prints the compared and skipped counts; a skip is a file that `iris check`
rejects, and nothing else. Its extra count is the layout and `clippy::eq_op`
specs of `iris-gen/tests`, the names a program uses itself, and the limit specs
at the nesting maximum. A second line counts the reads compared.

`cargo test -p gecode-iris-gen` includes the width sweep in `tests/rust_layout.rs`: every
layout form, with names and strings of every length past the 60 and 100 column
limits, at several depths, must pass `rustfmt --check`. It runs one `rustfmt` per
worker over all the programs, and a failure prints the diffs and names the form,
depth and length in the file name.

For the MSRV checks, run `cargo +1.88.0 build --workspace --locked` and
`cargo +1.88.0 test --workspace --locked`.

## Browser build

From `site/`, `npm run prepare:wasm` builds only `iris-wasm` for wasm32 using
the size-oriented `wasm` profile, pinned wasm-bindgen 0.2.129 and Binaryen
132.0.0. See the [site guide](../site/README.md) for setup, parity and size
checks. Native release/dist profiles and CLI archives are unchanged.

From this directory:

```sh
cargo test --locked -p iris-wasm
cargo +1.88.0 check -p iris-wasm --target wasm32-unknown-unknown --locked
```

From `typescript/`, `npm run build` builds `iris-js` with the same `wasm`
profile; see the [TypeScript package guide](../typescript/README.md). From this
directory:

```sh
cargo test --locked -p iris-js
cargo clippy -p iris-js --target wasm32-unknown-unknown --locked -- -D warnings
cargo +1.88.0 check -p iris-js --target wasm32-unknown-unknown --locked
```

The MSRV target must be installed for that compiler. Native tests exercise the
same API; the site checks execute the optimized WASM binary.

## Language version

The live workspace reads Iris 1.0 only. `LanguageVersion` has the one variant
`V1_0`, and `LanguageVersion::SUPPORTED.as_str()` reports `"1.0"`. Rust
callers can validate a textual request with `str::parse::<LanguageVersion>()`;
`Spec::parse` reads the supported version. Replacing `V0_1` by `V1_0` is a
change of the language contract and is listed apart from the API changes in
the changelog. The conformance runner, grammar check and example extraction
select their suite version independently.

## API stability

Package versions and language versions are separate. The stable Rust surface is
the `gecode-iris` crate: preparation, reading, selection, catalogs, libraries,
parameters, limits, typed handles in `gecode_iris::handle`, the `iris!` macro,
borrowed records and projections, checked narrowing, dzn export and the error
types. Its crate documentation lists that surface, its lifetimes, copies and
thread sharing, and what it leaves out: the spec builder in
`gecode_iris::build`, whose tier is not yet decided, items hidden from the
documentation, and the implementation crates such as `gecode-iris-syntax` and
`gecode-iris-sema`, whose items can change in any release. The exception is the
items of those crates that `gecode-iris` re-exports or names in its signatures,
such as `Library`, `BigInt` and `LanguageVersion`, which are stable through it.
No public signature of `gecode-iris` names a type of another crate that
`gecode-iris` does not re-export, apart from the standard library and serde;
[scripts/rust-public-types.py](../scripts/rust-public-types.py) checks this in
CI. [ADR 0025](../docs/adr/0025-public-contracts.md) sets the 1.0 guarantees,
and [the API surface report](../docs/api-surface.md#63-rust) records how the
Rust surface is verified.
Breaking API changes may accompany minor package releases (for example, 0.1 to
0.2); patch releases preserve the public API. Formatter output changes only in
minor package releases and must be noted in the changelog.
CI compares the public API of every published library crate with its latest
release on crates.io, and the macros of `gecode-iris-macros` through the crates
that export them; [RELEASING.md](../RELEASING.md#public-api-changes) describes
the check and how to make an intended break.

The reader API distinguishes language diagnostics (`Failure::Language`), host
failures (`Failure::Host`), and invalid access to successfully read data
(`AccessError`). The [umbrella API documentation](https://docs.rs/gecode-iris)
explains these types. Its public error enums `Failure`, `HostError`, and
`AccessError` are non-exhaustive so callers can handle future variants, and so
are `ReadOptions` and `record::Schema`. An `ErrorCode` is compared through
`as_str()`, since later language versions add codes.

## Development checks

Check reconstruction of every valid-UTF-8 reader spec in the repository:

```sh
cargo test --locked -p gecode-iris-syntax repository_losslessness -- --nocapture
```

The parser tests also cover the six pinned Gecode reader specs, embedded pattern
nodes, malformed-input recovery, and the nesting maximum. See the
[crate README](iris-syntax/README.md) for its syntax/semantic boundary and fixture
regeneration.

Check a reader spec and run every parse-only conformance case:

```sh
cargo run --locked -p gecode-iris-cli -- check path/to/spec.iris
cargo test --locked -p iris-driver --test parse_conformance -- --nocapture
```

The parse integration test loads the whole version tree and selects parse
cases. The `read_conformance` test requires every discovered case in
`conformance/cases/0.1` and `formats` to pass through `iris-driver`, with no
exemptions. It prints counts by operation and area; new cases run automatically.
Read and catalog enforce the idle and expression budgets in
[Specification §10](../spec/0.1/10-work-budgets.md), with limits 2^20 and 2^20
+ 16*N for the full original input byte length N. Equality succeeds; an excess
charge immediately reports `E-BUDGET`. The allowances span every traversed
instance, including deferred rejections, and restart for each operation.
Rendering dzn consumes no language work budget.

Read input and run the full conformance test:

```sh
cargo run --locked -p gecode-iris-cli -- read path/to/spec.iris path/to/input.txt
cargo run --locked -p gecode-iris-cli -- read path/to/spec.iris path/to/input.txt --summary
cargo run --locked -p gecode-iris-cli -- read path/to/spec.iris path/to/input.txt --json
cargo run --locked -p gecode-iris-cli -- read path/to/spec.iris path/to/input.txt --dzn
cargo run --locked -p gecode-iris-cli -- list path/to/spec.iris path/to/input.txt --dzn
cargo test --locked -p iris-driver --test read_conformance -- --nocapture
```

The read command defaults to `--summary`: each file has a header with its path
and optional format name, followed by entry names, value types, scalar values,
and array shapes. Shapes report the outer size, the second-level row-length
range, and `x ...` for each deeper dimension, as Gecode does. Summary rendering
is iterative and linear in stored data and output size. Choose `--json` for
canonical JSON or `--dzn` for MiniZinc data; output options are mutually
exclusive. Multiple files concatenate their output, buffered until every file
has been read successfully. Repeated `--param NAME=VALUE` options preserve exact
strings and let later values replace earlier values for the same key.
`iris list SPEC FILE...` lists counts, usable names, and first rejection summaries in Gecode's
`-list` format. Parameters retain exact strings; defaults execute even when
overridden. `iris list --dzn` renders catalog data instead of the listing.
Driver `dzn` reads and renders one input; `catalog --format dzn` catalogs and
renders it. Both use the public `Data::write_dzn` API; `to_dzn` returns a
buffered byte vector like `to_json`.

`iris --version` prints the package version and supported language versions.
`read`, `list`, and `check` exit 0 on success, 1 for language, file, or resource
errors, and 2 for usage errors. `iris lsp` starts the stdio language server;
transport failures exit 1 and invalid arguments exit 2.

Format reader specs in place, preview changes, or format standard input:

```sh
cargo run --locked -p gecode-iris-cli -- fmt path/to/spec.iris path/to/directory
cargo run --locked -p gecode-iris-cli -- fmt --check --diff path/to/directory
cat path/to/spec.iris | cargo run --locked -p gecode-iris-cli -- fmt --stdin-filepath path/to/spec.iris -
cargo test --locked -p gecode-iris-cli --test fmt
```

Directories recurse into `.iris` files, skipping symlinks and including
`.gitignore` matches. `--check` leaves files unchanged and exits 1 when changes
are needed; `--diff` previews unified diffs without writing files and combines
with `--check`. Standard input normally produces formatted source on stdout.
The line width comes from `.editorconfig`'s `max_line_length`, defaulting to 100
when absent, `unset`, or `off`; all other properties are ignored. Source errors,
including invalid UTF-8, leave the file unchanged and make the command exit 1;
other files still run. See the [CLI README](iris-cli/README.md#formatting) for
stdin options and exit statuses. Do not reformat Specification examples or
conformance reader specs: some test layout or error positions deliberately.

Run cases through `iris` with an implementation's executable or wrapper command:

```sh
cargo run --locked -p gecode-iris-cli -- conformance '<command>' \
  --driver-id '<stable-id>' --filter '<path-substring>' --version 1.0 \
  --timeout 30 <cases-dir>...
cargo run --locked -p gecode-iris-cli -- conformance target/debug/iris-driver ../conformance/cases/1.0/carried/smoke
```

`iris conformance` calls the `gecode-iris-conformance` library directly. With no roots,
it uses `conformance/cases/1.0` relative to the invocation directory (run from
the repository root or supply explicit roots). Version defaults to `1.0`, the
language version of the live drivers; `0.1` selects the frozen suite, for a
driver of the saved revision. The timeout defaults to 30 positive seconds per
case. The driver string uses shell quoting for its executable and prefix
arguments, without running a shell. Quote a path containing spaces inside that
string. Options match `iris-conformance run`; its `--driver` becomes a positional
operand. The same roots, options, and driver produce the same report and exits:
0 when all cases pass or have selected exemptions, 1 for failures or unexpected
passes, and 2 for configuration, case-loading, or zero-selection errors.

Run the full Rust driver suite with the standalone runner after the workspace build:

```sh
cargo run --locked -p gecode-iris-conformance -- run --driver "\"$PWD/target/debug/iris-driver\"" ../conformance/cases/0.1
cargo run --locked -p gecode-iris-conformance -- run --version 1.0 --driver "\"$PWD/target/debug/iris-driver\"" ../formats
```

The format library reads Iris 1.0. The
[conformance workflow](../.github/workflows/conformance.yml) runs it against
Rust on every push and pull request, and its historical job runs the 0.1
suite with the saved revision's formats against the saved Rust driver and
the pinned Gecode adapter, on Ubuntu and macOS, and against Rust alone on
Windows, where it also runs the workspace tests. The workspace build supplies both the runner and `iris-driver`;
Rust uses no driver ID or exemptions.

Driver IDs select precise known-failure annotations and are independent of the
executable's name. Omit the ID to apply no exemptions. See
`iris conformance --help` and the
[contract](../conformance/README.md#running-cases) for filtering, timeouts and exits.
No adapter or real language cases are supplied by this crate.

These demonstrations use only canned fixture outputs:

```sh
cargo run --locked -p gecode-iris-conformance -- run --driver 'python3 iris-conformance/tests/canned-driver.py' iris-conformance/tests/fixtures/passing
cargo run --locked -p gecode-iris-conformance -- run --driver 'python3 iris-conformance/tests/canned-driver.py' --driver-id canned iris-conformance/tests/fixtures/known
cargo run --locked -p gecode-iris-conformance -- run --driver 'python3 iris-conformance/tests/canned-driver.py' --driver-id canned iris-conformance/tests/fixtures/failing
```

The first two exit 0; the third intentionally exits 1 and demonstrates failure
reports and a stale known-failure annotation. All fixtures remain under the
crate's tests directory. Another implementation needs only to supply the four
protocol commands; it does not need to link this library.

Checks and structural record expressions are implemented. The full conformance
test runs all 971 cases (158 parse, 764 read, 30 catalog, 19 dzn). Expression
and lifted traversal use iterative borrowed views;
false-check diagnostics retain witness paths and saved record positions. The
differential test has 3,072 probes, including 640 dzn probes at seed 73010, and
a separate 50-value check of the documented Gecode float precision gap. Dzn
tests check linear work at 4× input size, I/O failures, and 65,536 dimensions
without recursion. See the [core README](iris-core/README.md) for the
complexity regressions and separate read/evaluator doubling measurements.

### The slowest tests

These tests of `cargo test --workspace --locked` take the most CPU time, in
seconds on an Apple M1 Max in December 2026. The first run builds the
crates that a test compiles, and later runs reuse them.

| Test | First run | Later runs | What takes the time |
|---|---:|---:|---|
| `gecode-iris-gen`, `rust_layout` | 142 | 142 | rustfmt over 12,470 programs |
| `gecode-iris`, `build_types` | 113 | 4 | trybuild builds the dependencies |
| `gecode-iris`, `builder_round_trip` | 53 | 21 | Clippy and rustc on one large crate |
| `gecode-iris`, `macro_errors` | 42 | 1 | trybuild checks the dependencies |

`builder_round_trip`, `opening_consumer` and `release_client` write crates
outside the workspace. `gecode-iris/tests/client_cargo` gives those crates one
target directory, so only the first builds the dependencies.

## Release binaries

The [release workflow](../.github/workflows/rust-v-release.yml) builds `iris`
with cargo-dist 0.32.0. It runs only for `rust-v` version tags, such as
`rust-v0.1.0`; pull requests and other component tags do not trigger it.
The package version `0.1.0` maps to the GitHub release tag `rust-v0.1.0`.
The [workspace configuration](../dist-workspace.toml) selects the platforms,
installers and archive formats. The [CLI distribution configuration](iris-cli/dist.toml)
names the release component `rust` so cargo-dist can parse those tags, while
Cargo continues to build `gecode-iris-cli`. Only `iris` is distributed; `iris-driver`
stays a conformance tool.

For a package version `VERSION`, download assets from
`https://github.com/Gecode/iris/releases/download/rust-vVERSION/ASSET`.
Asset names are stable across versions; the release tag selects the version:

| Server host | Target triple | Archive asset |
|---|---|---|
| Linux x86_64 | `x86_64-unknown-linux-gnu` | `rust-x86_64-unknown-linux-gnu.tar.gz` |
| Linux aarch64 | `aarch64-unknown-linux-gnu` | `rust-aarch64-unknown-linux-gnu.tar.gz` |
| macOS x86_64 | `x86_64-apple-darwin` | `rust-x86_64-apple-darwin.tar.gz` |
| macOS aarch64 | `aarch64-apple-darwin` | `rust-aarch64-apple-darwin.tar.gz` |
| Windows x86_64 | `x86_64-pc-windows-msvc` | `rust-x86_64-pc-windows-msvc.zip` |

Tar archives contain `rust-TARGET/iris`; the Windows zip contains `iris.exe`
at its root. Archives also include `LICENSE`, `README.md`, `CHANGELOG.md`, and
`THIRD-PARTY-NOTICES.txt` with the licences of the crates compiled into `iris`
([RELEASING.md](../RELEASING.md#third-party-notices)), and `share/` with shell
completions and man pages ([CLI README](iris-cli/README.md#shell-completions-and-man-pages)). Download clients,
including the JetBrains plugin, must select the server host's target in remote
development, verify the archive before extraction, and check `iris --version`
before starting `iris lsp`.

Each archive has a sibling checksum asset named `ARCHIVE.sha256`. The release
also includes `sha256.sum`, which collects the archive checksums. Both use
the `sha256sum` binary-file format: 64 lowercase hexadecimal SHA-256 digits,
one ASCII space, `*`, the asset basename, and a newline. Ignore empty lines
(cargo-dist adds a trailing blank line). For example, a checksum line ends in
` *rust-aarch64-apple-darwin.tar.gz`. Hash the downloaded archive bytes and
compare with the entry for that exact basename; the hash is not for the
extracted executable. With the archive and checksum in the same directory:

```sh
shasum -a 256 -c rust-aarch64-apple-darwin.tar.gz.sha256
```

Other release assets include `rust-installer.sh` (shell),
`rust-installer.ps1` (PowerShell), `source.tar.gz` and its checksum, and
`dist-manifest.json` (release metadata). There is no Homebrew tap, so releases
ship no Homebrew formula. Release 0.1.0 uploaded an `iris.rb` formula and its
notes advised `brew install Gecode/tap/iris`, which does not work.

Install the pinned tool and check or build the release locally from this
directory (these commands do not publish):

```sh
cargo install cargo-dist --locked --version 0.32.0
dist plan
dist plan --tag rust-v0.1.0
dist generate --check --mode ci
dist build --target aarch64-apple-darwin --tag rust-v0.1.0
```

`dist plan --tag rust-vVERSION` must list one app, `rust`, with one `iris` binary
per target. cargo-dist treats every publishable crate with a binary as an app, so
`gecode-iris-conformance` sets `dist = false`, and a new crate with a binary needs the
same. Replace the build target with the host's target triple. `dist plan` without a
tag infers `vVERSION`; supply `--tag rust-vVERSION` to check the actual release
URLs. Distribution artifacts go into `target/distrib/` at the repository root.
`CARGO_TARGET_DIR` controls Cargo's compiled output separately. The `dist`
profile inherits `release` and enables thin LTO; ordinary `--release` and
benchmark builds keep their existing profile settings. Regenerate the workflow
with `dist generate` after changing the configuration. Keep the tag namespace
and `pr-run-mode = "skip"` in the configuration so regeneration preserves the
trigger restrictions.

## Performance

[`scripts/reader-benchmark.py`](../scripts/README.md#benchmark-the-readers)
measures preparation, reading, access and rendering of the live reader through
the programs of [`benches/reader`](benches/reader), beside the other languages
and the saved Iris 0.1 reader. [The reader
measurements](../docs/1.0-reader-performance.md) record the results.

The [pre-1.0 reader baseline](../docs/0.1-reader-baseline.md) adds deterministic
doubling DIMACS, uneven-job and catalog workloads, phase timings and process
memory measurements. It records the 0.1 source revision and how to rebuild it
after the reader has been replaced.

Run `cargo bench` to benchmark every case of the 1.0 format library, including
rejected inputs, parameters, selectors and catalogs. The Criterion suite parses reader specs and
loads inputs before timing; each iteration reads and drops its result. Input-byte
throughput tracks small-input regressions. Criterion is a dev-dependency only.

The reader prepares a flat execution plan when a reader spec loads. A repeat
containing one list dispatches directly to its descriptor and reuses frame-entry
handles for that active repeat. General expressions retain the ordinary
evaluator; the [core README](iris-core/README.md) describes the boundary. The CLI
comparison below includes preparation, input reading, validation, data
construction, summary rendering and process teardown.

The end-to-end acceptance comparison uses the [fixed-seed DIMACS
generator](benches/generate-dimacs.py), ordinary release binaries, buffered input,
and Hyperfine medians after two warm-ups and ten measured runs. Compare canonical
JSON before timing. The comparison reads the Iris 0.1 DIMACS reader, so run it
from a checkout of the saved revision `e32d9f308c9593116505843ef1f3cb432250cd56`
named in [gaps](../conformance/gaps/README.md). From the root of that checkout
(with Hyperfine on `PATH`):

```sh
bench_dir=/tmp/iris-performance
mkdir -p "$bench_dir"
export CARGO_TARGET_DIR="$bench_dir/target"
cargo build --manifest-path rust/Cargo.toml --release --locked -p gecode-iris-cli -p iris-driver --bins
scripts/gecode-reference.sh
eval "$(scripts/gecode-reference.sh --print-env)"
adapter=$(conformance/adapters/gecode/build.sh)
python3 -I rust/benches/generate-dimacs.py "$bench_dir/dimacs-100mb.cnf" \
  --bytes 100000000 --variables 100000 --seed 73013
spec_file="$PWD/formats/dimacs-cnf/dimacs-cnf.iris"
input_file="$bench_dir/dimacs-100mb.cnf"
"$CARGO_TARGET_DIR/release/iris-driver" read "$spec_file" "$input_file" \
  > "$bench_dir/rust.json"
"$adapter" read "$spec_file" "$input_file" > "$bench_dir/gecode.json"
cmp "$bench_dir/rust.json" "$bench_dir/gecode.json" && \
hyperfine --warmup 2 --runs 10 --output null --style basic \
  --export-json "$bench_dir/hyperfine.json" \
  "\"$CARGO_TARGET_DIR/release/iris\" read --summary \"$spec_file\" \"$input_file\"" \
  "\"$GECODE_REFERENCE_INSTANCE_TOOL\" -spec \"$spec_file\" -summary \"$input_file\""
```

Read medians from the exported wall-clock samples; Hyperfine's terminal table
reports means. The acceptance gate is Rust median ≤ Gecode median on the same
machine and input. [Gecode/gecode#270](https://github.com/Gecode/gecode/pull/270)
records the historical 1.40 s result; it is not a portable absolute threshold.

Measured 2026-11-02 on a MacBook Pro (MacBookPro18,4), Apple M1 Max,
10 cores (8 performance, 2 efficiency), 64 GiB RAM, arm64 macOS 27.0.1
(26A434). Rust 1.98.1 / LLVM 22.1.8, Apple Clang 21.0.0,
Python 3.15.1, Hyperfine 2.0.0. Gecode reference pin:
`599f977b7855dba2a1a5f67db1892722372067d3`. Rust baseline:
`f540ed2a3942747c141c7634074570fb218a00b9`; final runs include the local
rust-018 changes. Both use ordinary release builds.
The generator produced 4,724,402 clauses and 100,000,054 bytes including the
header, SHA-256
`e2d416ac60ce4d1096a48b21e7d04da3026569d269a91b69404f17a229f822bc`.
Python's random-library sequence is recorded for this interpreter version.

| Run | Rust median | Gecode median | Rust/Gecode |
|---|---:|---:|---:|
| Baseline, 10 samples each | 2.438004 s | 1.502599 s | 1.622525 |
| Final, 20 samples each | 1.500373 s | 1.515234 s | 0.990192 |
| Complete repeat, 20 samples each | 1.497005 s | 1.505805 s | 0.994156 |

The parity gate passes in both final comparisons. Hyperfine 2 executes commands
in blocks; each final invocation alternates Rust/Gecode/Rust/Gecode blocks,
with two warm-ups and ten measured runs per block. Each implementation's median
uses all 20 wall-clock samples. The first comparison retains a 2.135 s Rust
outlier; the complete repeat confirms the result. Canonical JSON matches both
the pinned adapter and the baseline before timing, and every measured command
exits successfully.

No task-owned build, test, profile or Criterion run overlaps these timings.
The first final run's endpoint snapshots contain no compiler or Gecode test
jobs. The repeat starts with an unrelated single-core Gecode test and finishes
after it exits. Earlier compiler bursts disrupted Criterion measurements;
the performance procedure waited for a usable window, with a 30-minute cap.
The 14 format-library inputs show no reproducible regression. An external
Criterion probe also alternates predecessor and candidate reads within each
sample to control for changing load. Reader specs, inputs and parameters stay
outside timing; both reads and result destruction are timed.

The raw Hyperfine output and samples, load snapshots, paired Criterion
results, generated input, JSON, profiles and temporary probes remain outside
Git; rerun the recipe above to reproduce them.

## Fuzzing

The separate [fuzz crate](fuzz/README.md) fuzzes the parser and the reader with
cargo-fuzz. It needs nightly Rust and keeps its own workspace and lockfile, so
the stable commands above never build it. From this directory:

```sh
python3 -I fuzz/seed-corpus.py
cargo +nightly fuzz run --sanitizer none parse -- -max_total_time=300 -max_len=8192 -timeout=60
cargo +nightly fuzz run --sanitizer none read -- -max_total_time=300 -max_len=8192 -timeout=60
cargo +nightly fmt --manifest-path fuzz/Cargo.toml -- --check
cargo +nightly clippy --manifest-path fuzz/Cargo.toml --all-targets --locked -- -D warnings
```

The script writes seed corpora from the conformance cases and formats. The
`parse` target checks byte-for-byte reconstruction; the `read` target splits
its input at the first NUL byte into a reader spec and data, then reads,
catalogs and renders. The [fuzz workflow](../.github/workflows/fuzz.yml) runs
each target for two minutes when `rust/`, the cases, or the formats change.
