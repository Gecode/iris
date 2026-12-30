# gecode-iris-cli

The `iris` command reads inputs through Iris 1.0 reader specs, and checks,
formats and generates code from the specs. This README documents every
command, option and exit status. They are a contract once published
([ADR 0025](../../docs/adr/0025-public-contracts.md)), and so are the JSON and
dzn that the commands print. The wording of messages, summaries, listings and
help is for people and may change in any release.

There is no migration command from Iris 0.1. The 0.1 command, its driver and
their tests are described in this file at the saved revision
`e32d9f308c9593116505843ef1f3cb432250cd56`; see
[development checks](../../conformance/gaps/README.md).

## Commands

```text
iris read SPEC INPUT... [--summary | --json | --dzn] [--index N | --key K | --all]
    [--param NAME=VALUE]... [--library FILE]... [--max-work UNITS]
    [--max-file-bytes BYTES] [--stdin-filepath PATH] [--error-format human|json]
iris list SPEC INPUT... [--json] [--param NAME=VALUE]... [--library FILE]...
    [--max-work UNITS] [--max-file-bytes BYTES] [--stdin-filepath PATH]
    [--error-format human|json]
iris check SPEC [--library FILE]... [--max-file-bytes BYTES] [--stdin-filepath PATH]
    [--error-format human|json]
iris fmt PATH... [--check] [--diff] [--stdin-filepath PATH]
iris gen --lang LANGUAGE SPEC [--library FILE]... [--max-file-bytes BYTES]
    [--stdin-filepath PATH]
iris gen builder --lang LANGUAGE SPEC [--library FILE]... [--max-file-bytes BYTES]
    [--stdin-filepath PATH]
iris lsp
iris conformance DRIVER [ROOT]... [--version VERSION] [--filter TEXT]
    [--skip TEXT]... [--driver-id ID] [--timeout SECONDS] [--counts-json PATH]
iris completions SHELL
iris man-pages DIRECTORY
```

| Command | What it does |
|---|---|
| [`read`](#reading-input) | Prints one instance, or every instance, of each input as a summary, JSON or dzn. |
| [`list`](#listing-instances) | Prints the instances of each input with their keys and rejections. |
| [`check`](#checking-a-reader-spec) | Checks a reader spec without an input. |
| [`fmt`](#formatting) | Formats reader specs in place, or shows what would change. |
| [`gen`](#generating-views) | Prints the typed views and handles of a reader spec. |
| [`gen builder`](#generating-builders) | Prints a program that builds the reader spec. |
| [`lsp`](#language-server) | Serves the language server on standard input and output. |
| [`conformance`](#conformance) | Runs conformance cases against a driver. |
| [`completions`, `man-pages`](#shell-completions-and-man-pages) | Print a completion script and write the man pages. |

Options may stand before, between or after the operands. `iris help COMMAND`
and `--help` with any command print its help, and `iris --version` prints
`iris VERSION (languages: 1.0)`: the package version and the language versions
that the command reads.

From a checkout, run it in `rust/` as `cargo run --locked -p gecode-iris-cli --
COMMAND`.

## Exit statuses

| Status | Meaning |
|---|---|
| 0 | Success, or help and version output. |
| 1 | An Iris error, such as a source, library, call, input, check or export error, or a failure outside the language: a file that cannot be read, a stop at a limit, or output that cannot be written. |
| 2 | A usage error. Nothing is read and nothing goes to standard output. |

Two commands give 1 a meaning of their own. `iris fmt --check` exits 1 when a
file would change, and `iris conformance` when a case fails. `iris conformance`
uses 2 for every run without a result: a driver string or case that it cannot
load, a selection without cases, and a report or `--counts-json` file that it
cannot write.

A result goes to standard output only, and diagnostics to standard error only.
`read`, `list`, `check` and `gen` print their result once it is complete, so a
failure leaves standard output empty, also when an earlier input of several was
fine. When standard output is closed or full the command exits 1, and when
standard error is, the diagnostic is lost and the status stays the same.

These are usage errors, each found before any file is read:

- an unknown command or option, a missing operand or an option value that does
  not parse: `--index` that is not an integer from 0 to 2^63 - 1, `--max-work`
  or `--max-file-bytes` that is not an integer from 1 to 2^64 - 1, `--timeout`
  that is not a positive number, and `--param` without `=` or with an empty
  name;
- options that exclude each other: `--index`, `--key` and `--all`; two of
  `--summary`, `--json` and `--dzn`; `--all` with `--dzn`;
- `--dzn`, `--index`, `--key` or `--all` with `iris list`, which has none of
  them;
- `-` given more than once among the reader spec, the libraries and the
  inputs, and `--stdin-filepath` without a `-`;
- the same `--param` name given twice.

`tests/operations.rs`, `tests/complete.rs` and `tests/exit_status.rs` check the
statuses, and `tests/share.rs` that the synopsis above has exactly the
options that `--help` lists for each command.

## Checking a reader spec

`iris check SPEC` prepares the reader spec, with the libraries of `--library`,
and prints `SPEC: ok`, followed by ` (format NAME)` when the spec names its
format. It reads no input, so it does not run parameter defaults, and
`--max-work` does not apply. The first error of the spec or a library is
reported as [Error output](#error-output) describes.

## Reading input

`iris read` reads each input through the reader spec and prints, after every
input has been read, one result per input:

- `--summary`, the default: a header with the input's name and the spec's
  format name, then each top-level field in definition order with its type
  and its value: `int 3`, `bool true`, `float 0.5`, `decimal 1.25`,
  `bigint 99999999999999999999`, `string "hi"` with control characters
  escaped, `array N` with the length, `matrix RxC`, `record`, `variant TAG`
  for a choice, or `absent`;
- `--json`: the plain record JSON, one document per line. It is the `data` of
  the [canonical document](../../spec/1.0/data.md) without the schema: a bigint
  is a string, a decimal is the int of its stored units, a choice has the
  member `$tag`, an absent field has no member and an absent array element is
  `null`. A matrix is the array of its rows, without its shape;
- `--dzn`: MiniZinc data, the translation of the [Specification's dzn
  section](../../spec/1.0/data.md#dzn), or an `E-EXPORT-*` error when the
  result has no dzn form.

Selection follows the Specification's [one file, several
instances](../../spec/1.0/operations.md#one-file-several-instances). Without
a selector a read needs a file of one instance. `--index N` reads the
instance at the zero-based index N. `--key K` reads the only instance whose
key is K: K is an int when the declared key is an int, possibly optional, and
K spells a signed 64-bit integer, and a string otherwise, so `--key 1` on a
string key selects the string `"1"` and never an index. A key of the wrong
type, or a key where the spec declares none, fails with `E-CALL-SELECTOR`;
no match, two instances of one key and a file of several instances without a
selector fail with `E-CALL-SELECTION`. `--all` reads every instance: `--json`
prints an array of plain records on one line per input, `[]` for none, and the
summary prints `INPUT: N instances` and then each instance's summary under
the header `INPUT instance I`. A rejected instance fails `--all` with the
first rejection, while `--index` and `--key` still read the others. An error
that is no rejection, such as a truncated file, fails every operation on the
file, whichever instance is selected. The selector applies to every input.

`--param NAME=VALUE` gives the parameter NAME the exact text after the first
`=`, which may be empty or contain `=`. The arguments apply to every input
and to `list`. An unknown name, a missing required argument and a value that
does not convert fail with `E-CALL-PARAMETER`. Giving a name twice is a usage
error.

`--library FILE` registers the [library](../../spec/1.0/operations.md#prepare-once)
declared in FILE before the spec's names resolve; repeat it to register
several, in order. `check`, `read`, `list`, `gen` and `gen builder` take it.
A library that does not parse fails with its `E-LIBRARY-*` error, and a
namespace given twice with `E-SOURCE-LIBRARY`, each shown with an excerpt of
that library.

Reads have finite limits. `--max-work UNITS`, 10000000 by default, the budget
of the language server and the conformance driver, bounds the work of one
operation on one input: parameters, every instance, skipped ones too, and
the catalog or dzn output. `--max-file-bytes BYTES`, 64 MiB (67108864) by
default, bounds each file read: the reader spec, each library, each input and
standard input. Either stop exits 1 with text that names the file and the
option to raise. Both values are at least 1, and neither has an unlimited
setting.

`tests/operations.rs` checks selection, duplicate keys, read-all, every kind of
value, parameters, libraries, limits, overflow and truncated input. The `cli`
test of [iris-driver](../iris-driver/README.md) compares `check`, `read` and
`list` with the driver on every case of `conformance/cases/1.0` and `formats`.

## Listing instances

`iris list` prints each input's instance count, then a line for each
instance with a key or a rejection: its index, its key and `(rejected:
MESSAGE)` for its first failed check. A string key is quoted and escaped as
`read --summary` shows strings, so `"7"` differs from the int key `7`, and
control characters in a key or message never reach the terminal. A rejected
instance does not fail the command. `--json` prints the canonical catalog
document `{"iris":"1.0","catalog":[...]}` of each input, one per line, which
matches [data.schema.json](../../spec/schema/1.0/data.schema.json); a rejection
there is the error document of its first failed check. The Specification gives
catalog data no dzn form, so `list` has no `--dzn`. `--param`, `--library` and the limits are those of
[`iris read`](#reading-input).

## Standard input

`iris check`, `read`, `list`, `gen` and `gen builder` read standard input for
the operand `-`, in place of a file, as `iris fmt -` does. It may stand for
the reader spec, for a library of `--library` or for one input: `iris read -
input.txt < spec.iris`, `iris read spec.iris a.txt - < b.txt` and `iris read
spec.iris input.txt --library - < limits.iris` all work. Standard input can be
read only once, so a second `-`, as in `iris read - -` or `iris read - input.txt
--library -`, is a usage error. To name a file called `-`, write a path such
as `./-`.

Diagnostics and output name standard input `<stdin>`, the name `iris fmt`
uses: in the location of an error and in its excerpt header, in the line of
`iris check`, and in the file headers of a summary and a listing.
`--stdin-filepath PATH` gives standard input that name instead, so a buffer
piped from an editor is reported under its own path. The path is only a name:
it need not exist, and it is never read. It also names the C++ namespace and
the Java or Kotlin class of a view, as the spec's file name does: with
`--stdin-filepath src/job-shop.iris`, `iris gen --lang cpp -` declares
`namespace job_shop` and `--lang java` the class `JobShop`, and without the
option `namespace spec` and the class `Spec`. No other generated code depends
on it. The option requires the operand `-`. A failure to read standard input
exits 1 and names it like a file, and so does standard input longer than
`--max-file-bytes`. The spans of a `--error-format json` document locate the error by line, column and
byte; their `origin` is that name.

`iris lsp` speaks LSP on standard input, so it takes no file. `iris
conformance` takes a driver command and directories of cases, which standard
input cannot stand for. `iris completions` and `iris man-pages` read nothing.

`tests/stdin.rs` checks the commands and the usage errors, and
`tests/diagnostics.rs` validates errors from standard input.

## Error output

`iris check`, `read`, `list` and `gen` print diagnostics on standard error, so
standard output carries only results. `--error-format human`, the default,
prints a location and message whose first line ends with the error code, such
as `[E-INPUT-MISSING]`, followed by excerpts of the input and of the reader
spec or library the error names. An error that names no file, such as a
selection that matches no instance, is prefixed with the input's name:
`keys.txt: 2 instances have the key "A"; select one by index
[E-CALL-SELECTION]`. Control characters are escaped in the text and its
excerpts. `--error-format json` prints the canonical error document
that the conformance driver writes, on one line, matching
[error.schema.json](../../spec/schema/1.0/error.schema.json); the commands
stop at the first error, so there is at most one. `iris gen` has no
`--error-format` and prints the text. The option is not called `--json`
because `read --json` and `list --json` already select the data output, and
the two combine: `read --json --error-format json` prints a data document on
success and an error document on failure. Clap's help and usage errors are
text.

A stop has no code and says nothing about the reader spec or the input: a file
that cannot be read, a file longer than `--max-file-bytes`, an operation
stopped at `--max-work`, or a reader spec nested deeper than the 256 levels
that this implementation follows. It prints as one line of text that names the
file, and the option that raises a limit, as in `in.txt: stopped at the work
limit of 10000000 units (raise it with --max-work)`. With `--error-format
json` it prints the
[stop document](../../spec/1.0/errors.md#resource-and-io-stops) on one line,
`{"iris":"1.0","stop":{"kind":"resource","message":"..."}}`, with kind `"io"`
for a file that cannot be read. An error document has the member `code` and a
stop document the member `stop`. A result that cannot be written to standard
output is reported as text in both formats.

Scripts should use the exit status and the `code`, `class`, `path` and spans of
the JSON document, never the text of a message.

`tests/diagnostics.rs` and `tests/operations.rs` check the codes in the text
and validate the JSON documents against the schema.

## Formatting

`iris fmt PATH...` formats files in place using the
[approved style](../../docs/formatting.md). Directory operands recurse into
all regular files whose names end in `.iris`, including hidden files and
files matched by `.gitignore`. Explicit file operands may have any suffix.
An explicit operand that is a symbolic link is followed: the file or
directory it names is formatted, and a changed file is written in place of
the link's target, so the link stays a link. Symbolic links met while walking
a directory are skipped, files and directories alike. Directory entries are
processed in path order. A changed file is written to a temporary file beside
it, which then replaces the original with the original's permissions, so a
failed write leaves the original intact. The directory must therefore be
writable. A read-only file that needs formatting is refused with an error on
stderr and exit 1, since the replacement would bypass its permissions.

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
that exists but cannot be opened is an error rather than skipped. An absent or
`unset` property, or `off`, means width 100. Other values must be positive integers; invalid widths and
configuration read failures are reported with exit status 1. No other property
controls formatting: indentation is always two spaces, for example.

Syntax errors and invalid UTF-8 are source errors: they are reported with a
location and source excerpt, the file is left unchanged, and the command exits
1. Invalid bytes are replaced only in the diagnostic excerpt. Formatting needs
valid syntax, without requiring successful semantic analysis.
Processing continues after per-file failures, so successful files are still
formatted. Any source, configuration, or I/O failure makes the overall exit
status 1, regardless of other successes. Otherwise it exits 0, except when
`--check` finds changes.

The two formatter dependencies are `ec4rs` 1.2 for the required EditorConfig
lookup and `similar` 2.7 for unified diffs, including context and missing-final-
newline markers. Both use their default features and add no transitive
dependencies. This avoids maintaining a configuration parser or diff algorithm.
CLI tests use temporary directories with a `root = true` boundary that
supplies no properties unless a test sets them; configuration above the
temporary directory cannot affect results.

## Generating views

`iris gen --lang LANGUAGE SPEC` prints a module of record views and declared
handles for a text spec, through [gecode-iris-gen](../iris-gen/README.md). The
handles have the types a spec builder returns, so `data.get` gives the same host
types. Rust, Python, C++, Java, Kotlin and TypeScript have view printers. For
Rust, with the record views shortened:

```rust
// Typed views and handles of a reader spec, generated by `iris gen --lang rust`.
use gecode_iris::handle::{D1, D2, Field, Int, Record};
#[allow(dead_code)]
pub fn root(data_: &gecode_iris::Data) -> Root<'_> {
    Root(data_.record().root())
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
records the output for the opening job shop, and `gecode-iris`'s `build_jobshop` test
includes that file and checks that its handles have the builder's types.

From `rust/`, this checks what each handle promises, without compiling:

```sh
cargo test --locked -p gecode-iris --test view_soundness -- --nocapture
```

`view_soundness` checks that every handle reads every successful conformance
case, and that a wrong handle is found. The round trip under [Generating
builders](#generating-builders) compiles the views and compares them with untyped
access.

`iris gen --lang python SPEC` prints a module of handles declared with
`gecode_iris.declared`, one per field of a result, named as the Rust
handles are and read as `data[jobshop.jobs_steps_machine]`:

```python
"""Typed handles of a reader spec, generated by `iris gen --lang python`."""

import gecode_iris as iris

n = iris.declared(("n",), iris.IntField[int])
jobs = iris.declared(("jobs",), iris.RecordField[list[iris.Record]])
jobs_m = iris.declared(("jobs", "m"), iris.IntField[list[int]])
# ... jobs_steps, jobs_steps_machine and jobs_steps_duration
```

`tests/fixtures/jobshop-view.py` records the output for the jobshop spec, and
`gecode-iris`'s ignored `python_views` test checks views of every spec in
`conformance/cases/1.0` and `formats` with ruff, ty, pyright and mypy and reads
each case through them; see
[gecode-iris-gen](../iris-gen/README.md#python-views) for its command.

`iris gen --lang cpp SPEC` prints a header of `inline constexpr` handles in a
namespace named after the spec's file, one per field of a result, named as the
Rust handles are and read as `data.get(jobshop::jobs_steps_machine)`:

```cpp
// Typed handles of a reader spec, generated by `iris gen --lang cpp`.
#pragma once

#include <iris/handle.hpp>

#include <cstdint>

namespace jobshop {

inline constexpr iris::Field<std::int64_t> n{"n"};
inline constexpr iris::Field<iris::Record, 1> jobs{"jobs"};
inline constexpr iris::Field<std::int64_t, 1> jobs_m{"jobs.m"};
inline constexpr iris::Field<iris::Record, 2> jobs_steps{"jobs.steps"};
inline constexpr iris::Field<std::int64_t, 2> jobs_steps_machine{
    "jobs.steps.machine"};
inline constexpr iris::Field<std::int64_t, 2> jobs_steps_duration{
    "jobs.steps.duration"};

} // namespace jobshop
```

Every depth gets a typed handle, and a field without one value type and depth
gets an `iris::DynField`. The header passes clang-format and clang-tidy 22.1.8
with the settings of `cpp/`. `tests/fixtures/jobshop-view.hpp` records the
output for the jobshop spec, and `gecode-iris`'s ignored `cpp_views` test
compiles views of every spec in `conformance/cases/1.0` and `formats` that
`iris check` accepts and reads each case through them; see
[gecode-iris-gen](../iris-gen/README.md#c-views) for its command.

`iris gen --lang java SPEC` prints a class of `public static final` handles
named after the spec's file, with result paths in lower camel case, read as
`data.get(Jobshop.jobsStepsMachine)`:

```java
// Typed handles of a reader spec, generated by `iris gen --lang java`.

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Value;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.RecordField;
import java.util.List;

public final class Jobshop {
  public static final IntField<java.lang.Long> n = intField("n");
  public static final RecordField<List<Value.RecordValue>> jobs = record1("jobs");
  public static final IntField<long[]> jobsM = int1("jobs.m");
  public static final RecordField<List<List<Value.RecordValue>>> jobsSteps = record2("jobs.steps");
  public static final IntField<List<long[]>> jobsStepsMachine = int2("jobs.steps.machine");
  public static final IntField<List<long[]>> jobsStepsDuration = int2("jobs.steps.duration");

  private Jobshop() {}
}
```

The class has no package line; add one after the first comment. The types of
`java.lang` are qualified, so that classes such as `Long` or `String` in the
package cannot take their place. Depths 0 to 3 get handles of a view type, such
as `List<long[]>`, deeper fields read `Values`, and a field without one value
type and depth gets a `DynField`. The class passes google-java-format.
`tests/fixtures/jobshop-view.java` records the output for the jobshop spec, and
`java/iris-views` and the Java round trip compile views of every format and of
every spec in `conformance/cases/1.0` and read each case through them; see
[gecode-iris-gen](../iris-gen/README.md#java-views).

`iris gen --lang kotlin SPEC` prints an object of the same handles, read as
`data[Jobshop.jobsStepsMachine]`. For the opening job shop:

```kotlin
// Typed handles of a reader spec, generated by `iris gen --lang kotlin`.

import dev.gecode.iris.Value.RecordValue
import dev.gecode.iris.build.IntField
import dev.gecode.iris.build.RecordField
import dev.gecode.iris.kotlin.build.intField
import dev.gecode.iris.kotlin.build.int1
import dev.gecode.iris.kotlin.build.int2
import dev.gecode.iris.kotlin.build.record1
import dev.gecode.iris.kotlin.build.record2
import kotlin.Long
import kotlin.LongArray
import kotlin.collections.List

public object Jobshop {
    public val n: IntField<Long> = intField("n")
    public val jobs: RecordField<List<RecordValue>> = record1("jobs")
    public val jobsM: IntField<LongArray> = int1("jobs.m")
    public val jobsSteps: RecordField<List<List<RecordValue>>> = record2("jobs.steps")
    public val jobsStepsMachine: IntField<List<LongArray>> = int2("jobs.steps.machine")
    public val jobsStepsDuration: IntField<List<LongArray>> = int2("jobs.steps.duration")
}
```

A handle of a field that can be absent has a nullable type, such as
`IntField<Long?>`. The view passes ktfmt in kotlinlang style, and
`java/iris-views` and the Kotlin round trip compile and read such views; see
[gecode-iris-gen](../iris-gen/README.md#kotlin-views).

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

## Generating builders

`iris gen builder --lang LANGUAGE SPEC` prints a program that builds the reader
spec with the spec builder of that language, through
[gecode-iris-gen](../iris-gen/README.md). The languages are `rust`, `python`,
`cpp`, `java`, `kotlin` and `typescript`. The program is a complete file: its
`builder` function returns the `SpecBuilder`, and for Rust, Python, TypeScript
and C++ its handles too, and running it prints the spec's source.

A spec that `iris check` rejects exits 1 with the same message on standard error
and nothing on standard output. A file that cannot be read also exits 1, and an
unknown language or a missing `--lang` is a usage error with exit 2. `gen` has
no `--error-format`; run `iris check` for the error document.

`tests/fixtures` records the builder program and the view of three reader specs
in every language: `jobshop`, the opening job shop; `wcnf`, with nested choices,
bigints and computed fields; and `limit`, with a library and a parameter.
`tests/gen.rs` compares them and generates from every format in `formats/` in
every language. After an intended change to the generated code, write them from
`rust/`:

```sh
IRIS_BLESS=1 cargo test --locked -p gecode-iris-cli --test gen
```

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
A second binary brings a view into a crate in each of the three ways that
[Generating views](#generating-views) lists, with warnings as errors.

Its first line gives the counts. `compared` is the files that `iris check`
accepts and `skipped` is the files that it rejects, so the two add up to the
whole corpus; nothing else is skipped. `extra` is the specs beyond the corpus,
which go through the same steps: the layout forms at several widths, the
operands of `clippy::eq_op`, names that a program uses itself, and the limit
specs at the nesting maximum, which only build and print. Its
second line counts the `iris!` outcomes, record views and handle entries
compared.

The ignored `builder_round_trip_typescript` test does the same for TypeScript
programs with oxfmt, oxlint and tsc, and runs them in Node; see
[gecode-iris-gen](../iris-gen/README.md#typescript-views) for its command.

## Language server

`iris lsp` serves framed LSP over stdin/stdout through
[gecode-iris-lsp](../iris-lsp/README.md), with parse and resolution diagnostics.
See that crate's README for editor startup, synchronization, and encodings.
Errors go to stderr; the server exits 0 after shutdown/exit, or 1 on failure.

## Conformance

`iris conformance DRIVER [ROOT]...` runs the cases of a conformance suite
against a driver and prints the case lines and the final report of
`iris-conformance run`. The driver is a command string split using shell
quoting, with no shell execution or expansion; quote paths with spaces inside
the string. Roots are relative to the invocation directory. With none, the
default is `conformance/cases/1.0`, for a run from the repository root.

- `--version VERSION` is the language version of the cases and the driver,
  `1.0` by default.
- `--filter TEXT` selects the cases whose paths contain TEXT, and `--skip TEXT`,
  repeatable, reports the selected cases whose paths contain TEXT as skipped.
  A `--skip` that matches no selected case is an error, exit 2.
- `--driver-id ID` applies the known failures that the cases record for that
  driver. Without it there are no exemptions. An exemption covers one exact
  outcome, and one that no longer occurs is reported as XPASS and fails the run.
- `--timeout SECONDS` bounds each case, 30 seconds by default.
- `--counts-json PATH` writes the counts by operation and area to PATH, in the
  document that [conformance/results](../../conformance/results/README.md)
  describes.

It exits 0 when no case fails, 1 when at least one is FAIL or XPASS, and 2 when
there is no result. See the [runner
contract](../../conformance/README.md#running-cases) and the [driver
protocol](../../conformance/README.md#driver-protocol).

## Shell completions and man pages

`iris completions SHELL` prints a completion script for `bash`, `zsh`,
`fish`, `powershell` or `elvish`, generated from the command line by
`clap_complete`. `iris man-pages DIR` writes a man page for `iris` and one for
each command, such as `iris-read.1` and `iris-gen-builder.1`, generated by
`clap_mangen`; it creates `DIR` if needed and replaces pages of the same names.
A directory or page that cannot be written exits 1. A page names no version, so
the pages stay the same from one release to the next; `iris --version` names it.
To install them from an installed `iris`:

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

## The command as a library

The command runs in the library: `gecode_iris_cli::run(args)` takes the process
arguments, program name first, and returns the exit status as a `u8`. It
writes to the process's standard output and error, flushes standard output
before it returns, and never exits the process. The command runs on a thread
of its own with a stack of 8 MiB, so that the deepest reader specs fit
whatever the caller's stack: the main thread has 1 MiB on Windows. Help and
usage messages name the program from the first argument, as clap does. The
`iris` binary only passes `std::env::args_os()` to it, and the Python package's
`iris` console script calls it through the extension module (see the [Python
README](../../python/README.md#the-iris-command)).

## Tests

From `rust/`:

```sh
cargo test --locked -p gecode-iris-cli
cargo test --locked -p iris-driver --test cli -- --nocapture
```

The second compares the command with the [conformance
driver](../iris-driver/README.md), which answers the requests of the
[driver protocol](../../conformance/README.md#driver-protocol) one at a time,
and prints the counts.
