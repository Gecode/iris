# conformance

This directory holds the language-neutral conformance contract for Iris.
[PLAN.md §7](../PLAN.md#7-conformance-suite) describes the suite; milestone
M2 builds the runner, Gecode adapter and cases. This README is authoritative
for the case format and the [driver protocol](#driver-protocol). The standalone
runner is available in
[rust/iris-conformance](../rust/iris-conformance/), with a
[Gecode adapter](adapters/gecode/README.md) and 15 [smoke cases](cases/0.1/smoke/).

[COVERAGE.md](COVERAGE.md) maps appendix D's individual decided rules to
existing cases and hand-written supplements in `cases/0.1/pinned/`.

## Case files and discovery

```text
conformance/cases/0.1/<area>/<case>/
  spec.iris                 required, valid UTF-8 source, OR
  spec.bin                  same role; arbitrary bytes, never both
  input.txt                 required for read/catalog/dzn, OR
  input.bin                 same role; arbitrary bytes, never both
  params.json               optional string-to-string JSON object
  expected.json             successful read/catalog JSON or parse success, OR
  expected.dzn              successful dzn bytes, OR
  error.json                canonical language error
  case.toml                 optional metadata and operation
  known/<driver-id>/...      optional alternate expectations referenced below
```

Exactly one primary expectation file exists. An empty input file and a missing input
file are different. Preserve every source/input/dzn byte, including NUL, CR LF, invalid
UTF-8, and the final newline. A case has exactly one of `spec.iris` and `spec.bin`.
The runner rejects invalid UTF-8 in `spec.iris`; use `spec.bin` for those negative
cases. It passes the selected spec path unchanged to the driver, which must not depend
on its extension. The runner does not parse Iris source or validate input UTF-8.
Either spec file may be a regular file or a file symlink, allowing formats to reuse
their reader spec. Do not follow directory symlinks during discovery.

`case.toml` omission means a read case with no descriptive metadata. Parse and catalog
cases must state their operation. A parse case may contain one input file, but the
runner must not pass or read that input for the parse request. Its params must be absent
or `{}`. Read, catalog, and dzn require exactly one input file even when the contents
are empty.

Recursively discover directories containing `spec.iris`, `spec.bin`, or `case.toml`,
and also accept a case directory itself as a root. Once a case directory is found, validate it and do
not descend into its support files. A metadata-only directory with no spec is an invalid
case. Deduplicate overlapping roots by canonical case-directory path, sort paths for
deterministic execution, and reject nonexistent roots or zero selected cases. Do not
infer an operation from directory names or an error code. This also supports
`formats/<format>/cases/<name>/` without special format logic.

For `--filter`, PATTERN is a case-sensitive literal substring of the displayed
case-directory path, normalized to `/`; it is not a regex or glob. Display paths
relative to the invocation directory when possible, otherwise absolute. Matching
therefore does not depend on shell expansion.

## case.toml keys

The loader rejects unknown metadata fields. Omitted metadata has no execution effect.
The complete key table and loader validation define the metadata contract.
[spec/schema/case.schema.json](../spec/schema/case.schema.json) states it as a JSON
Schema for `case.toml` decoded to JSON, with definitions for `params.json` and the
parse-success object below; the [data](../spec/schema/data.schema.json) and
[error](../spec/schema/error.schema.json) schemas check the other JSON expectations.
A nonempty string holds a character other than Unicode White_Space, as Rust's `trim`
defines it; the schema spells that class out, because `\s` differs between regular
expression dialects. The schema is stricter than the loader in two places: `section`
must be a Specification link, and an `expected_file` must not start with a drive
letter. From `rust/`,
`cargo test --locked -p gecode-iris-conformance --test case_schema` validates every
case in `conformance/cases` and `formats` against these schemas, and the conformance
workflow runs it with the workspace tests. The rules between files, such as exactly
one reader spec file and one primary expectation, stay with the loader, and so do
unique `known_failure` drivers, unique `params.json` names, an empty parameter map for
`parse`, and an alternate that differs from the primary expectation.

| Key | Type and default | Rules |
|---|---|---|
| `operation` | `"parse"`, `"read"`, `"catalog"`, `"dzn"`; default `"read"` | Selects the language operation. |
| `output` | `"json"` or `"dzn"`; default JSON except for operation dzn | In 0.1, catalog may override its default to dzn; in 1.0, catalog data has no dzn form. Parse/read/read_all require JSON; dzn requires dzn. |
| `title` | optional nonempty string | Human description. |
| `section` | optional nonempty string | Repository-relative Specification link including an anchor when available. |
| `source` | optional nonempty string | E.g. `gecode:test/instance.cpp:Read::Scalars`, or `spec:spec/0.1/03-data-model.md#data-definition-order`. |
| `tags` | array of strings; default `[]` | Descriptive only; no skipping or status effects. |
| `known_failure` | array of tables; default `[]` | At most one entry per driver ID; precise alternate outcome or narrow serialization exception, below. |

Read/catalog JSON success uses `expected.json` with the existing canonical data
document. Parse JSON success uses the protocol document below in `expected.json`. dzn
success, including a 0.1 catalog with `output = "dzn"`, uses `expected.dzn`. Every
operation/output combination can instead use `error.json`. Reject incompatible
combinations during loading. In particular, a read case with expected.dzn is invalid,
and a 0.1 catalog dzn case must say `output = "dzn"` even when its expectation is an error.

Example metadata, of a 0.1 case:

```toml
operation = "catalog"
output = "dzn"
title = "Catalog rejection summaries"
section = "spec/0.1/appendix-b-dzn.md#b7-catalog-data-and-executable-examples"
source = "spec:spec/0.1/appendix-b-dzn.md#dzn-catalog-summaries"
tags = ["instances", "dzn"]
```

The selected suite version and runner options supply execution policy; case metadata has
no version, timeout, command, skip flag or assertion language. The grammar check
classifies primary error codes as described below; it needs no additional metadata.

## Suite version and archive

Each case belongs to the nearest enclosing `suite.toml`, starting in the
case directory. The [0.1 cases](cases/0.1/suite.toml), the
[draft cases](cases/1.0/suite.toml) and the
[format library](../formats/suite.toml) each declare their language and
suite version. The format library reads Iris 1.0, with the same manifest as
the draft cases.

```toml
language = "0.1"
version = "0.1.0"
```

For a local suite, put this file above your cases. You can pass the whole
tree, a subdirectory or individual cases to the runner. Every discovered
case must have a manifest, even when filtered out. A missing or malformed
manifest, a suite version for a different language, or a root or case
whose language differs from `--version` fails before the first driver
request. All manifests in a selection must also name the same suite version,
including cases excluded by a filter. Run suites for different languages or
suite versions separately.

[ADR 0020](../docs/adr/0020-conformance-cases-and-error-codes-across-versions.md)
defines the release archive. Build and verify it locally with the
[archive scripts](../scripts/README.md#build-the-conformance-suite-archive);
[RELEASING.md](../RELEASING.md#conformance-suite) describes publication.

- The suite is a component with the tag `conformance-vVERSION`. VERSION is
  `MAJOR.MINOR.PATCH`: `MAJOR.MINOR` is the language version tested, and PATCH counts
  the suite's releases for it. Any change that can change a run's result raises PATCH.
  Drafts add `-draft.N`, for example `1.0.0-draft.3`.
- `iris-conformance-VERSION.tar.gz` and its `.sha256` file are built from the tag's
  tree and attached to the GitHub release. The archive holds `suite.toml`, the
  version's `cases/` with the format cases under `cases/formats/` and symlinks
  replaced by files, the case, data and error schemas under `schema/`, a README with
  this case format and driver protocol, and the MIT and Gecode licenses. The released
  runner, `iris conformance`, runs it and refuses a manifest whose language version
  it does not support.

The builder currently packages frozen Iris 0.1 only. It reads a selected Git
commit, including both 0.1 manifests and all format reader specs, without
reading working-tree fixture bytes. Since the format library reads 1.0, that
commit is the saved revision `e32d9f308c9593116505843ef1f3cb432250cd56` or
an earlier one. The generated manifest records the full
source commit, suite version, total cases and counts by operation. Its single
manifest covers all archived cases; no nested manifests shadow it.

After verifying the adjacent SHA-256 file, extract away from the checkout and
run from the archive directory with an installed 0.x CLI:

```sh
iris conformance '/absolute/path/to/driver' cases --counts-json counts.json
```

The CLI takes DRIVER positionally; the standalone runner uses
`iris-conformance run --driver CMD cases`. Core case identities retain their
paths below `cases/`. The explicit format mapping is
`formats/<format>/cases/<case>` to `cases/formats/<format>/<case>`.
The archive checker compares every mapped identity and classification with
both source roots, as well as every fixture and support-file byte. The
[Gecode adapter](adapters/gecode/README.md#archived-01-inputs) uses these
archived inputs now that the live formats read 1.0.

## Parameters

`params.json` is one UTF-8 JSON object mapping strings to strings. Reject duplicate
keys, non-string values, invalid Unicode, a BOM, and extra documents. Preserve object
insertion order because unknown parameters are checked in supplied order. Omission means
the empty map.

The runner passes the original validated JSON text as one `--params` argument. The
driver decodes each pair in source order and calls `Params::set(name, value)` once per
pair. It must not use the assignment-string parser, parse or reformat numbers, trim
strings, split commas, or apply shell expansion. For example
`{"n":"0007","label":"a,b","z":"-0.0"}` passes exactly those three strings. JSON escapes
are decoded once into the string values. Omitted params need no option; `{}` and
omission have the same meaning.

## Driver protocol

A driver answers one request for each run. These are the requests of Iris 1.0:

```text
DRIVER parse SPEC           [--params JSON] [--library FILE]... [--version V]
DRIVER read SPEC INPUT      [--params JSON] [--library FILE]... [--version V] [--selector JSON]
DRIVER read_all SPEC INPUT  [--params JSON] [--library FILE]... [--version V]
DRIVER catalog SPEC INPUT   [--params JSON] [--library FILE]... [--version V] [--format json]
DRIVER dzn SPEC INPUT       [--params JSON] [--library FILE]... [--version V] [--selector JSON]
```

`SPEC`, `INPUT` and each `FILE` are paths, with no required extension, and
the operands come before the options. `parse` prepares the reader spec
and reads no input. `read` returns one instance, `read_all` every instance and
`catalog` the entry of every instance. `dzn` renders what `read` returns.

- `--version V` names the language version, `1.0` when it is omitted. The
  runner always supplies it.
- `--params JSON` holds the [parameters](#parameters) as an object of strings.
  An omitted option and `{}` mean the same, and `parse` takes no other value.
- `--library FILE` registers the library that the file declares. Repeat it to
  register several, in order.
- `--selector JSON` selects the instance to read: an object with exactly one
  member, `{"index":N}` with a zero-based N from 0 to 2^63 - 1, `{"key_int":K}`
  with a signed 64-bit integer or `{"key_string":K}` with a string. The type
  of a key is part of the request, and an index is never a key.
- `--format json` is what `catalog` writes in any case. Catalog data has no dzn
  form in Iris 1.0, so `--format dzn` is misuse.

| Exit | stdout | Meaning |
|---|---|---|
| `0` | One document, or the complete dzn bytes | Success. `parse` writes the [parse-success object](#parse-success), and `read`, `read_all` and `catalog` write a document of the [data schema](../spec/schema/1.0/data.schema.json). A catalog with rejected instances is a success. |
| `1` | One document of the [error schema](../spec/schema/1.0/error.schema.json) | An Iris error: of the reader spec, a library, the call, the input, a check or the export. |
| `2` | Empty; diagnostic on stderr | Misuse: a request that this section does not allow. |
| `3` | A stop document, or empty; diagnostic on stderr | A [stop of the host](../spec/1.0/errors.md#resource-and-io-stops), which says nothing about the input. |

A driver judges a request before it reads a file. An unknown operation, a
missing or extra operand, an unknown option, a repeated option other than
`--library`, an option of another operation and a malformed option value are
misuse, whatever the version. A well-formed request for a version that the
driver does not read then fails with `E-CALL-VERSION`, status 1. A selector
that is well formed but selects no single instance, or whose type is not the
declared key's, is an Iris error of the call too.

The stop document is `{"iris":"1.0","stop":{"kind":K,"message":M}}`. `K` is
`"resource"` for a stop at an implementation's limit and `"io"` for a file that
the driver cannot read. The runner checks the document, reports its kind and
message, and fails the case: a stop is never an outcome that a case can expect
or a known failure. Empty stdout is for a failure that is neither, such as an
answer that cannot be written.

A document may end in JSON whitespace, and nothing else accompanies it. The
`message` of an Iris error or a stop is for people: only the message of a
failed check, which the reader spec gives, is compared
([Draft 1.0 cases](#draft-10-cases)). Every status other than these four, a
signal, a timeout and output that breaks these rules fail the case.

The Rust, C++ and Java drivers and the test drivers of Python and TypeScript
implement this protocol. The `cli` test of
[iris-driver](../rust/iris-driver/README.md) exercises the whole table and
checks every document that a case yields against its schema.

## Four driver commands

This is the protocol of the frozen Iris 0.1 suite, which the drivers of the
saved revision and the Gecode adapter implement. The rules after the table hold
for both versions.

```text
DRIVER parse SPEC             [--params JSON] [--version V]
DRIVER read SPEC INPUT        [--params JSON] [--version V]
DRIVER catalog SPEC INPUT     [--params JSON] [--version V] [--format json|dzn]
DRIVER dzn SPEC INPUT         [--params JSON] [--version V]
```

`SPEC` and `INPUT` are file paths, with no required extension. `JSON` is inline JSON
text, not a pathname.
`--version` defaults to `0.1`. The runner always supplies its selected
language version explicitly.
Options may follow the positional arguments as shown. Unknown/repeated options, missing
arguments, a nonempty parse parameter map, and unsupported versions are driver misuse.
Parse must parse and resolve only, without reading input, executing defaults or
statements, or inventing empty read data.

`catalog --format dzn` is the minimal extra protocol option required by notation §2.3
and appendix B.7. It catalogs first and renders those returned data; it does not
select/read one instance. Default catalog output is canonical JSON. The `dzn` command
continues to mean read-then-render. No fifth command is needed.

| Exit | stdout | Meaning |
|---|---|---|
| `0` | Exactly one operation-success JSON document, or the complete dzn byte sequence | Successful parse/read/catalog/dzn. JSON may have trailing JSON whitespace, with no other text. Empty dzn is valid. |
| `1` | Exactly one canonical error document | A language error, including a parse error during any operation. |
| `2` | Empty; diagnostic on stderr | Driver misuse. Never a language outcome or known failure. |
| `3` | Empty; diagnostic on stderr | Host/adapter failure, including inability to serialize non-Unicode reference data. Never a language outcome; only the exact `unrepresentable` exception below may be exempted. |

Other exit statuses, signal termination, timeout, stdout/stderr read failure, and
violations of these output rules are hard driver failures. stderr is diagnostic only and
is included in failure reports; its wording is compared only for the exact `unrepresentable` exception below. On errors there must be no
partial successful output. `E-UNMAPPED` is always a hard adapter failure even if
returned with exit 1 and structurally valid JSON. It must never occur in a primary or
alternate expectation.

## Parse success

The protocol-only parse-success object is:

```json
{"iris":"0.1","parsed":true}
```

It goes in `expected.json` with `operation = "parse"`. Require exactly these two
members, the selected language version, and the boolean `true`; ignore object order and
insignificant JSON whitespace. In 1.0 `iris` is `"1.0"`. This is neither a data document nor a modification to the
canonical data/error schemas. Parse failure remains ordinary canonical error JSON in
`error.json`.

## Comparison

Consume [Specification chapter 3](../spec/0.1/03-data-model.md) and the existing
schemas; do not publish a second canonical encoding. Validate both fixture expectations
and driver documents at the boundary, retaining raw JSON number tokens until
type-directed validation has finished.

* Data: compare the version and ordered entries, with exact names, value types, depths,
  array shapes, strings and integers. Ignore only JSON object order and insignificant
  whitespace. Preserve int64 values without converting them through f64. Reject
  duplicate members, duplicate entry names, missing/extra members, wrong leaf
  types/depths, invalid Unicode, non-finite or overflowing floats, and invalid canonical
  numeric spellings. Empty/ragged arrays retain their declared types and depths. Use the
  [data schema](../spec/schema/data.schema.json) and
  [error schema](../spec/schema/error.schema.json) structural rules and chapter 3's
  additional semantic rules, not JSON Value equality alone.
* Floats: validate each raw number against chapter 3.5's canonical spelling and then
  compare that spelling exactly. No tolerance, ULP allowance, zero-sign normalization,
  or generic JSON number equality. For example canonical float 3 is `3`, canonical 1000
  is `1e3`, and negative zero is `-0.0`; `3.0`, `1000`, and `1E+03` are not
  substitutes in those positions. The runner uses Ryū's shortest decimal digits with the
  Specification's fixed/scientific choice and zero rules. dzn formatting has separate
  rules.
* dzn: compare the byte vectors exactly. Do not decode/parse/reformat them, normalize
  line endings, trim spaces, or supply a missing final LF. This includes catalog strings
  and zero-byte results. Appendix B defines rendering; the runner only compares its
  result.
* Errors: validate the canonical shape, then compare precisely
  `(code, primary_line, primary_column, record_path)`. Pick input_location if non-null,
  otherwise spec_location if non-null, otherwise `(null,null)`. Do not fill a null
  input column from the reader-spec location. Preserve null versus `[]` for the path.
  Ignore message, origin, context and secondary coordinates. Do not compare the complete
  error object or reinterpret witness paths from message/context text.

Validate code membership against the [existing registry](../spec/0.1/errors.md),
without inventing local codes. Do not reimplement error message mapping, error ordering,
or coordinate computation in the runner: these belong to drivers. The decoder follows
the canonical schemas' field requirements, including required nullable fields; nullable
fields must still be present.

## Known failures

Select a stable driver ID with optional runner argument `--driver-id ID`, independent
of executable name, installation path, and wrapper arguments. No new driver query
command is needed. Without this option, no known-failure entries apply; normal failures
remain failures. The reference ID is `gecode-6.5.0-599f977b7855`, binding exemptions to
the pinned reference. A later changed pin gets a new ID and a review of its remaining
discrepancies.

Each entry has these keys, with no others:

| Key | Meaning |
|---|---|
| `driver` | Nonempty stable driver ID; unique in this case. |
| `outcome` | `"data"`, `"parse"`, `"dzn"`, or `"error"` determines the alternate result kind and its required status 0 or 1. Besides `"error"`, only the success kind of the case is allowed: `"parse"` for `parse`, `"dzn"` for dzn output, and `"data"` otherwise. `"unrepresentable"` selects the exact Gecode serialization exception below. |
| `expected_file` | Case-relative path to the complete alternate result, conventionally under `known/<driver-id>/`; no absolute path or `..`. Required for alternate outcomes; forbidden for `"unrepresentable"`. |
| `reason` | Nonempty explanation of the exact observed discrepancy. |
| `difference` | Required when `driver` starts with `gecode-`: `spec/0.1/appendix-c-differences.md#c<N>-...` with a decimal subsection number and nonempty slug. Optional for other drivers. `"unrepresentable"` requires a `gecode-` driver and the exact C.1 link `spec/0.1/appendix-c-differences.md#c1-unicode-strings`. |

Example contract, not a real case to add in this task:

```toml
[[known_failure]]
driver = "gecode-6.5.0-599f977b7855"
outcome = "dzn"
expected_file = "known/gecode-6.5.0-599f977b7855/output.dzn"
reason = "The pinned printer omits float leaves in the range documented in C.4."
difference = "spec/0.1/appendix-c-differences.md#c4-dzn-floats-just-below-1e17"
```

The alternate file describes the complete expected observable outcome, not a wildcard,
error-code-only exception, or permission to ignore selected fields. Validate it with the
same rules as an ordinary outcome of its kind. Its success kind must be compatible with
the requested operation/output; error is permitted for every operation. It must differ
from the primary comparison outcome; reject a no-op exemption.

The `unrepresentable` exception has no alternate file. It matches only exit 3,
empty stdout, and stderr equal byte for byte to this complete line, including its final LF:

```text
iris-gecode-driver: cannot serialize non-UTF-8 reference string
```

For example:

```toml
[[known_failure]]
driver = "gecode-6.5.0-599f977b7855"
outcome = "unrepresentable"
reason = "Gecode reads a non-UTF-8 word after byte-wise token splitting; the adapter cannot serialize it."
difference = "spec/0.1/appendix-c-differences.md#c1-unicode-strings"
```

This annotation records the C.1 raw-byte string difference at the adapter's
serialization boundary. It does not accept any language outcome or other host failure.

Classification order:

1. A selected `unrepresentable` annotation with exactly the exit status, stdout,
   and stderr above: UNREPRESENTABLE, reported separately from XFAIL.
2. Any other driver/protocol failure, malformed/noncanonical JSON, crash, timeout,
   host/adapter error, or E-UNMAPPED: FAIL immediately, regardless of annotations.
   dzn remains an opaque byte result: the runner does not add a MiniZinc parser that
   would preempt a documented printer discrepancy such as C.4.
3. Actual outcome matches the primary: PASS if no matching annotation, otherwise XPASS,
   including for an `unrepresentable` annotation.
4. Actual outcome differs from the primary and matches the selected complete alternate:
   XFAIL. An `unrepresentable` annotation cannot match a representable alternate.
5. Anything else: FAIL, showing the primary diff and, if applicable, why the alternate
   did not match.

A known error-code difference cannot mask another line/column/path difference. A known
data difference cannot mask another value/entry/shape difference. Error wording remains
ignored by the normative projection, not by an exemption. Report XPASS separately and
make it nonzero so stale annotations must be removed. XFAIL and UNREPRESENTABLE do not
make the run fail.

An annotation does not create a language difference. The loader checks the shape of
Gecode difference links; authors must check that the linked accepted difference actually
permits the alternate outcome. New disagreements with pinned Gecode need an accepted
appendix C entry before exemption; stop and report absent authority. The only adapter
serialization exemption is the exact C.1 `unrepresentable`
exception above. Malformed JSON, every other host failure, and undefined crash behavior
remain hard failures. Appendix C.3 specifies no deterministic result for reference
undefined arithmetic, so it is not a wildcard exemption either.

## Specification examples and extraction

Gecode test porting follows [PORTING.md](PORTING.md). Extract the Specification's
executable examples from the repository root with:

```sh
(cd rust && cargo run --locked -p gecode-iris-conformance -- extract-examples \
  ../spec/0.1 ../conformance/cases/0.1/spec-examples)
```

Add `--check` to compare the complete generated tree without writing. It exits nonzero
for missing, changed, or stale files and stale directories. Run it after changing an
example or the extractor:

```sh
(cd rust && cargo run --locked -p gecode-iris-conformance -- extract-examples \
  ../spec/0.1 ../conformance/cases/0.1/spec-examples --check)
```

The source directory's name selects the language version: `spec/0.1` or
`spec/1.0`. Generated links and expectation validation use that version.
Only 0.1 examples receive the Gecode annotations below. Draft 1.0 examples use the recursive data and structured error schemas in
`spec/schema/1.0`, separately from the frozen 0.1 documents. The executable block notation is the same in both
versions; ordinary `iris` fences are not extracted.

The extractor fully owns its destination: regeneration replaces its contents,
including deleting stale cases and support files. Keep generated cases in Git; edit
examples or extractor-owned annotations rather than generated files. The command needs
a Rust build, so `scripts/check-repo.sh` does not invoke it. The
[conformance workflow](../.github/workflows/conformance.yml) runs it on pushes and
pull requests on Ubuntu and macOS, alongside the grammar check and Rust checks.
Its historical job builds the Rust driver of the saved revision and runs all
0.1 cases and that revision's formats against both `iris-driver` and the
pinned Gecode adapter; the live job runs the 1.0 format library.

Chapters are read in filename order. Each case is named `<chapter-stem>--<example-id>`,
for example `02-notation--notation-no-final-newline`. Notation §2.3 requires explicit,
globally unique IDs; missing or duplicate IDs are errors. Reordering examples does not
rename cases. Metadata records the chapter and ID and sets operation explicitly. A
catalog expected-dzn block additionally sets `output = "dzn"`.

The shared transport is direct: example `spec` becomes `spec.iris` when its decoded
bytes are valid UTF-8, otherwise `spec.bin`. Hex that decodes to valid UTF-8 still uses
`spec.iris`. Input becomes `input.bin`; params becomes `params.json`, preserving values
and source member order; expected data and expected parse become `expected.json`;
expected dzn becomes `expected.dzn`; expected error becomes `error.json`. Decode
literal/hex/no-final-newline exactly by notation §2.4, without dedenting, trimming,
adding LF, or interpreting source backslashes. Expected JSON uses the same canonical
validation as the runner. Malformed examples fail before the destination is changed.

Notation [§2.3](../spec/0.1/02-notation.md#23-example-headers-and-parts) admits
`--- expected parse` only for successful parse. It contains the protocol object above.
Empty data cannot stand in for parse success.

The extractor's `known_failure` function in
[examples.rs](../rust/iris-conformance/src/examples.rs) owns six deliberate annotations
and the five complete alternate expectations for `gecode-6.5.0-599f977b7855`:

- `input-invalid-utf8-split`: the exact `unrepresentable` exception above, under
  [C.1](../spec/0.1/appendix-c-differences.md#c1-unicode-strings).
- `input-invalid-utf8-comment` and `input-invalid-utf8-tail`: Gecode reads `x = 7`,
  under [C.1](../spec/0.1/appendix-c-differences.md#c1-unicode-strings).
- `reader-invalid-utf8-string` and `reader-invalid-utf8-comment`: Gecode parses
  successfully, under [C.2](../spec/0.1/appendix-c-differences.md#c2-reader-spec-source).
- `dzn-float-precision-gap`: Gecode omits three float leaves, under
  [C.4](../spec/0.1/appendix-c-differences.md#c4-dzn-floats-just-below-1e17).

These are fixed annotations reviewed against appendix C. The extractor never invokes
a driver or infers exemptions from its output. `input-invalid-utf8-split` reports
UNREPRESENTABLE only when its annotation
matches the exact serialization failure; every other failure remains FAIL.

## Checking the formal grammar

From `rust/`, check reader specs independently of any implementation or driver:

```sh
cargo run --locked -p gecode-iris-conformance -- check-grammar
cargo run --locked -p gecode-iris-conformance -- check-grammar ../conformance/cases/0.1
cargo run --locked -p gecode-iris-conformance -- check-grammar --version 1.0 \
  --spec-dir ../spec/1.0 ../conformance/cases/1.0 ../formats
```

[`scripts/spec-grammar.py`](../scripts/README.md#check-the-reader-specs-against-the-grammar)
checks the repository's other Iris 1.0 files with the same recognizer.

The default version is `0.1`. Discovery checks `suite.toml` against the
selected version before reading the grammar, just as the runner does.
Roots for different language versions require separate invocations.

For 0.1, the command interprets [grammar.ebnf](../spec/0.1/grammar.ebnf), including its named
predicates, lexical rules, decoded patterns and parser limits. The grammar is embedded
at build time; `cargo run` rebuilds after it changes. With no paths, the command uses
`conformance/cases/0.1` in the build-time checkout. Supply explicit,
invocation-relative case roots when using an installed or moved binary. Discovery,
loading and canonical deduplication use the same rules as the runner, including
`spec.bin` and file symlinks. Overlapping roots do not inflate counts.

For 1.0, it reads `grammar.lark` from `--spec-dir`, defaulting to `spec/1.0`
in the build-time checkout, and uses Lark 1.3.1 through `uv run --with`.
This requires `uv` on `PATH` and downloads Lark on first use. With no case paths, it selects
`conformance/cases/1.0` and `formats`. Supply explicit paths while that suite is being
drafted. `--spec-dir` also accepts a 0.1 directory with `grammar.ebnf`.
The 1.0 boundary checks recursive schemas and values, matrix dimensions,
canonical bigint strings, optional positions, tagged arms and catalog entries.
It compares binary64 floats by value including the sign of zero, ordered
schema pairs, and every diagnostic member except origin strings and the
messages of errors other than failed checks.
The grammar-negative 1.0 codes are E-SPEC-UTF8, E-SOURCE-CHARACTER,
E-SOURCE-STRING and E-SOURCE-SYNTAX. Type, context, pattern and preparation
errors still require acceptance by the outer grammar. Library files use
`library_file`; only E-LIBRARY-SYNTAX expects rejection there.

Success expectations require grammar acceptance. In 0.1, a primary error expectation requires
rejection for these codes:

- `E-SPEC-UTF8`, `E-SPEC-CHARACTER`, `E-SPEC-STRING`, `E-SPEC-NUMBER`;
- `E-SPEC-SYNTAX`, `E-SPEC-PLACEMENT`, `E-SPEC-PATTERN`;
- `E-SPEC-UNKNOWN-TYPE`, `E-SPEC-NESTING`.

Other registered codes require acceptance. Parse-time semantic failures, such as an
unknown function or record-field error, therefore remain grammar-positive. The
operation, tags and driver-specific alternate expectations do not change this
classification. No additional `case.toml` field is required. When adding an error code
to the registry, check whether it belongs in the rejection set under
[appendix A.5](../spec/0.1/appendix-a-grammar.md#a5-syntax-and-other-parse-time-checks)
and [error ownership](../spec/0.1/errors.md#114-parse-time-codes).

The check recognizes source only. It does not reproduce expected error codes or
coordinates, perform static semantic checks, or execute the reader spec. It maintains
only the type visibility and alphabet-alias information required by grammar dispatch
and capture restrictions. Each disagreement prints its case path and expected class,
with recognition details for unexpected rejections; checking continues through the
remaining cases. Pattern diagnostics identify the outer string's source line and a
decoded byte offset. Successful cases have no individual output line.

The final line has this format (counts shown for the default 0.1 roots):

```text
Grammar summary: total=922 valid=861 invalid=61 accepted=861 rejected=61 fail=0
```

`valid` and `invalid` count expected classes; `accepted` and `rejected` count actual
recognition results. Each pair partitions `total`; `fail` counts disagreements. Exit
**0** means no disagreements, **1** means at least one disagreement, and **2** means a
CLI, grammar configuration, case-loading, IO or zero-selection error. Counts are per
case, including cases that share a reader spec. The checker uses no driver-specific
known-failure handling.

## Comparing reader specs

`iris-conformance compare LEFT RIGHT` compares two reader specs as syntax trees,
through the same recognizer as the grammar check. A language adding a builder
generator uses it to round-trip the corpus; see the [gecode-iris-conformance
README](../rust/iris-conformance/README.md#comparing-reader-specs).

## Running cases

From `rust/`:

```sh
cargo run --locked -p gecode-iris-conformance -- run --driver '<command>' \
  [--driver-id ID] [--filter PATTERN] [--skip PATTERN]... [--version V] [--timeout SECONDS] \
  [--counts-json PATH] [--gaps MANIFEST] <cases-dir>...
```

The default language is `0.1`. Use `--version 1.0` for the
[draft cases](#draft-10-cases), including recursive data, structured
errors and byte-for-byte dzn results. Running those cases requires a
driver that supports 1.0. `differential --version 1.0` compares such drivers
on [generated and mutated cases](../rust/iris-conformance/README.md#iris-10).

`--gaps MANIFEST` replaces the pass requirement with the development
accounting of [gaps](gaps/README.md): every failing case must have an entry
in the manifest that names its reason, owning task and kind, every listed
case must still fail, and a crash, timeout or malformed output is a
problem. The runner prints the unfinished cases and the problems, and exits
0 only when there are no problems. That is not a conformance pass.

The timeout is
positive and defaults to 30 seconds per case. As many cases run at once as the
machine has processors, each in a driver process of its own, so a driver or its
wrapper must not write to a fixed file. The report keeps the order of the case
paths. The driver string is split once using shell quoting rules; its first word
is the executable and the remaining words are prefix arguments. No shell runs:
there is no glob, pipeline, environment assignment, variable expansion or
command substitution.
Quote paths containing spaces inside the string, or supply an executable wrapper.
Request arguments are appended as separate argv elements. The runner retains its
invocation directory, closes driver stdin, and passes absolute spec/input paths.

Stdout and stderr are drained concurrently. The deadline covers child execution
and pipe completion. On Unix each driver leads a process group of its own, which
a timeout kills with everything the driver started in it. When the runner itself
is interrupted or killed, a small shell process that it started kills the groups
that remain. Elsewhere a timeout kills the direct child alone. Wrappers must
forward exit status and complete streams.

Cases are all loaded before any driver runs. Configuration errors stop the run;
executed failures do not prevent later valid cases from running. Each case prints
`PASS`, `XFAIL`, `UNREPRESENTABLE`, `FAIL` or `XPASS` and its path. Failures include
field or byte differences and bounded diagnostic/output excerpts. The final line is exactly:

```text
Summary: total=N pass=P xfail=K fail=F xpass=U unrepresentable=R
```

Counts partition total. `--skip PATTERN`, repeatable, takes a literal substring like
`--filter`. Selected cases whose paths contain it are loaded but not run. Each one prints `SKIP`
and its path, is left out of the counts, and the summary gains ` skipped=S`. A pattern
that matches no selected case is a configuration error, so stale skips must be removed.
CI uses it only for the Gecode adapter on Linux, with the list in
[`adapters/gecode/libstdcxx-skips.txt`](adapters/gecode/libstdcxx-skips.txt): the
pinned reference reads and prints out-of-range floats wrongly when built against
libstdc++, and that platform bug is not an appendix C difference. Runner exits: **0** when fail and xpass are both zero;
**1** when either is nonzero; **2** for CLI, configuration, loading or zero-selection
errors. Help and version exit 0. A driver exit 2 is a case failure, hence runner
exit 1. XFAIL and UNREPRESENTABLE lines include the driver ID, reason and any difference
link. XPASS identifies a stale annotation and requires its removal.

`--counts-json PATH` also writes the run's counts by operation and by area to
`PATH`, in the document that [`results/README.md`](results/README.md) describes;
a file that cannot be written is exit 2. Each run selects one language version;
the document's `version` identifies the language, and `suite_version` records
the common suite version of the selected manifests.
`iris conformance` takes the same
option. The files in [`results/`](results) are these counts for every
implementation, and the site's conformance page shows them.

The live Rust driver reads Iris 1.0. Build the Rust workspace and run the
format library from the repository root:

```sh
(cd rust && cargo build --workspace --locked)
(cd rust && cargo run --locked -p gecode-iris-conformance -- run --version 1.0 --driver "\"$PWD/target/debug/iris-driver\"" ../formats)
```

Run `../conformance/cases/0.1` with the driver of the saved revision named in
[gaps](gaps/README.md).

The Rust driver needs no `--driver-id`: every case must match its primary
expectation, with no exemptions. CI uses `iris-conformance run` for both drivers
so they share the same command and report format.

See [Rust build instructions](../rust/README.md) for the canned driver demonstration.
Build the adapter and run the real suite from the repository root:

```sh
adapter=$(conformance/adapters/gecode/build.sh)
ctest --test-dir "$(dirname "$adapter")" --output-on-failure
(cd rust && cargo run --locked -p gecode-iris-conformance -- run --driver "\"$adapter\"" \
  --driver-id gecode-6.5.0-599f977b7855 ../conformance/cases/0.1)
```

The build prints the absolute executable path, so the driver works from the runner's
current directory. For a direct invocation, use
`"$adapter" read /absolute/spec.iris /absolute/input.bin`. The adapter preserves
the reference's UTF-8 behavior rather than implementing the Iris-only validation
differences in appendix C.1–C.2.
Non-Unicode reference string results fail at the serialization boundary with
exit 3 and empty stdout, for both JSON and dzn; they are not language errors. Only a
selected `unrepresentable` annotation with the exact C.1 link and exact diagnostic line
above exempts that serialization failure. Other exit 3 results remain hard failures.

## Draft 1.0 cases

The checked-in draft is `cases/1.0`, version `1.0.0-draft.1`. It contains
the Specification examples, two hand-written opening failures, the cases
carried from the 0.1 corpus in `carried/` and, in `rules/`, cases for rules
that no other case covered. The [format library](../formats/README.md)
belongs to the same suite version and holds the format cases ported from
0.1; select both roots together. [`COVERAGE-1.0.md`](COVERAGE-1.0.md) maps
every rule heading of the Specification and every error code to cases.
`cases/1.0` holds 927 cases: 272 extracted examples, two opening failures in
`read/`, 371 carried cases and 282 in `rules/`.
A published suite archive remains later work. The Rust and C++ drivers read
every case, and [gaps](gaps/README.md) accounts for the other drivers.

From the repository root:

```sh
(cd rust && cargo run --locked -p gecode-iris-conformance -- extract-examples ../spec/1.0 ../conformance/cases/1.0/spec-examples --check)
(cd rust && cargo test --locked -p gecode-iris-conformance --test case_schema --test draft -- --nocapture)
(cd rust && cargo run --locked -p gecode-iris-conformance -- check-grammar --version 1.0 --spec-dir ../spec/1.0 ../conformance/cases/1.0 ../formats)
```

Omit `--check` to regenerate the owned example tree. Its [block
notation](../spec/1.0/cases.md#executable-example-notation) adds an optional
JSON `options` part for separate typed selectors, ordered library source
strings and version-refusal requests. Generated case metadata stores a
`selector` table, case-relative `libraries` filenames and `requested_version`.
The 1.0 metadata schema is `spec/schema/1.0/case.schema.json`. These inputs
are forbidden in 0.1. `read_all` is the additional 1.0 operation.

The runner poses each case through the [driver protocol](#driver-protocol):
the `selector` as `--selector`, and one `--library` for each of the
`libraries`, in order. `requested_version` replaces only
the driver's `--version` value, allowing an unsupported-version test without
changing the selected suite or expectation schema. `iris read --index N`,
`--key K`, `--all` and `--library FILE` and `iris list --json` pose the same
requests from the command line.

The message of a failed check is the string that ends the check statement, so
drivers must agree on it. A case leaves the `message` of an expected
`E-CHECK-FAILED` error empty, and the runner takes the message from the
statement whose `check` keyword `spec_span` selects, also for the rejections of
an expected catalog. It refuses to load a case whose span selects no such
statement. A message in the case that is not empty is compared as it is. The
wording of every other error stays open.

Document validation rejects duplicate JSON members, wrong versions, unknown
schema constructors, wrong value types, field/arm duplicates, malformed
bigint strings and mismatched shapes before a driver runs. JSON Schema tests
check structural contracts; the case loader additionally checks relationships
between schema and value and between operation and envelope. Grammar checking
performs recognition only. Expected results are reviewed predictions, not
results obtained by running a 1.0 implementation.

## Nesting

A nesting maximum is a resource stop of an implementation and not part of the
language, so no case covers one. The readers still share a maximum, so that a
reader spec that one accepts is not refused by another for its depth:

**No reader and no expression stands inside more than 256 levels.**

Each of these is a level around what it holds:

- a reader: a block, repetition, conditional, choice, `keyed`, `line` reader
  or matrix, and a range or `subtract` around its operands. The use of a named
  reader is a level around the reader that it names, which counts its own;
- a branch of a choice, an arm of `sections`, and the block of a `line`
  statement, of `keyed` rows and of `instances`;
- in an expression, a pair of parentheses, an operator, the sign of a negative
  literal, a comparison, a tag test, a call, a quantifier or sum, a field
  access and a subscript. In a chain such as `a + b + c` each operator is a
  level around those before it.

The pattern of a line or branch is no level, so its captures stand inside the
levels around it.

[`nesting.toml`](nesting.toml) lists the forms in which a reader spec nests,
each with the deepest nesting that the maximum admits. Its comment describes
the format, which needs no TOML parser. The depth tests of Rust
(`rust/iris-driver/tests/nesting.rs`), C++ (`cpp/tests/nesting_test.cpp`),
Java (`java/iris/src/test/java/dev/gecode/iris/NestingTest.java`), Python
(`python/tests/test_nesting.py`) and TypeScript
(`typescript/test/smoke/nesting.js`, in Node.js, a browser and workerd) read
it: each form reads at its deepest and stops one deeper. A new form of the
language that nests gets an entry there. The [differential
run](../rust/iris-conformance/README.md#differential-runs) reports a nesting
stop of one reader alone as a difference.

## Accounting for the 0.1 corpus

[ADR 0020 §3](../docs/adr/0020-conformance-cases-and-error-codes-across-versions.md#3-the-10-suite-is-built-from-a-ledger-of-the-01-suite)
requires a complete ledger at `cases/1.0/from-0.1.toml`. It gives each of
the 971 sources one disposition: the 922 cases of `cases/0.1` and the 49
format cases of the saved revision `e32d9f308c9593116505843ef1f3cb432250cd56`.
Of the 971 sources, 371 are rewritten as cases in `carried/`, 49 format
cases are rewritten in `formats/`, 132 are retired one by one and 419
Specification examples are retired as one group; none is converted. [The porting record](PORTING-1.0.md) gives the reasons. Ordinary runs, schema checks and example extraction do
not require a ledger. From the repository root, with that revision in local
Git:

```sh
scripts/check-ledger.sh
(cd rust && cargo test --locked -p gecode-iris-conformance --test ledger --test coverage -- --nocapture)
```

[The script](../scripts/README.md#check-the-ledger) also fails when the
frozen 0.1 tree differs from the saved revision. The `ledger` test checks
the repository ledger the same way, and small complete inventories that
exercise each rule of the contract; `coverage` checks the
[coverage map](COVERAGE-1.0.md). To check another ledger, from `rust/`:

```sh
cargo run --locked -p gecode-iris-conformance -- check-ledger SOURCE TARGET --source-formats OLD_FORMATS --target-formats NEW_FORMATS
```

`SOURCE` and `TARGET` are the full independent 0.1 and 1.0 suite roots.
`TARGET/from-0.1.toml` is the ledger. Supply every separate format root through
the corresponding option; omit that option only when its cases are already
inside the suite root or there are no formats in that fixture. Do not select
subtrees to claim complete repository coverage. Each inventory uses its
language's manifests and case loader, without running a driver. Both roots in
one inventory must declare the same suite version. `--repository PATH` selects
the checkout used to resolve decision links; its default is the build checkout.
The command exits 0 on success and 2 on invalid accounting or input.

Case identifiers use `/`, without a leading slash, empty segment, `.` or `..`.
Segments contain ASCII letters, digits, `_`, `-` and `.`. Core identifiers are
paths below the suite root, for example `read/ranges/exclusive-upper`.
A live format case `OLD_FORMATS/tiny/cases/one` has identifier
`formats/tiny/one`, the same as the archived `SOURCE/formats/tiny/one`.
Supplying both copies is a duplicate identifier, not two source cases.

The ledger has only these entry forms (the names below illustrate the format):

```toml
[[case]]
source = "read/scalar"
disposition = "converted"

[[case]]
source = "read/computed"
disposition = "rewritten"

[[case]]
source = "read/obsolete"
disposition = "retired"
reason = "Tests a removed rule; explain the specific rule here."
decision = "spec/1.0/appendix-a-from-0.1.md#records-replace-implicit-columns"

[[retired_group]]
source = "spec-examples"
reason = "The 1.0 Specification supplies its own executable examples."
decision = "docs/adr/0020-conformance-cases-and-error-codes-across-versions.md#3-the-10-suite-is-built-from-a-ledger-of-the-01-suite"
```

Every source occurs exactly once, including format cases. The single
`spec-examples` group covers all `spec-examples/` descendants and cannot overlap
individual entries. No other group or glob is supported. Every retirement
requires a nonblank reason and a decision link into `docs/adr/` or `spec/1.0/`.
Linked files and supplied heading anchors must exist.

Each converted or rewritten source has exactly one target whose `case.toml`
says `carried_from = "SOURCE_IDENTIFIER"`. A retired source has none. Conversely,
every `carried_from` resolves to one converted or rewritten ledger entry.
New 1.0 cases omit `carried_from` and `change`. A rewritten target requires
`change = "spec/1.0/appendix-a-from-0.1.md#ENTRY"`; a converted target forbids it.
The checker rejects a missing, duplicate or dangling link in either direction,
including a link from a retired example. Gecode annotations remain in 0.1.
These metadata keys are forbidden in 0.1 and described by the 1.0 case schema.

### Conservative conversion dry run

The standalone runner prints a deterministic JSON object mapping filenames to
UTF-8 file contents. It never writes a destination or modifies the source:

```sh
cargo run --locked -p gecode-iris-conformance -- convert-case SOURCE_CASE --carried-from read/scalar
```

This supports only a successful `read` of unique, non-keyword `name: int`
declarations, one per line, with no settings, parameters, annotations, arrays,
checks or other statements. Source uses printable ASCII, tabs and LF; input
uses complete signed decimal i64 tokens separated by spaces, tabs or LF.
The source expectation must agree with those tokens, in declaration order,
with one depth-zero integer entry per field. The only supported files are
`spec.iris`, `input.txt`, `expected.json` and optional `case.toml`; file symlinks
are read as their contents. Blank source lines are allowed. Names start with
an ASCII letter and continue with ASCII letters, digits or underscores.

For this subset the source and input bytes are unchanged. The converter builds
the 1.0 record schema and data from the validated 0.1 entries, adds `carried_from`
and sets `section` and `source` to the 1.0 scalar-reader rules. It adds no language
version declaration. Everything else is refused, including errors: the old
locations cannot in general establish the new spans, path or context. Extending
this subset needs its own semantic justification and fixtures. This is case
accounting tooling, not the deferred `iris migrate` command.

A converted target must equal that conversion. File sets, source and input are
compared byte for byte; TOML metadata and JSON are compared as values so layout
does not turn a conversion into a rewrite. `change` itself is excluded from that
comparison, then checked against the disposition: an otherwise identical
conversion cannot claim a rewrite just by adding a link. Unsupported conversion
requires rewriting with a reviewed difference link or retirement. A rewritten
expectation still needs independent review against the Specification; accounting
and grammar recognition cannot establish its semantic correctness.
