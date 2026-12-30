# gecode-iris-conformance

The shared conformance runner for Iris implementations, part of milestone M2
in [PLAN.md §7.2](../../PLAN.md#72-runner-and-driver-protocol). It has no
dependency on the implementation crates. The CLI also uses its library to
provide `iris conformance`.

The [conformance contract](../../conformance/README.md) defines the case format,
driver protocol, runner commands, and grammar checks. From `rust/`:

```sh
cargo test --locked -p gecode-iris-conformance
cargo run --locked -p gecode-iris-conformance -- --help
```

The runner embeds two Specification files in `embedded/0.1/`, so that the
crate builds outside the repository, as in the Python source distribution:
`grammar.ebnf` is a copy of `spec/0.1/grammar.ebnf`, and `error-codes.txt`
lists the codes in the first column of `spec/0.1/errors.md`, one per line.
`tests/embedded.rs` fails when either differs from the Specification; after a
change to those files, update the copies to match.

`run --version V` selects a suite whose `suite.toml` names V. JSON counts
include that language version. `run --gaps MANIFEST` accounts for the failures
of a driver that implements part of a suite, as
[conformance/gaps](../../conformance/gaps/README.md) describes; the `gaps`
module loads and checks the manifest. `extract-examples` takes a `spec/VERSION`
directory and uses its version for expectations and generated links.
`check-grammar --version 1.0 --spec-dir ../spec/1.0 CASE_ROOT` checks draft
cases with that directory's `grammar.lark`, using Lark 1.3.1 through `uv`.
The default grammar check still uses the embedded 0.1 grammar. Draft 1.0 support validates recursive data, catalog and structured error
documents with versioned schemas, without implementing the language.
`canonical::draft` owns this boundary; extraction splits and validates blocks,
case loading validates metadata and operation envelopes, and grammar recognition
checks source and portable declarations. The driver transports `read_all`,
separate typed selectors and ordered library files only for 1.0. See the
[case notation](../../spec/1.0/cases.md#executable-example-notation).
The draft grammar fixture in `cargo test` requires `uv` on `PATH` too.

## Comparing reader specs

`compare` tells whether two reader specs are the same program. It is how the
[builder round trip](../README.md) checks what a generated builder prints:

```sh
cargo run --locked -p gecode-iris-conformance -- compare left.iris right.iris
cargo run --locked -p gecode-iris-conformance -- compare --manifest pairs.tsv
```

Both sides go through the recognizer of the embedded formal grammar, so the
comparison needs no implementation crate. It ignores only what cannot change a
spec's meaning: layout, comments, redundant parentheses, the spelling of numbers,
strings and format names, the names of records and comprehension variables, and
an `each` or `as` that nothing uses. A reference must still reach the same
repeat or variable on both sides, so renaming is ignored and retargeting is not.

Iris 1.0 specs compare with `--version 1.0`, which parses both sides with the
Lark grammar of `spec/1.0` through uv and pinned Lark 1.3.1, as
`check-grammar` does; `--spec-dir DIR` reads the grammar from another
Specification directory. It ignores the same differences, with comprehension
variables and `as` indices renamed consistently, and takes a line break written
as an escape in a capture as a blank:

```sh
cargo run --locked -p gecode-iris-conformance -- compare --version 1.0 left.iris right.iris
```

A manifest has one `ORIGINAL TAB PRINTED` line per pair, or `ORIGINAL` alone for
a skip, and a summary reports the compared and skipped counts. The command exits
0 when the sides agree, 1 on a difference, and 2 when a spec cannot be read or
recognized.

## Differential runs

`differential` compares two or more drivers on generated and mutated cases. It
needs one limit, `--cases N` or `--duration SECONDS`. `--version 1.0` makes
[Iris 1.0 cases](#iris-10) for the live drivers. The default is `0.1`; run it in
a checkout of the saved revision `e32d9f308c9593116505843ef1f3cb432250cd56`,
whose drivers and `formats/` are 0.1, since the live ones read Iris 1.0:

```sh
cargo run --release --locked -p gecode-iris-conformance -- differential \
  --driver "\"$PWD/target/release/iris-driver\"" \
  --driver "\"$PWD/../cpp/build/asan/iris-driver\"" \
  --seed 7 --duration 600 --jobs 8 --keep /tmp/iris-differential \
  ../conformance/cases/0.1 ../formats
```

Any driver of the protocol can take part. The [Java
driver](../../java/README.md#building-and-testing) is
`../java/iris-driver/build/install/iris-driver/bin/iris-driver` after
`./gradlew :iris-driver:installDist` in `java/`; it starts a JVM for every
request, so a run compares far fewer cases in the same time. A driver that can
answer many requests in one process takes part with `--server COMMAND` in place
of `--driver COMMAND`, as [Iris 1.0](#iris-10) shows. The scheduled
[assurance workflow](../../.github/workflows/assurance.yml) compares the live
Rust driver with the C++ and with the Java driver for half an hour each, and the
saved 0.1 Rust driver with the C++ one as long and with the Java one for five
minutes.

Case `I` of seed `S` depends on `(S, I)` alone, so `--seed S --start I
--cases 1` replays it. Without `--seed` the run picks one from the clock and
prints it. Each case is made by one of two strategies:

- `generate` writes a valid reader spec, one statement per line, with
  matching input and sometimes `params.json`. Input tokens are perturbed
  now and then with boundary numbers, wrong kinds, control bytes,
  truncation and invalid UTF-8, so reads also fail.
- `mutate` takes a case from the given roots, leaving out the work-budget
  cases of chapter 10, and changes one to three tokens, lines, settings or
  parameters. Without roots only `generate` runs.

Every driver gets `parse`, `read`, `catalog` as JSON and as dzn, and `dzn` for
each case; when all agree the spec fails to parse, the rest are skipped.
Outcomes are compared as the runner compares them with an expectation: data and
catalogs by value, errors by code, line, column and record path, dzn byte for
byte. A difference, or any exit status other than 0 or 1, a timeout
(`--timeout`, 30 seconds) or undecodable output, stops the run. A driver that
does not answer in time is killed with everything it started, and on Unix also
when the runner is interrupted or killed
([timeouts](../../conformance/README.md)). The case is reduced while it still
fails in the same way: whole libraries, parameters and the selector go first,
then lines and then tokens of the spec, libraries and input. With `--keep DIR`,
`DIR/original/` and `DIR/reduced/` hold it as a conformance case without an
expectation, and `drivers.txt` holds each driver's command, status and output;
without it the reduced case is printed. The run then prints the replay command
and exits 1. It ends with a line such as

```text
Differential: seed=7 cases=12000 comparisons=48000 disagreements=0
```

and counts per strategy, request and outcome kind. Usage and I/O errors exit
2. `tests/differential.rs` checks the subcommand with the fake driver
`tests/differential-driver.py`, and `gecode-iris-cli`'s
`tests/differential_generator.rs` checks that most generated specs are valid
and read.

### Iris 1.0

From `rust/`, after building both drivers:

```sh
cargo run --release --locked -p gecode-iris-conformance -- differential --version 1.0 \
  --driver "\"$PWD/target/release/iris-driver\"" \
  --driver "\"$PWD/../cpp/build/dev/iris-driver\"" \
  --seed 7 --cases 20000 --jobs 8 --keep /tmp/iris-differential \
  ../conformance/cases/1.0 ../formats
```

In place of a `--driver`, `--server` names a command that answers many requests
in one process. The runner starts one for each job, writes the arguments of a
request as one line with a JSON array, and reads one line with a JSON object,
whose members `status`, `stdout` and `stderr` are what the driver would exit
with and print. Java's `iris-driver-serve` does so, because the start of a JVM
costs more than most requests:

```sh
  --server "\"$PWD/../java/iris-driver/build/install/iris-driver/bin/iris-driver-serve\"" \
```

With case directories, half of the cases are generated and half are mutated;
without them all are generated.

- `generate` (`src/differential/generate_1_0/`) writes a reader spec from the
  whole language and an input that follows it: records, counted, open and
  terminated arrays, bounded lines, patterns, tokens with vocabularies, numbers
  of every type with bounds, sentinels and decimals, matrices in every row form
  and layout, choices, conditionals, sections with every form of arm, named
  readers, settings, parameters, libraries, computed and local values, checks
  with locations, and instances with counts and keys. Conditions of arms test
  counts, words, the presence of other arms and the arms of variants, also of
  one element, and separate checks of these values decide them one by one. The generator keeps the
  types and the values that direct a read, so that over nine in ten reader specs
  are valid and over a third of the inputs read to the end. Some tokens, counts
  and lines are wrong on purpose, among them sizes far beyond the input, which
  must not make a reader loop. Half of the generated cases are then changed
  further, most often in the input, and otherwise in the spec, the libraries,
  the parameters or the selector.
- `mutate` changes a conformance case one to three times, in its spec, input,
  library declarations, parameters or selector: numbers at the limits of their
  types, other readers, operators and names, new statements and checks on names
  of the spec, lines and tokens deleted, repeated, exchanged or taken from
  another case, other line breaks, truncation, and characters outside ASCII or
  invalid UTF-8. Such a case also depends on the seeds, so replay it with the
  case tree it came from.

Every driver gets `parse`, `read`, `read_all`, `catalog` and `dzn`. Outcomes
are equal when every member of an error but its message is (the message of a
failed check is the reader spec's own text and counts too), with both spans,
the path, the context and the instance, and when schemas and data are. Two
errors that name different request files also differ.

A stop at the maximum of work, nesting or expansion of a reader is no language
result. Such a request compares nothing, and the run counts these cases apart
from the outcomes. The readers share the maximum of nesting, so a nesting stop
where another reader does not stop is a difference.

[The open questions](../../docs/1.0-open-questions.md) leave a few differences
to the readers. Each has a rule in `src/differential/rules.rs` that cites its
heading there, and the run prints how many cases each rule excused:

| Rule | Excuses |
|---|---|
| `record-start` | A failed check whose zero-width witness spans lie at different places |
| `library-name` | `E-SOURCE-LIBRARY` for a library whose name is a reserved word or `_`, or `E-LIBRARY-CONSTANT` for the first constant called `_`, where the other reader accepts the name |
| `library-order` | An invalid library reported by one reader and a later error of the reader spec by the other, or, before a library called `iris` or named twice, a number or pattern error by one and another error after the syntax that starts earlier by the other |
| `layouts-capture` | `E-SOURCE-TYPE` at the reader of a capture that is declared with `layouts`, from one reader |
| `colon-blanks` | Any difference on an input with a blank beside a colon where a pattern has the colon and no blank |
| `row-start` | Failed checks, equal except that the first row of a matrix has a zero-width input span in one reader and none in the other, for a reader spec with `layouts` |
| `exponent-digits` | dzn that differs in the leading zeros of exponents |

Any other difference fails the run. When a question is settled, remove its
rule with its entry; a test fails for a rule whose heading is gone. A
difference that the Specification decides is a bug in a reader and gets no
rule.

Version 0.1.0 is published on crates.io, as are the other publishable crates of
the workspace.

## Accounting between suites

`check-ledger SOURCE TARGET` checks `TARGET/from-0.1.toml` against complete
independent inventories; `--source-formats` and `--target-formats` include
separate format roots. `convert-case SOURCE_CASE --carried-from ID` prints a
read-only conversion dry run for the deliberately narrow integer-read subset.
See the [ledger format, identifiers, commands and limits](../../conformance/README.md#accounting-for-the-01-corpus).
Neither command changes the language any package reads. The repository ledger
accounts for every 0.1 case: `tests/ledger.rs` checks it and small complete
fixtures, and `tests/coverage.rs` checks the
[coverage map](../../conformance/COVERAGE-1.0.md).
