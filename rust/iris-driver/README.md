# iris-driver

The live Rust driver reports Iris 1.0 and uses its schema, data and error
documents. All 246 acceptance cases of the opening job shop, DIMACS CNF and
PSPLIB, QAPLIB and time windows, Nonogram and DIMACS colouring, TSPLIB and
CVRPLIB, WCNF and ordered choices, and whole files and instances steps must
pass. It answers `parse`, `read`, `read_all` and `catalog`, and takes
`--selector` for `read`; dzn export exits with status 2, naming task v1-027.
The development check also executes every other draft case and accounts for each unfinished
result separately.

See [development checks](../../conformance/gaps/README.md) for active checks,
unfinished cases and the saved 0.1 test run. The API descriptions and examples
below describe revision `e32d9f308c9593116505843ef1f3cb432250cd56`.

## Archived 0.1 API

The conformance driver of the Rust reference implementation. It implements the
[driver contract](../../conformance/README.md) with `parse`, `read`, `catalog`
and `dzn`, and the tests in this crate run the whole suite through it. It is a
tool for this repository, so it is neither published nor part of the release
archives; `iris` is the command for users.

```sh
cargo run --locked -p iris-driver -- parse path/to/spec.iris --version 0.1
cargo test --locked -p iris-driver --test read_conformance -- --nocapture
```

`iris-cli-under-test` is the `iris` command for the tests that compare the two.
