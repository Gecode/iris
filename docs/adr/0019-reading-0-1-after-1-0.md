# 0019. Reading Iris 0.1 after Iris 1.0

## Status

Accepted with amendments, 2026-11-29. Proposed on 2026-11-20 for the Iris 1.0
design ([PLAN.md §10](../../PLAN.md#10-toward-iris-10)). The maintainer chose
A with C, as recommended, but without the required version declaration and
without fixes to the 0.x line after 1.0.0. The Decision section states what
holds; the sections after it are the proposal as weighed.

## Decision

1. **The 1.x packages read Iris 1.0 only.** Iris 1.0 replaces Iris 0.1 in
   every package's 1.x line, and `main` drops the 0.1 code when the 1.0
   implementations land. `spec/0.1` and `conformance/cases/0.1` stay, as
   the record of what the 0.x packages read and as the corpus for
   `iris migrate`. The builders and the generator target 1.0 only.
2. **A 1.0 reader spec need not declare its language version.** A 1.x
   package reads every reader spec as Iris 1.0. Whether 1.0 has an optional
   declaration belongs to the triage of the
   [header idea](../1.0-ideas.md#declare-the-language-version-and-lexical-settings-in-a-header).
3. **A host does not choose the version.** Each package reports the one
   language version it reads. Asking for another, through `parse_version`
   or the driver's `--version`, is a usage error.
4. **Migration help is a best-effort `iris migrate`** in the Rust CLI, which
   Python users get through the console script, with no guarantee and no
   quick fixes in the language server, as option C describes. The 1.0
   Specification's appendix of differences from 0.1 is its guide.
5. **The 0.x line gets no fixes after 1.0.0.** Patch releases of the 0.x
   packages come from `main` until the 1.0 implementations replace the 0.1
   code there. No maintenance branch is kept.
6. **Java and Kotlin release 0.1.0** before 1.0, as the other packages did.
7. **Gecode 7 need not read the reader specs of Gecode 6.5 users unchanged.**
   This follows from the maintainer's decision of 2026-11-14 that Gecode 7
   has no compatibility requirement with Gecode 6.5.0's instance API or
   language.

Without a required declaration, a 1.x package cannot tell a 0.1 reader spec
from a 1.0 one. A 0.1 reader spec given to a 1.x package is read as 1.0: it
may be refused with an ordinary 1.0 error, or it may read different data.
Adding 0.1 reading to a 1.x package later is therefore a breaking change, not
the compatible addition the recommendation kept open.

## Context

[ADR 0018](0018-no-compatibility-requirement-for-1-0.md) removed the
requirement that Iris 1.0 be compatible with Iris 0.1. Three questions
remain ([PLAN.md §12](../../PLAN.md#12-decisions), open question 1):
whether packages keep reading Iris 0.1 after 1.0, how a reader spec or a host
names a language version if they do, and whether any migration help is
offered.

### Releases

Package version 0.1.0 was released for the Rust crates and CLI on 2026-11-06,
for Python and TypeScript on 2026-11-08, and for C++ as a source archive on
2026-11-09. Java and Kotlin are ready but unreleased
([RELEASING.md](../../RELEASING.md)). Users therefore hold 0.1 reader specs,
and so do Gecode 6.5.0 users, whose programs embed them.

### Where the language version enters today

The locations below are at commit 83f059b.

| Place | State |
|---|---|
| Rust syntax | `LanguageVersion` has the one variant `V0_1` and is not `#[non_exhaustive]` (`rust/iris-syntax/src/lib.rs:27`). `parse` takes a version (`rust/iris-syntax/src/lib.rs:111`) and stores it on the `Parse`, but no lexer, parser, or formatter path reads it. `format` and `format_range` take it too (`rust/iris-syntax/src/format/mod.rs:87`, `rust/iris-syntax/src/format/range.rs:32`). |
| Rust sema | Takes a `Parse` and has no version of its own. |
| Rust core | `Spec::parse` passes `V0_1` (`rust/iris-core/src/lib.rs:35`), and `Spec::parse_version` takes a version (`rust/iris-core/src/lib.rs:39`). The JSON writer writes `"iris":"0.1"` as a literal (`rust/iris-core/src/json.rs:17`). |
| CLI, language server, playground | Every call passes `V0_1`, for example `rust/iris-cli/src/lib.rs:31`, `rust/iris-cli/src/command/fmt.rs:131`, `rust/iris-lsp/src/document.rs:92`, `rust/iris-lsp/src/formatting.rs:48` and `:86`, `rust/iris-lsp/src/navigation.rs:309`, and `rust/iris-wasm/src/lib.rs:72`, `:106` and `:136`. `iris --version` prints `(languages: 0.1)` (`rust/iris-cli/src/command.rs:17`). The playground refuses a request whose language is not `0.1` (`rust/iris-wasm/src/lib.rs:161`). The `iris!` macro and the fuzz targets also pass `V0_1`. |
| Python, TypeScript | `Spec.parse(text, origin)` takes no version (`python/python/gecode_iris/_native.pyi:20`, `typescript/src/spec.ts:33`). The Python `iris` console script runs the Rust CLI (`python/python/gecode_iris/_cli.py`). |
| C++ | `iris::Spec::parse(text, origin, …)` takes no version (`cpp/include/iris/spec.hpp:43`). Only the conformance driver names 0.1 (`cpp/driver/json.cpp:356`, `cpp/driver/driver.cpp:129`). |
| Java | The `Spec.parse` overloads take no version (`java/iris/src/main/java/dev/gecode/iris/Spec.java:83`). Canonical JSON writes 0.1 as a literal (`java/iris/src/main/java/dev/gecode/iris/internal/read/CanonicalJson.java:18`), and the driver accepts only `--version 0.1` (`java/iris-driver/src/main/java/dev/gecode/iris/driver/Driver.java:224`). |
| Builders and generator | Every builder prints Iris 0.1 text (`cpp/include/iris/build.hpp:8` says so), and `gecode-iris-gen` prints builders and views from 0.1 semantic facts. |
| Conformance | The runner's `--version` defaults to 0.1 and refuses any other (`rust/iris-conformance/src/lib.rs:139`, `rust/iris-conformance/src/differential/mod.rs:344`). The driver protocol carries `--version V` ([conformance/README.md](../../conformance/README.md#four-driver-commands)). The data schema fixes `"iris"` to `"0.1"` (`spec/schema/data.schema.json:8`). The grammar check embeds only the 0.1 grammar (`rust/iris-conformance/src/grammar/mod.rs:19`) and loads every case as 0.1 (`rust/iris-conformance/src/grammar/mod.rs:73`), and example extraction decodes as 0.1 (`rust/iris-conformance/src/examples.rs:300`). |

The seam exists at the driver protocol and at the Rust parse entry, and
nothing below it branches on the version. Reading a second version would not
be a few branches. A 1.0 shaped like the sketches in the
[clean-slate critique](../1.0-critique.md#how-the-pieces-fit), with a
declarative header, one-token statement dispatch, lines and records in the
reading model, and a declared schema, changes the lexer, parser, semantic
model, reader and data model throughout. A package that reads both versions
therefore keeps either a second implementation beside the first or a branch
at every changed rule.

### What a package that reads both versions keeps

Lines of source, excluding test directories, measured at 83f059b:

| Part | Lines |
|---|---:|
| Rust: syntax with the formatter, semantic model, core | about 19,000 (5,100, 3,000 and 11,000) |
| Rust: language server | about 4,100 |
| C++: the library without the builder | about 9,800 |
| Java: the library without the builder | about 11,000 (syntax 4,100, reading 4,700) |
| Builders: Rust, Python, TypeScript, C++, Java, Kotlin | about 29,000 (5,000, 5,600 with stubs, 5,000, 5,400, 6,200, 1,400) |
| Generator, `gecode-iris-gen` | about 18,000 |
| Java annotation processor | about 1,600 |

The 0.1 conformance suite has 922 cases in `conformance/cases/0.1`, and six
formats in `formats/` have their own cases. The 0.1 Specification defines 65
error codes. The optimized WebAssembly module of the TypeScript package is
613,022 bytes (about 600 KiB, 255 KiB gzipped). The playground's module is
688,631 bytes (about 670 KiB, 285 KiB gzipped), against the site's budget of
1 MiB raw and 384 KiB gzipped ([site/README.md](../../site/README.md)).

### How 0.1 meets a version declaration

These probes ran on temporary files outside the repository, with the Rust CLI
at 83f059b (`iris 0.1.0 (languages: 0.1)`) and the C++ and Java conformance
drivers built from the same commit.

- A reader spec whose first line is `iris 1.0` is refused by all three with
  `E-SPEC-SYNTAX` at line 1, message `unknown statement 'iris'`. The
  Specification requires this for any statement position whose identifier
  names no statement
  ([§5.6](../../spec/0.1/05-reader-specs.md#56-statements-declarations-and-blocks)),
  so every conforming 0.1 implementation refuses a reader spec that starts
  with such a line rather than misreading it.
- A version in a directive comment, such as `# iris: version 1.0`, is ignored
  like any comment
  ([§5.2](../../spec/0.1/05-reader-specs.md#52-white-space-and-comments)).
  `iris check` accepted such a reader spec and `iris read` read data with it.
  A version in a comment therefore cannot make a 0.1 package refuse a 1.0
  reader spec.
- Iris 0.1 has no version statement, so no 0.1 reader spec states its
  version.

### Two major versions in one host

- **Rust:** a crate can depend on two major versions of a package through
  renamed dependencies.
- **TypeScript:** npm installs two major versions of a package through
  aliases.
- **Python:** an environment holds one version of a distribution, and both
  versions import as `gecode_iris`. A host could vendor one version under
  another name only by rewriting its absolute imports in Python and in its
  Rust extension.
- **Java and Kotlin:** a Maven build resolves one version of an artifact, and
  a module layer holds one `dev.gecode.iris` module. Both versions can share
  a JVM only if the host loads one of them in its own module layer or class
  loader, or shades it.
- **C++:** both versions use the namespace `iris` and the library name
  `iris`, so linking both as published breaks the one-definition rule. A
  host would have to rebuild one version under another namespace, or load
  it in a separate symbol namespace with platform-specific loader calls.

## Options

### A. Iris 1.0 replaces Iris 0.1 in every package

The 1.x packages read only Iris 1.0, and the 0.x packages only Iris 0.1. Fixes
to 0.x come from a maintenance branch for a stated period, which keeps the
history of `main` linear. `main` drops the 0.1 code when the 1.0
implementations land. `spec/0.1` and `conformance/cases/0.1` stay, as the
contract of the 0.x packages and as the corpus for any migration tool. The
builders and the generator target 1.0 only.

A costs nothing beyond 1.0 itself. Users convert their reader specs or stay
on 0.x, and Rust and TypeScript hosts can depend on both majors.

### B. Packages read both versions

- **B1, a host parameter.** The host names the version: Rust's
  `parse_version`, a `version=` argument in Python, an option in TypeScript,
  a parse option in C++, an overload in Java. One version must be the
  default, so the users of the other one change their code by an argument.
- **B2, a declaration in the reader spec.** A 1.0 reader spec declares its
  version in a form that 0.1 rejects, and a reader spec without one is 0.1.
  Hosts change nothing. A reader spec embedded in a Gecode 6.5 program would
  keep reading in Gecode 7, if Gecode 7 adopts a C++ library that reads both.
- **B3, both.** The declaration decides, and a host may also state the
  version it expects, with a mismatch an error.

What B costs each implementation:

- **Rust.** About 19,000 lines of 0.1 syntax, semantic model and core stay
  frozen beside 1.0, as modules or as the published 0.1.x crates under
  renamed dependencies. The crates copy no code but give the host two `Data`
  types. One `Data` type suffices only if the 1.0 data model is a superset of
  0.1's, as it is if 1.0 only adds big integers or record values. The
  formatter and the language server dispatch per document, and the language
  server's features need both semantic models. The fuzz targets double.
- **Python and TypeScript.** Dispatch in the bindings is small. The linked
  0.1 reader enlarges the wheel and the WebAssembly module, and a playground
  with two readers would likely exceed the 384 KiB gzip budget.
- **C++.** A frozen 0.1 copy of about 9,800 lines in an internal namespace,
  or branches through the 1.0 code. Sanitizer, fuzzing and differential runs
  are needed for each version. Gecode 7 is the strongest user of this.
- **Java.** The same, with about 11,000 lines. The record reader and the
  annotation processor follow the output entries of each version.
- **Builders and generator.** Either 1.0 only, which is the sensible choice
  under any B, or all six builders and the generator's backends carry both
  versions, roughly doubling about 29,000 and 18,000 lines.
- **Conformance.** Every option needs the runner and the grammar check to
  select by version. Under B, every package's CI runs both suites
  indefinitely, and every later 0.1 bug is fixed in Rust, C++ and Java.

### C. A one-time migration tool with no guarantee

`iris migrate FILE...` exists only in the Rust CLI, and Python users get it
through the console script. It parses 0.1, preferably through the published
0.1 crates as a renamed dependency, so that `main` keeps no 0.1 code. Whether
Cargo accepts those crates beside the 1.x workspace crates of the same names
must be checked before relying on it. The tool writes 1.0 text and refuses,
with a location, each construct that has no 1.0 equivalent. It does not
promise the same data. Its tests run it on every 0.1 conformance and format
reader spec, report how many were converted and how many refused, and compare
the data of the format samples as information.

C costs one Rust module and its tests, which grow with the number of changes
in the 1.0 change set. It combines with A or with B.

### The version seam under each option

| | A | B1 | B2 | B3 |
|---|---|---|---|---|
| How the version is chosen | The package reads one version | A host argument | A declaration in the reader spec | The declaration, optionally checked against the host's expectation |
| What is refused | A reader spec without a 1.0 declaration, with a defined error that names Iris 0.1; a host request for another version, as a usage error | An unknown version argument | An unknown declared version, at its location | Both, and a mismatch |
| What 0.x packages do with a 1.0 reader spec | Refuse an `iris 1.0` line with `E-SPEC-SYNTAX` | The same | The same | The same |

Under every option `LanguageVersion` gains a variant, either as a deliberate
breaking change or after it is marked `#[non_exhaustive]`; `iris --version`
and each library report the language versions they read; and the driver
refuses a `--version` it does not know.

### The maintainer's directions of 2026-11-14

These bear on the options without deciding between them.

- **Names declared by the host,** such as `Gecode.max_int`. A package that
  reads both versions keeps 0.1's fixed `gecode.int_max` and `gecode.int_min`
  in its 0.1 reader and a registry of declared names for 1.0. The host API
  that declares names must then say what it does for a 0.1 reader spec.
- **Big integers.** If the 1.0 data model only adds a type, 0.1 data embeds in
  it without loss, so the data side of B is cheap. The typed handles and the
  generated views still differ between the versions.

## Recommendation

Choose A with C, and require a version declaration in Iris 1.0:

1. Iris 1.0 replaces Iris 0.1 in each package's 1.x line. The 0.x line is
   maintained on a branch for a period the maintainer sets.
2. A 1.0 reader spec must declare its language version, in a form that 0.1
   rejects. The `iris 1.0` line of the
   [header idea](../1.0-ideas.md#declare-the-language-version-and-lexical-settings-in-a-header)
   is the natural form; its syntax belongs to the triage of that idea. A 1.x
   package refuses a reader spec without the declaration with an error,
   defined in the 1.0 Specification, that names Iris 0.1 and the 0.x
   packages, and it refuses a declared version it does not read. A host does
   not choose the version; asking for one the package does not read, through
   `parse_version` or the driver's `--version`, is a usage error.
3. Migration help is a best-effort `iris migrate` in the CLI, with no
   guarantee and no quick fixes in the language server. The 1.0
   Specification's appendix of differences from 0.1 is its guide.

The reasons:

- **Cost.** No reader is duplicated in three native code bases, six builders,
  and the generator.
- **Consistency with ADR 0018.** 1.x carries no 0.1 maintenance indefinitely.
- **Reversibility.** The required declaration keeps 0.1 reader specs
  recognizable, so one package can later add 0.1 reading without breaking
  anyone. Choosing B and dropping it later would be a breaking removal.
- **The WebAssembly budget** stays intact.
- **Rust and TypeScript hosts** can already depend on both majors.

The costs:

- Gecode 6.5 users who move to Gecode 7 must convert their reader specs. The
  tool helps but guarantees nothing.
- A Python, Java or C++ host cannot use both published packages side by
  side in one process: it must isolate one version (a Java module layer or
  class loader), or rename and rebuild it (shading in Java, a vendored
  package in Python, another namespace in C++).
- The 0.x line needs a maintenance branch.
- The tool's quality depends on the size of the 1.0 change set.

## Consequences

If the recommendation is accepted:

- The version seam in each implementation stays small: the version literals
  go, each package reports the one language version it reads, and it refuses
  any other.
- The runner and the grammar check still need to select by version, since
  both suites stay in the repository.
- `iris migrate` needs its own specification: what it converts, what it
  refuses, and how it is tested.
- [RELEASING.md](../../RELEASING.md) gains the 0.x maintenance branch.
- A 0.1.x patch release may make the 0.x message for an `iris` line name
  Iris 1.0. The error code and location stay the same, and message wording is
  not normative.

## Alternatives considered

B1, B2 and B3, as weighed above. C alone, with no maintained 0.x line, which
leaves 0.1 users without fixes. Reading both versions only in the packages
backed by Rust, which was rejected because the packages would then disagree
on what they read.

## Condition to revisit

Gecode 7, if it adopts the C++ library, or users of the C++, Java or Python
packages need Iris 0.1 and Iris 1.0 in one process. Then that package adds
B2, which the required declaration allows without a breaking change.

## Points for the maintainer

1. Which of A, B1, B2, B3 and C to choose. The recommendation is A with C and
   a required declaration.
2. How long the 0.x line is maintained, for example until Gecode 7 plus a
   stated period, and on which branch.
3. Whether the 1.0 version declaration is required. This ties to the triage
   of the header idea.
4. Whether Gecode 7 must read the reader specs of Gecode 6.5 users unchanged.
   That is the strongest case for B2 in C++ alone, and the condition to
   revisit.
5. Whether to release Java 0.1.0 at all. Unreleased, it has no 0.1 users, so
   A costs Java nothing.
