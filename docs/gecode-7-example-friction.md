# Gecode's examples on the Iris C++ API

Gecode 7 will read its instances with the Iris C++ library. To see what that
costs a solver, the instance reading of Gecode's examples was rewritten
against the library as it is, and every place where the Iris code is
longer, less safe or slower than it should be is recorded here with the
change proposed. Gecode 7 owes nothing to Gecode 6.5.0's `gecode/instance`
API ([ADR 0018](adr/0018-no-compatibility-requirement-for-1-0.md)), so the
proposals aim at the best API for a solver, not at the old one.

The ports read Iris 1.0 through the installed library (task v1-079). They
were first written for Iris 0.1, and tasks gecode7-014 to gecode7-020
changed the 0.1 library after them; the entries below keep that history
short and link the 0.1 code at the saved revision
`e32d9f308c9593116505843ef1f3cb432250cd56`, and each says what holds for
the 1.0 ports.

## Method

The sources are Gecode's examples at commit
`599f977b7855dba2a1a5f67db1892722372067d3`. Six of them read instance
files through a reader spec, and all six are ported:

| Port | Gecode source | Format and cases |
|---|---|---|
| [job_shop.hpp](../cpp/tests/gecode_examples/job_shop.hpp) | `examples/job-shop.cpp` | [jobshop](../formats/jobshop/) |
| [tsptw.hpp](../cpp/tests/gecode_examples/tsptw.hpp) | `examples/tsptw.cpp` | [tsptw](../formats/tsptw/) |
| [sudoku.hpp](../cpp/tests/gecode_examples/sudoku.hpp) | `examples/sudoku-instances.hh`, `examples/sudoku.cpp` | [sudoku](../formats/sudoku/) |
| [nonogram.hpp](../cpp/tests/gecode_examples/nonogram.hpp) | `examples/nonogram.cpp` | [nonogram](../formats/nonogram/) |
| [sat.hpp](../cpp/tests/gecode_examples/sat.hpp) | `examples/sat.cpp` | [dimacs-cnf](../formats/dimacs-cnf/) |
| [tsp.hpp](../cpp/tests/gecode_examples/tsp.hpp) | `examples/tsp.cpp` | [tsplib](../formats/tsplib/) |

Four examples are not ported. `sudoku-advanced.cpp` reads through the same
`SudokuInstance` as `sudoku.cpp`. `bin-packing.cpp`, `multi-bin-packing.cpp`
and `qcp.cpp` use `InstanceOptions` only to name built-in instances and read
no files. The driver's handling of `-spec`, `-param` and the selection of an
instance is driver code, which
[`from_gecode.cpp`](../cpp/examples/from_gecode.cpp) shows.

Each port is a reduced copy that keeps the example's reading class or
function, its names and its Gecode notice (the notices are also collected in
[formats/GECODE-LICENSE.md](../formats/GECODE-LICENSE.md)). It embeds the
format library's reader spec, takes an `iris::Data` and reads it through the
typed handles that `iris gen --lang cpp` prints for the format, checked in
under [views/](../cpp/tests/gecode_examples/views/). Gecode's types are
stubbed in [gecode.hpp](../cpp/tests/gecode_examples/gecode.hpp): `IntArgs`
with `int` elements, which copies a `std::vector<int>` as Gecode 6.5.0's
constructor does, and `Int::Limits::max`. `IntSharedArray` and `Region` are
not needed, because a port keeps the `iris::Data` where Gecode kept a copy.
The job-shop class `Spec` is renamed `Problem`, as `Spec` would clash with
`iris::Spec` and with the meaning of spec in this repository.

The ports and their tests are a CMake project of their own,
[cpp/tests/gecode_examples](../cpp/tests/gecode_examples/CMakeLists.txt),
which finds the installed package alone with `find_package(iris)`, as
Gecode would, and builds with C++23 and warnings as errors. The
`gecode-examples` test of `ctest` in `cpp/` builds it against the copy that
`consumer-install` installs and runs its tests; `scripts/check-cpp-dist.sh`
builds it against a release archive. The test of each port,
`gecode-example-NAME` in that project, runs from the repository root, reads
every case of the format through the port's embedded spec with the case's
selector, and checks:

1. The data equals the case's `expected.json` byte for byte as canonical
   JSON, and an error equals its `error.json` but for the message and the
   origins of its spans, which the conformance runner ignores too.
2. Every accessor of the port agrees with untyped access to the same data,
   such as `data["jobs"][i]["steps"][j]["machine"].integer()`, at every
   index.
3. Values worked out by hand, each with its arithmetic in a comment, agree
   for the cases that have them: the job-shop bounds, the TSPTW travel times
   from and to the depot, the sudoku givens, the nonogram specification, the
   SAT clauses and the TSPLIB distances. A case named in such a table must
   exist.
4. A number beyond `int` fails to narrow with `iris::NarrowingError`, with
   its path in the result where the port narrows through a handle, and the
   read stays intact: a job-shop duration and total duration, a TSPTW due
   time and travel time, a SAT number of variables and a TSPLIB weight. The
   nonogram and sudoku specs bound every number below `int`.
5. Allocations, counted by replacing the global `operator new` in the test
   project: preparing the spec and reading each case through a counting
   memory resource allocates from the resource alone and gives it all back,
   and each port allocates on the global heap exactly what the Summary
   below lists. The counts are skipped where the library is a Windows DLL,
   which takes `operator new` from its own runtime. The counts of each port
   are skipped in a debug MSVC build too (`_ITERATOR_DEBUG_LEVEL` above 0),
   where every container allocates a proxy from the global heap even when
   it is empty; the read through a memory resource is still checked there.

Each test also checks that the embedded spec is the format library's spec
byte for byte. `gecode-example-views`, a test of `cpp/` that needs Cargo,
checks that the six views are what `iris gen` prints today.

Gecode's sudoku and job-shop specs read files of several instances. The
sudoku test reads a file made of the `four-by-four` input followed by the
`bad-box-size` input: puzzle 1 reads as `four-by-four`, puzzle 2 fails as
`bad-box-size` with the instance index 1, a read without a selector fails
with `E-CALL-SELECTION`, and the catalog lists two puzzles and rejects the
second.

Lines are counted by inspection: the lines of code, without comments, blank
lines, lines that hold only a brace, member declarations and the reader
spec, that turn the data into what the model uses. For Gecode that is the
file branch of the reading class and the accessors and model lines that
index its result; for a port, its constructor, accessors and functions.
Code the port keeps unchanged, such as the job-shop bounds and the TSPLIB
distance arithmetic, is left out of both. [The reader
measurements](1.0-reader-performance.md) cover the speed of the readers; here the
allocation counts stand for the cost of access.

## Summary

| Example | Lines, Gecode → Iris | Copies of the data before the model, Gecode → Iris | Unchecked casts and indexing, Gecode → Iris | Name lookups, Gecode → Iris | Global heap allocations of the port | Friction |
|---|---|---|---|---|---|---|
| job-shop | 16 → 21 | 4 → 2 | 4 → 0 | 0 → one per step, once | 3 | F1, F6, F11, F14, F16, F18, F19, F20 |
| tsptw | 18 → 15 | 6 → 0 | 5 → 1 | 0 → one per node, once | 0, and 8 for the model arguments | F1, F6, F11, F14, F16, F17, F18 |
| sudoku | 9 → 8 | 1 → 0 | 4 → 0 | 0 → 0 | 0 | F6, F11, F14, F18, F21 |
| nonogram | 16 → 20 | rows + 1 → 0 | 2 → 0 | rows → 0 | 1 | F6, F14, F18, F21 |
| sat | 12 → 19 | clauses → 0 | 1 → 0 | 2 per clause → 0 | 1, and one per sign that a clause has | F1, F6, F12, F16, F18, F21 |
| tsp | 5 → 9, and 15 lines of helpers | 4 → 2 for coordinates, 0 for weights | 1 → 0 | 0 → one per node, once | 2 for weights, 3 for coordinates | F1, F6, F9, F10, F14, F16, F17, F18 |

An access to the library through a handle, `data.get(handle)` or
`iris::narrow<int>(data, handle)`, allocates nothing on the global heap
(F18, resolved), which each test measures and requires. Before T11 each
such access allocated once, and with `a` for the allocations of one access
the counts were 5a + 3, 2a (2a + 8), 4a, 4a + 1, 2a + 1 and 3a + 2
(4a + 3), in the order of the table. The allocations are the port's own
buffers, the model's `int` arguments made twice where
`iris::narrow` copies into a `std::vector<int>` and the stand-in `IntArgs`
copies that vector, as Gecode 6.5.0's constructor does: TSPTW's
`model_args` makes three such buffers (the matrix, the ready times and the
due times) and the times from and to the depot once each, and tsp one for
explicit weights. An `IntArgs` that adopted the vector, or a model that took
spans, would remove the second copy; that is Gecode's side (gecode7-012).
Walking the views and calling the accessors allocates nothing.

Gecode's casts are `static_cast<int>` of `Data::integer`, which returns
`long long`, and indexing into `IntSharedArray` or `IntArgs` at a computed
offset. Gecode's `Data::ints` narrows each element with a check
(`gecode/instance/data.cpp`, l. 333). The ports narrow with `iris::narrow`,
index views with `operator[]`, which throws `AccessError` out of range, and
check the job-shop step themselves; TSPTW reads column 0 of its narrowed
matrix at the computed offset `d[i * n]`. The tsp port reads three entries
that the reader spec guarantees but the handles cannot, through a helper
that throws `std::logic_error` if the guarantee breaks.

The 1.0 ports are longer than the 0.1 ports, whose counts were 11, 12, 6,
15, 12 and 7: the job shop checks its own step index over the copies it
narrows once (F19), the nonogram and SAT ports count before they fill so
that each buffer is allocated once, and the tsp port unwraps each optional
coordinate (F9).

## The examples

### job-shop

The example reads the numbers of jobs and machines and a (machine, duration)
pair per step, and computes a lower and an upper bound. Gecode's `read`
(`examples/job-shop.cpp`, l. 194–207) copies both matrices and interleaves
them into a third array, which the accessors read at an offset without a
check (l. 150 and l. 154):

```cpp
IntArgs mach = d.ints("machine"), dur = d.ints("duration");
...
return data[2 + i*machines()*2 + j*2];
```

The port's `Problem` narrows the machines and the durations once, through
the handles `jobshop::jobs_steps_machine` and `jobs_steps_duration`, into
two `std::vector<int>`, and its accessors read them through `step`, which
throws `std::out_of_range` for a step that does not exist. The views of the
handles would read without a copy, but each element access looks up the
field names again (F19), and narrowing flattens the rows (F20). `clower` and
`cupper` sum in 64 bits and narrow each bound once, since the 1.0 spec no
longer bounds the durations by Gecode's `int` (F16). The or-library case
selects its instance `handmade-or` with the selector of its `case.toml`,
which the test passes to `iris::Selector::key`.

### tsptw

The example reads a travel time matrix and a time window per node. Gecode
(`examples/tsptw.cpp`, l. 166–178) copies `ready` and `due`, interleaves them
into a third array, copies `dist` into an `IntSharedArray`, and the model
copies `dist` again (l. 232–236) to read row 0 as `p.d[i]` and column 0 as
`p.d[i*n]`.

The port's `Problem` holds the data and the `iris::IntMatrix` of `dist`.
`model_args` makes only the model's arguments: the whole matrix with
`iris::narrow<int>(p.d.cells())`, rows 0 and column 0 from that copy, and
the ready and due times through the handles of the record fields
`nodes.ready` and `nodes.due`. A travel time beyond `int` fails with its
index among the cells but no path, since a matrix narrows without a handle
(F17).

### sudoku

This is the multi-instance example: a file may hold several puzzles, and the
caller selects one with `-param instance=K`. Gecode copies the cells into
`IntArgs` (`examples/sudoku-instances.hh`, l. 1930–1936) and the model reads
`si.givens[j*nn+i]` (`examples/sudoku.cpp`, l. 93).

The port's `SudokuInstance` keeps the rows of the cells as the handle's
`iris::Rows` view and reads field (i, j) as `givens[j][i]`. `read_puzzle`
selects puzzle `k`, counted from 1 as Gecode counts, with
`iris::Selector::index(k - 1)`, and `count_puzzles` returns the size of the
file's `iris::Catalog`; the test reads the rejection of the second puzzle
from the catalog entry.

### nonogram

The example turns ragged rows of clues into one array: width and height,
then for each column and row its number of clues and the clues. Gecode
(`examples/nonogram.cpp`, l. 95–111) looks up `col` or `row` by name and
copies the line for each of the `width + height` lines:

```cpp
IntArgs line = column ? d.ints("col", {k}) : d.ints("row", {k-w});
```

The port iterates the `iris::Rows` views of `nonogram::cols` and
`nonogram::rows`, whose rows are columns of the lines' numbers. A line of
the 1.0 format holds `0` when it has no clue, so the port filters the clues
with `is_clue`, and it counts the specification's size first so that its
`IntArgs` is allocated once. It looks each name up once and copies no line.

### sat

The example posts a clause per row of `clause`. Gecode
(`examples/sat.cpp`, l. 112–121) calls `d.size("clause")` in the loop
condition and copies each row with `d.ints("clause", {c})`. The port
iterates the rows of `dimacs_cnf::clauses` with one lookup and no copy of
the data, and splits each clause into the variables of its positive and its
negative literals, each counted first and allocated once. `Clause` holds
variable indices where Gecode builds `BoolVarArgs`.

### tsp

The example reads explicit weights or coordinates and computes distances.
Gecode (`examples/tsp.cpp`, l. 313–316) copies the edge weight type into a
`std::string`, the weights into `IntArgs` and the coordinates into
`ArgArray<double>`.

The port reads the metric as a `string_view`, whose handle is required since
the spec gives the metric a default (F7), narrows the cells of the weights
matrix, and copies the coordinates into `std::vector<double>`, as Gecode
does, through `coordinates`. The weights and coordinates are required by
`required when` on the metric, but their handles say "may be absent" (F9),
and so does each coordinate, so the port unwraps them through `guaranteed`,
which throws `std::logic_error`. Gecode's own check that a distance cannot
overflow the tour cost becomes a host exception without an input location
(F10). The reduced copy leaves out the `CEIL_2D`, `ATT` and `GEO` distances,
whose arithmetic uses no more of the data.

## Friction points

### F1: Data is 64-bit, and Gecode takes int

- **Status:** addressed by task gecode7-014 on 0.1, and in 1.0 by
  `<iris/narrow.hpp>`: `iris::narrow<T>` converts one `std::int64_t`, a
  span, `IntRows`, a handle's `Column` or `Rows`, or the value of a required
  integer handle of depth 0 to 2 with `narrow<T>(data, handle)`, and throws
  `iris::NarrowingError`, an `AccessError`, with the value, the target range,
  its position among the values narrowed and the call site, and with its
  path in the result when it narrows through a handle. Every port narrows
  through it, and the tests check the path.
- **Seen in:** every port, before the change: `to_int` and `to_int_args`
  in the 0.1 stand-ins
  ([gecode.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/gecode.hpp)).
  Indices still have the mismatch: the ports index with `int` as Gecode
  does, and views take `std::size_t`, so the ports and tests convert each
  index.
- **Kind:** longer and less safe. A host that writes `static_cast<int>`, as
  Gecode's examples did, trusts the reader spec's checks without a test.
- **Proposed change:** checked narrowing in the data API; done. A matrix
  still narrows without a path (F17).
- **Language change:** no. Follow-up T1, done. Host limits as a library are
  F16.

### F2: Matrices have no rows

- **Status:** addressed by task gecode7-015 on 0.1 (`FlatArray` rows). In
  1.0, `iris::IntMatrix` has checked rows, `operator[](i)` and `cells()`,
  and a handle of depth 2 gives `iris::Rows` of `iris::Column`, whose
  `operator[]` throws `AccessError` out of range. TSPTW reads row 0 and
  the cells of its matrix, and sudoku reads `givens[j][i]`.
- **Seen in:** before the change, the job-shop bounds read every element
  through `at`, and TSPTW and sudoku read `at(i, j)`.
- **Kind:** slower, or longer.
- **Proposed change:** done. Element access through record fields is F19.
- **Language change:** no. Follow-up T2, done.

### F3: An instance is selected through a magic parameter

- **Status:** resolved in 1.0. Task v1-034 removed the parameter
  `instance`: `Spec::read` takes an `iris::Selector`, which names an
  instance by its index, counted from 0, or by an int or string key, so a
  number and a name can no longer be confused. The sudoku port selects with
  `iris::Selector::index(k - 1)`, `from_gecode.cpp` takes
  `-instance-name NAME` as `iris::Selector::key(NAME)`, and the job-shop
  `or-library` case names its key in `case.toml`.
- **Seen in:** the 0.1 sudoku port's
  `params.set("instance", std::to_string(k))`, which gecode7-016 replaced
  with `select_instance`.
- **Kind:** less safe: one string carried both a 1-based number and a name.
- **Proposed change:** done.
- **Language change:** the 1.0 ideas
  [Separate ordinal and name selection](1.0-ideas.md#separate-ordinal-and-name-selection)
  and
  [Type parameters and make instances an array of records](1.0-ideas.md#type-parameters-and-make-instances-an-array-of-records).

### F4: Command-line parameters are parsed by hand

- **Status:** addressed by task gecode7-017, and holds in 1.0.
  `Params::set_assignment("NAME=VALUE")` splits at the first `=`, as the
  `iris` CLI's `--param` does, and throws `std::invalid_argument` for an
  assignment without `=` or with an empty name. `from_gecode.cpp` calls it
  and reports the error as a usage error; its fourth command line passes
  `-param horizon`.
- **Seen in:** the 0.1 `from_gecode.cpp` before the change, which split on
  `=` itself.
- **Kind:** longer and less safe.
- **Proposed change:** done.
- **Language change:** no. Follow-up T4, done.

### F5: Catalog entries are untyped

- **Status:** replaced in 1.0. Task gecode7-018 gave the 0.1 catalog record
  typed handles; the 1.0 library returns an `iris::Catalog`, whose entries
  have an index, a key and a rejection. The sudoku port counts puzzles with
  `catalog_text(...).size()`, and its test reads the second entry's
  `rejection()`.
- **Seen in:** the 0.1 sudoku port's `catalog_text(...).integer("instances")`.
- **Kind:** less safe.
- **Proposed change:** done.
- **Language change:** no. Follow-up T5, done.

### F6: An embedded spec and its handles can drift apart

- **Seen in:** every port embeds a spec and includes handles generated from
  a file. Only `gecode-example-views`, which needs the Rust CLI, and the
  test's comparison with `formats/` keep them together. `from_gecode.cpp`
  declares its four handles by hand.
- **Kind:** less safe. A handle that no longer matches its spec fails only
  when the port first reads it, with `AccessError`, or at compile time when
  a changed type changes what the port can do with the view. Changing the
  depth of `nodes_ready` in `views/tsptw.hpp` from 1 to 2 still compiles,
  since narrowing either depth gives a vector, and fails at the first read.
- **Proposed change:** either the C++ library computes the value type, depth
  and presence of each output entry and a host checks its handles against
  the parsed spec once at startup; or `iris gen` prints the spec text beside
  the handles, so that one generated file holds both.
- **Language change:** no. Follow-ups T8 and T9, between which the maintainer
  chooses. The 1.0 idea
  [Give every entry and expression a static type](1.0-ideas.md#give-every-entry-and-expression-a-static-type)
  would make the first one part of the language.

### F7: An entry with a default still may be undefined

- **Status:** addressed by task gecode7-020 on 0.1, and covered by the 1.0
  language: the tsplib spec declares `metric: "EDGE_WEIGHT_TYPE :" Metric
  default "EXPLICIT"`, and its handle in
  [views/tsplib.hpp](../cpp/tests/gecode_examples/views/tsplib.hpp) is
  required, so the tsp port reads it as `data.get(tsplib::metric)`.
- **Seen in:** the 0.1 tsp port before the change,
  `guaranteed(data.get(tsplib::edge_weight_type), "edge_weight_type")`.
- **Kind:** longer and less safe.
- **Proposed change:** done.
- **Language change:** no. Follow-up T7, done.

### F8: Records arrive as columns

- **Status:** resolved in the 1.0 language: records are values, and the
  data holds one record per node. A handle of a record field below an array,
  such as `tsptw::nodes_ready`, still gives the field as a column, which is
  what the TSPTW model takes as `IntArgs`.
- **Seen in:** the 0.1 TSPTW and tsplib ports' parallel arrays.
- **Kind:** longer.
- **Proposed change:** none in the library.
- **Language change:** yes, made in 1.0:
  [Make records values in the data](1.0-ideas.md#make-records-values-in-the-data).

### F9: Presence depends on a string

- **Seen in:** [tsp.hpp](../cpp/tests/gecode_examples/tsp.hpp)'s
  `guaranteed` and `coordinates`. The 1.0 spec says
  `required when metric == "EXPLICIT" weights` and
  `required when metric != "EXPLICIT" nodes`, but the handles of `weights`,
  `nodes.x` and `nodes.y` are `Presence::Maybe`, and the `Column` of a
  `Maybe` handle wraps each element in `std::optional` too, so the port
  unwraps the column and every coordinate, and copies them, where a span
  would do.
- **Kind:** longer and less safe: each host writes its own check, and if the
  reader spec and the host disagree it fails with a host exception, not an
  Iris error.
- **Proposed change:** none in the library; a handle whose presence follows
  a condition needs the type system below.
- **Language change:** yes:
  [Add variant types for values with several forms](1.0-ideas.md#add-variant-types-for-values-with-several-forms).

### F10: A computed bound cannot be a check

- **Seen in:** [tsp.hpp](../cpp/tests/gecode_examples/tsp.hpp),
  `throw std::range_error(file + ": distance too large")`. The distance is a
  rounded square root of floats, which no check can compute.
- **Kind:** less safe: the error has no code and no input location, and the
  host must name the file itself.
- **Proposed change:** none in the library.
- **Language change:** yes:
  [Consider arithmetic on float data](1.0-ideas.md#consider-arithmetic-on-float-data).

### F11: Views borrow the data

- **Status:** holds in 1.0, documented in [cpp/README.md](../cpp/README.md):
  the views that `Data::get` returns, `std::string_view`, `iris::Column`,
  `iris::Rows` and `iris::IntMatrix`, do not keep their `Data` alive.
- **Seen in:** the job-shop, TSPTW and sudoku ports keep an `iris::Data`
  beside the name, matrix or rows they borrow.
- **Kind:** less safe. A class that stores a view and drops the last copy of
  its `Data` dangles without a diagnostic. Copying the `Data` is cheap, and
  copies share the memory, so keeping one is enough.
- **Proposed change:** no API change.
- **Language change:** no.

### F12: Failures arrive through several channels

- **Seen in:** the test support reads with `try_read_text`, which returns an
  `iris::Error` in a `std::expected`; `read_puzzle` throws it; an unreadable
  file throws `std::system_error`; misuse throws `AccessError`, and a number
  that does not fit throws `iris::NarrowingError`, an `AccessError`; a read
  that exceeds its budget throws `iris::ResourceStop`; `set_assignment`
  throws `std::invalid_argument`; the ports' own checks throw
  `std::range_error`, `std::domain_error`, `std::out_of_range` or
  `std::logic_error`. Gecode's `InstanceOptions` had `is_file()` and one
  `Instance::Error`.
- **Kind:** longer: a solver's `main` catches several types to report a bad
  instance. `from_gecode.cpp` catches `iris::Error` and `iris::AccessError`.
- **Proposed change:** none: an unreadable file is not a language error,
  misuse is a programming error, and a number beyond `int` is the host's
  limit, not the reader spec's (F16).
- **Language change:** no.

### F13: The Gecode guide describes the 0.1 port

- **Status:** open. Task gecode7-019 updated the guide and
  `from_gecode.cpp` for 0.1 (`flat_ints<2>`). `from_gecode.cpp` now reads
  Iris 1.0 through handles, `iris::Selector::key` and `iris::narrow`, but the
  site's Gecode guide (`site/src/content/docs/guides/gecode.mdx`, "A Gecode
  script, ported") still names `params.select_instance_named`, `flat_ints`
  and four command lines.
- **Kind:** longer: the guide teaches calls the 1.0 library does not have.
- **Proposed change:** describe the 1.0 port in the guide: selection with
  `iris::Selector`, handles and `iris::narrow`, the dzn of the job shop, and
  the fifth command line, whose replacement spec lacks `n_jobs`.
- **Language change:** no. A site task, outside the C++ library.

### F14: Built-in instances bypass the reader

- **Seen in:** job-shop, TSPTW, sudoku, nonogram and tsp keep built-in
  instances as C arrays, numbered from 0 or named, beside files whose
  instances are numbered from 1, and each reading class has a branch for
  each. The ports drop the built-in branches.
- **Kind:** longer, on Gecode's side: two code paths and two numberings for
  one kind of data.
- **Proposed change:** Gecode 7 stores built-in instances as embedded
  instance texts and reads them through the same spec.
- **Language change:** no. Handed to task gecode7-012; not an Iris task.

### F15: Gecode's embedded specs are not the format library's

- **Status:** the 1.0 ports embed the format library's spec byte for byte,
  and the tests check it. Gecode 7's examples would do the same, or include
  it with their handles (F6), so this entry is now F16.
- **Seen in:** the 0.1 nonogram, sat and tsp ports, whose Gecode specs
  differed from the format library's or were rejected by Iris 0.1.
- **Kind:** less safe, on Gecode's side.
- **Proposed change:** Gecode 7's examples take their specs from one place,
  the format library or a generated header.
- **Language change:** no. Handed to task gecode7-012.

### F16: Gecode's bounds left the format specs

- **Seen in:** every port but nonogram and sudoku. Gecode's specs bounded
  numbers by its `int`: the job shop checks that the total duration is at
  most `gecode.int_max` and bounds the number of jobs, the TSPTW distances
  are at most `gecode.int_max / 2 / n` and the times `gecode.int_max / 2`,
  the TSPLIB dimension is at most 46340, so that `n * n` fits, and its
  weights `gecode.int_max / n`, and the SAT variables `gecode.int_max`. The
  1.0 format library's specs bound none of them, since the formats have no
  such limit. A number beyond `int` therefore reads,
  and the host's narrowing rejects it with `iris::NarrowingError`, after the
  read, outside the Iris error model. The job shop sums its durations in 64
  bits so that the bounds cannot overflow before they are narrowed.
- **Kind:** less safe: the error has a path but no input location or code,
  and each port must find every place where Gecode's spec bounded a value.
- **Proposed change:** none in the library. Gecode 7 passes its limits as a
  host library, as the `jobshop-consumer` test does with `Gecode.max_int`,
  and its examples add the bounds to the format library's spec, or the
  format library takes the limits as parameters.
- **Language change:** no. Handed to task gecode7-012.

### F17: A matrix narrows without a path

- **Seen in:** TSPTW's `iris::narrow<int>(p.d.cells())` and tsp's weights.
  A travel time or weight beyond `int` fails with its index among the
  cells, row after row, and no path, where a field narrowed through a
  handle names `["nodes", 1, "due"]`.
- **Kind:** less safe: the host reconstructs the row and column from the
  index and names the entry itself.
- **Proposed change:** `iris::narrow<T>(data, handle)` for a
  `Matrix<std::int64_t>` handle, returning the cells row after row and
  naming the entry, the row and the column in the error.
- **Language change:** no. Follow-up T10.

### F18: Each handle access allocates on the global heap

- **Status:** resolved. `detail::fit` walks the schema twice without
  collecting the leaves, so `Data::get` and `narrow` through a handle
  allocate nothing on the global heap; the `memory` test reads every kind
  of handle with the global heap forbidden, and the ports' tests require
  that an access allocates nothing. The trial record follows.
- **Seen in:** every port. `Data::get` and `iris::narrow<T>(data, handle)`
  check the handle against the result's schema with `detail::fit` in
  `cpp/src/handle.cpp`, which builds a `std::vector` of the leaves it
  reaches on every call: one allocation of the global heap per access, even
  when the spec and the data use a memory resource. The README's
  "Allocation" section says that the data and its projections allocate from
  the resource; views are not projections, but a host that counts
  allocations finds them.
- **Kind:** slower and against the memory contract a host expects. A port
  reads each handle once, so the cost is small; a host that calls
  `data.get` in a loop pays it per call.
- **Proposed change:** check a handle without allocating, with a small
  inline buffer or by walking the schema without collecting the leaves, and
  cover `Data::get` and `narrow` through a handle in the `memory` test.
- **Language change:** no. Follow-up T11, done.

### F19: Element access through record fields looks names up

- **Seen in:** the job-shop port. The `Rows` and `Column` views of
  `jobs.steps.machine` walk the rest of the path, `steps` and then
  `machine`, from each element they return, with a field lookup by name per
  row and per element, and `Column::span()` gives a span only for an array
  that holds the numbers directly. A model that reads the steps many times
  is cheaper with one narrowed copy, so the port makes one and checks its
  own index into it.
- **Kind:** slower, or a copy and a hand-written index check.
- **Proposed change:** resolve the field's position in the record once,
  when the view is made, so that each element access is an index.
- **Language change:** no. Follow-up T12.

### F20: Narrowing a handle of depth 2 drops the rows

- **Seen in:** the job-shop port's `iris::narrow<int>(data,
  jobshop::jobs_steps_machine)`, which returns the values of all rows in one
  vector. The port relies on every job having `n_machines` steps; a ragged
  array, such as the nonogram's lines, would need the row sizes from the
  view.
- **Kind:** longer for ragged data.
- **Proposed change:** a narrowing that returns the cells and the offsets of
  the rows, as the dzn form of the data does with `jobs_steps_offsets`.
- **Language change:** no. Part of T12.

### F21: View types are long to spell

- **Seen in:** the nonogram and SAT ports, which name
  `iris::Rows<std::int64_t, 2, iris::Presence::Required>` and
  `iris::Column<std::int64_t, iris::Presence::Required>` through aliases,
  and the sudoku port's member of that type. `Column` and `Rows` have no
  default for their presence, and the library has no alias for the view of
  a handle.
- **Kind:** longer.
- **Proposed change:** `Presence::Required` as the default of `Column` and
  `Rows`, or an alias such as `iris::ViewOf<Handle>`, which the generated
  views could use.
- **Language change:** no. Part of T12.

## What is better than Gecode 6.5.0

- **Few copies while reading.** Matrices, rows of numbers and strings are
  views of the read data, and the read allocates from the host's memory
  resource alone. Gecode copied every array it handed out, often twice. The
  ports copy where the model needs `int` arguments, a narrowed
  `std::vector<int>` and the `IntArgs` made from it, and where F9 and F19
  make a copy cheaper than the view.
- **Typed handles.** A handle carries the value type, depth and presence, so
  `data.get(sudoku::cells)` has a type the compiler checks, and a handle
  that does not fit the result fails at its first use with `AccessError`.
- **Checked access.** Every port access is checked: `operator[]` throws
  `AccessError`, and narrowing throws `iris::NarrowingError` with the path
  of the value. Gecode's examples cast and indexed without checks.
- **One read, shared.** `iris::Data` copies share the entries, so a class
  keeps the data instead of rebuilding it in an `IntSharedArray`.
- **Ragged rows.** Iterating a ragged array yields columns, with one name
  lookup for the whole array (nonogram, sat).
- **Selection by kind.** An instance is selected by index or by key, and a
  file of several instances without a selector fails with
  `E-CALL-SELECTION`; the catalog lists every instance with its rejection.
- **Errors with places.** A rejected instance reports its error code, input
  location, record path and, for a file of several instances, its index.

The tests were checked against four mutations, none of them kept: swapping
`i` and `j` in job-shop's `machine` fails the accessor checks and stops the
test with the port's `std::out_of_range`; changing one character of the
message of an embedded spec fails the comparison with `formats/`; changing
the depth of `nodes_ready` in `views/tsptw.hpp` from 1 to 2 stops the TSPTW
test at its first read with `AccessError` (it still compiles, F6) and fails
`gecode-example-views`; and renaming a case in a table of values worked out
by hand fails the check that the case exists.

## Trial record (v1-079)

The ports were run against a local release artifact of the C++ library, built
from the candidate tree of task v1-079 and not published:

- **Artifact:** `iris-cpp-0.1.0.tar.gz`, SHA-256
  `8109f94e0d2154d1f9785228dc7d86965342eabf95317bcdd31b3de16e1d246e`,
  built with `scripts/cpp-dist.sh 0.1.0 OUTDIR` from the candidate commit of
  this task, which a later rebase or amendment may rename; the archive is
  not a published release.
- **Consumption:** `scripts/check-cpp-dist.sh OUTDIR/iris-cpp-0.1.0.tar.gz
  WORKDIR` extracted it, built and installed it as a top-level project with
  warnings as errors into `WORKDIR/prefix`, built the consumer and the
  job-shop consumer against it, built `cpp/tests/gecode_examples` against it
  with `-DIRIS_REPOSITORY` naming the checkout, ran the six port tests with
  `ctest` from the repository root, and built the consumer through
  FetchContent of the archive.
- **Results:** with Apple Clang on macOS, the archive built and installed,
  the consumers ran, and all six port tests passed. Every case of the six
  formats read through the ported code, its typed values agreed with
  untyped access, and its allocation counts matched the summary above.
  Each read through a memory resource used no global allocations.
- **Not covered:** wall-clock timing, which [the reader
  measurements](1.0-reader-performance.md) record; GCC and
  MSVC, which the C++ workflow runs; and Gecode itself: the ports use the
  `IntArgs` stand-in, and no Gecode change is part of this task.

## Follow-up tasks

Changes that need no language change. Each names the friction it removes.
T1 to T7 were tasks of the `gecode7` area on Iris 0.1, kept as a record.

1. **T1: Add checked integer narrowing to the C++ data API** (F1). Done in
   task gecode7-014, and in the 1.0 library's `<iris/narrow.hpp>`.
2. **T2: Give FlatArray sub-arrays and row iteration** (F2, F11). Done in
   task gecode7-015; the 1.0 library's matrices and views have rows.
3. **T3: Select instances through typed Params methods** (F3). Done in task
   gecode7-016, and replaced by `iris::Selector` in task v1-034.
4. **T4: Parse NAME=VALUE assignments into Params** (F4). Done in task
   gecode7-017.
5. **T5: Give catalog entries typed handles** (F5). Done in task gecode7-018,
   and replaced by `iris::Catalog` in 1.0.
6. **T6: Update the Gecode guide and from_gecode.cpp to flat arrays** (F13).
   Done in task gecode7-019 for 0.1; the guide's description of the 1.0 port
   is open (F13).
7. **T7: Infer that an entry with a default is always defined** (F7). Done
   in task gecode7-020; the 1.0 `default` makes the handle required.
8. **T8: Check typed handles against a reader spec's entries in C++** (F6).
   Outcome: the C++ library knows the value type, depth and presence of each
   output entry, and a host checks its handles against a parsed spec once,
   so drift between an embedded spec and its handles fails before any input
   is read. Done when: the C++ output entries equal what `iris gen --lang
   cpp` reports for every spec in `conformance/cases/1.0` and `formats`; a
   check API with a test for each kind of mismatch; it is covered by the
   `memory` test; `iris-docs` builds without warnings; the ports call it.
   Complexity: advanced. AFK: no; the maintainer decides between T8 and T9.
9. **T9: Print the reader spec beside the handles in iris gen** (F6, F15).
   Outcome: an option of `iris gen` adds the spec's text as a constant to
   the module of handles it prints, so a host that embeds a format's spec
   includes one generated file and the text and handles cannot drift.
   Done when: the option is tested for every view language in
   `gecode-iris-gen` and the CLI's `gen` test; the generated constant equals
   the spec file byte for byte, escapes included, for every spec in
   `conformance/cases/1.0` and `formats`; the views tests of each language
   compile the constant; the `gecode_examples` ports use it and drop their
   embedded copies. Complexity: standard. AFK: no; the maintainer decides
   between T8 and T9.
10. **T10: Narrow an integer matrix through its handle** (F17). Outcome:
    `iris::narrow<T>(data, handle)` takes a `Matrix<std::int64_t>` handle
    and names the entry, row and column of a value that does not fit. Done
    when: the `narrow` test covers the bounds of each target type and an
    absent matrix; the TSPTW and tsp ports use it and their tests check the
    path; `iris-docs` builds without warnings. Complexity: routine. AFK: yes.
11. **T11: Check a handle without allocating** (F18). Outcome: `Data::get`
    and `narrow` through a handle allocate nothing on the global heap. Done
    when: the `memory` test reads every kind of handle with the global heap
    forbidden; the ports' tests require `a` to be 0; the result of a misfit
    is unchanged. Complexity: standard. AFK: yes. Done: the `memory` test's
    `accesses_handles_without_allocating` and the ports' tests check it.
12. **T12: Make views of record fields cheap to walk and to name** (F19,
    F20, F21). Outcome: a `Column` or `Rows` of a field below records
    resolves the field once; narrowing a handle of depth 2 can keep its row
    offsets; `Presence::Required` is the default presence of a view. Done
    when: the `data-api` and `narrow` tests cover them; the job-shop port
    reads through its views without a copy, with allocation counts that
    show it; the public API change is recorded in `docs/api-surface.md`.
    Complexity: standard. AFK: no; it changes the public API.
