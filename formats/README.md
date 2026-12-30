# Format library

Ready-made Iris 1.0 reader specs for thirteen benchmark formats: six from
Gecode's examples, and PSPLIB, CVRPLIB, WCNF, Taillard, QAPLIB, DIMACS graph
colouring and OR-Library bin packing, written for this repository. This is
the format library in [PLAN.md §8.9](../PLAN.md#89-format-library-formats),
part of milestone M2; its layout follows [§5](../PLAN.md#5-repository-layout).
The library holds thirteen formats with 52 conformance cases.

| Format | Samples |
|---|---|
| [DIMACS CNF](dimacs-cnf/) | Three variables; a clause across lines; an out-of-range literal. |
| [DIMACS graph colouring](dimacs-col/) | A five-cycle with a chord, a triangle and a pendant node with edges both ways and node weights; a node out of range, too few edges, a repeated node line. |
| [TSPLIB](tsplib/) | Five-city EXPLICIT and EUC_2D files; missing weights. |
| [TSPTW](tsptw/) | Three nodes; a reversed time window. |
| [Job shop](jobshop/) | Three jobs and machines in OR-Library and JSPLIB layouts; a repeated machine. |
| [Sudoku](sudoku/) | A 4×4 grid with 2×2 boxes; incompatible box dimensions. |
| [Nonogram](nonogram/) | A 5×5 X, also with the `columns` alias; a clue wider than the board, a width given twice. |
| [PSPLIB](psplib/) | Four and three jobs; an unknown successor, a short successor list, a wrong job count. |
| [CVRPLIB](cvrplib/) | Six EUC_2D and four EXPLICIT nodes; a demand above capacity, a depot list without -1, a depot with a demand. |
| [WCNF](wcnf/) | Hard and soft clauses in the current and legacy layouts, a top of 2^64 - 1; a weight of 2^63, soft weights that reach top, an unknown parameter. |
| [Taillard](taillard/) | Two flow shop instances, one selected by its seed, one job shop instance, a catalog of three job shop instances; a repeated machine. |
| [QAPLIB](qaplib/) | Four facilities one row per line, five with rows that span lines; a short row, a size smaller than the matrices. |
| [Bin packing](binpack/) | Two uniform problems selected by identifier, a triplet problem in tenths, a catalog of three uniform problems; an item larger than the bin, a missing item. |

Each `<format>/<format>.iris` is the reader of the format's section in
[Thirteen formats in Iris 1.0](../spec/1.0/formats.md), the Specification's
chapter of format examples. Twelve are that example formatted with
`iris fmt` according to the [formatting guide](../docs/formatting.md), which
changes only whitespace and line breaks. The WCNF reader is the example's
text: the formatter moves a long check's message to a continuation line,
which the formal grammar of Iris 1.0 does not allow. The six readers that
started as Gecode examples were extracted from Gecode at commit
`599f977b7855dba2a1a5f67db1892722372067d3`, and the
[Gecode notices](GECODE-LICENSE.md) accompany them.

Each format README cites the public format description, describes the
subset its reader reads, and lists its cases. A test fails when a format,
a reader or a case goes missing: run
`cargo test --locked -p iris-driver --test format_library` in `rust/`.

## Samples and cases

The library is a suite of Iris 1.0 cases, with the same manifest as
`conformance/cases/1.0` in its `suite.toml`. Samples live directly in
`cases/<name>/input.txt`, alongside their `case.toml`, `expected.json` or
`error.json` and optional `params.json`. There is no second sample or
expectation directory. Each case follows the
[conformance contract](../conformance/README.md#case-files-and-discovery).
Its `spec.iris` is a relative file symlink to `../../<format>.iris`.
This keeps a single reader spec per format, so case copies cannot drift.
The runner supports file symlinks and discovers these cases from `formats/`.
On Windows, clone with `git clone -c core.symlinks=true`, which needs
Developer Mode or an elevated shell; without it Git writes each link as a file
holding its target path, and the cases fail.

All samples were written by hand for this repository and are freely
redistributable under its [MIT license](../LICENSE). No benchmark instances
were copied.

Every expectation follows from the Specification: the format's section in
[formats.md](../spec/1.0/formats.md), the predictions for the library in
[cases.md](../spec/1.0/cases.md#check-the-proposed-changes-against-the-library),
and the error documents of [errors.md](../spec/1.0/errors.md). Each case
names its section in `case.toml`. A case carried from the Iris 0.1 library
names its old case with `carried_from` and the difference from 0.1 with
`change`.

## Run the cases

From `rust/`, with the Rust driver:

```sh
cargo build --locked -p iris-driver
cargo run --locked -p gecode-iris-conformance -- run --version 1.0 \
  --driver "\"$PWD/target/debug/iris-driver\"" ../formats
```

The library is part of the 1.0 selection: add `../formats` after
`../conformance/cases/1.0` wherever a command runs the 1.0 suite. Never
combine it with `conformance/cases/0.1`.

Each language also has a hand-written builder of every format, whose tests run
these cases through it: the headers in `cpp/examples`, and the programs in
`java/iris-examples`, `python/examples`, `rust/gecode-iris/examples` and
`typescript/examples`
([docs/builders.md](../docs/builders.md#testing-builders)). The Kotlin ones in
`java/iris-examples` are still Iris 0.1.

## The Iris 0.1 library

The Iris 0.1 reader specs, their cases and their notes on what 0.1 made
awkward are at the saved revision
`e32d9f308c9593116505843ef1f3cb432250cd56`, and in the conformance suite
archive that `scripts/conformance-dist.py` builds from it (see
[conformance/README.md](../conformance/README.md)). Their expectations were
checked against the pinned Gecode reference. The ledger
[`conformance/cases/1.0/from-0.1.toml`](../conformance/cases/1.0/from-0.1.toml)
accounts for each of the 49 old cases, and `scripts/check-ledger.sh`
checks it against the saved revision.
