# Development checks

The live Rust implementation and the native C++ and Java libraries read Iris
1.0. Package versions are separate from the language version. The Python and
TypeScript bindings read 1.0 records through the Rust reader.

`rust.json` names every unfinished 1.0 case by its exact repository path.
Each entry gives a reason and the task that owns the missing behavior.
The Rust driver test executes every case and rejects stale entries,
unexpected passes and failures with no entry. The Rust reader has finished
every step, so the file has no entries: all 272 cases of the opening job
shop, DIMACS CNF and PSPLIB, QAPLIB and time windows, Nonogram and DIMACS
colouring, TSPLIB and CVRPLIB, WCNF and ordered choices, whole files and
instances, and libraries, parameters and dzn steps must pass. Transport
gaps are distinct from language mismatches. Crashes, timeouts, malformed
output and host failures fail the check. Runner failure kinds identify them without examining message text.
This development accounting is separate from conformance success and the
published result counts.

`rust-tests.json` records test families that require the old API or corpus,
their live replacements and the tasks that will port the remaining features.
The active target lists in the Cargo manifests make this transition explicit.
The Rust builder, its generator, views and `iris!` read Iris 1.0 and their
tests are active, and so are the Python generator, round trip and views,
the TypeScript generator's tests, its builder round trip and its views test,
and the C++ generator's tests and the C++ round trip and views of
`gecode-iris`; the listed families are the other languages' builders and
views, and the scalar differential against Gecode 6.5.0, which reads only
Iris 0.1 and stays historical.

`python-tests.json` does the same for the Python package. It lists no files
now, since the format builders read Iris 1.0 too, and
`python/tests/test_conformance.py` requires the Python driver to fail exactly
the cases in `rust.json`. Cases the Rust driver refuses as transport gaps
must also be transport gaps for Python. Like the Rust driver, the Python
and Node drivers take `read_all` and `--selector`.

The TypeScript package has no archived test families: its `npm test`, type
checks and linter cover every file, the format builders included, and
`typescript/test/conformance.test.ts` requires the Node driver to fail
exactly the cases in `rust.json`, with the same rule for refused requests.

`java.json` names the unfinished cases of the Java driver in the same way.
`./gradlew conformance` in `java/` executes every draft and format case
through the Rust runner. The 244 cases of the opening job shop, the DIMACS CNF
and PSPLIB step, the QAPLIB and time windows step, the Nonogram and DIMACS
colouring step, the TSPLIB and CVRPLIB step, the WCNF and ordered choices
step, and the whole files and instances step of `docs/1.0-reader-cases.md` and the 2 in `read/` must pass without an
entry. The driver refuses a later form with exit
status 2 and names the task in its standard error. Each entry's task is that
named task, so it follows the first feature the case needs rather than its
row in the reader-case table. A case whose request the driver does not accept
yet, which has libraries, parameters or the operation `dzn`, is a transport
gap. `java-tests.json` lists the suspended Gradle modules, test
files and test methods, with the task that ports each and its live
replacement. `TestInventoryTest` checks that every module in `java/` is built
or listed, and that every listed path is gone.

The historical workflow checks out
`e32d9f308c9593116505843ef1f3cb432250cd56` into its own Git repository and
runs its exact saved Rust tests, including corpus discovery, builder and
view checks, formatting and archive integration. It preserves all 971
historical cases, including the 49 format cases. The live workflow runs the
current workspace and every draft case. The 270 extracted examples,
the two hand-written opening failures, the carried cases and the `rules/`
cases remain separate from the archive.

Jobs for components that still consume 0.1 keep their current sources and
tests. After checkout, the [Rust 0.1 action](../../.github/actions/rust-0.1/action.yml)
selects only the saved `rust/` directory in that job, or the directories
its `paths` input names, such as `rust cpp python typescript formats` for
the site's C++, Python and TypeScript guides, its format pages and the Python
API reference. Remove the
action from each job when the component switches to 1.0. This includes the
site's playground.

The [Java 0.1 action](../../.github/actions/java-0.1/action.yml)
selects the saved `java/` directory in the same way for the site's Java guide
and API references and the scheduled Rust and Java differential. The Java
workflow's historical and builder round-trip jobs check out the saved
revision and run its Gradle build, its conformance counts and its Java and
Kotlin round trips.

Historical differential runs use the saved Rust driver with other 0.1
drivers. The live Rust and C++ drivers are compared on
[mutated 1.0 cases](../../rust/iris-conformance/README.md#iris-10); Java and
generated valid cases belong to v1-075.

The [format library](../../formats/README.md) reads Iris 1.0, and its 52
cases belong to the 1.0 selection with the draft cases. Each driver's gap
file accounts for them too, and the Rust, C++, Python and TypeScript runs
require them all to pass. The ledger `conformance/cases/1.0/from-0.1.toml`
accounts for the 49 format cases of the saved revision and for every case of
`conformance/cases/0.1`, which `scripts/check-ledger.sh` and the `ledger`
test of `rust/iris-conformance` check.
The Rust corpus tests of `gecode-iris`, the builder round trips, the C++
views and `view_soundness`, read the roots in `CORPUS_ROOTS` of
`rust/gecode-iris/tests/round_trip/mod.rs`: `conformance/cases/1.0` and
`formats`.

## C++

`cpp.json` accounts for the C++ driver in the same form, with `"driver":
"cpp"`. The C++ reader handles every step, so the file has no entries: all
272 cases of the opening job shop, DIMACS CNF and PSPLIB, QAPLIB and time
windows, Nonogram and DIMACS colouring, TSPLIB and CVRPLIB, WCNF and
ordered choices, whole files and instances, and libraries, parameters and
dzn steps must pass. A later draft case that the reader does not handle
yet would be a language entry, and a request that the driver declines as
misuse a transport entry, each naming its task. The runner does the
accounting itself:

```sh
(cd rust && cargo run --locked -p gecode-iris-conformance -- run --driver "\"$PWD/../cpp/build/dev/iris-driver\"" --version 1.0 --gaps ../conformance/gaps/cpp.json ../conformance/cases/1.0)
```

It prints each unfinished case and each problem, and fails on a listed
pass, an unlisted failure, a stale or malformed entry, or a crash, timeout
or malformed output. The `conformance-gaps` and `conformance-required`
tests of `cpp/` run it and the 272 required cases; `conformance-gaps` runs
the format cases too.

The C++ test families that use the 0.1 API, corpus or tools are not in the
live tree. The C++ workflow's `historical` job runs the saved revision's
`ctest`, and checks its frozen counts in `conformance/results/cpp.json`.
v1-045 brought the spec builder and the generated views to Iris 1.0: the
live `ctest` runs `build-api`, `build-call-sites`, `build-types`, the
`compiles-` and `compile-fails-` pairs, `builder-round-trip` and
`generated-views`. v1-059 brought the examples and format builders back:
it runs `example-NAME` for each program in `cpp/examples`, `example-view`,
`format-builder-spans`, `format-builders` and `format-builder-sources`.
v1-079 brought the Gecode example ports back: `gecode-examples` builds them
against the installed package and runs their tests, `gecode-example-views`
checks their views, and `example-from_gecode` runs `from_gecode.cpp`.

| Family at the saved revision | Owning task |
|---|---|
| `cpp/examples` and `format-builders` | Ported by v1-059: the thirteen format builders with their programs and recordings, the guide programs `read`, `files`, `access`, `output`, `errors`, `expected` and `memory`, and `view.sh`, run by `example-NAME`, `example-view`, `format-builders` and `format-builder-sources` |
| `cpp/examples/from_gecode.cpp` | Ported by v1-079: run by `example-from_gecode` |
| `cpp/tests/gecode_examples` and `gecode-example-views` | Ported by v1-079: the six ports as a project of their own against the installed package, run by `gecode-examples`, with `gecode-example-views` |
| `budget` | Ported by v1-035 as the resource stops of `spec-api`, including instances that a selection discards; v1-004 added the caller's `ReadOptions::max_work`, tested in `spec-api` and the release client |
| `dzn-names` and `dzn-conformance` | Retired by v1-035: the `data-api` export-name tests replace `dzn-names`, since 1.0 builds no `Data` from entries, and the dzn conformance cases, with `dzn-minizinc`, replace `dzn-conformance` |
| `catalog-conformance` | Covered by the live `conformance-required` and `conformance-gaps` tests, which run the 1.0 `catalog` cases through the runner (v1-034) |
| `bench-summary` and the `bench` preset | v1-076 |
