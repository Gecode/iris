# iris-driver

The conformance driver of the Rust reference implementation. It answers the
requests of the [driver protocol](../../conformance/README.md#driver-protocol)
for Iris 1.0: `parse`, `read`, `read_all`, `catalog` and `dzn`, with their
options, exit statuses and documents. It is a tool for this repository, so it
is neither published nor part of the release archives;
[`iris`](../iris-cli/README.md) is the command for users.

From `rust/`:

```sh
cargo run --locked -p iris-driver -- read path/to/spec.iris path/to/input.txt --version 1.0
cargo test --locked -p iris-driver --test cli -- --nocapture
cargo test --locked -p iris-driver --test read_conformance -- --nocapture
```

A read stops after ten million units of work, with status 3 and a stop
document.

The `cli` test exercises the protocol as a caller: the default version, the
requests that are misuse, which the driver refuses before it reads a file,
the version refusal, selectors, libraries and the two kinds of stop. It also
compares `iris check`, `read` and `list` with the driver on every case of
`conformance/cases/1.0` and `formats`, checks every document that either prints
against `spec/schema/1.0`, and prints the counts.

`read_conformance` requires the 272 cases of the steps in
[docs/1.0-reader-cases.md](../../docs/1.0-reader-cases.md), `development_gaps`
runs every draft and format case and checks that no gap remains,
`format_library` checks the thirteen readers of `formats/`, and `nesting` the
[nesting maximum](../../conformance/README.md#nesting).

The ignored `formatted_specs_cpp` test formats every accepted reader spec of
the repository at each width from 20 to 100 and gives each distinct text to
the C++ driver that `IRIS_CPP_DRIVER` names. The C++ `ctest` runs it as
`formatted-specs`.

`iris-cli-under-test` is the `iris` command for the tests that compare the two.

The 0.1 driver is at revision `e32d9f308c9593116505843ef1f3cb432250cd56`; see
[development checks](../../conformance/gaps/README.md).
