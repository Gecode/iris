# gecode-iris-cli

The live CLI reports Iris 1.0. Checking, reading, diagnostics, formatting and
Rust view generation share the new preparation path. `iris gen builder --lang
rust SPEC` prints a Rust builder program of a 1.0 spec and `iris gen --lang rust
SPEC` its record views and handles, named by result path; the other languages
exit 1 naming the task that ports them. `tests/fixtures/jobshop-builder.rs` and
`jobshop-view.rs` record the output for the opening job shop. `read --json` writes plain
record data. Reads have a finite host work limit. Unavailable commands and
output forms fail explicitly.

See [development checks](../../conformance/gaps/README.md) for active checks,
unfinished cases and the saved 0.1 test run. The API descriptions and examples
below describe revision `e32d9f308c9593116505843ef1f3cb432250cd56`.

## Archived 0.1 API

The `iris` command, part of milestone M3 in
[PLAN.md §8.1](../../PLAN.md#81-rust-rust) and the [§4.2
layers](../../PLAN.md#42-the-rust-reference-implementation-is-layered). The
user command checks and formats reader specs, reads inputs through
[gecode-iris-core](../iris-core/README.md), and starts the language server. The
[conformance driver](../iris-driver/README.md), a separate crate, implements
parse-and-resolve, reading, catalog, and dzn output. Parse-only requests never
execute expressions or parameter defaults.

From `rust/`:

```sh
cargo run --locked -p gecode-iris-cli -- --version
cargo run --locked -p gecode-iris-cli -- lsp
cargo run --locked -p gecode-iris-cli -- check path/to/spec.iris
cargo run --locked -p gecode-iris-cli -- check - < path/to/spec.iris
cargo run --locked -p gecode-iris-cli -- read path/to/spec.iris path/to/input.txt
cargo run --locked -p gecode-iris-cli -- read path/to/spec.iris path/to/input.txt --summary
cargo run --locked -p gecode-iris-cli -- read path/to/spec.iris path/to/input.txt --json --param instance=2
cargo run --locked -p gecode-iris-cli -- read path/to/spec.iris path/to/input.txt --dzn
cargo run --locked -p gecode-iris-cli -- read path/to/spec.iris path/to/input.txt --error-format json
cargo run --locked -p gecode-iris-cli -- read path/to/spec.iris - < path/to/input.txt
cargo run --locked -p gecode-iris-cli -- list path/to/spec.iris path/to/input.txt
cargo run --locked -p gecode-iris-cli -- list path/to/spec.iris path/to/input.txt --dzn
cargo run --locked -p gecode-iris-cli -- fmt path/to/spec.iris
cargo run --locked -p gecode-iris-cli -- fmt --check --diff path/to/directory
cargo run --locked -p gecode-iris-cli -- gen builder --lang rust path/to/spec.iris
cargo run --locked -p gecode-iris-cli -- gen --lang rust path/to/spec.iris
cargo run --locked -p iris-driver -- parse path/to/spec.iris --version 0.1
cargo run --locked -p gecode-iris-cli -- conformance target/debug/iris-driver ../conformance/cases/0.1/smoke
cargo run --locked -p gecode-iris-cli -- completions bash
cargo run --locked -p gecode-iris-cli -- man-pages path/to/man1
cargo test --locked -p gecode-iris-cli
cargo test --locked -p gecode-iris-cli --test stdin
cargo test --locked -p gecode-iris-cli --test share
cargo test --locked -p gecode-iris-cli --test complete
cargo test --locked -p gecode-iris-cli --test gen
cargo test --locked -p gecode-iris-cli --test diagnostics
cargo test --locked -p iris-driver --test parse_conformance -- --nocapture
```

`iris check SPEC` prints `SPEC: ok`, optionally with the format name, and exits
0. A language error exits 1 and prints a Gecode-compatible location/message
header, with the error code in brackets at its end, followed by a source
excerpt and caret. The added excerpt is a CLI
presentation choice: Gecode's parse diagnostics have only the header. Reported
virtual capture lines remain in the header; the excerpt uses the raw source.
The renderer escapes control characters in diagnostic text and excerpts.
Usage errors exit 2; file acquisition and resource failures exit 1.
`iris --version` reports the Cargo package version and supported language versions
(currently `iris 0.1.0 (languages: 0.1)`).

## Error output

`iris check`, `read` and `list` print diagnostics on standard error, so standard
output carries only results. `--error-format human`, the default, prints the
text described here, whose first line ends with the error code, such as
`[E-EXPECTED-VALUE]`; `iris gen` prints a rejected spec's error the same way. `--error-format json` prints the canonical error document
that the conformance driver writes, on one line, matching
[error.schema.json](../../spec/schema/error.schema.json); the commands stop at
the first error, so there is at most one. A failure outside the language, such
as an unreadable file or a write error, has no code and prints as text in both
formats. The option is not called `--json` because `read --json` already
selects the data output, and the two combine: `read --json --error-format json`
prints a data document on success and an error document on failure. Clap's
help and usage errors are text.

| Status | Meaning |
|---|---|
| 0 | Success. |
| 1 | An Iris error, or a file, resource or output failure. |
| 2 | A usage error, such as a missing operand or an unknown option value. |

`tests/diagnostics.rs` checks the codes in the text and validates the JSON
against the schema.

## Standard input

`iris check`, `read`, `list`, `gen` and `gen builder` read standard input for
the operand `-`, in place of a file, as `iris fmt -` does. It may stand for
the reader spec or for one input: `iris read - input.txt < spec.iris` and
`iris read spec.iris a.txt - < b.txt` both work. Standard input can be read
only once, so a second `-`, as in `iris read - -` or `iris read spec.iris - -`,
is a usage error that exits 2 with the message `iris read: standard input can
be read only once, so at most one operand may be -`, before anything is read.
To name a file called `-`, write a path such as `./-`.

Diagnostics and output name standard input `<stdin>`, the name `iris fmt`
uses: in the location of an error and in its excerpt header, in the `origin`
of `input_location` or `spec_location` in a `--error-format json` document (a
string, as the schema requires), in the line of `iris check`, and in the file
headers of a summary and a listing. `--stdin-filepath PATH` gives standard
input that name instead, so a buffer piped from an editor is reported under its
own path. The path is only a name: it need not exist, and it is never read.
`iris gen` takes its name for the generated module, namespace or class from
it too, so `iris gen --lang java - --stdin-filepath jobshop.iris` prints
`class Jobshop`, where `<stdin>` gives `class Stdin`. The option requires the
operand `-`; without one it is a usage error that exits 2. A failure to read
standard input exits 1 and names it like a file.

`iris lsp` speaks LSP on standard input, so it takes no file. `iris
conformance` takes a driver command and directories of cases, which standard
input cannot stand for. `iris completions` and `iris man-pages` read nothing.

`tests/stdin.rs` checks the commands and the usage errors, and
`tests/diagnostics.rs` validates errors from standard input against the schema.

The command runs in the library: `gecode_iris_cli::run(args)` takes the process
arguments, program name first, and returns the exit status as a `u8`. It
writes to the process's standard output and error, flushes standard output
before it returns, and never exits the process. Help and usage messages name
the program from the first argument, as clap does. The `iris` binary only
passes `std::env::args_os()` to it, and the Python package's `iris` console
script calls it through the extension module (see the [Python
README](../../python/README.md#the-iris-command)).

## Reading input

`iris read SPEC FILE... [--summary|--json|--dzn] [--param NAME=VALUE]...
[--stdin-filepath PATH] [--error-format human|json]`
defaults to `--summary`. Each file has a header with its path and optional
format name. Entries follow in definition order: name, value type, scalar
value or array shape. As in `gecode-instance -summary`, arrays show the outer
size, then the minimum and maximum second-level row lengths (0 for an empty
outer array), then `x ...` for every deeper dimension. Scalar strings use
escaped quotes and control characters. Rendering is iterative, takes linear
work in stored data and output bytes, and copies no subtrees.

Output options are mutually exclusive. `--json` uses
canonical JSON; `--dzn` uses the exact bytes in [Specification appendix
B](../../spec/0.1/appendix-b-dzn.md), including its float spelling, type
comments, and final LF rules. Multiple files concatenate JSON or dzn documents
without headers or extra separators; summaries retain each file's header.
Output is buffered until all files have been read successfully. Split assignments at the first `=`; the remainder is the exact
string value. Repeated keys replace their earlier values without moving their
supplied positions. Parameters apply to every file. Runtime language errors
exit 1 with an input location, message and code, bounded excerpt, caret,
and active reader-spec line. No partial read data is printed. File/serialization failures
exit 1; usage errors exit 2.

`iris list SPEC FILE... [--param NAME=VALUE] [--stdin-filepath PATH]
[--error-format human|json]`
matches Gecode's `-list`: print each file's instance count, then numbered names
when all are usable, with first rejection summaries in `(failed: MESSAGE)`. Without usable names, only failed
instances get individual lines. Catalog traverses every instance even when the
caller supplies a selector. Add `--dzn` to render that catalog data with the
same writer as `iris-driver catalog --format dzn`, without listing headers. The
plain listing keeps Gecode's command-line behavior; catalog dzn is an
additional CLI representation (Gecode's `-list` and `-dzn` select separate
modes).

## Conformance

`iris conformance DRIVER [ROOTS...] [--driver-id ID] [--filter TEXT]
[--version 0.1] [--timeout SECONDS]` reuses the `gecode-iris-conformance` library.
It prints the same case lines and final report as `iris-conformance run`.
The driver is a command string split using shell quoting, with no shell
execution or expansion; quote paths with spaces inside the string. Roots are
relative to the invocation directory. With none, the default is
`conformance/cases/0.1`, intended for invocation from the repository root;
from `rust/` or an installed binary, supply explicit roots.

The language version defaults to `0.1` (the only supported version), and the
positive timeout defaults to 30 seconds per case. `--filter` selects a path
substring. `--driver-id` selects that driver's precise known-failure annotations;
without it, no exemptions apply. Exemptions cannot hide arbitrary differences;
stale annotations produce XPASS and fail the run. These options mirror
`iris-conformance run`, with its `--driver` supplied positionally.
Exit 0 means no FAIL or XPASS, exit 1 means at least one, and exit 2 means a
usage, configuration, loading, or zero-selection error. See the
[runner contract](../../conformance/README.md#running-cases) for exemptions and
driver protocol details.

## Shell completions and man pages

`iris completions SHELL` prints a completion script for `bash`, `zsh`,
`fish`, `powershell` or `elvish`, generated from the command line by
`clap_complete`. `iris man-pages DIR` writes a man page for `iris` and one for
each command, such as `iris-read.1` and `iris-gen-builder.1`, generated by
`clap_mangen`; it creates `DIR` if needed and replaces pages of the same names.
A page names no version, so the pages stay the same from one release to the
next; `iris --version` names it. To install them from an installed `iris`:

```sh
iris completions bash > ~/.local/share/bash-completion/completions/iris
iris completions zsh > ~/.zfunc/_iris        # a directory on fpath
iris completions fish > ~/.config/fish/completions/iris.fish
iris man-pages ~/.local/share/man/man1
```

The release archives carry the same files in `share/`:
`share/completions/iris.bash`, `share/completions/_iris` for zsh and
`share/completions/iris.fish`, and `share/man/man1/*.1`. Copy them to the
places above, or under an installation prefix such as `/usr/local/share`.
The files are checked in at [share/](share/), because cargo-dist's `include`
in [dist-workspace.toml](../../dist-workspace.toml) copies files that exist
before the build and runs no command of ours. A generator in a build script or
a release step would have to build and run `iris` for each target; checked-in
files keep the release build unchanged. `tests/share.rs` fails when they differ
from what the two commands print. After a change to the command line, write
them from `rust/`:

```sh
IRIS_BLESS=1 cargo test --locked -p gecode-iris-cli --test share
```

## Language server

`iris lsp` serves framed LSP over stdin/stdout through
[gecode-iris-lsp](../iris-lsp/README.md), with parse and resolution diagnostics.
See that crate's README for editor startup, synchronization, and encodings.
Errors go to stderr; the server exits 0 after shutdown/exit, or 1 on failure.

## Formatting

`iris fmt PATH...` formats files in place using the
[approved style](../../docs/formatting.md). Directory operands recurse into
all regular files whose names end in `.iris`, including hidden files and
files matched by `.gitignore`. Explicit file operands may have any suffix.
Symlinks are skipped, including explicit operands; directory symlinks are
never traversed. Directory entries are processed in path order. A changed file
is written to a temporary file beside it, which then replaces the original with
the original's permissions, so a failed write leaves the original intact. The
directory must therefore be writable.

- `--check` leaves files unchanged, reports each file that would change on
  stderr, and exits 1 if any would change.
- `--diff` leaves files unchanged and prints unified diffs on stdout. Each
  header names the file, then a tab and `original` or `formatted`, so
  `patch -p0` applies the diff even to names with spaces. A difference alone
  does not change its exit status; combine it with `--check` to print diffs
  and exit 1 when formatting is needed.
- `-` must be the only operand. It reads standard input and normally prints
  the formatted reader spec on stdout, even if already formatted. `--check`
  suppresses that output; `--diff` prints a diff instead. With both options,
  it prints only the diff and checks for changes.
- `--stdin-filepath PATH` uses that path for `.editorconfig` lookup and
  diagnostics; the path need not exist and is never written. Without it,
  standard input uses width 100 without looking up configuration and is named
  `<stdin>` in diagnostics and diffs. This option requires `-`.

For files and named standard input, only `max_line_length` from `.editorconfig`
affects formatting. Lookup uses `ec4rs`, including ancestor configurations,
globs, overrides and `root = true`; unlike `ec4rs` alone, an `.editorconfig`
that exists but cannot be opened is an error rather than skipped. An absent or `unset` property, or `off`,
means width 100. Other values must be positive integers; invalid widths and
configuration read failures are reported with exit status 1. No other property
controls formatting: indentation is always two spaces, for example.

Syntax errors and invalid UTF-8 are source errors: they are reported with a
location and source excerpt, the file is left unchanged, and the command exits
1. Invalid bytes are replaced only in the diagnostic excerpt. Formatting needs
valid syntax, without requiring successful semantic analysis.
Processing continues after per-file failures, so successful files are still
formatted. Any source, configuration, or I/O failure makes the overall exit
status 1, regardless of other successes. Otherwise it exits 0, except when
`--check` finds changes. Usage errors exit 2.

The two formatter dependencies are `ec4rs` 1.2 for the required EditorConfig
lookup and `similar` 2.7 for unified diffs, including context and missing-final-
newline markers. Both use their default features and add no transitive
dependencies. This avoids maintaining a configuration parser or diff algorithm.
CLI tests use temporary directories with a `root = true` boundary that
supplies no properties unless a test sets them; configuration above the
temporary directory cannot affect results.

## Generating builders

`iris gen builder --lang LANGUAGE SPEC` prints a program that builds the reader
spec with the spec builder of that language, through
[gecode-iris-gen](../iris-gen/README.md). The languages are `rust`, `python`,
`cpp`, `java`, `kotlin` and `typescript`. The program is a complete file: its `builder` function returns the
`SpecBuilder`, and for Rust and TypeScript its handles too, and running it
prints the spec's source.

A spec that `iris check` rejects exits 1 with the same message on standard error
and nothing on standard output. A file that cannot be read also exits 1, and an
unknown language or a missing `--lang` is a usage error with exit 2.
`tests/fixtures/jobshop-builder.rs`, `jobshop-builder.py`,
`jobshop-builder.cpp`, `jobshop-builder.java`, `jobshop-builder.kt` and
`jobshop-builder.ts` record the output for the jobshop format; after an
intended change to the generated code, write the new output there.

The round trip checks what the programs do, from `rust/`:

```sh
cargo test --locked -p gecode-iris --test builder_round_trip -- --nocapture
```

It generates a builder for every `.iris` file under the roots that
`gecode-iris/tests/round_trip/mod.rs` lists, `conformance/cases/1.0` for now,
then formats, lints, compiles and runs them, and compares each printed spec with
its original as a syntax tree; the printed spec must also read every case as the
case expects. The same program compiles each spec's view and its `iris!`
expansions, from the file and inline, checks that their handles have the
builder's types and paths, reads each case through both expansions and
`Spec::parse`, which must agree, and compares every successful read through the
record views, the view handles and the builder's handles with untyped access.
A second binary brings a view into a crate in each of the three ways below, with
warnings as errors.

Its first line gives the counts. `compared` is the files that `iris check`
accepts and `skipped` is the files that it rejects, so the two add up to the
whole corpus; nothing else is skipped. `extra` is the specs beyond the corpus,
which go through the same steps: the layout forms at several widths, the
operands of `clippy::eq_op`, names that a program uses itself, and the limit
specs at the nesting limits of the syntax, which only build and print. Its
second line counts the `iris!` outcomes, record views and handle entries
compared.

The ignored `builder_round_trip_typescript` test does the same for TypeScript
programs with oxfmt, oxlint and tsc, and runs them in Node; see
[gecode-iris-gen](../iris-gen/README.md#typescript-views) for its command.

## Generating views

`iris gen --lang LANGUAGE SPEC` prints a module of record views and declared
handles for a text spec, through [gecode-iris-gen](../iris-gen/README.md). The
handles have the types a spec builder returns, so `data.get` gives the same host
types. Rust, Python, C++, Java, Kotlin and TypeScript have view printers. For
Rust, with the record views shortened:

```rust
// Typed views and handles of a reader spec, generated by `iris gen --lang rust`.
use gecode_iris::build::{D1, D2, Field, Int, Record};
#[allow(dead_code)]
pub fn root(data_: &gecode_iris::Data) -> Root<'_> {
    Root(data_.record().expect("record data").root())
}
// ... the structs Root, RootJobs and RootJobsSteps, with an accessor per field
#[allow(dead_code, non_upper_case_globals)]
pub const n: Field<Int> = Field::declared(&["n"]);
#[allow(dead_code, non_upper_case_globals)]
pub const jobs_m: Field<Int, D1> = Field::declared(&["jobs", "m"]);
#[allow(dead_code, non_upper_case_globals)]
pub const jobs_steps_duration: Field<Int, D2> = Field::declared(&["jobs", "steps", "duration"]);
```

Save the output to a file and bring it into a crate in one of three ways:

```rust
mod jobshop; // the output is src/jobshop.rs

mod jobshop {
    include!("jobshop.rs"); // relative to this file; suits a build script's output
}

include!("jobshop.rs"); // the views, handles and the `use` join this module
```

The first two give a module of its own, so prefer them. With the third, the
including module must not define or import the same names: an entry `main` clashes
with `fn main`, and a second `use` of `Field` is an error.

Use the handles by path, as in `data.get(jobshop::jobs_steps_duration)`, and the
record views through `jobshop::root(&data)`. The constants are lowercase, like
their fields, so any import of one has a cost: after `use jobshop::*`,
`use jobshop::n` or the third form above, a `let n = 3;` in that scope declares
no variable. It becomes a pattern that matches the constant, and normally fails
to compile with a type mismatch. A `match` arm of that name changes the same way.
The record views bind only `data_` and `value_`, which no handle is named.
Each item carries its own `#[allow(...)]`, since an inner attribute of the file
would be an error in the second and third forms.

A handle is named by its result path joined with `_`, in snake case: `fn` is the
raw identifier `r#fn`, and `self`, `super` and `crate` end in `_`. A name wider
than 40 columns keeps its start and ends in `_` and eight hex digits of a hash
of the whole name, so it does not depend on the other fields. Two paths with
one name, such as a root field `a_b` and the field `b` of a record `a`, are an
error that names both, and so is a path named `spec` or `root`, which `iris!`
keeps for its own members: rename one of the fields. Each handle holds its path
as the field names. A field that may be absent gets `Maybe`, and one without one
value type or depth through its variant arms gets `Dyn` or `DynDepth`. Exit
statuses are those of `iris gen builder`. `tests/fixtures/jobshop-view.rs`
records the output for the jobshop format; after an intended change to the
generated code, write the new output there. `gecode-iris`'s `build_jobshop` test
includes that file and checks that its handles have the builder's types.

From `rust/`, this checks what each handle promises, without compiling:

```sh
cargo test --locked -p gecode-iris --test view_soundness -- --nocapture
```

`view_soundness` checks that every handle reads every successful conformance
case, and that a wrong handle is found. The round trip above compiles the views
and compares them with untyped access.

`iris gen --lang python SPEC` prints a module of handles declared with
`gecode_iris.build.declared`, one per field of a result, named as the Rust
handles are and read as `data[jobshop.jobs_steps_machine]`:

```python
"""Typed handles of a reader spec, generated by `iris gen --lang python`."""

import gecode_iris.build as ib

n = ib.declared(("n",), ib.IntField[int])
jobs = ib.declared(("jobs",), ib.RecordField[list[ib.Record]])
jobs_m = ib.declared(("jobs", "m"), ib.IntField[list[int]])
# ... jobs_steps, jobs_steps_machine and jobs_steps_duration
```

`tests/fixtures/jobshop-view.py` records the output for the jobshop spec, and
`gecode-iris`'s ignored `python_views` test checks views of every spec in
`conformance/cases/1.0` and `formats` with ruff, ty, pyright and mypy and reads
each case through them; see
[gecode-iris-gen](../iris-gen/README.md#python-views) for its command.

`iris gen --lang cpp SPEC` prints a header of `inline constexpr` handles in a
namespace named after the spec's file, read as `data.get(jobshop::machine)`:

```cpp
// Typed handles of a reader spec, generated by `iris gen --lang cpp`.
#pragma once

#include <iris/handle.hpp>

#include <cstdint>
#include <string>

namespace jobshop {

inline constexpr iris::Field<std::string, 0, iris::Presence::Maybe> name{
    "name"};
inline constexpr iris::Field<std::int64_t> n_jobs{"n_jobs"};
inline constexpr iris::Field<std::int64_t, 2> machine{"machine"};

} // namespace jobshop
```

Every depth gets a typed handle, and an entry without one value type and depth
gets an `iris::DynField`. The header passes clang-format and clang-tidy 22.1.8
with the settings of `cpp/`. `tests/fixtures/jobshop-view.hpp` records the
output for the jobshop format, and `gecode-iris`'s ignored `cpp_views` test
compiles views of every format and reads each case through them; see
[gecode-iris-gen](../iris-gen/README.md#views) for its command.

`iris gen --lang java SPEC` prints a class of `public static final` handles
named after the spec's file, read as `data.get(Jobshop.machine)`:

```java
// Typed handles of a reader spec, generated by `iris gen --lang java`.

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.StringField;
import java.util.List;
import org.jspecify.annotations.Nullable;

public final class Jobshop {
  public static final StringField<java.lang.@Nullable String> name = string0("name").optional();
  public static final IntField<java.lang.Long> nJobs = int0("n_jobs");
  public static final IntField<java.lang.Long> nMachines = int0("n_machines");
  public static final IntField<List<long[]>> machine = int2("machine");
  public static final IntField<List<long[]>> duration = int2("duration");

  private Jobshop() {}
}
```

The class has no package line; add one after the first comment. The types of
`java.lang` are qualified, and the Kotlin view below imports the standard
library's types it names, so that classes such as `Long` or `String` in the
package cannot take their place. Depths 0 to 3
get handles of a view type, such as `List<long[]>`, deeper entries read a
`Value`, and an entry without one value type and depth gets a `DynField`.
`iris gen --lang kotlin SPEC` prints an object of the same handles, read as
`data[Jobshop.machine]`:

```kotlin
// Typed handles of a reader spec, generated by `iris gen --lang kotlin`.

import dev.gecode.iris.build.IntField
import dev.gecode.iris.build.StringField
import dev.gecode.iris.kotlin.build.int0
import dev.gecode.iris.kotlin.build.int2
import dev.gecode.iris.kotlin.build.string0
import kotlin.Long
import kotlin.LongArray
import kotlin.String
import kotlin.collections.List

public object Jobshop {
    public val name: StringField<String?> = string0("name").optional()
    public val nJobs: IntField<Long> = int0("n_jobs")
    public val nMachines: IntField<Long> = int0("n_machines")
    public val machine: IntField<List<LongArray>> = int2("machine")
    public val duration: IntField<List<LongArray>> = int2("duration")
}
```

The views pass google-java-format and ktfmt in kotlinlang style.
`tests/fixtures/jobshop-view.java` and `jobshop-view.kt` record the output for
the jobshop format, and `java/iris-views` compiles views of every format and
reads each case through them; see
[gecode-iris-gen](../iris-gen/README.md#views).

`iris gen --lang typescript SPEC` prints a module of object literals typed as
the `Handle` of `gecode-iris`, named by their result path joined with `_` and
read as `data.get(jobshop.jobs_steps_machine)` after
`import * as jobshop from "./jobshop-view.ts"`. For the opening job shop:

```ts
// Typed handles of a reader spec, generated by `iris gen --lang typescript`.

import type { Handle as $Handle } from "gecode-iris";

export const n: $Handle<"int", 0, "required"> = {
  path: ["n"],
  valueType: "int",
  depth: 0,
  presence: "required",
};

export const jobs: $Handle<"record", 1, "required"> = {
  path: ["jobs"],
  valueType: "record",
  depth: 1,
  presence: "required",
};

export const jobs_m: $Handle<"int", 1, "required"> = {
  path: ["jobs", "m"],
  valueType: "int",
  depth: 1,
  presence: "required",
};

export const jobs_steps: $Handle<"record", 2, "required"> = {
  path: ["jobs", "steps"],
  valueType: "record",
  depth: 2,
  presence: "required",
};

export const jobs_steps_machine: $Handle<"int", 2, "required"> = {
  path: ["jobs", "steps", "machine"],
  valueType: "int",
  depth: 2,
  presence: "required",
};

export const jobs_steps_duration: $Handle<"int", 2, "required"> = {
  path: ["jobs", "steps", "duration"],
  valueType: "int",
  depth: 2,
  presence: "required",
};
```

A depth above 8 gets the depth `null`, and a field without one value type and
depth gets the value type `"dyn"`. A keyword, or a name with a leading or
trailing `_`, is exported through an alias, `export { $if as if }`, and a
field named `then` or two paths of one name exit 1. The module passes oxfmt
and oxlint with the settings of `typescript/`. `tests/fixtures/jobshop-view.ts`
records the output above, and `gecode-iris`'s ignored `typescript_views` test
type-checks views of every 1.0 spec and reads each case through them; see
[gecode-iris-gen](../iris-gen/README.md#typescript-views) for its command.

## Conformance driver

`iris-driver parse SPEC [--params JSON] [--version 0.1]` implements the
[driver protocol](../../conformance/README.md#four-driver-commands). It emits
only the parse-success document (exit 0) or a canonical error (exit 1).
Misuse exits 2 and host failures exit 3, with empty stdout. Parse parameters
must be an empty JSON object; duplicate members, non-string values, malformed
Unicode, extra documents, unknown/repeated options, and unsupported versions
are rejected.

`iris-driver read SPEC INPUT [--params JSON] [--version 0.1]` returns canonical
data (exit 0) or a canonical language error (exit 1). It buffers output before
writing stdout. Host failures exit 3; unsupported reached features and misuse
exit 2, both with empty stdout. Parameters are decoded as ordered string pairs,
with exact values and duplicate rejection. Unknown names fail before input
UTF-8 validation. Parameter defaults execute even when overridden.

`iris-driver dzn SPEC INPUT [--params JSON] [--version 0.1]` performs the same
read and emits dzn on success. `iris-driver catalog SPEC INPUT [--params JSON]
[--version 0.1] [--format json|dzn]` renders catalog data, defaulting to JSON.
Both read and catalog defer eligible instance rejections while keeping hard
errors immediate. Language failures remain canonical error JSON (exit 1) for
both output formats. All driver documents are buffered before stdout; writer
and stdout I/O failures use the existing host-failure status 3.

The integration test discovers and loads the entire `conformance/cases/0.1`
tree through the runner library, selects exactly `Operation::Parse`, and gives
those case directories to the existing runner. Non-parse cases are excluded
before invocation, never silently passed or exempted. Counts follow the current
tree, including generated Specification examples and pinned supplements.

Messages match the pinned reference for ASCII failures. A valid non-ASCII
character rejected by the lexer is rendered as its Unicode scalar; Gecode's
single-byte message can be invalid Unicode and cannot always be reproduced
byte for byte in canonical JSON. Codes and locations follow the Specification.

The `read_conformance` test requires every discovered case in
`conformance/cases/0.1` and `formats` to pass through `iris-driver`. It prints
counts by operation and area; new cases run automatically. The current total
is 971 cases (158 parse, 764 read, 30 catalog, 19 dzn). No driver ID is needed:
Rust must match the primary expectations without exemptions. The
[conformance workflow](../../.github/workflows/conformance.yml) also runs both
roots through `iris-conformance run` against the built driver on every push
and pull request, on Ubuntu and macOS alongside the Gecode adapter runs, and
on Windows.

```sh
cargo test --locked -p iris-driver --test read_conformance -- --nocapture
```

Read and catalog enforce [Specification §10's work budgets](../../spec/0.1/10-work-budgets.md):
2^20 idle units and 2^20 + 16*N expression units for the entire original input's
byte length N. Both allowances span all traversed instances and deferred
rejections. Equality is accepted; an excess charge immediately returns
`E-BUDGET`, including in skipped instances and catalog. Parse performs no
budgeted execution.

The ignored differential test runs 256 bounded scalar probes with fixed seed
73003, 384 array/read probes with seed 73004, 384 repeat probes with seed
73005, 384 line/sections probes with seed 73006, and 512 checks probes with
seed 73007, plus 512 params/instances/catalog probes with seed 73008 and 640
dzn probes with seed 73010 (3,072 total). JSON results use the independent
canonical validator; dzn bytes compare exactly. Scalar probes cover input
spellings, arithmetic boundaries, frozen types, settings, control flow,
functions, comparisons, and error order. Array/read probes cover ranks 1–4,
zeros, subtree copies, offsets and promotion, all nine layouts, byte alphabets,
sentinel/eol lists, aggregates, indexing, and comprehensions. Per-family counts
are printed. Repeat probes cover count admission and fresh frames, termination
and scanning, stores and aliases, ragged lists, missing rows and type/depth
consistency, nested columns, index statements, and progress diagnostics.
Line/sections probes cover capture boundaries and references, selected
commitment and ranges, line search, skips and token expectations, arm order,
termination and stores, and nested execution. CLI diagnostics also check
capture spans, repeated-arm precedence, missing-arm locations and interleaved
section and repeat contexts. Both CLI entry points exercise sections at the
parser's nesting boundary and serialize deeply dimensional arrays in arm
bodies. Every generated reader spec is validated before either driver runs. The
test preserves a temporary reproducer and prints commands on the first
mismatch. Build the pinned adapter from the repository root, then run from
`rust/`:

```sh
adapter=$(../conformance/adapters/gecode/build.sh)
GECODE_ADAPTER="$adapter" cargo test --locked -p iris-driver --test scalar_differential -- --ignored --nocapture
```

Checks execute immediately outside instances. False checks report a saved
record start when a record witness exists, the current input cursor otherwise,
and a path of lifted indices followed by retained `all` indices. Hard errors
inside checks retain a null path. The CLI location table asserts all 33 pinned
probes beyond conformance's primary comparison, including source lines, raw
spans, contexts, empty bodies, Unicode byte positions, and explicit selections.
Deep checks exercise both user and driver routes at parser admission limits
and on 16,384-dimensional values without recursive JSON decoding.

The seed-73008 group has eight families of 64 probes: parameter conversions and
reexecution, ordinal/name selection, deferred checks, catalog checks, catalog
sections, local frames and records, and usable names. Bounds are 1–8 instances,
1–4 array leaves, sampled payloads -3–5, and 1–8 parameters. Another 34 pinned
location probes assert code, input coordinates, reader-spec line, context, and
record path for parameters, selection, skipped bodies, and deferred rejections.

The seed-73010 group covers finite binary64 bit patterns and spelling
boundaries, including signed zero, extremes and subnormals; all ASCII string
bytes and multibyte UTF-8; the frozen name quoting set; empty, rectangular,
ragged and cross-parent shapes at depths 1–10; records; catalog summaries; and
read failures. A separate differential test checks all 50 signed values in
appendix C.4: Iris emits their exact fixed spelling, and the pinned reference
omits leaf text. The CLI test compares all 21 dzn cases against the driver,
including catalog, parameters, repeated input files, empty documents, and error
output boundaries.
