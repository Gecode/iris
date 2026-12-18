# fuzz

Coverage-guided fuzzing of the Rust parser, formatter and reader with
[cargo-fuzz](https://rust-fuzz.github.io/book/cargo-fuzz.html) and libFuzzer,
part of milestone M3 in [PLAN.md §7.4](../../PLAN.md#74-fuzzing). Differential
fuzzing across implementations belongs to M4c.

The crate needs nightly Rust, so it declares its own empty workspace and keeps
its own `Cargo.lock`; the stable workspace commands in
[rust/README.md](../README.md) never build it. Install the tools once:

```sh
rustup toolchain install nightly --component rustfmt,clippy
cargo install cargo-fuzz --locked
```

## Targets

- `parse` parses arbitrary bytes as a reader spec. Valid UTF-8 must give a
  syntax tree whose text equals the source byte for byte; invalid UTF-8 must
  give the source error.
- `format` formats syntax-clean reader specs at widths 40, 80 and 100. It
  checks that formatting twice gives identical text and that the output parses
  to the same tree, including node boundaries, token text and comments, with
  whitespace ignored. Source failures and syntax errors are skipped.
- `read` splits its input at the first NUL byte: the bytes before it are the
  reader spec and the bytes after it are the data input. An input without NUL
  is a spec with empty data, so specs here never contain NUL; `parse` covers
  those. It prepares the reader, reads the input with no parameters and
  renders successful results as plain and canonical JSON. It also checks
  structured error JSON and human diagnostics.

The read target sets a host work limit of 100,000 units. This bounds
repetitions with large counts even when each row consumes no input.
An exhausted limit stops the read without producing a language error.

## Running

From `rust/`, write the seed corpora, then fuzz one target:

```sh
python3 -I fuzz/seed-corpus.py
cargo +nightly fuzz run --sanitizer none parse -- -max_total_time=300 -max_len=8192 -timeout=60
cargo +nightly fuzz run --sanitizer none format -- -max_total_time=300 -max_len=8192 -timeout=60
cargo +nightly fuzz run --sanitizer none read -- -max_total_time=300 -max_len=8192 -timeout=60
cargo +nightly fmt --manifest-path fuzz/Cargo.toml -- --check
cargo +nightly clippy --manifest-path fuzz/Cargo.toml --all-targets --locked -- -D warnings
```

`+nightly` overrides the stable release that `rust-toolchain.toml` pins. Every
Iris crate forbids unsafe code, so the runs skip AddressSanitizer. That
sanitizer would check only dependencies, and it slows allocation-heavy
reading several times. Debug assertions and overflow checks stay on. A failing
input is written to `fuzz/artifacts/TARGET/`; reproduce it with
`cargo +nightly fuzz run --sanitizer none TARGET fuzz/artifacts/TARGET/FILE`.

The [fuzz workflow](../../.github/workflows/fuzz.yml) checks this crate's
formatting and lints, then runs each target for two minutes on pushes and pull
requests that touch `rust/`, the conformance cases, or the formats. It uploads
failing inputs as artifacts.

The [assurance workflow](../../.github/workflows/assurance.yml) runs each
target, and each C++ target, for an hour on Mondays and Thursdays. Its
corpora outlive the run: each job restores the newest corpus of its target
from the Actions cache, adds the seeds, fuzzes, minimizes the corpus with
`cargo fuzz cmin`, and saves it under a new key. A failure uploads the
failing inputs and opens or comments on the one open issue titled
"Scheduled assurance failed", which links the artifacts and inlines small
inputs.

## Corpora

`seed-corpus.py` generates the seeds from the reader specs and inputs in
`conformance/cases/1.0` instead of committing them. The cases
stay the single source, new cases join the corpora automatically, and the
repository does not carry hundreds of copies that libFuzzer would rename and
grow on every run. The parser and formatter use the same reader spec seeds.
The read corpus omits specs containing its NUL delimiter.
`corpus/`, `artifacts/` and
`coverage/` are ignored.

Fix each finding in the crate that owns the behavior, and add its input there
as a regression test, so it runs with `cargo test --workspace` on every push.
