# Format library

Ready-made Iris 0.1 reader specs for thirteen benchmark formats: six from
Gecode's examples, and PSPLIB, CVRPLIB, WCNF, Taillard, QAPLIB, DIMACS graph coloring and OR-Library bin packing, written for this repository. This is the format library in [PLAN.md §8.9](../PLAN.md#89-format-library-formats),
part of milestone M2; its layout follows [§5](../PLAN.md#5-repository-layout).

| Format | Samples |
|---|---|
| [DIMACS CNF](dimacs-cnf/) | Three variables; an out-of-range literal. |
| [DIMACS graph coloring](dimacs-col/) | A five-cycle with a chord, a triangle and a pendant node with edges both ways and node weights; a node out of range, too few edges, a repeated node line. |
| [TSPLIB](tsplib/) | Five-city EXPLICIT and EUC_2D files; missing weights. |
| [TSPTW](tsptw/) | Three nodes; a reversed time window. |
| [Job shop](jobshop/) | Three jobs and machines in OR-Library and JSPLIB layouts; a repeated machine. |
| [Sudoku](sudoku/) | A 4×4 grid with 2×2 boxes; incompatible box dimensions. |
| [Nonogram](nonogram/) | A 5×5 X; a clue wider than the board. |
| [PSPLIB](psplib/) | Four and three jobs; an unknown successor, a short successor list, a wrong job count. |
| [CVRPLIB](cvrplib/) | Six EUC_2D and four EXPLICIT nodes; a demand above capacity, a depot list without -1, a depot with a demand. |
| [WCNF](wcnf/) | Hard and soft clauses in the 2022 and 2021 variants, a weight of 2^63; a top of 2^64 - 1, soft weights that reach top, an unknown variant. |
| [Taillard](taillard/) | Two flow shop instances, one job shop instance, a catalog of three job shop instances; a repeated machine, a seed used as selector. |
| [QAPLIB](qaplib/) | Four facilities one row per line, five with rows that span lines; a short row, a size smaller than the matrices. |
| [Bin packing](binpack/) | Two uniform problems selected by identifier, a triplet problem with decimal sizes, a catalog of three uniform problems; an item larger than the bin, a missing item. |

Each `<format>/<format>.iris` from Gecode contains `instance_spec` from the
corresponding Gecode example at commit
`599f977b7855dba2a1a5f67db1892722372067d3`, formatted with `iris fmt`
according to the [formatting guide](../docs/formatting.md). Formatting
changes only whitespace and line breaks. All six were extracted from C++ raw
string literals without escape decoding; extraction was checked against
bytes emitted by compiling the original literal. The
[Gecode notices](GECODE-LICENSE.md) accompany these specs.

A format added for the [1.0 design](../docs/1.0-ideas.md), such as PSPLIB, CVRPLIB, WCNF, Taillard, QAPLIB, DIMACS graph coloring or OR-Library bin packing,
has a reader spec written for this repository in Iris 0.1 as it is, formatted
with `iris fmt`, and a README that cites the public format description and
records what 0.1 makes awkward. Each awkward construction is an entry in
[Iris 1.0 ideas](../docs/1.0-ideas.md), and each mistake a tool could have
flagged an entry in [lint candidates](../docs/lint-candidates.md).

Every format, from Gecode or added here, has a hand-written
[spec builder](../docs/builders.md) in each host language, and each
implementation's format-builder test reads every case of the format
through it.

## Samples and cases

Samples live directly in `cases/<name>/input.txt`, alongside their
`expected.json` or `error.json` and optional `params.json`. There is no
second sample or expectation directory. Each case follows the
[conformance contract](../conformance/README.md#case-files-and-discovery).
Its `spec.iris` is a relative file symlink to `../../<format>.iris`.
This keeps a single reader spec per format, so case copies cannot drift.
The runner supports file symlinks and discovers these cases from `formats/`.
On Windows, clone with `git clone -c core.symlinks=true`, which needs
Developer Mode or an elevated shell; without it Git writes each link as a file
holding its target path, and the cases fail.

All samples were written by hand for this repository and are freely
redistributable under its [MIT license](../LICENSE). No benchmark instances
were copied. Each format README cites its format documentation and describes
the subset read by the pinned spec.

Expected results come from running the pinned `gecode-instance` tool on
every sample. For a format written for this repository, they come from the
Rust implementation and were checked the same way against the reference. Successful dzn output was compared byte for byte with the
adapter's dzn output before capturing canonical JSON through the adapter.
Invalid samples' reference diagnostics were checked against the adapter's
canonical errors, including locations and record paths. These cases need
no known-failure annotations.

## Run the cases

From the repository root:

```sh
eval "$(scripts/gecode-reference.sh --print-env)"
adapter=$(conformance/adapters/gecode/build.sh)
(cd rust && cargo run --locked -p gecode-iris-conformance -- run --driver "\"$adapter\"" \
  --driver-id gecode-6.5.0-599f977b7855 ../formats)
```

For a direct read with the reference tool:

```sh
"$GECODE_REFERENCE_INSTANCE_TOOL" -spec formats/tsplib/tsplib.iris -dzn \
  formats/tsplib/cases/euc-2d-five/input.txt
```

Changes to the meaning of these specs belong in a later language version. Format
limitations and awkward constructions feed into [Iris 1.0 ideas](../docs/1.0-ideas.md).
