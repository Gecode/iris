# iris-driver

The live Rust driver reports Iris 1.0 and uses its schema, data and error
documents. Every draft case must pass, among them the 272 cases of the steps
of the opening job shop, DIMACS CNF and PSPLIB, QAPLIB and time windows,
Nonogram and DIMACS colouring, TSPLIB and CVRPLIB, WCNF and ordered choices,
whole files and instances, and libraries, parameters and dzn. It answers `parse`, `read`,
`read_all`, `catalog` and `dzn`, takes `--selector` for `read` and `dzn`, and
registers each `--library FILE` in order for every operation. `catalog
--format dzn` exits with status 2: the Specification gives catalog data no dzn
form. The `cli` test compares `iris check`, `read` and `list` with the driver
on every case of `conformance/cases/1.0` and `formats`, and prints the counts:

```sh
cargo test --locked -p iris-driver --test cli -- --nocapture
```

The ignored `formatted_specs_cpp` test formats every accepted reader spec of
the repository at each width from 20 to 100 and gives each distinct text to
the C++ driver that `IRIS_CPP_DRIVER` names. The C++ `ctest` runs it as
`formatted-specs`.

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
