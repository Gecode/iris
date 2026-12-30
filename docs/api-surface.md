# Public API of the Iris packages

[ADR 0025](adr/0025-public-contracts.md) sets the stability policy at
publication. The documented reading, data and error APIs, CLI commands,
machine output and public generated interfaces are stable then. This
includes Java's annotation processor contract. Decide builder stability
after real 1.0 trials in each language; no builder tier is assigned yet.
Interfaces can change freely before publication. The inventory below
describes the 0.1 packages. Section 6 separates the work needed for
1.0 from earlier proposals.

Iris 1.0 owes no compatibility to Iris 0.1 or to the 0.x packages
([ADR 0018](adr/0018-no-compatibility-requirement-for-1-0.md)), so the
proposals ask what each package should promise from 1.0.0 on, not what it
already promises.

The version reporting APIs now follow
[ADR 0019](adr/0019-reading-0-1-after-1-0.md): Rust exposes
`LanguageVersion::SUPPORTED`, `as_str()` and `FromStr`, Python exposes
`LANGUAGE_VERSION: str`, and TypeScript exposes `languageVersion(): string`.
C++ exposes `static constexpr std::string_view Spec::language_version() noexcept`,
and Java and Kotlin use `public static String Spec.languageVersion()`.
Design-019 follows the narrowed decision by centralizing reporting without
version arguments or stored per-spec versions. The native drivers use these
accessors for option validation, usage and JSON. An unsupported request answers
with the error document of `E-CALL-VERSION` and status 1 before loading files,
and names the requested and supported versions. All five APIs report `"1.0"`. Rust retains its typed parse
signatures and exhaustive version enum, whose one variant is now `V1_0`; the
0.1 variant `V0_1` was removed, a deliberate major API break.
The CLI protocol constant `PARSE_SUCCESS` becomes `parse_success()` with the
same output bytes. The [language decisions](1.0-triage.md) apply to the 1.0
target.

## 1. Status, scope and terms

Every count and line number was measured at commit `1d9c9e9`, with the
commands in [section 2](#2-method). They go stale as the code moves; rerun
the commands rather than trust the figures.

**Packages.** The published artifacts are:

- the ten crates on crates.io: `gecode-iris-syntax`, `gecode-iris-sema`,
  `gecode-iris-core`, `gecode-iris-gen`, `gecode-iris-macros`,
  `gecode-iris-build`, `gecode-iris` (the umbrella), `gecode-iris-conformance`,
  `gecode-iris-lsp` and `gecode-iris-cli`;
- `gecode-iris` on PyPI, imported as `gecode_iris`, with the `iris` console
  script;
- `gecode-iris` on npm;
- the C++ release archive, which installs the headers, the library, the
  CMake package `iris` and `iris.pc`;
- `dev.gecode:iris`, `dev.gecode:iris-kotlin` and `dev.gecode:iris-processor`
  on Maven Central. These are configured (`iris.published` in
  `java/build-logic`) but unreleased: the repository has no `java-v` tag.

The unpublished crates `iris-driver`, `iris-wasm`, `iris-js` and the fuzz
crate, the Python extension crate and the Java `iris-driver` module are
internal by construction and are not inventoried.

**Non-library surfaces.** Users also depend on the `iris` command line, the
JSON schemas in `spec/schema`, the conformance driver protocol, the code
that `iris gen` and `iris!` generate, the formatter's output and the
language server. [Section 3.8](#38-non-library-surfaces) covers them.

**Terms.** The report uses the terms of `CONTEXT.md`, and defines four of
its own:

- A **data API** is the part of a package that parses a reader spec, reads
  or catalogs input, and gives the data and errors: everything except
  builders, generators and tooling. Rust, Python, TypeScript, C++ and Java
  each have one; Kotlin extends Java's.
- A **view** is generated code that declares the typed handles of one
  reader spec: the output of `iris gen --lang L SPEC`, the fields of the
  value `iris!` returns, and the classes the annotation processor writes.
- The **annotation processor** is `dev.gecode:iris-processor`, which writes
  a view and a record for a reader spec named by `@IrisSpec` while javac
  compiles.
- A **stability tier** is one of three promises:
  - *Stable*: covered by semantic versioning from 1.0.0. A breaking change
    needs a new major version.
  - *Unstable*: usable, but only through an opt-in marker or feature, and it
    may break in a minor release.
  - *Internal*: not for users. It is hidden or removed from the public
    surface.

**Today's promise.** Only Rust states one. Its packages may break the API
in a minor 0.x release, and patch releases preserve it
([rust/README.md](../rust/README.md#api-stability)); cargo-semver-checks
reports breaks on every push and gates the crates.io release
([RELEASING.md](../RELEASING.md#public-api-changes)). The C++ library says
that every 0.x minor version may break the interface: its soname is
`libiris.so.0.1` (`cpp/CMakeLists.txt:80`) and its CMake version file
accepts only the same minor version (`cpp/CMakeLists.txt:121`). Python,
TypeScript and Java state nothing.

## 2. Method

Run each command from the repository root unless it says otherwise. Raw
line counts are `wc -l` over tracked files, with
`c(){ git ls-files "$@" | xargs cat | wc -l; }`.

**Rust items.** From `rust/`, with the pinned toolchain (1.99.1):

```sh
cargo doc --no-deps --locked --all-features -p CRATE
grep -o '<ul class="all-items">.*' target/doc/CRATE_NAME/all.html | grep -o '<li>' | wc -l
```

`CRATE_NAME` is the crate name with underscores. `all.html` lists every
public item a user can name, re-exports from other crates included, but not
methods or fields. The kinds of enum, the methods, the public fields and the
foreign types in signatures come from rustdoc JSON, made on nightly
(rustc 1.101.0-nightly 3e92e1a2d 2026-11-01, JSON format 61):

```sh
cargo +nightly rustdoc --locked -p CRATE --lib --all-features -- -Z unstable-options --output-format json
```

A throwaway script walked the JSON from the crate root through public
modules and re-exports, and counted the enums without `#[non_exhaustive]`,
the inherent public methods of reachable types, the public fields, and the
types from crates outside the workspace and the standard library that appear
in reachable signatures and fields. The script is not kept; the JSON format
changes between nightlies. Who uses each crate comes from
`git grep -l 'gecode_iris_CRATE\b' -- 'rust/*/src' python/src`.

**Python.** `git ls-files python/python` lists the package. After the
`python/` setup of `AGENTS.md`:
`.venv/bin/python -I -c "import gecode_iris as g, gecode_iris.build as b; print(g.__all__, len(b.__all__))"`
in `python/`.

**TypeScript.** The `exports` of `typescript/package.json`, and the
`export { ... }` lists of `typescript/src/index.ts` and
`typescript/src/build/index.ts`. A value export is a class, function or
constant; a type export is a type or interface.

**C++.** `git ls-files cpp/include | xargs wc -l`;
`grep -c IRIS_API cpp/include/iris/*.hpp`;
`grep -n 'namespace detail' cpp/include/iris/*.hpp`.

**Java and Kotlin.** The `module-info.java` files of `java/iris` and
`java/iris-kotlin`. Public top-level types per package: in
`java/iris/src/main/java`, list each package's own files with
`git ls-files PACKAGE | grep -E "^PACKAGE/[^/]+\.java$"` and count those
with a line starting `public `. Kotlin's public declarations:
`git grep -cE '^(public )?(inline |infix |operator )*(fun|class|data class|sealed|object|interface|val|annotation|enum class|value class|typealias)' java/iris-kotlin/src/main/kotlin`
(the module compiles in explicit API mode, so these are the declarations
marked `public`). `java/iris/src/test/java/dev/gecode/iris/ApiTest.java`
checks the module descriptor and that public signatures name only public
types; it was read, not run, for this report.

**Change cost.** For a commit, `git show --numstat --format= SHA` and a
table of path prefixes: `rust/iris-build`, `rust/iris-gen`,
`rust/iris-sema`, other `rust/`, `python`, `typescript`, `cpp`,
`java/iris-kotlin`, `java/iris-processor`, other `java/`, `docs`.

## 3. Inventory and proposal per package

The original proposals predate ADR 0025. Use that ADR for the accepted
guarantees and section 6 for implementation follow-ups. Each table groups
items by module or type group. "Used by" names the code
in this repository that depends on the group; an item used only by sibling
crates or bindings is a candidate for the internal tier.

### 3.1 Rust crates

The public items per crate, from `all.html`:

| Crate | Items | Kinds | Public methods | Public fields | Enums without `non_exhaustive` |
|---|---:|---|---:|---:|---|
| `gecode-iris-syntax` | 40 | 22 structs, 10 enums, 6 functions, 2 constants | 47 | 22 | 9 of 9 |
| `gecode-iris-sema` | 30 | 19 structs, 7 enums, 4 functions | 25 | 59 | 7 of 7 |
| `gecode-iris-core` | 56 | 14 structs, 26 enums, 6 traits, 4 functions, 1 type alias, 5 constants | 80 | 9 | 21 of 25; 19 of the 21 are uninhabited marker types |
| `gecode-iris-gen` | 40 | 13 structs, 21 enums, 1 trait, 5 functions | 5 | 28 | 19 of 21 |
| `gecode-iris-build` | 108 | 85 of its own and 23 re-exported from core's `handle` | 116 | 0 | 2 of 3, both uninhabited markers |
| `gecode-iris` | 166 | everything in core and build, and `iris!` | — | — | as core and build |
| `gecode-iris-conformance` | 53 | 29 structs, 13 enums, 10 functions, 1 constant, in 9 modules | 15 | 120 | 13 of 13 |
| `gecode-iris-lsp` | 2 | 2 functions | 0 | 0 | — |
| `gecode-iris-cli` | 10 | 7 functions, 1 struct, 1 enum, 1 constant | 0 | 2 | 1 of 1 |
| `gecode-iris-macros` | 2 | the procedural macros `iris` and `pattern` | — | — | — |

Methods, fields and enum kinds count the crate's own items. The rustdoc JSON
counts differ from `all.html` only by re-exports: syntax re-exports three
foreign items, core re-exports `LanguageVersion`, and cli re-exports
`render_error`.

**What the review's claims amount to.** The review of 2026-11-14 says the
crates expose "the syntax tree, the semantic model, the generator's
representation, exhaustive enums, and re-exported `rowan`, `serde_json`,
and `lsp_server` types". Checked against the JSON:

- The syntax tree, the semantic model and the generator's representation
  are public: `gecode-iris-syntax` exports `SyntaxNode` and its iterators
  (`rust/iris-syntax/src/lib.rs:23`), `gecode-iris-sema` exports its whole
  model module (`rust/iris-sema/src/lib.rs:17`) with 59 public fields, and
  `gecode-iris-gen` exports `program` and `view` (`rust/iris-gen/src/lib.rs:16`
  and `:20`).
- Re-exported foreign types: only `TextRange` and `TextSize` (from
  `text-size`, through `rowan`) and `rowan::WalkEvent`
  (`rust/iris-syntax/src/lib.rs:20`). `rowan` is pinned to `=0.16.1`
  (`rust/iris-syntax/Cargo.toml:22`). Since the Unreleased change in
  `rust/CHANGELOG.md`, `SyntaxNode`, `SyntaxToken` and `SyntaxElement` are
  the crate's own types, not rowan's.
- Foreign types that appear in signatures without being re-exported:
  `serde_json::Error` in `Data::to_json`, `Data::write_json` and
  `Error::to_json` (`rust/iris-core/src/json.rs:9`, `:16`, `:92`) and in
  `gecode_iris_cli::protocol` (`rust/iris-cli/src/protocol.rs:9`, `:38`,
  `:41`); `lsp_server::Connection` in `gecode_iris_lsp::run`
  (`rust/iris-lsp/src/lib.rs:19`).
- `TextRange` and `TextSize` reach the umbrella's stable candidates:
  `Error::spec_span`, `Error::spec_focus` and `Error::owner`
  (`rust/iris-core/src/error.rs:254`, `:260`, `:282`) and
  `UnsupportedFeature::range` (`rust/iris-core/src/lib.rs:322`). The review
  did not name this.
- Exhaustive enums: true for every enum of syntax, sema, conformance and
  cli, and for 19 of 21 in gen. In core, the only data-carrying enums
  without `#[non_exhaustive]` are `ErrorCode` and `Leaves`; `Failure`,
  `HostError`, `AccessError` and `ColumnError` have it. Two exhaustive enums
  matter for 1.0 in particular: `LanguageVersion` has one variant and no
  `#[non_exhaustive]` (`rust/iris-syntax/src/lib.rs:29`), so adding `V1_0`
  breaks every exhaustive match; and core's `ErrorCode` wraps sema's
  exhaustive `ErrorCode` (`rust/iris-core/src/error.rs:9`), so a new error
  code breaks the umbrella's API.

**Other facts that bear on the proposal.**

- The umbrella's API is core's: `pub use gecode_iris_core::*`
  (`rust/gecode-iris/src/lib.rs:35`), the `build` module (`:40`) and a
  hidden `__private` module for `iris!` (`:44`).
- Core's API reaches into sema and syntax: `Error::from_spec` takes a
  `gecode_iris_sema::Error` (`rust/iris-core/src/error.rs:167`),
  `ErrorCode::Spec` holds sema's `ErrorCode`, and `LanguageVersion`,
  `TextRange` and `TextSize` come from syntax. A stable umbrella therefore
  pins those parts of sema and syntax too, unless they are hidden.
- `Spec`, `Data`, `Instances`, `Catalog`, `Library`, `Error` and `Failure`
  are `Send` and `Sync` (`rust/gecode-iris/src/lib.rs:69`; checked by
  `rust/iris-core/tests/reader_api.rs:930`). One `Spec` serves reads on many
  threads at once. The Python binding holds one parsed `Spec`, which
  threads share (`python/src/spec.rs:27`).
- Builder plumbing sits in core's public API: `Spec::with_call_sites`,
  `Spec::call_sites` (`rust/iris-core/src/lib.rs:68`, `:75`) and
  `CallSites`, used only by `gecode-iris-build`. So does the CLI's summary
  renderer, `gecode_iris_core::summary`, used only by `iris read`.
- Who uses what. Syntax: sema, core, gen, macros, cli, lsp, wasm. Sema:
  core, gen, macros, cli, lsp, wasm. Gen: cli (`builder_code`,
  `view_code`, `Language`, `ViewError`) and macros (`rust_view`,
  `RustView`, `RustHandle`); nothing outside gen uses `program`, `view` or
  `lower`. Build: the umbrella. Conformance: cli. Cli: the Python
  extension (`run`) and `iris-driver` (`protocol`). Lsp: cli.

**Proposal.**

| Item | Where | Used by | Proposed tier | Marker or mechanism | Reason | Change needed before 1.0 (candidate) |
|---|---|---|---|---|---|---|
| `gecode-iris`: `Spec`, `Params`, `ParamName`, `ParamValue` | `rust/iris-core/src/lib.rs:26`, `:201` | all hosts | Stable | — | The reading API every guide teaches | Language-version entry point per design-018 |
| `gecode-iris`: `Data`, `Entry`, `Value`, `ValueRef`, `Leaves` | `rust/iris-core/src/value.rs:33` | all hosts | Stable | — | The data model of Specification chapter 3 | `#[non_exhaustive]` on `Leaves` if big integers add a leaf type |
| `gecode-iris`: `Error`, `ErrorCode`, `Location`, `InputSpan`, `CallSite` | `rust/iris-core/src/error.rs:9`, `:124` | all hosts | Stable | — | Error codes are stable by [ADR 0006](adr/0006-stable-error-codes.md) | `#[non_exhaustive]` on both `ErrorCode`s; replace `TextRange`/`TextSize` in `spec_span`, `spec_focus`, `owner` with Iris types or byte ranges; hide `Error::from_spec`; a `serde_json`-free error type for `to_json` |
| `gecode-iris`: `Failure`, `HostError`, `UnsupportedFeature`, `AccessError`, `ColumnError` | `rust/iris-core/src/lib.rs:297`, `:319` | all hosts | Stable | already `#[non_exhaustive]` except `UnsupportedFeature` | Separates language, host and access errors | `UnsupportedFeature::range` uses `TextRange` |
| `gecode-iris`: `handle` module (`Handle`, depth and value markers) | `rust/iris-core/src/handle.rs:391` | builder, views, `iris!` | Stable | — | Typed access is part of the data API in every language | none found |
| `gecode-iris`: `ReadOptions`, `CancellationToken` | `rust/iris-core/src/cancellation.rs:10`, `:20` | CLI, LSP | Stable | — | Host control of a read | Depends on design-015 (budgets) |
| `gecode-iris`: `LanguageVersion` | `rust/iris-syntax/src/lib.rs:29` | `Spec::parse_version` | Stable | `#[non_exhaustive]` | Needed to name 1.0 | Add `#[non_exhaustive]`; settle with design-018 |
| `gecode-iris`: `Spec::with_call_sites`, `Spec::call_sites`, `CallSites` | `rust/iris-core/src/lib.rs:68` | `gecode-iris-build` | Internal | `#[doc(hidden)]` | Builder plumbing | Hide |
| `gecode-iris`: `summary` module | `rust/iris-core/src/summary.rs:4` | `iris read` | Internal | move to the CLI, or `#[doc(hidden)]` | CLI rendering, not data access | Move or hide |
| `gecode-iris`: `iris!` | `rust/gecode-iris/src/lib.rs:44` | hosts | Stable for the `spec` field and the handle names and types; the expansion's other details internal | — | The handle names are the view contract of [section 3.8](#38-non-library-surfaces) | none found |
| `gecode-iris`: `build` module | `rust/gecode-iris/src/lib.rs:40` | hosts | See [section 5](#5-builders-and-generated-code) | a cargo feature | Builder choice | — |
| `gecode-iris-core` as a crate | — | umbrella, bindings | Internal, or stable only through the umbrella | crate documentation | Users are told to depend on `gecode-iris` | State it in the crate docs |
| `gecode-iris-syntax`: tree, `parse`, diagnostics, `Excerpt`, suggestions | `rust/iris-syntax/src/lib.rs:16`–`23` | sema, core, gen, macros, cli, lsp | Unstable | crate stays 0.x, or a feature | Tooling only; a 1.0 grammar will reshape it | Remove the `rowan` re-exports or keep the crate below 1.0 |
| `gecode-iris-syntax`: `format`, `format_range`, `FormatOptions` | `rust/iris-syntax/src/lib.rs:19` | cli, lsp, wasm | Unstable | as above | Formatter output may change in minor releases already | — |
| `gecode-iris-sema`: `analyze`, model, `render_*` | `rust/iris-sema/src/lib.rs:10`–`36` | core, gen, macros, cli, lsp | Internal or unstable | crate stays 0.x | Implementation detail of the reference; 59 public fields | — |
| `gecode-iris-gen`: `builder_code`, `view_code`, `Language`, `ViewError` | `rust/iris-gen/src/lib.rs:35`, `:111`, `:166` | cli | Unstable | crate stays 0.x | Only the CLI calls it | — |
| `gecode-iris-gen`: `program`, `view`, `lower`, `rust_view`, `RustView` | `rust/iris-gen/src/lib.rs:16`, `:20`, `:28`, `:186` | macros (`rust_view`) | Internal | `pub(crate)` or `#[doc(hidden)]` | No user, and the representation changes with every construct | Hide |
| `gecode-iris-macros` | `rust/iris-macros/src/lib.rs:30`, `:41` | umbrella, build | Internal | already reached through `__private` | Users call `iris!` and `pattern!` | none |
| `gecode-iris-conformance` | `rust/iris-conformance/src/lib.rs:2`–`10` | cli | Unstable | crate stays 0.x | The CLI's `iris conformance` is the user interface; 120 public fields | — |
| `gecode-iris-lsp`: `run`, `run_stdio` | `rust/iris-lsp/src/lib.rs:19`, `:24` | cli | Internal | crate documentation | The protocol is the API; `lsp_server::Connection` is foreign | Drop `run(Connection)` from the public API or keep the crate below 1.0 |
| `gecode-iris-cli`: `run` | `rust/iris-cli/src/command.rs:55` | Python extension | Internal | `#[doc(hidden)]` | The command line is the API | — |
| `gecode-iris-cli`: `protocol`, `check_spec`, `format_name`, `render_error` | `rust/iris-cli/src/lib.rs:4`–`42` | `iris-driver` | Internal | `#[doc(hidden)]` or move to `iris-driver` | Driver plumbing; exposes `serde_json::Error` | Hide or move |

One mechanism follows from the table: the crates that are not stable could
keep 0.x versions while `gecode-iris` goes to 1.0, as long as the umbrella
neither re-exports their types nor names them in stable signatures. Today
the umbrella names sema's `Error` and `ErrorCode` and syntax's
`LanguageVersion`, `TextRange` and `TextSize`.

### 3.2 Python

| Item | Where | Count |
|---|---|---|
| `gecode_iris.__all__`: `CallSite`, `Data`, `Entry`, `Error`, `Location`, `Spec`, `Value` | `python/python/gecode_iris/__init__.py:15` | 7 names |
| `gecode_iris.build.__all__` | `python/python/gecode_iris/build/__init__.py:125` | 78 names |
| `gecode_iris.build.gecode.__all__`: `INT_MAX`, `INT_MIN` | `python/python/gecode_iris/build/gecode.py:5` | 2 names |
| Stubs | `_native.pyi` (105 lines), `build/__init__.pyi` (1,448), `build/gecode.pyi` (8) | 3 files |
| Console script `iris` | `python/pyproject.toml:22` | the Rust command line |

The package has no budget or cancellation option and no language-version
argument. Since the Unreleased change in `python/CHANGELOG.md`, `Error`
carries `input_location`, `spec_location` and `context` as Rust does; the
review's D10 no longer holds. Two facts set Python apart:

- `Spec.read(str)` reads the file at that path; a `str` is never input text
  (`python/src/spec.rs:35`). `Spec.parse(str)` takes reader spec text.
  TypeScript and Java read a string as input text.
- The handle type `Field` lives in `gecode_iris.build`
  (`python/python/gecode_iris/build/__init__.pyi:192`), and
  `Data.__getitem__` accepts it (`_native.pyi:71`). In every other language
  the handle type belongs to the data API. A Python builder that is not
  stable would take the typed views with it unless `Field` moves.

| Item | Where | Used by | Proposed tier | Marker or mechanism | Reason | Change needed before 1.0 (candidate) |
|---|---|---|---|---|---|---|
| `Spec`, `Data`, `Entry`, `Value`, `Error`, `Location`, `CallSite` | `__init__.py:15`, `_native.pyi:13` | hosts | Stable | `__all__` | The data API | Language version per design-018 |
| `Field` and the other handle types | `build/__init__.pyi:192` | views, `data[handle]` | Stable | move to `gecode_iris` | Typed access is the data API | Move out of `build`, keep a re-export |
| `gecode_iris.build` (builder) | `build/__init__.py:125` | hosts | See [section 5](#5-builders-and-generated-code) | — | Builder choice | — |
| `gecode_iris.build.gecode` | `build/gecode.py:5` | builder users | Same tier as the builder | — | Host constants for the builder | Depends on the host-names design in design-014 |
| `Spec._parse_built`, `Spec._call_sites`, `_data_with_names`, modules starting with `_` | `_native.pyi:24`, `:26`, `:104` | the builder, tests | Internal | leading underscore (already) | Python's convention | none |
| `run_cli` in `gecode_iris._native` | `_native.pyi:101` | the console script | Internal | private module (already) | Plumbing | none |
| Console script `iris` | `pyproject.toml:22` | users | Same as the Rust CLI | — | The same command line | — |

### 3.3 TypeScript

The package has six entry points (`typescript/package.json`, `exports`):
`.`, `./inline` and `./manual` share the declarations of
`dist/index.d.ts`, and `./build`, `./build/inline` and `./build/manual`
share `dist/build/manual.d.ts`, which re-exports the main API and the
builder (`typescript/src/build/manual.ts`).

| Entry | Values | Types |
|---|---:|---:|
| `typescript/src/index.ts` | 5: `initialize`, `Spec`, `Data`, `IrisError`, `IrisInternalError` | 17 |
| `typescript/src/build/index.ts` | 60 | 36 |

The declarations are built with `stripInternal`
(`typescript/tsconfig.build.json:5`), so members tagged `@internal`, such
as `Data.fromTransfer` (`typescript/src/data.ts:60`) and `Spec.parseBuilt`
(`typescript/src/spec.ts:41`), are absent from the types but present at run
time. `ReadOptions` holds only `params` (`typescript/src/spec.ts:9`): no
cancellation, no language version. `Data.toJSON()` still returns a string
(`typescript/src/data.ts:181`), so `JSON.stringify(data)` encodes twice
(review D5).

| Item | Where | Used by | Proposed tier | Marker or mechanism | Reason | Change needed before 1.0 (candidate) |
|---|---|---|---|---|---|---|
| `Spec`, `Data`, `IrisError`, `IrisInternalError`, `initialize` and their types | `typescript/src/index.ts:3`–`16` | hosts | Stable | — | The data API | `Data.toJSON()` returns a JSON value or is renamed (D5); language version per design-018 |
| `Handle`, `HandleDepth`, `HandleValue`, `Presence`, `ViewOf`, `BigIntViewOf` | `typescript/src/index.ts:16` | views, builder | Stable | — | Typed access | none found |
| Entry points `.`, `./inline`, `./manual` | `typescript/package.json` | hosts | Stable | — | How runtimes load the module | none |
| `@internal` members | `data.ts:60`, `spec.ts:41`, `errors.ts:68`, `:80` | the builder | Internal | `stripInternal` (already) | Hidden from types | Optionally move behind a symbol so that plain JavaScript cannot call them |
| `gecode-iris/build` and its two variants | `typescript/src/build/index.ts` | hosts | See [section 5](#5-builders-and-generated-code) | the subpath already separates it | Builder choice | — |

### 3.4 C++

The install holds eight headers, 4,565 lines (`git ls-files cpp/include`):
`build.hpp` 2,848, `data.hpp` 701, `handle.hpp` 417, `params.hpp` 212,
`error.hpp` 208, `spec.hpp` 112, `export.hpp` 36 and `iris.hpp` 31. Of the
108 uses of the export macro `IRIS_API`, `build.hpp` has 49, `data.hpp` 30,
`spec.hpp` 13, `params.hpp` 12, `error.hpp` 2 and `handle.hpp` 2. Code in
`namespace detail` (in `error.hpp`, `data.hpp`, `params.hpp` and six blocks
of `build.hpp`) is internal by convention but visible to every includer.

The public API needs C++23: `std::expected` in `spec.hpp` and `build.hpp`,
and `target_compile_features(iris PUBLIC cxx_std_23)`
(`cpp/CMakeLists.txt:75`; review G3,
[ADR 0009](adr/0009-cpp23-and-java27-baselines.md)). The shared library is
built with hidden visibility (`cpp/CMakeLists.txt:91`). Since the review,
the library has gained flat access to rectangular arrays (`FlatArray`,
`cpp/include/iris/data.hpp:120`; G2 no longer holds) and typed handles for
catalogs (`99be32e`). It has no canonical JSON: only the driver writes it
(`cpp/driver/json.cpp`). It takes no language version: the driver accepts
`--version 0.1` and nothing else (`cpp/driver/driver.cpp:128`).

The promise has three parts that can differ:

- **Source compatibility** of everything outside `detail`: code that
  compiles against 1.0.0 compiles against 1.x.
- **ABI** of the shared library: today the soname changes with every minor
  version. A stable ABI would bind every exported class layout and inline
  function, including `ErrorDetails`, whose comment already relies on
  member order for positional initializers (`cpp/include/iris/error.hpp:104`).
- **`detail` namespaces**: never part of either promise.

| Item | Where | Used by | Proposed tier | Marker or mechanism | Reason | Change needed before 1.0 (candidate) |
|---|---|---|---|---|---|---|
| `Spec`, `Params`, `Data`, `ValueRef`, `FlatArray`, `narrow`, `Error`, `ErrorCode`, `ErrorDetails`, `Location`, `AccessError` | `spec.hpp:39`, `params.hpp:88`, `data.hpp:120`, `error.hpp:20`, `:148` | Gecode 7, hosts | Stable (source) | — | The data API Gecode 7 is built on | Canonical JSON on `Data` and `Error`; language version per design-019; C++23 decision |
| `iris::Field` and views | `handle.hpp:340` | views, builder | Stable (source) | — | Typed access | none found |
| ABI of `libiris.so` | `cpp/CMakeLists.txt:80` | packagers | Unstable within 1.x, or stable per major | soname per minor, as now | An ABI promise binds layouts | State the soname rule for 1.x |
| `detail` namespaces | `error.hpp:15`, `data.hpp:28`, `params.hpp:25`, `build.hpp:123` | the headers | Internal | documentation | Convention | State it in the README |
| `iris/build.hpp`, `iris::build` | `build.hpp:41` | hosts | See [section 5](#5-builders-and-generated-code) | separate header and namespace (already) | Builder choice | — |
| CMake package `iris`, target `iris::iris`, `iris.pc` | `cpp/CMakeLists.txt:121` | packagers | Stable | — | How consumers find the library | none |

### 3.5 Java

The module `dev.gecode.iris` exports `dev.gecode.iris` and
`dev.gecode.iris.build` (`java/iris/src/main/java/module-info.java:8`–`9`);
`ApiTest` asserts that every other package is under
`dev.gecode.iris.internal.` and that no export is qualified. The exported
package `dev.gecode.iris` has 24 public top-level types; `dev.gecode.iris.build`
has 61 public types in 77 files. Under `internal` are 52 files.

- `CanonicalJson` is internal (`java/iris/src/main/java/dev/gecode/iris/internal/read/CanonicalJson.java:10`),
  but the exported API offers canonical JSON through `Data.toJson()`
  (`Data.java:87`) and `IrisError.toJson()` (`IrisError.java:29`).
- Module encapsulation holds only on the module path. On the class path,
  the public classes of `dev.gecode.iris.internal` are reachable. The 0.1
  annotation processor depended on that; the 1.0 one uses the public API alone.
- A `Spec` is immutable and shared between threads. Work runs on a bounded
  pool, and an interrupted caller gets `CancellationException`
  (`Spec.java:29`–`34`); the review's D6 no longer holds.
- No method takes a language version, and no method parses a reader spec
  from a path.

The 1.0 library replaces most of these types. Its data API is `Spec`, `Data`,
the sealed `Value` and `Schema`, `Selector`, `InstanceKey`, `Instances`,
`Catalog` and `CatalogEntry`. `Library` supplies named constants to
`Spec.parse`. `ReadOptions` carries the parameters and an opt-in maximum of
work of one read, in place of overloads that take `Params`, and a stop at a
limit throws `ResourceStopException`, which is no `IrisException`
([ADR 0021](adr/0021-resource-limits.md)). `getInt` and `toIntArray` narrow to
`int`, and throw `NarrowingException` with the value and its path from the
root. `Entry`, `ValueType` and `Location` are gone. `Field` is a typed handle
that `Data.get` reads, `Spec.reader` makes a `RecordReader` into nested records,
whose components `@FieldPath` names, and `Param` is a typed parameter that
`Params.with` binds. `dev.gecode.iris.build` holds the handle classes, which
generated views name, beside the builder's statements, so the views need that
package even if the builder gets a weaker tier; [section 6.5](#65-java)
recommends to end that first. [The README](../java/README.md) describes the API.

| Item | Where | Used by | Proposed tier | Marker or mechanism | Reason | Change needed before 1.0 (candidate) |
|---|---|---|---|---|---|---|
| `Spec`, `Data`, `Entry`, `Value`, `ValueType`, `Params` | `dev/gecode/iris/Spec.java:36`, `Data.java:42`, `Params.java:23` | hosts | Stable | module export | The data API | Language version per design-019 |
| `IrisException`, `IrisError`, `ErrorCode`, `Location` | `IrisException.java:23`, `IrisError.java:9`, `ErrorCode.java:8` | hosts | Stable | — | Errors | none; `ErrorCode` can gain constants, and its Javadoc asks for a `default` branch |
| `Field`, `RecordReader` | `Field.java:17`, `RecordReader.java:35` | views, processor | Stable | — | Typed access and records | none found |
| `dev.gecode.iris.internal.*` | 52 files | the library | Internal | not exported (already) | — | none; the README says that class-path access is unsupported |
| `dev.gecode.iris.build` | 77 files | hosts, Kotlin DSL | See [section 5](#5-builders-and-generated-code) | separate exported package | Builder choice | — |

### 3.6 Kotlin

`dev.gecode.iris.kotlin` requires `dev.gecode.iris` transitively and
exports `dev.gecode.iris.kotlin` and `dev.gecode.iris.kotlin.build`
(`java/iris-kotlin/src/main/java/module-info.java:3`–`7`). The module
compiles in explicit API mode (`java/build-logic/src/main/kotlin/iris.kotlin-conventions.gradle.kts:15`),
so every public declaration says so. `checkDependencies` allows only the
Kotlin standard library and `dev.gecode:iris`.

The builder has 340 public top-level declarations in six files: the factories
of handles in `Handles.kt` (92) and of readers in `Readers.kt` (109), operators
and functions in `Expressions.kt` (110), openings of blocks in `Openings.kt`
(16), the receivers of blocks in `Scopes.kt` (6), and `irisBuilder`,
`irisSpec` and parameters in `Spec.kt` (7). It has no handle or reader class of
its own: signatures name those of `dev.gecode.iris.build`, so Kotlin's builder
cannot be more stable than Java's. Views need `Handles.kt` alone, whose factories
must therefore be as stable as views are, whatever the builder's tier. The
design is in [builders.md](builders.md#kotlin).

The data extensions are 33 declarations in six files: access and
kinds in `Access.kt` and `Kinds.kt`, bulk conversions and sequences in
`Extensions.kt`, `tagAs` and destructuring in `Variants.kt`, delegated
properties and `Schema.decimalPlaces` in `Properties.kt`, and `Map.toParams`,
`Library.with(String, Int)` and the components of `CatalogEntry` in
`Operations.kt`. `Map.toParams` keeps its signature. `Data.asSequence` gives
pairs, since `Entry` is gone. [The README](../java/iris-kotlin/README.md) lists
them, names what callers use from Java directly and states the contract, and
`ApiTest` pins their signatures. [Section 6.6](#66-kotlin) gives the evidence.
The first row of the table below is of 0.1.

| Item | Where | Used by | Proposed tier | Marker or mechanism | Reason | Change needed before 1.0 (candidate) |
|---|---|---|---|---|---|---|
| Data extensions: `Value.get`, `toIntArray`, `toLongArray`, `toDoubleArray`, `asSequence`, `leaves`, `Data.asSequence`, `Map.toParams` | `Extensions.kt:16`–`80` | hosts | Stable | — | Thin and follows the Java data API | none found |
| `dev.gecode.iris.kotlin.build` | 6 files | hosts, views (`Handles.kt`) | Decide after Kotlin trials, see [section 5](#5-builders-and-generated-code) | `@RequiresOptIn` if unstable | It sits on the Java builder | — |

### 3.7 The annotation processor

For Iris 1.0 the annotation has a second member, `libraries`, which names library
declarations, the handles are named after result paths, and the record nests a
record class for each record field. The text and table below are of 0.1.

`dev.gecode:iris-processor` is an automatic module,
`dev.gecode.iris.processor` (`java/iris-processor/build.gradle.kts:18`),
with two public types: the annotation `@IrisSpec`, kept only in source
(`IrisSpec.java:43`–`46`), and `IrisSpecProcessor`, registered as a service.
Its promise is less the annotation than what it writes: for a type
`Jobshop`, the classes `JobshopHandles` (the `Spec`, one typed handle per
entry named as `iris gen --lang java` names it, and a `RecordReader`) and
`JobshopData` (a record with one component per entry), and the option
`iris.root`. `:iris-views:test` compares its handles with the CLI's.

| Item | Where | Used by | Proposed tier | Marker or mechanism | Reason | Change needed before 1.0 (candidate) |
|---|---|---|---|---|---|---|
| `@IrisSpec` and the option `iris.root` | `IrisSpec.java:46` | hosts | Stable at publication | — | The annotation alone is small | none |
| Names and types of the generated handles and record components | `Generator.java` | hosts | Same tier as views ([section 3.8](#38-non-library-surfaces)) | — | User code names them | none found |
| Layout and helpers of the generated classes | `Generator.java`, `Layout.java` | — | Internal | documentation | Users should not depend on them | none; the README states it |
| Use of the library's internal packages | `build.gradle.kts` | the processor | Internal | — | Ties the processor's version to the library's | Publish both with one version, as now |

### 3.8 Non-library surfaces

| Item | Where | Used by | Proposed tier | Marker or mechanism | Reason | Change needed before 1.0 (candidate) |
|---|---|---|---|---|---|---|
| `iris` commands `read`, `list`, `check`, `fmt`, `lsp`, `gen`, `conformance`, `completions`, `man-pages`, their options and exit statuses (0, 1, 2) | `rust/iris-cli/src/command.rs:28` | users, scripts, the Python console script | Stable for commands, options and exit statuses; human output not | `rust/iris-cli/README.md` documents them all | Scripts depend on them | Question 19 of [1.0-open-questions.md](1.0-open-questions.md): a stop under `--error-format json` |
| `--error-format json` and `read --json` | `rust/iris-cli/README.md` | scripts | Stable | the schemas | They print the canonical documents | none |
| `spec/schema/data.schema.json`, `error.schema.json` | `spec/schema` | every implementation, tools | Stable per language version | — | Canonical JSON is the contract ([ADR 0005](adr/0005-conformance-and-canonical-json.md)) | none |
| `spec/schema/case.schema.json` and the case format | `spec/schema`, [conformance/README.md](../conformance/README.md) | implementers | Stable per suite version | the suite version of [ADR 0020](adr/0020-conformance-cases-and-error-codes-across-versions.md) (Accepted) | Implementers depend on it | Build the suite manifest, version and archive |
| Driver protocol: `parse`, `read`, `read_all`, `catalog` and `dzn` with `--params`, `--library`, `--selector`, `--format` and `--version`, exit statuses 0 to 3 and the stop document | [conformance/README.md](../conformance/README.md#driver-protocol), [PLAN.md §7.2](../PLAN.md#72-runner-and-driver-protocol) | implementers, the Gecode adapter | Stable | — | Every driver implements it | none; `iris-driver`'s `cli` test pins it |
| Views: handle names, value types, depths and presence that `iris gen --lang L` prints, `iris!` returns and the processor writes | `rust/iris-gen/src/lib.rs:166` | hosts | Stable for names and types; layout not | — | User code names the handles | Name the presence rules in the Specification or the API docs, since they change handle types (`a283ea6`) |
| Builder programs that `iris gen builder` prints | `rust/iris-gen/src/lib.rs:111` | the round-trip tests | Decide after each language’s 1.0 builder trial | documentation | Depends on the builder contract; source formatting is an implementation choice | — |
| Formatter output | `rust/iris-syntax/src/lib.rs:19` | `iris fmt`, editors | Changes only in minor releases, as now | changelog | [rust/README.md](../rust/README.md#api-stability) already says so | none |
| Language server: `iris lsp`, its capabilities and the `# iris: sample` directive comment | `rust/iris-lsp/src/server.rs:119`, `rust/iris-lsp/README.md` | editors, the JetBrains plugin | Stable for the command and the directive; capabilities additive | — | Editors and reader specs depend on them | none found |

## 4. Cross-language contract

The five data APIs implement one language, and the conformance suite tests
them against one set of cases. Nothing yet says which operations each
must offer, or which guarantees they share. The table records what each
offers today; "none" means the operation does not exist in that API.

| Operation or guarantee | Rust | Python | TypeScript | C++ | Java | Today's differences |
|---|---|---|---|---|---|---|
| Parse a reader spec from text or bytes, with an origin | `Spec::parse(&[u8], &str)` returns `Result<Spec, Failure>`, `rust/iris-core/src/lib.rs:35` | `Spec.parse(str \| bytes, origin)` raises `Error`, `_native.pyi:20` | `Spec.parse(string \| Uint8Array, origin)` throws `IrisError`, `spec.ts:33` | `Spec::parse(string_view, origin, memory)` throws `Error`; `try_parse` returns `std::expected`, `spec.hpp:43`, `:47` | `Spec.parse(byte[] \| String [, origin])` throws `IrisException`, `Spec.java:83`–`118` | Result, exception or `expected`; C++ alone takes an allocator |
| Parse a reader spec from a path | none | `Spec.load`, `_native.pyi:28` | none (no file system in the API) | `Spec::load`, `try_load`, `spec.hpp:53`, `:57` | none | Only Python and C++ |
| Name a language version | `Spec::parse_version` with `LanguageVersion` (one variant), `lib.rs:39` | none | none | none | none | design-018 and design-019; [ADR 0019](adr/0019-reading-0-1-after-1-0.md) (Accepted) makes asking for an unknown version a usage error |
| Read input from bytes or text, with params | `read`, `lib.rs:89`; `read_with_options`, `:93` | `read(bytes, params, origin=)`, `_native.pyi:31` | `read(input, origin, options)`, `spec.ts:49` | `read_text`, `try_read_text`, `spec.hpp:71`, `:79` | `read(byte[] \| String, origin, params)`, `Spec.java:164`–`228` | A Python `str` is a path, a TypeScript or Java string is text |
| Read input from a path | `read_path`, `lib.rs:178` | `read(str \| PathLike)` | none | `read(path)`, `try_read`, `spec.hpp:67`, `:76` | `read(Path)`, `Spec.java:240` | TypeScript has none |
| Catalog | `catalog`, `catalog_path`, `lib.rs:128`, `:137` | `catalog`, `_native.pyi:40` | `catalog`, `spec.ts:54` | `catalog`, `catalog_text` and `try_` forms, `spec.hpp:86`–`101` | `catalog` overloads, `Spec.java:270`–`362` | Rust has no catalog with options |
| Params | `Params` with `set(name, value)` for strings and numbers, `lib.rs:201` | `Mapping[str, str]` | `Params`: a record or pairs of strings, `spec.ts:7` | `Params`, typed setters and handle setters, `params.hpp:88` | `Params.of`, `with`, `Params.java:23`–`65` | All end as string pairs; Rust and C++ format numbers for the caller |
| Entries in definition order, with name, value type and depth | `Data::entries`, `value.rs:168` | `Data.entries` of `Entry(name, value_type, depth)`, `_native.pyi:65` | `Data.entries` of `Entry`, `data.ts:41` | `Data::size`, `name(i)`, `value(i)`, `data.hpp:560`–`564` | `Data.entries`, `Data.java:42` | — |
| Access by name and path | `Data::value(name, path)`, `int`, `ints`, `value.rs:171`–`182` | `data[name]` (whole value), `ints(name, *path)`, `_native.pyi:69`, `:76` | `int`, `float`, `string`, `ints`, `value(name, path)`, `data.ts:85`–`134` | `at`, `integer`, `number`, `text`, `ints`, `floats`, `data.hpp:579`–`598` | `Data.get(name)`, `Value.get(i)`, `Value.java:42` | Python copies a whole value into Python objects |
| Rectangular numeric arrays as one sequence | `Value::leaves` (row-major leaves, no shape check), `value.rs:258` | `array()` gives a numpy array when numpy is present and the array is rectangular, `_native.pyi:79` | one row only: `ints`, `bigInts`, `data.ts:107`, `:115` | `flat_ints<D>`, `flat_floats<D>` with extents, `data.hpp:120` | one row only: `longs`, `doubles`, `Value.java:221`, `:227` | [Idea entry](1.0-ideas.md#give-every-implementation-flat-access-to-rectangular-numeric-arrays) |
| Checked narrowing of integers | none | not needed | none | `narrow<T>` for values, spans and flat arrays, with the value, its indices and the call site in the error, `data.hpp:403` | `Value.ints()` narrows a one-dimensional array with `Math.toIntExact`, whose error names neither the index nor the entry, `Value.java:86`; Kotlin's `Value.toIntArray()`, `Extensions.kt:24`. In 1.0 `getInt` and `toIntArray` throw `NarrowingException` with the value and its path, and Kotlin shares them | [Idea entry](1.0-ideas.md#give-every-implementation-checked-integer-narrowing-where-it-applies) |
| Typed handles | `Handle`, `Data::get`, `handle.rs:391`, `:417` | `Field`, `data[field]`, in `gecode_iris.build` | `Handle`, `data.get`, `handle.ts:23`, `data.ts:150` | `iris::Field`, `data.get`, `handle.hpp:340` | `Field`, `Data.get(Field)`, `Field.java:17`; records through `RecordReader`, `RecordReader.java:35` | Java alone reads records; Python's handle type is in the builder module |
| Integers | `i64` | `int` | `number` from −(2^53−1) to 2^53−1, throwing outside it, or `bigint` through `bigInt` and `bigInts` | `std::int64_t` | `long` | Big integers depend on design-014 ([ADR 0014](adr/0014-integers-beyond-64-bits.md)) |
| Canonical JSON of data | `Data::to_json` returns bytes and a `serde_json::Error`, `json.rs:9` | `to_json() -> str`, `_native.pyi:89` | `toJSON(): string`, `data.ts:181` (D5) | none in the library | `Data.toJson()`, `Data.java:87` | C++ has none; TypeScript's name collides with `JSON.stringify` |
| Canonical JSON of an error | `Error::to_json`, `json.rs:92` | `Error.to_json()`, `_error.py:109` | `IrisError.toJSON()`, `errors.ts:98` | none in the library | `IrisError.toJson()`, `IrisError.java:29` | C++ has none |
| dzn | `Data::to_dzn`, `write_dzn`, `dzn.rs:26`, `:35` | `to_dzn()`, `_native.pyi:92` | `toDzn()`, `data.ts:191` | `Data::dzn()`, `data.hpp:576` | `Data.toDzn()`, `Data.java:100` | — |
| Errors: code, message, input location, reader spec location, context, record path, call site | `Error` with `code` and accessors, `error.rs:124`–`286`; `Failure` separates host and unsupported failures, `lib.rs:297` | `Error` with the same fields; host failures raise built-in exceptions, `_error.py` | `IrisError`, `errors.ts:20`; `IrisInternalError` | `Error` with `ErrorDetails`, `error.hpp:104`, `:148`; files throw `std::system_error` | `IrisException` with a sealed `IrisError`, `IrisException.java:23` | Error codes are an enum in Rust, C++ and Java and a string in Python and TypeScript |
| Budgets and cancellation | Budgets fixed by Specification §10; `ReadOptions` with a `CancellationToken`, reads only, `cancellation.rs:20` | budgets fixed; no cancellation | budgets fixed; no cancellation | budgets fixed; no cancellation | budgets fixed; interruption cancels, `Spec.java:31` | design-015 decides whether budgets are language semantics |
| Concurrency | `Spec`, `Data` and the results are `Send` and `Sync`; one `Spec` serves many threads | one `Spec` shared between threads, `python/src/spec.rs:27` | single-threaded; a `Spec` is disposable, `spec.ts:58` | threads read with one `Spec` at once, `spec.hpp:25`; tested under TSan | a `Spec` is immutable and shared, `Spec.java:29` | TypeScript is the exception |

**Operations to propose for every data API.** The rows of the table
fall into two groups. An API offers each required operation, in its own
spelling; an optional one is the host's choice.

| Operation | Proposed | Gap today |
|---|---|---|
| Parse a reader spec from text or bytes, with an origin | required | none |
| Name the language version of a reader spec | required | only Rust; design-018 and design-019 decide how |
| Read input from text or bytes, with params | required | none |
| Catalog the instances of input, with params | required | none |
| Set params by name | required | none |
| List entries in definition order, with name, value type and depth | required | none |
| Access a value by entry name and path | required | none |
| Read through typed handles | required | none; Python's handle type sits in the builder module |
| Integers across the full range the language allows | required | TypeScript's `number` accessors stop at 2^53−1 and need `bigInt`; the range itself is design-014's |
| Canonical JSON of data and of an error | required | C++ has none |
| dzn of data | required | none |
| Errors with code, message, input location, reader spec location, context, record path and call site | required | none in the fields; error codes are an enum in three APIs and a string in two |
| Parse a reader spec from a path, read or catalog a path | optional | TypeScript has none, by design |
| Rectangular numeric arrays as one sequence | optional | Rust, TypeScript and Java ([idea entry](1.0-ideas.md#give-every-implementation-flat-access-to-rectangular-numeric-arrays)) |
| Checked narrowing of integers | optional, where the host has narrower integer types | Rust and TypeScript have none; Java's names neither the index nor the entry ([idea entry](1.0-ideas.md#give-every-implementation-checked-integer-narrowing-where-it-applies)) |
| Records read through a reader | optional | only Java |
| Cancellation | optional | only Rust and Java; design-015 decides whether budgets are language semantics |

**Guarantees to propose for every data API.**

1. It passes the conformance suite of its language version with no
   exemptions, through a driver that speaks the protocol of
   [section 3.8](#38-non-library-surfaces).
2. Data equality is canonical JSON equality
   ([ADR 0005](adr/0005-conformance-and-canonical-json.md)), and each API
   can produce the canonical document for data and for errors. C++ cannot
   today.
3. Errors compare by code and location; message wording is not normative
   ([ADR 0006](adr/0006-stable-error-codes.md), and ADR 0020 for how codes
   evolve across versions). New codes can appear in a minor release, so a
   typed code is open: `#[non_exhaustive]` in Rust, a documented rule for
   Java's enum and C++'s `enum class`.
4. Entries come in definition order, and output is deterministic.
5. Strings are UTF-8 ([ADR 0011](adr/0011-utf8-strings.md)).
6. Only the path variants touch the file system.
7. One parsed reader spec serves any number of reads, and the API states
   whether threads can share it.
8. Each API names a language version in the way design-018 and design-019
   settle.
9. Typed handles carry name, value type, depth and presence, and reading
   through one cannot fail on a name or a type
   ([builders.md](builders.md)).

**Where variation is intended.** Overloads or default arguments, exceptions
or results, host collections (numpy, typed arrays, records, spans), and the
host's resource controls (allocators in C++, interruption in Java,
disposal in TypeScript) are each language's own. The contract fixes the
operations and the guarantees, not the spelling.

## 5. Builders and generated code

The builders and the processor are the largest part of the surface and the
one most exposed to language change. A builder prints Iris text and parses
it with the ordinary `Spec::parse`, with one builder construct for each
syntax construct ([PLAN.md §8.15](../PLAN.md#815-spec-builders)), so every
change to the language's syntax changes every builder.

### 5.1 What exists

The figures of this section are of the 0.1 builders.

| Part | Rust | Python | TypeScript | C++ | Java | Kotlin |
|---|---:|---:|---:|---:|---:|---:|
| Builder library, lines | 5,017 | 5,610 | 4,961 | 5,431 | 6,229 | 1,353 |
| Generator backend, lines | 2,394 | 2,534 | 3,162 | 3,180 | 2,657 | 2,930 |
| Format builders, lines (6 formats) | 451 | 411 | 353 | 583 | 521 | 485 |
| Released | rust-v0.1.0 | python-v0.1.0 | typescript-v0.1.0 | cpp-v0.1.0 | no | no |

The commands: `c rust/iris-build/src`; `c 'python/python/gecode_iris/build/*'`
(the 1,456 lines of stubs included); `c 'typescript/src/build/*'`;
`c cpp/include/iris/build.hpp $(git ls-files cpp/src/builder)`;
`c 'java/iris/src/main/java/dev/gecode/iris/build/*'`;
`c 'java/iris-kotlin/src/main/kotlin/dev/gecode/iris/kotlin/build/*'`; for
each backend `c rust/iris-gen/src/L.rs "rust/iris-gen/src/L/*"`. The format
builders exclude `.out` files. The six libraries total 28,601 lines; the
generator is 18,452 lines, of which 1,595 are shared (`lib.rs`, `lower.rs`,
`program.rs`, `view.rs`); the processor adds 1,553. The review's "about
18,000 lines" for the builders does not match these raw counts, which
include stubs, headers and documentation comments; its generator figure
matches.

The generator's representation has 27 statement events
(`rust/iris-gen/src/program.rs:79`), 4 type forms (`:227`) and 7 built-in
functions (`:295`). With about 38 constructs, a builder library averages
130 to 165 lines per construct and a generator backend 63 to 84, before
tests. The averages hide a wide spread: `sections` and `repeat` take far
more than a comment.

### 5.2 What changes cost: evidence

No language feature has been added since the builders exist, because all
six were written after 0.1 froze. Cross-builder fixes and the rollouts
stand in:

| Commit | Change | Files | Lines added and removed | Where |
|---|---|---:|---|---|
| `de30af1` | A parameter keeps depth 0 from a scalar default, in every builder | 20 | +392 −27 | Rust builder 79, Python 52, TypeScript 75, Java 81, Kotlin tests 55, generator 10, CLI and tests 38, docs 2 |
| `29c719b` | The same rule in C++, and the round trip on MSVC | 17 | +345 −54 | C++ 158, generator 85, other Rust 57, docs, site and CI 45 |
| `65f723e` | One builder check in three builders | 6 | +78 −3 | Rust 23, Python 25, TypeScript 30 |
| `a283ea6` | An entry that an `if` defines on every path gets a required handle | 14 | +739 −32 | sema 336 (with tests), Java's own output entries 326, C++ 13, Rust tests 34, changelogs and docs |
| `f632204`, `2421ef4`, `16b4b20`, `07e0340`, `421a9c9` | A whole builder library with tests | 33–82 | +8,225 to +8,925 each | Rust, Python, TypeScript, C++, Java |
| `0c84573`, `f54d385`, `15d711e`, `2aec172`, `08a1d09` | A generator backend and its round trip | 20–44 | +3,474 to +6,875 each | Rust, Python, TypeScript, C++, Java |
| `03a058a` | The Kotlin DSL and its generator backend | 40 | +6,119 −57 | Kotlin 2,179, generator 3,413, Java 155 |
| `3466498`, `f052d4c`, `95e2738`, `70bb3d9`, `3fac7fd` | Views and format builders per language | 25–116 | +1,385 to +5,422 each | `3fac7fd` includes the processor, 1,561 |

`a283ea6` shows a cost the builders do not cause but views share: a rule
about which entries are present changed handle types in every language.
For Rust, Python and TypeScript the views follow `gecode-iris-sema`
automatically; Java computes output entries again in its own
`OutputEntries` (771 lines, against 273 in `rust/iris-sema/src/output.rs`),
and the processor uses Java's.

### 5.3 The unit of a language change

For each host language, a change to the language's syntax touches:

- the builder library: API, printer and builder checks;
- its tests: behavior, the parity test (`python/tests/test_build_parity.py`
  fails when a Rust builder test has no Python counterpart), type tests and
  compile-fail snapshots;
- the generator backend's builder half and its `*_backend` test;
- for Kotlin, the DSL over the Java builder;
- the round-trip run, guide examples and `docs/builders.md`;
- format builders that use the construct.

A new value type or presence rule adds the handle types, the view printers
in six languages, `iris!`, Java's `OutputEntries`, the processor and its
records, and each data API.

### 5.4 Worked estimates

The estimates are ranges, in lines added or changed across the six builder
languages and the generator, derived from sections 5.1 to 5.3. They exclude
the reader itself in Rust, C++ and Java, which a language change costs
under every choice, and the Specification and conformance cases.

| Change | Per language | Generator and shared | Total, stable | Unstable | Internal |
|---|---|---|---|---|---|
| A new built-in function, such as a comparison for big integers | 20–80 lines in 2–5 files (an expression helper, its signature and a test; `distinct` touches 1–5 files per builder) | 30–120 lines; `distinct` appears in 14 generator files | 150–600 | same work; a language may follow later | lowering only, or Rust alone: 30–200 |
| A statement change, such as ADR 0013's raw lines or ADR 0015's line-local reads | 100–400 lines: a statement method, printer, checks, type tests | 50–150 per backend and lowering | 1,000–3,000 in 40–70 files | same work; may lag; no major version | 15–25 % of stable |
| Earlier variant sketch, before [ADR 0012](adr/0012-variant-types.md) adopted tagged records | 400–1,200 lines, comparable to `sections` and `if` together | 150–400 per backend; presence rules in sema and Java's `OutputEntries`, 300–700 each (`a283ea6`) | 4,000–10,000 | same work; may lag | Rust builder and lowering: 1,000–2,500 |
| Earlier big-integer sketch with digit arrays and radix options, superseded by [ADR 0014](adr/0014-integers-beyond-64-bits.md) | 60–250 lines | 30–100 per backend | 800–2,500 | same work; may lag | 150–600 |
| Big integers as a separate value type ([idea entry](1.0-ideas.md#support-big-integers-as-a-separate-type)) | builder as above, plus a handle value kind: 160–550 | view printers in six languages, `iris!`, processor records; plus the data APIs, canonical JSON, the schema and dzn in five implementations, 300–1,000 each | 5,000–12,000 | the builder part may lag; the data API part is stable whatever the builder tier | the builder part shrinks; the data API part stays |

These estimates compare uniform policies. Apply the trade-off separately
to each builder after its trial.

- **Stable.** A stable builder carries the construct in the release that
  adds it. Removing or reshaping a construct requires a major version. The cost above is paid at once.
- **Unstable.** The work is the same in the end, but a builder may follow
  in a later minor release, and a builder construct can change without a
  major version. Users of the builder accept breakage in minor releases.
- **Internal.** Builders exist only as test machinery, or Rust's alone stays
  public. A language change costs the lowering and the builder that
  remains. Views are not builders: their handle types belong to the data
  APIs and stay under the data APIs' tier.

**One-time costs.**

- Introducing markers: a cargo feature on `gecode-iris` for `build` (a few
  lines in `Cargo.toml` and `lib.rs`, with documentation and feature-gated
  tests); a documented provisional status for `gecode_iris.build`, or an
  import-time warning; `@experimental` TSDoc on `gecode-iris/build`; an
  `iris::experimental` namespace or a documented exclusion of
  `iris/build.hpp`; an `@Experimental` annotation in `dev.gecode.iris` or a
  separate artifact for `dev.gecode.iris.build`; a `@RequiresOptIn`
  annotation on the public declarations of the Kotlin DSL other than the
  factories of handles, which views use. Moving
  Python's `Field` into the data API comes first in any case.
- Dropping a released builder: users of the Rust, Python, TypeScript and
  C++ 0.1.0 builders keep the text their builder prints as a `.iris` file
  and read it through a view. The text is Iris 0.1, so it needs the same
  conversion to 1.0 as every other reader spec; ADR 0018 allows both.

### 5.5 Markers per language

How a builder could mark an experimental API after its trial. None is in
use for this purpose yet; the precedents are named.

| Language | Options | Precedent in the repository |
|---|---|---|
| Rust | an `unstable-build` cargo feature; `#[doc(hidden)]`; keeping a crate below 1.0 | `__private` modules (`rust/iris-build/src/lib.rs:101`); the semver workflow already checks with all features and with the defaults |
| Python | a documented provisional module; `FutureWarning` on import; an `_experimental` path | leading underscores |
| TypeScript | TSDoc `@experimental`; the separate `./build` subpath | `@internal` with `stripInternal` |
| C++ | `iris::experimental`; a macro the includer must define; the separate header | `namespace detail` |
| Java | an `@Experimental` annotation; a separate artifact; a non-exported package | `dev.gecode.iris.internal` |
| Kotlin | `@RequiresOptIn` | — |

## 6. Implementation follow-ups for 1.0

Use [ADR 0025](adr/0025-public-contracts.md) for the guarantees and the
[data interface](../spec/1.0/data.md#the-interface) for the operations
that callers need.

1. **Document package boundaries.** State the stable reading, data, typed
   access and error surface in each package's API documentation and release
   policy. Identify internal tooling and plumbing, including published Rust
   implementation crates. State C++ source and ABI promises separately and
   exclude `detail` from the public contract.
2. **Complete the data and reading contracts.** Implement and document the
   adopted 1.0 operations and host types: preparation, whole-file validation,
   read, read-all, catalog, index and key selection, owned results, records,
   projections, matrices, bulk access, checked narrowing, exact bigint
   and presence guarantees. State access failure, lifetime and thread-sharing
   rules in each host API. Recheck the 0.1 gaps in section 4 against the
   1.0 design.
3. **Keep structured errors extensible.** Apply ADR 0020's additive code
   policy to Rust's error-code enums and document it for Java and C++.
   Cover structured locations, field paths and failures; message wording
   and excerpts can evolve. Retain the settled language-version decisions.
4. **Cover CLI and machine contracts.** Document and check command names,
   options, exit statuses, versioned schemas and the driver protocol against
   1.0. Provide canonical data and error output in C++ and correct
   TypeScript's `Data.toJSON()` for the adopted JSON contract. Check machine
   output separately from human presentation.
5. **Check generated clients.** For unchanged reader specs and library
   declarations, cover public names, types, nesting and presence in all
   `iris gen` views, Rust's `iris!` and Java's processor. Include `@IrisSpec`,
   `iris.root`, generated handles, record components and accessors. Compile
   or type-check a hand-written client with explicit names and types.
   Deriving the client from the generator's output can hide a breaking
   rename. Layout and helpers remain implementation choices.
6. **Trial builders before assigning tiers.** Exercise each language's 1.0
   builder with real formats: construction, typed use, diagnostics and
   generated examples. Then record each language's stability decision and
   any opt-in mechanism before publishing that builder. Kotlin needs its
   own trial even though it wraps Java. Data and generated public interfaces
   retain their guarantees regardless of the builder's tier.

**Optional implementation suggestions from the inventory.** Replacing Rust's
foreign error types with Iris types, hiding call-site and generator plumbing,
moving Python handles out of `gecode_iris.build` and changing Python's path
convention are possible ways to improve the API. Evaluate them against the
adopted contracts and real use. ADR 0025 leaves these changes, crate versions,
markers and API spellings open. Document the public contract of each
stable data or handle type independently of the builder's eventual tier.

### 6.1 Python

The state of the follow-ups for `gecode_iris`, as of task v1-007. The
builder's tier is not decided here; task v1-013 decides it.

| Follow-up | State | Evidence |
|---|---|---|
| 1. Package boundaries | Documented: stable, not covered and internal names, copies, lifetimes and threads | `python/README.md`, section "Public API and stability" |
| 2. Data and reading contracts | Covered through the public API, including whole-file validation of a selected read, files of no instances, int keys against indices, digit-string keys, repeated keys, and failures under a library-bounded spec | `python/tests/test_data.py`, `test_bulk.py`, `test_spec.py`, `test_limits.py`, `test_error.py`, `test_handles.py` |
| 3. Structured errors | `code` is a string from the Rust reader, so new codes are additive; paths, spans and locations are tested | `python/tests/test_error.py` |
| 4. CLI and machine contracts | The `iris` script is the Rust command line, compared with its recordings | `python/tests/test_cli.py`, `test_conformance.py` |
| 5. Generated clients | A hand-written client type-checks and reads fresh views with explicit names and types | `python/release-check/`, the `client` job of `.github/workflows/python.yml` |
| 6. Builder trial | Done, recorded below; tier open | this section |

**The handle move.** The handle classes `Field`, `IntField`,
`BigIntField`, `FloatField`, `BoolField`, `StrField`, `RecordField`,
`MatrixField` and `DynField`, and `declared(path, kind)`, belong to
`gecode_iris` (`python/python/gecode_iris/_handle.py`). They are typed keys
without operators. The builder's classes of the same names derive from them
and from the builder's expressions, so `data[handle]` reads both, and the
builder's opt-in marker, whichever it is, cannot reach a view. Views that
`iris gen --lang python` prints import `gecode_iris as iris` alone, and
tests check that importing `gecode_iris` or a view never imports
`gecode_iris.build`. `ib.declared` is gone without a re-export, which
replaces the proposal in [section 3.2](#32-python); ADR 0025 needs no shims
before publication. A declared handle is no builder expression: type
checkers reject it in builder calls, and the builder raises `TypeError` at
the call. The spellings, the same class names in both modules,
`iris.declared` and the reserved view alias `iris`, are proposals for review
before publication.

**The client check.** `python/release-check/client.py` is written by hand
against fixed copies of the opening job shop bounded by a `Gecode` library,
QAPLIB and WCNF. It names every handle and its type, pins what
`data[handle]` returns with `assert_type`, passes mypy and pyright in strict
mode, compares typed with dynamic access, and checks errors, narrowing,
retained results and selection. CI runs it against the manylinux wheel on
Python 3.10 and 3.15. It found that the WCNF view stopped at a dynamic
`formula_clauses`. A view now merges the records that the arms of a choice
have at one path, so the clauses, literals, weights and costs have precise
handles, in every language. Projections and columns by path still stop at a
variant of several arms.

**The builder trial.**

- Construction and typed use: the 13 hand-written format builders in
  `python/examples/build_*.py` pass mypy and pyright in strict mode, and
  `tests/test_format_builders.py` reads every format case through them.
- Generated examples: `iris gen builder --lang python` prints a program
  for each of the 13 format specs; each runs, and what it prints compares
  equal with the original as a syntax tree. Their helper functions have
  parameter and return annotations, such as
  `def read_1(r: ib.Read0[ib.Required]) -> ib.IntField[int]:`, and the round
  trip checks every generated program and view with pyright and mypy in
  strict mode, as well as with ruff and ty.
- Diagnostics, in scratch copies of the job shop and DIMACS CNF builders: a
  statement on an outer scope inside an open block is kind `"scope"` ("this
  statement goes to a block that is not the innermost open one"); a computed
  field given a handle of the wrong depth is kind `"handle"`; a field named
  `"clause list"` is kind `"printable"`; a second root field `vars` is kind
  `"language"` with `E-SOURCE-DUPLICATE`. Each names the line of the call in
  `call_site`. Neither type checker flags any of the four, nor an array
  handle used in a scalar comparison outside its block, which `build()`
  reports as `E-SOURCE-TYPE`.
- Friction: `==` builds an expression, so handles are compared with `is`;
  `and`, `or` and `not` cannot build expressions; `/`, `//`, `%` and `**`
  raise; scopes are typed as `Scope0` to `Scope8`, and a handle deeper than
  eight arrays is a `DynField`; the builder's stub has 6,550 lines; line
  patterns are t-strings only on Python 3.14 and later; generated programs
  spell bigints as strings, `ib.big("1")`; and before the handle move a
  declared handle type-checked as a builder expression.

**Opt-in options for v1-013.** With the handle move, none of them touches
data or views.

- (a) A documented provisional status of `gecode_iris.build`, with no
  runtime marker. Proposed as the default, since it costs generated
  programs and users nothing.
- (b) A `FutureWarning` when `gecode_iris.build` is imported.
- (c) An experimental import path, such as `gecode_iris.experimental.build`.

### 6.2 TypeScript

The state of the follow-ups for `gecode-iris`, as of task v1-008. The
builder's tier is not decided here; task v1-014 decides it.

| Follow-up | State | Evidence |
|---|---|---|
| 1. Package boundaries | Documented: stable, not covered and internal names, lifetimes, copies and threads | `typescript/README.md`, section "Public API and stability" |
| 2. Data and reading contracts | Covered through the public API, including whole-file validation of a selected read, int keys against indices, digit-string keys, repeated keys, `readAll` against selected reads, and the spans of a failure under a library-bounded spec | `typescript/test/spec.test.ts`, `data.test.ts`, `views.test.ts`, `columns.test.ts`, `libraries.test.ts`, `limits.test.ts`, `errors.test.ts` |
| 3. Structured errors | `code` is a string from the Rust reader, so new codes are additive; paths, spans and locations are tested | `typescript/test/errors.test.ts`, `spec.test.ts` |
| 4. CLI and machine contracts | `toJSON()` corrected, see below; the canonical documents are unchanged and drive the conformance suite | `typescript/test/json.test.ts`, `conformance.test.ts` |
| 5. Generated clients | A hand-written client type-checks and reads fresh views with explicit names and types | `typescript/release-check/`, the `client` job of `.github/workflows/typescript.yml` |
| 6. Builder trial | Done, recorded below; tier open | this section |

**The JSON contract.** `JSON.stringify(data)` wrote the canonical document
as one JSON string, since `toJSON()` returned text. `Data`, `Instances`,
`Catalog` and `IrisError` now follow one rule: `toJSON()` returns a JSON
value, so `JSON.stringify` writes it once.

- `Data.toJSON()` is the [plain JSON](../spec/1.0/data.md#json) of the
  data as a value: records without absent fields, `$tag` first, matrices
  as arrays of rows, absent elements as `null` and big integers as
  strings. An int beyond 2^53 - 1 in magnitude throws `NarrowingError`
  with the path of the first one. `Instances.toJSON()` is the array of
  those values, and such a path starts with the instance's index.
- `Data.toPlainJSON()` and `Instances.toPlainJSON()` write the same plain
  JSON as text, with every int exact.
- `toCanonicalJSON()` on all four types returns the text that `toJSON()`
  returned before. `Catalog.toJSON()` and `IrisError.toJSON()` return that
  document as a plain object. A catalog's int key is a `number`, as an int
  is in `Data.toJSON()`, and one beyond 2^53 - 1 throws `NarrowingError`
  with the path `["catalog", index, "key", "value"]`. An error's numbers are
  offsets, coordinates and indices bounded by an input, a spec or a result,
  which `number` holds exactly.

`test/json.test.ts` compares `toJSON()` and `toPlainJSON()` with the
expected data of every successful `read` case in `conformance/cases/1.0`
and `formats`: 233 compared, 4 of them with an int that `toJSON()` must
refuse, and 35 with a selector, a library or parameters skipped. The names `toPlainJSON` and
`toCanonicalJSON` follow `toObject`, `toArray` and `toTypedArray`, and are
proposals for review before publication. A rejected alternative was
`JSON.rawJSON` inside `toJSON()`: it makes big ints exact, but the value
then holds opaque objects instead of plain data, and runtime support
varies.

**Views and the builder.** `Handle`, `ViewOf` and `BigIntViewOf` are in
the main entry point, and the views that `iris gen --lang typescript`
prints import only `type { Handle as $Handle }` from `gecode-iris`.
Python's handle move has no TypeScript counterpart. `gecode-iris/build`
re-exports the data API as the same objects, so the builder's tier cannot
reach data or views.

**The client check.** `typescript/release-check/client.ts` is written by
hand against fixed copies of the opening job shop bounded by a `Gecode`
library, QAPLIB and WCNF. It names every handle and its type, pins what
`data.get` returns at compile time, and type-checks against fresh views in
a strict consumer of the packed package, with `noUncheckedIndexedAccess`,
`exactOptionalPropertyTypes` and without `skipLibCheck`. It compares typed
with dynamic access and checks matrices, bigints, errors with their spans,
narrowing, retained results and selection. CI runs it on Node 22 and 26.
It found two things:

- The WCNF view stopped at a dynamic `formula_clauses`. It now has precise
  handles below it, as described for Python.
- `$tag` on `RecordValue` and `BigIntRecordValue` was typed as a field
  value. It is now `string | undefined` through an intersection type,
  which also type-checks in the package check's consumer without
  `exactOptionalPropertyTypes`.

**Open: generated record types.** [ADR 0012](adr/0012-variant-types.md)
and the [data interface](../spec/1.0/data.md#the-interface) give
TypeScript a read-only discriminated union with optional properties. At
run time records behave so: views are read-only, `$tag` is on the selected
arm and absent fields are `undefined`. Statically, the view generator
prints handles only, and a record handle reads as the index-signature
`RecordValue`, with no typed fields or tag literals. Python's view
generator prints handles only too; Rust prints record views. Generating
record types adds a stable generated interface and needs a decision before
publication.

**The builder trial.**

- Construction and typed use: the 13 hand-written format builders in
  `typescript/examples/build-*.ts` pass tsc and oxlint, and
  `test/format-builders.test.ts` reads all 52 format cases through them.
- Generated examples: `iris gen builder --lang typescript` prints a program
  for each of the 13 format specs. In a strict consumer of the packed
  package each passes tsc, oxlint with the package's configuration and
  oxfmt, and runs; `iris check` accepts what it prints, and for DIMACS CNF,
  the job shop, QAPLIB and TSPTW the text equals the format's file byte for
  byte. The builder round trip compares all 13 with their formats as
  syntax trees, among 329 specs compared with no difference.
- Diagnostics, in scratch copies of the job shop and DIMACS CNF builders,
  each a `BuildError` whose call site names the line of the call: a
  statement on an outer scope inside an open block is kind `"scope"` ("this
  statement goes to a block that is not the innermost open one"); a
  computed field given a handle of the wrong depth is kind `"handle"`; a
  field named `"clause list"` is kind `"printable"`; a second root field
  `clauses` is kind `"language"` with `E-SOURCE-DUPLICATE` and the emitted
  line; a reader left without its final part is kind `"scope"`. tsc flags
  none of them.
- Friction: `eachAs` names its index, so the built PSPLIB text has `i` to
  `i5` where the format reuses `i`; oxlint's `no-shadow` rejects nested
  callbacks that reuse a scope's name, and the distinct names it asks for
  let an author reach an outer scope, which only the builder reports; arm
  fields come out as `"maybe"` handles, so `build-wcnf.ts` writes `?? []`;
  a `Field.declared` handle of the wrong depth builds, and fails only at
  `data.get` with a `TypeError`; before this task `$tag` was typed as a
  field value on record copies.

**Opt-in options for v1-014.** None of them touches data or views.

- (a) A documented provisional status of the `gecode-iris/build` entry
  points, with TSDoc `@experimental` on their exports. Proposed as the
  default, since it costs data, views and generated programs nothing.
- (b) An experimental entry point, such as `gecode-iris/experimental/build`.
- (c) A warning when the entry point is imported, which browsers and
  workerd make noisy.

### 6.3 Rust

The Rust packages carry out items 1, 2, 3, 5 and 6 as follows. Item 4, the
CLI and machine contracts, is checked separately. Each check runs from `rust/`
with `cargo test --locked -p CRATE --test NAME`.

| Item | What holds | Checked by |
|---|---|---|
| 1 | The `gecode-iris` crate documentation lists the stable surface, what it leaves out, lifetimes, copies and thread sharing. Every implementation crate says in its own documentation that it is outside the contract. Builder and CLI plumbing (`Spec::with_call_sites`, `Spec::call_sites`, `CallSites`, `summary`, `Error::from_spec`) is hidden. No public signature names a type of another crate that `gecode-iris` does not re-export, apart from the standard library and serde. | `cargo test --locked -p gecode-iris --doc`; `python3 -I ../scripts/rust-public-types.py` |
| 2 | Library preparation, whole-file reads, `read_all`, `catalog`, selection by index and by typed key, opt-in limits, failures with their original spans and paths, retained results, matrix shapes, exact bigints, `Option` slots, and sharing results across threads. Checked narrowing is `Data::narrow` with `NarrowingError`, which names the first value that does not fit, its path and the target's bounds. | gecode-iris-core: `instances`, `reader_api`, `narrowing`, `path_errors`, `parameters_and_export`; gecode-iris: `release_client`, `opening_consumer`, `dzn_export` |
| 3 | Core's `ErrorCode` is opaque, so a caller compares `as_str()`. Sema's `ErrorCode` and syntax's `DiagnosticCode` are `#[non_exhaustive]`. A `LibraryError` converts into `Error` and `Failure` with its code, origin and span. Spans in a reader spec are `Range<usize>` byte ranges. | `compile_fail` doctests on the two enums; `reader_api` |
| 5 | A hand-written client, kept apart from the generator and round-trip tests, compiles against views freshly generated for a fixed reader spec and library declaration. It names every handle and type itself, and its views import only `gecode_iris::handle`. It also reads through `iris!` and through untyped access. | gecode-iris: `release_client`, `opening_consumer`, `view_soundness`, `macro_handles` |
| 6 | The thirteen format builders build Iris 1.0 specs, and every error of a format case, catalog rejections included, has a call site in its builder. | gecode-iris: `format_builders`, `builder_round_trip`, `build_jobshop`, `build_corpus`, `build_types` |

Replacing `LanguageVersion::V0_1` by `V1_0` is a change of the language
contract, not of the API. The changelog lists it apart from the API changes.

**Handle boundary.** Views and `iris!` import their handle type from
`gecode_iris::handle`, the data API's module, and no longer from the builder.
The type `Field` stays defined in `gecode-iris-build` because the builder
implements `std::ops` operators for it. The orphan rule forbids those
implementations in any crate other than the one that defines `Field`.
`gecode_iris::handle::Field` and `gecode_iris::build::Field` are therefore one
type. Narrowing goes through core's `NarrowHandle` trait, which `Field`
implements. A builder tier therefore cannot remove the `gecode-iris-build`
dependency, but it can hide the module.

**Friction found and fixed.** The trial clients needed these changes:
- `Spec::read_instance_path` reads a selected instance from a path, like the
  other path forms.
- `Selector::key` takes `impl Into<InstanceKey>`, so `Selector::key(2)` and
  `Selector::key("ft01")` work.
- `InstanceKey` and each `PathElement` implement `Display` in Iris notation,
  such as `jobs` and `[1]`. `display_path` displays the whole path of an
  `Error` or a `NarrowingError`, such as `jobs[1].steps[0].duration`.
- `Debug` on `RecordRef`, `Column` and `Rows` shows values rather than storage.
- `Column::iter` and `Rows::iter` capture only the data's lifetime, so an
  iterator outlives its view.
- Catalog rejections carry builder call sites, as reads already did.

**Open questions for the data API.**
- Presence can be stated only once for each handle, and narrowing covers
  integer handles of fixed depth. Matrices and `DynDepth` need their own
  forms.
- `iris!` cannot register libraries, so a spec that names `Gecode.max_int`
  needs a generated view.
- The variant enums of an `iris!` expansion are declared inside a block. A
  caller can match a variant only through `tag()`, not through its arms.
- `Debug` of `Data` and `RecordData` still shows storage.
- Section 3.1's statement that `Spec` is neither `Send` nor `Sync` describes
  the 0.1 inventory. The 1.0 `Spec`, `Data`, `Instances`, `Catalog`,
  `Library`, `Error` and `Failure` are all `Send` and `Sync`.

**Builder trial.** The format builders and the round trip exercise
construction, typed use, diagnostics and generated examples. Two points of
friction remain. Choice arms are named by strings that are checked only when
the spec is built, and the handle of a `decimal places p` reader is a `Field<Int>`
in units of `10^-p`, as the reader's documentation says.

**Proposed opt-in, not decided.** Put `gecode_iris::build` and `pattern!`
behind an off-by-default `unstable-build` feature. Views and `iris!` need no
feature because they import `gecode_iris::handle`. View handles are the
builder's `Field`, so the feature would not hide everything: its `std::ops`
operators and its `dynamic`, `any_depth` and `maybe` methods stay reachable
through any view handle. The alternatives are a
stable builder, or a builder kept in a crate that stays below 1.0. The
maintainer records the decision with the other builder tiers.

### 6.4 C++

The state of the follow-ups for the C++ library, as of task v1-004. The
spellings it adds, `canonical_json()`, `ReadOptions` and the narrowing
additions, are proposals for review before publication. The builder's tier
is not decided here; the maintainer decides it after trying the builders,
in task v1-010.

| Follow-up | State | Evidence |
|---|---|---|
| 1. Package boundaries | Documented: the source contract, what it leaves out, what is not covered yet and what is internal, with the ABI stated apart, lifetimes, copies and threads | `cpp/README.md`, section "Public API and stability" |
| 2. Data and reading contracts | Covered through the public API: libraries, whole-file reads, `read_all`, `catalog`, selection by index and key, the caller's limits, retained results, matrix shapes, exact bigints, absent values, narrowing with its path and reads on threads | `cpp/tests/spec_test.cpp`, `data_test.cpp`, `narrow_test.cpp`, `memory_test.cpp`, the release client |
| 3. Structured errors | `ErrorCode` and `ErrorClass` are documented as open: a `switch` needs a `default` branch, and enumerator values are outside the contract; the enum is checked against the registry | `cpp/tests/error_codes_test.cpp`, test `error-codes` |
| 4. CLI and machine contracts | The canonical documents moved from the driver into the library, see below; the driver's output is unchanged byte for byte on every 1.0 case and format case | `cpp/tests/data_test.cpp`, `conformance-required`, `conformance-gaps` |
| 5. Generated clients | A hand-written client builds against the installed package and views generated fresh, with explicit names and types, and runs | `cpp/tests/release-client/`, tests `release-client-views` and `release-client` |
| 6. Builder trial | Done, recorded below; tier open | this section |

**Canonical JSON.** `Data::canonical_json()`, `Instances::canonical_json()`
and `Catalog::canonical_json()` return the
[operation documents](../spec/1.0/data.md#operation-documents) of `read`,
`read_all` and `catalog`, and `Error::canonical_json()` the
[structured error](../spec/1.0/errors.md), each without a trailing newline.
The first three allocate from the spec's memory resource, as `dzn()` does,
and are not metered, since rendering is linear in the result. An error's
origin, message or path name that is not UTF-8 is repaired to U+FFFD. The
conformance driver and the fuzz targets print these documents, and the
driver's output on the 657 cases of `conformance/cases/1.0` and the 52 of
`formats` is the same as before the move. C++ has no plain JSON form of
the data, which TypeScript's `toJSON()` and Python's `to_python()` give.

**Caller limits.** `iris::ReadOptions{.max_work = units}` is a new last
parameter, with a default, of each of the sixteen `read`, `read_all` and
`catalog` forms. The read stops at the lower of the caller's maximum and
the implementation's, which covers parameter defaults, the instances that a
selection discards and the dzn of the data, and throws
`iris::ResourceStop`, whose message says which maximum stopped it. A
`try_` form throws it too, since it is no language error. A unit is a step
of this implementation and is not comparable with Rust's.

**Narrowing path.** `iris::narrow<T>(data, handle)` narrows the values of
a required integer handle of depth 0, 1 or 2, row after row as the other
bulk forms do. Its `NarrowingError` adds `path()`, the path of the first
value that does not fit, which [the data interface](../spec/1.0/data.md#the-interface)
asks for, and names it in the message:
`jobs[1].steps[0].duration is 3000000000, which does not fit in the target
range -2147483648..2147483647`. Narrowing without a handle keeps its
position among the values narrowed and has no path.

**Error codes.** The `error-codes` test reads the registry table of
`spec/1.0/errors.md` and requires the 45 enumerators of `ErrorCode`, in
order, to have its spellings and classes. A `switch` in the test names
every enumerator, so with `-Werror=switch` (or MSVC's `/we4062`) a code
added to the enum fails the build until the test names it, and two
`static_assert`s require the code the test marks last to be the highest,
so the enum has no code that the registry lacks. A copy of `cpp/` without
the repository around it leaves the test out.

**The client check.** `cpp/tests/release-client/main.cpp` is written by
hand against fixed copies of the opening job shop and a keyed suite, both
bounded by a `Gecode` library declaration, and against QAPLIB and WCNF from
`formats/`. Each run generates its views with `iris gen --lang cpp`,
requires them to include `<iris/handle.hpp>` alone, and builds the client
with C++23 and warnings as errors against the package that
`consumer-install` installs, with clang-tidy when it is version 22.1.8. The client
pins every handle's type and what `Data::get` returns for it with
`static_assert`, compares the handles with records and projections, and
checks preparation errors, an input bound with its whole error document,
selection, `read_all`, the catalog, the caller's limit, narrowing with its
path, results that outlive their spec and later reads, and reads on
threads. As in Python and TypeScript, the clauses of the WCNF view have
precise handles, through which the client reads the weights and literals of
both forms.

**Open questions.**

- The ABI of 1.x: whether it holds within a major version, and the soname
  rule that says so. Within 0.x the soname changes with each minor version.
- The constructor contract: `Error`, `NarrowingError`, `AccessError` and
  `Library` have public constructors, and `ErrorDetails` relies on its
  member order. Which constructors a host may call, and whether members
  may be added only at the end, is open.
- Generated record accessors: C++ views give handles only, while Rust's
  views also give record views such as `view::root(&data).jobs()`.
- The projection shape: `Projection` has a rank and `int_rows()` covers
  rank 2 only; whether typed `Column` and `Rows` replace it for callers is
  open.
- A plain JSON form of the data, apart from the canonical document.
- Narrowing through a handle covers required integer handles of depth 0
  to 2; `Maybe` handles, bigints and matrices have no form.
- No public function renders a `Path` in Iris notation; the release client
  joins the elements itself, as the Rust client does.

**The builder trial.**

- Construction and typed use: the 13 headers `cpp/examples/build_*.hpp`
  build the readers of `formats/`, and `format-builders` reads all 52
  format cases through them, 13 formats with none skipped.
- Generated examples: the C++ round trip generated 1,014 programs,
  compared 329 specs as syntax trees with 130 skipped, 685 extra and no
  differences, compared 3,181 handles in 578 case reads, and found
  clang-format 22.1.8 and clang-tidy 22.1.8 clean. `iris gen builder --lang
  cpp` for each of the 13 format specs, in a scratch directory, compiles
  with `-Wall -Wextra -Wpedantic -Wconversion -Wsign-conversion -Wshadow
  -Wold-style-cast -Werror`, runs and prints its reader, and passes
  clang-format and clang-tidy without a `NOLINT`. The generated views of
  332 specs, 1,360 handles, compare 1,455 entries in 284 reads.
- Diagnostics, in scratch copies of the job shop and DIMACS CNF builders,
  each with the line of the defect as its call site: a statement on an
  outer scope inside an open block is kind `Scope` ("this statement goes
  to a block that is not the innermost open one"); a handle of another
  builder in a pattern is `Provenance`; a capture that no pattern uses is
  `Reference`; a field named `"clause list"` is `Printable`; a second root
  field `n` is `Language` with `E-SOURCE-DUPLICATE`; and a tag test
  `is(get(c, cost), "sof")` is `Language` with `E-SOURCE-NAME`. The
  compiler catches none of these. It does catch a builder handle given to a
  `Field` of another depth ("no viable conversion from `Field<[...], 1,
  [...]>` to `Field<[...], 2, [...]>`"), while a handle written out with
  the wrong depth fails only at `Data::get` with `AccessError`.
- Friction: `block()` returns a pair, so readers unpack handles with
  `std::get<1>` or structured bindings; handle structs spell out every
  `Field<V, D, P>`, such as `WcnfHandles`; choice tags are strings checked
  only by `build()`; bigints are written `big("...")`. Compile time is no
  friction: `<iris/build.hpp>`, 2,912 lines, adds about 0.1 s to a
  translation unit, and a generated builder compiles in about 0.9 s with
  Apple Clang. `Field::maybe()`, `dynamic()` and `any_depth()` belong to the
  handle, so views and builders share them.

**Opt-in options for v1-010.** None of them reaches data or views, since
views include `<iris/handle.hpp>` alone and the builder's operators live
in `iris::build`. The maintainer chooses after trying the builders.

- (a) A documented provisional status of `<iris/build.hpp>`, with a
  Doxygen `\warning` and no other marker.
- (b) A required macro, such as `IRIS_UNSTABLE_BUILD`, without which the
  header stops with `#error`.
- (c) A namespace that says so, such as `iris::experimental::build`, or a
  versioned inline namespace.
- (d) A separate CMake target for the builder, such as `iris::build`.

### 6.5 Java

The state of the follow-ups for `dev.gecode:iris` and
`dev.gecode:iris-processor`, as of task v1-005. The builder's tier is not
decided here.

| Follow-up | State | Evidence |
|---|---|---|
| 1. Package boundaries | Documented: stable, open, not covered and internal, copies, lifetimes and threads | `java/README.md`, section "Public API and stability"; the Javadoc of both exported packages; `ApiTest` |
| 2. Data and reading contracts | Covered through the public API: libraries, whole-file reads, `readAll`, `catalog`, keys against indices, the caller's maximum of work, retained results, matrix shapes, exact bigints, absent values, narrowing with its path and reads on threads | the tests of `java/iris` and `java/iris-consumer`, `java/release-check` |
| 3. Structured errors | `ErrorCode` is documented as open, so a `switch` needs a `default` branch; the enum is checked against the registry | `ErrorCodeTest`, the release check |
| 4. CLI and machine contracts | `toJson()` of data, instances, catalogs and errors gives the canonical documents, which the conformance suite compares | `./gradlew conformance` |
| 5. Generated clients | Hand-written clients compile against the published artifacts, fresh views and `@IrisSpec` classes with explicit names and types, and run | `java/release-check`, the `client` job of `.github/workflows/java.yml` |
| 6. Builder trial | Done, recorded below; tier open | this section |

**API added.** Each closes a gap that the format builders found, and none
belongs to the builder. No public type was renamed or moved.

| Addition | Counterparts |
|---|---|
| `ErrorCode.toString()` and `ErrorClass.toString()` return `text()` | Rust's `Display`; the code is a string in Python and TypeScript |
| `RecordReader.read` with a `Selector`, and `RecordReader.readAll` | Only Java has record readers, and the forms are those of `Spec.read` and `Spec.readAll` |
| `Spec.source()` | Rust's `Spec::source`; Python, TypeScript and C++ have none |
| `IrisError.callSite`, also of a catalog's rejection | Rust's `Error` of a rejection and its `call_site()` |
| A null handle is refused with a message that names the usual cause, a static field declared below the spec | A handle cannot be null in Rust and C++ |

**Handle boundary.** The views and the annotation processor import
`IntField`, `RecordField` and their kin from `dev.gecode.iris.build` and
statically the factories of `Iris`. These classes are builder expressions as
well: `IntField<V>` implements `IntExpr`, with `plus` and `lt`. ADR 0025 makes
the types of generated handles part of the contract, so today a stable view
names ten handle classes, `Values` and `Iris` of a package without a tier, and
an unstable builder could not change them.

*Recommendation:* before the builder gets a tier, let the views and the
processor declare their constants as `dev.gecode.iris.Field<V>`, made by
factories in `dev.gecode.iris`, such as
`Field<List<long[]>> jobsStepsMachine = Fields.int2("jobs.steps.machine")`.
`Data.get` takes any `Field<V>`, so reading needs no subclass, and the builder
keeps its handle classes and factories. This is the split that Python made
([section 6.1](#61-python)) with fewer types. A view's handle then no longer
serves as a builder expression. No example uses one so, and the round trip,
which requires the two to be equal, would compare their paths and types. The change is not mechanical: `Field` needs concrete
implementations beside the builder's, and `iris-gen`, the processor,
`iris-views`, the round trips and the Kotlin views all name the present classes. It was therefore not made in v1-005.

**The client check.** `java/release-check` finds `dev.gecode` only in a local
Maven repository. Its Java client is a named module that lists the exported
packages, every public type of `dev.gecode.iris`, and each handle and record
component of the generated classes. It fails when a type, handle or component
is missing, extra, renamed or of another type or presence, which trial changes
of each kind confirmed. Error Prone and NullAway check presence as the client
wrote it. The client showed three things that the documentation now says: the
generated classes are public only where the annotated type is; a named module
needs `requires static` for the processor, an automatic module, with a lint to
switch off; and a module that exports views needs
`requires transitive dev.gecode.iris`.

**Open questions.**

- The processor is an automatic module, so `-Xlint:all -Werror` needs
  `-Xlint:-requires-automatic` in a named module. A module descriptor for it
  would remove that.
- `Data.toString()` prints the class name and a hash, while a `Value` prints
  its JSON.
- Narrowing through a handle has no form: a caller narrows with
  `ArrayValue.toIntArray` of a projection, whose error has the path, or reads
  into a record.

**The builder trial.**

- Construction and typed use: the 13 classes `java/iris-examples` has for the
  formats read all 52 format cases, with none skipped.
- Generated examples: the Java round trip, which covers the 13 format specs,
  generated 1,091 programs and compared 403 specs as syntax trees, with 218
  skipped, 688 extra and no differences. It compared 3,474 handles in 656 case
  reads, and google-java-format, Error Prone and NullAway found nothing.
- Diagnostics, in a scratch program. Each `BuildException` names the line of
  the statement: a field `"clause list"` is `PRINTABLE`, as is a pattern with
  more `{}`s than captures; a handle outside its block is `REFERENCE`; a
  handle of another depth is `HANDLE`; a field of one arm read through a
  required handle is `PRESENCE`, and says that it needs an optional handle; a
  second root field `n` is `LANGUAGE` with `E-SOURCE-DUPLICATE`, and an
  operand that is read later the same with `E-SOURCE-NAME`. A statement
  outside `spec(...)` is an `IllegalStateException`. A read through a handle
  that the data does not have, or of another type, is an
  `IllegalArgumentException` that names both. The compiler catches a reader of
  another value type than the handle's, and Java's own `==` between handles as
  a condition. It catches neither a wrong depth nor a wrong path, and nothing
  reports a reader that no statement uses.
- Friction: the table in [builders.md](builders.md#friction-in-the-format-builders)
  lists what is left. The paths far from their statements, the depth in every
  factory name and `optional` at every level weigh most, since every handle
  meets them.

**Proposed opt-in.** Document a provisional status of the package
`dev.gecode.iris.build`, in its Javadoc and the README, with no other marker,
once the views no longer name it. javac has no opt-in of its own, so an
`@Experimental` annotation would tell a program nothing that the package name
does not. A separate artifact and module would make the choice visible in a
build file, but the builder shares call sites and handle internals with
`dev.gecode.iris`, which would then need qualified exports, and a later move
back would break its users. This is also option (a) for Python, TypeScript and
C++.

### 6.6 Kotlin

The state of the follow-ups for `dev.gecode:iris-kotlin`, as of task v1-006.
The builder's tier is not decided here.

| Follow-up | State | Evidence |
|---|---|---|
| 1. Package boundaries | Documented: stable, open, not covered and internal, copies, lifetimes and threads | `java/iris-kotlin/README.md`, section "Public API and stability"; `ApiTest` |
| 2. Data and reading contracts | Covered from Kotlin: libraries, whole-file reads, `readAll`, `catalog`, keys against indices, the caller's maximum of work, retained results, matrix shapes, exact bigints, null for absent values, narrowing with its path and reads on threads | the tests of `java/iris-kotlin`, `java/release-check/kotlin-client` |
| 3. Structured errors | The errors are Java's records, read as properties: code, spans, path and instance. `ErrorCode` is open, so a `when` needs an `else` | `OperationsTest`, the release check |
| 4. CLI and machine contracts | Java's `toJson()` and `toDzn()`; the module adds none | [section 6.5](#65-java) |
| 5. Generated clients | A hand-written client compiles against the published artifacts and fresh Kotlin views with explicit names, types and nullability, and runs. No class of the Java processor takes part | `java/release-check/kotlin-client`, the `client` job of `.github/workflows/java.yml` |
| 6. Builder trial | Done, recorded below; tier open | this section |

**API changed.** `Data.getInt` takes any `Field<Long>`, where it took an
`IntField<Long>`. With that, no extension of the data names the package of the
builder, which `ApiTest` checks.

**The signatures.** `ApiTest` compares the extensions, with their nullability,
modifiers and type parameters, with a text in the test, and the 91 factories of
handles with the rule that gives their types. The binary-compatibility
validation of the Kotlin Gradle plugin was the alternative. It is still
experimental, and its dump of the JVM's signatures leaves out nullability, which
is much of what the Kotlin layer adds.

**Handle boundary.** A Kotlin view imports `IntField` and its kin from
`dev.gecode.iris.build` and calls `int2` and its kin from
`dev.gecode.iris.kotlin.build`. A stable view thus rests on two packages without
a tier. The recommendation of [section 6.5](#65-java) covers both: views that
declare `Field<List<LongArray>>`, made by factories of the data API, name no
builder package. In Kotlin the factories would move to
`dev.gecode.iris.kotlin`, so that `optionalInt0` keeps its `Long?`.

**The client check.** The Kotlin client is a named module of its own. It lists
each extension and each handle of the views of four reader specs, and compares
what every handle reads with a walk along its path by name. Trial changes of
the generated views made it fail: a handle renamed, removed or added, a wrong
path, a present field made nullable and the reverse, a nullable array made
present and a record handle of another kind. An added extension, a changed
nullability and a changed type of a factory failed `ApiTest`.

**Open questions.**

- Kotlin has no typed records. `Spec.reader` takes a `@JvmRecord data class` only
  while every component is present and named as its field.
  *Recommendation:* wait for the kotlinx.serialization route rather than bend
  `RecordReader`; the README states the limit.
- Generated builder programs declare their handles as `private val`.
  *Recommendation:* keep that. A top-level `internal val n` would be visible in
  the whole module, and two generated files of one package would clash. Code
  elsewhere reads the data through a view, or through an equal handle that it
  declares itself, and a user who wants more edits one word.
- Narrowing an array through a handle has no form, as in Java:
  `data["xs"].toIntArray()` takes the name.

**The builder trial.**

- Construction and typed use: the 13 builders `java/iris-examples` has in Kotlin
  read all 52 format cases, with none skipped.
- Generated examples: the Kotlin round trip, which covers the 13 format specs,
  generated 1,091 programs and compared 403 specs as syntax trees, with 221
  skipped, 688 extra and no differences. It compared 3,743 handles in 656 case
  reads, and ktfmt, detekt and kotlinc with warnings as errors found nothing.
- Diagnostics, in a scratch program. Each `BuildException` names the Kotlin line
  of the statement, with the kinds of the Java trial: a field `"clause list"`
  and a pattern with more `{}`s than captures are `PRINTABLE`, a handle outside
  its block `REFERENCE`, one of another depth `HANDLE`, a field of one arm read
  through a required handle `PRESENCE`, and a second field `n`, an operand that
  is read later and a library that is not given `LANGUAGE`, with the code of the
  Specification. A failed check of a read has its spans, its path and the line of
  the `check`.
- The compiler refuses a statement of an outer block, a reader of another value
  type, `Long?` where `Long` is asked and `LongArray` where `IntArray` is. It
  catches neither a wrong depth nor a wrong path. The messages for a typed read
  are plain. For a wrong reader or operand they are not, as the friction table
  says.
- Friction: the table in
  [builders.md](builders.md#friction-in-the-kotlin-format-builders). Kotlin's own
  `check(condition) { message }` weighs most, since it compiles inside a block
  and leaves the check out of the reader spec.

**Proposed opt-in.** Kotlin has a mechanism that Java lacks. Declare
`@RequiresOptIn annotation class ExperimentalIrisBuilder` in
`dev.gecode.iris.kotlin.build` and mark `irisSpec`, `irisBuilder` and the five
scope classes with it, eight declarations with the overload of `irisSpec`. Every
builder program calls one of them or names a scope in a helper, so each needs
`@OptIn(ExperimentalIrisBuilder::class)` or the compiler option `optIn`, and the
readers, operators and functions need no marker. A scratch program confirmed that the
compiler refuses both uses without it. The factories of handles stay unmarked,
so views and their users see nothing. `iris gen builder --lang kotlin` would
print `@file:OptIn(...)`. Dropping the markers later breaks no program while the
annotation class stays. Nothing of this is in the module yet.

## 7. Questions this report leaves open

| Question | Settled by |
|---|---|
| How a language version is named through each API | design-018 (Rust crates and bindings), design-019 (C++ and Java) |
| Whether 1.x packages also read 0.1 | [ADR 0019](adr/0019-reading-0-1-after-1-0.md), Accepted: they read 1.0 only |
| How error codes and conformance cases evolve across versions | [ADR 0020](adr/0020-conformance-cases-and-error-codes-across-versions.md), Accepted |
| Whether budgets are language semantics, and whether hosts get resource limits | design-015 |
| How big integers reach each host language | design-014 |
| Which 1.0 changes builders must absorb, and when | design-017 (the change set), design-025 (the implementation plan) |
| Whether the C++ API keeps requiring C++23 | [ADR 0009](adr/0009-cpp23-and-java27-baselines.md) and the Gecode 7 work |
| Public contracts at publication | [ADR 0025](adr/0025-public-contracts.md). Each builder needs its own trial before a stability decision. |

## 8. Decisions for 1.0

Decided on 29 December 2026 in task v1-092, for the points that sections 3 to
6 leave open. The stability of each builder is not among them; tasks v1-009 to
v1-014 decide it. Task v1-094 carried out the Rust decisions; [section
6.3](#63-rust) describes the result. "Later" marks an addition that breaks no
caller and can come in a 1.x release.

| Point | Decision | Reason |
|---|---|---|
| TypeScript `toJSON`, `toPlainJSON`, `toCanonicalJSON` | Keep all three | `toJSON` must return a value for `JSON.stringify`, and the other two name the document that they write |
| Python import name | Keep `gecode_iris` | `iris` on its own is the import name of another published package |
| C++ `canonical_json()`, `ReadOptions`, `narrow`, `FieldValue` | Keep the names | They match the other languages, and a caller can name what iterating a record gives |
| C++ source compatibility | Hold it across 1.x. From 1.0, `find_package(iris 1.N)` accepts any later 1.x | A package that refuses 1.3 for a program written against 1.2 contradicts the source contract |
| C++ ABI | Promise none between minor versions. The soname stays `libiris.so.MAJOR.MINOR` | An ABI promise would fix every exported class layout and inline function for the whole of 1.x |
| Rust `ReadOptions` | Mark it `#[non_exhaustive]`, with a setter for each option | The byte, deadline and other limits of [ADR 0021](adr/0021-resource-limits.md) can then follow in a minor version |
| Rust `record::Schema` | Mark it `#[non_exhaustive]` | A later language version may add a type |
| Rust `LanguageVersion` | Mark it `#[non_exhaustive]` | A later release may read a second version |
| Rust `Selector`, `InstanceKey` | Keep them exhaustive | An index or a key, and an int or a string, are the whole of the Specification's selection |
| Rust error spans | Return `std::ops::Range<usize>` instead of `rowan`'s `TextRange` | The public API should not depend on the version of a parser library |
| Rust `Library::parse` and `Library::new` | Re-export their error as `gecode_iris::LibraryError` | A caller must be able to name it |
| Rust 0.1 entry API of `Data` | Remove it from the public API | [ADR 0018](adr/0018-no-compatibility-requirement-for-1-0.md) asks for no compatibility, and paths and handles replace it |
| Rust error and narrowing paths | Add one public way to display a whole path | Every caller writes the same loop today |
| Libraries in `iris!` | Later. The documentation points to a generated view | A view already covers it |
| Arms of an `iris!` choice, presence stated twice, narrowing at dynamic depth | Later | Each has a dynamic form today |
| Generated record types in Python and TypeScript | Later, as separate output that the caller asks for. Views print handles only | A record type would become a stable generated interface before anyone has used one |
| Rust record view names and `ViewError::RecordViewName` | Keep both | An accessor has the name of its handle, and a collision is an error rather than a suffix |
| Names that the Rust and C++ builders keep | Keep them for the life of the process, as both document | Handles are `Copy`, outlive their builder and can be constants in a view. Owned names would end that, and a program that builds the same reader specs again allocates no new names |
