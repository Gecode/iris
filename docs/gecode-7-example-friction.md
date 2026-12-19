# Gecode's examples on the Iris C++ API

Gecode 7 will read its instances with the Iris C++ library. To see what that
costs a solver, the instance reading of Gecode's examples was rewritten
against the library as it is, and every place where the Iris code is
longer, less safe or slower than it should be is recorded here with the
change proposed. Gecode 7 owes nothing to Gecode 6.5.0's `gecode/instance`
API ([ADR 0018](adr/0018-no-compatibility-requirement-for-1-0.md)), so the
proposals aim at the best API for a solver, not at the old one.

The ports read Iris 0.1. The C++ library now reads Iris 1.0, so the links
below point to the ports and examples as they were at commit
`e32d9f308c9593116505843ef1f3cb432250cd56`; v1-079 ports them to 1.0.

## Method

The sources are Gecode's examples at commit
`599f977b7855dba2a1a5f67db1892722372067d3`. Six of them read instance
files through a reader spec, and all six are ported:

| Port | Gecode source | Format and cases |
|---|---|---|
| [job_shop.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/job_shop.hpp) | `examples/job-shop.cpp` | [jobshop](../formats/jobshop/) |
| [tsptw.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/tsptw.hpp) | `examples/tsptw.cpp` | [tsptw](../formats/tsptw/) |
| [sudoku.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/sudoku.hpp) | `examples/sudoku-instances.hh`, `examples/sudoku.cpp` | [sudoku](../formats/sudoku/) |
| [nonogram.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/nonogram.hpp) | `examples/nonogram.cpp` | [nonogram](../formats/nonogram/) |
| [sat.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/sat.hpp) | `examples/sat.cpp` | [dimacs-cnf](../formats/dimacs-cnf/) |
| [tsp.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/tsp.hpp) | `examples/tsp.cpp` | [tsplib](../formats/tsplib/) |

Three examples are not ported. `sudoku-advanced.cpp` reads through the same
`SudokuInstance` as `sudoku.cpp`. `bin-packing.cpp`, `multi-bin-packing.cpp`
and `qcp.cpp` use `InstanceOptions` only to name built-in instances and read
no files. The driver's handling of `-spec` and `-param` is driver code, which
[`from_gecode.cpp`](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/examples/from_gecode.cpp) already shows.

Each port is a reduced copy that keeps the example's reading class or
function, its names and its Gecode notice (the notices are also collected in
[formats/GECODE-LICENSE.md](../formats/GECODE-LICENSE.md)). It takes an
`iris::Data` and reads it through the typed handles that
`iris gen --lang cpp` prints for the format, checked in under
[views/](https://github.com/Gecode/iris/tree/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/views/). Gecode's types are stubbed in
[gecode.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/gecode.hpp): `IntArgs` with `int`
elements and `Int::Limits::max`. `IntSharedArray` and `Region` are not
needed, because a port keeps the `iris::Data` where Gecode kept a copy. The
job-shop class `Spec` is renamed `Problem`, as `Spec` would clash with
`iris::Spec` and with the meaning of spec in this repository.

The test of each port, `gecode-example-NAME` in `ctest`, reads every case of
the format through the port's embedded spec, from the repository root, and
checks three things:

1. The data equals the case's `expected.json` byte for byte as canonical
   JSON, and an error equals its `error.json` but for the message, which
   the conformance suite ignores too.
2. Every accessor of the port agrees with untyped access to the same data,
   such as `data.integer("duration", {i, j})`, at every index.
3. Values worked out by hand, each with its arithmetic in a comment, agree
   for the cases that have them: the job-shop bounds, the TSPTW travel times
   from and to the depot, the nonogram layout, the SAT clauses and the
   EUC_2D distances. A case named in such a table must exist.

Each test also checks that the embedded spec is the format library's spec
byte for byte. `gecode-example-views` checks that the views are what
`iris gen` prints today.

Gecode's sudoku and job-shop specs read files of several instances, but no
case holds more than one, and a new case would change the case counts that
the repository checks. The sudoku test therefore reads a file made of the
`four-by-four` input followed by the `bad-box-size` input: puzzle 1 reads as
`four-by-four`, puzzle 2 fails as `bad-box-size` with the context
`instance [2]`, a read without a selector fails with `E-INSTANCE-SELECTION`,
and the catalog counts two puzzles and names the failure of the second.

Lines are counted by inspection: the lines of code, without comments, blank
lines and the reader spec, that turn the data into what the model uses.
For Gecode that is the file branch of the reading class and the accessors
and model lines that index its result; for a port, its constructor,
accessors and functions. Code the port keeps unchanged, such as the job-shop
bounds, is left out of both. Speed is measured in task gecode7-007, not
here.

## Summary

| Example | Lines, Gecode → Iris | Copies before the model, Gecode → Iris | Unchecked casts and indexing, Gecode → Iris | Name lookups in loops, Gecode → Iris | Friction |
|---|---|---|---|---|---|
| job-shop | 16 → 11 | 4 → 0 | 4 → 0 | 0 → 0 | F1, F2, F3, F6, F11, F14 |
| tsptw | 18 → 12 | 6 → 0 | 5 → 0 | 0 → 0 | F1, F2, F6, F8, F11, F14 |
| sudoku | 9 → 6 | 1 → 0 | 4 → 0 | 0 → 0 | F1, F2, F3, F5, F6, F11, F14 |
| nonogram | 16 → 15 | rows + 1 → 0 | 2 → 0 | rows → 0 | F1, F6, F14, F15 |
| sat | 12 → 12 | clauses → 0 | 1 → 0 | 2 per clause → 0 | F1, F6, F12, F15 |
| tsp | 5 → 7, and a 4-line helper | 4 → 0 | 1 → 0 | 0 → 0 | F1, F6, F7, F8, F9, F10, F14, F15 |

Gecode's casts are `static_cast<int>` of `Data::integer`, which returns
`long long`, and indexing into `IntSharedArray` or `IntArgs` at a computed
offset. Gecode's `Data::ints` narrows each element with a check
(`gecode/instance/data.cpp`, l. 333). The ports narrow with `iris::narrow`
and index with `FlatArray`'s `operator[]` or walk its rows, and an index
out of range throws `AccessError`. The tsp port
reads three entries that the reader spec guarantees but the handles cannot,
through a helper that throws `std::logic_error` if the guarantee breaks.
The copies left in the ports are made for the model's own `int`
arguments, such as the travel times that TSPTW passes to `element`. Each
is made twice: `iris::narrow` copies the elements into a `std::vector<int>`,
and the stand-in `IntArgs` copies that vector, as Gecode 6.5.0's
constructor does. TSPTW's `model_args` makes four such buffers (the
matrix, row 0, the ready times and the due times), and tsp one for explicit
weights. An `IntArgs` that adopted the vector, or a model that took spans,
would remove the second copy; that is Gecode's side (gecode7-012).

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

The port keeps two `FlatArray` views of the data and reads them with
`machine_[i][j]`
([job_shop.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/job_shop.hpp), l. 98–116). It
copies nothing, and every access is checked. `clower` and `cupper` walk the
rows with `std::views::zip` and the elements in 64 bits, without a check
per element, and narrow each bound once (l. 128–151); they used to call
`at` and `iris::narrow<int>` for every element (F1, F2).
The or-library case selects its instance by name through the parameter
`instance` (F3).

### tsptw

The example reads a travel time matrix and a time window per node. Gecode
(`examples/tsptw.cpp`, l. 166–178) copies `ready` and `due`, interleaves them
into a third array, copies `dist` into an `IntSharedArray`, and the model
copies `dist` again (l. 232–236) to read row 0 as `p.d[i]` and column 0 as
`p.d[i*n]`.

The port's `Problem` holds the data, a flat view of `dist` and spans of
`ready` and `due` ([tsptw.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/tsptw.hpp),
l. 82–99). `model_args` (l. 117–126) makes only the model's arguments: the
whole matrix with `iris::narrow<int>(p.d)`, row 0 with
`iris::narrow<int>(p.d[0])`, and column 0 from the first element of each
row in a range-for (F2). The ready and due times are separate
columns because the records of the repeat are not values (F8).

### sudoku

This is the multi-instance example: a file may hold several puzzles, and the
caller selects one with `-param instance=K`. Gecode copies the cells into
`IntArgs` (`examples/sudoku-instances.hh`, l. 1930–1936) and the model reads
`si.givens[j*nn+i]` (`examples/sudoku.cpp`, l. 93).

The port's `SudokuInstance` keeps a flat view of the cells and reads field
(i, j) as `givens[j][i]`
([sudoku.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/sudoku.hpp), l. 80–104).
`read_puzzle` selects a puzzle by its number with
`params.select_instance(k)` (l. 108–113); it used to set the parameter
`instance` to the decimal text of the number, the same string that would
select an instance named `2` (F3). The 1.0 library has no
`select_instance`: a port selects with `iris::Selector::index(k)`, counted
from 0. `count_puzzles` reads the catalog entry
`instances` through the handle `iris::catalog::instances` (l. 115–119); it
used to read it by its name, untyped (F5).

### nonogram

The example turns ragged rows of clues into one array: width and height,
then for each column and row its number of clues and the clues. Gecode
(`examples/nonogram.cpp`, l. 95–111) looks up `col` or `row` by name and
copies the line for each of the `width + height` lines:

```cpp
IntArgs line = column ? d.ints("col", {k}) : d.ints("row", {k-w});
```

The port iterates the `iris::Array` that the handle returns, whose elements
are spans of the rows
([nonogram.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/nonogram.hpp), l. 94–118). It
is no shorter, but it looks each name up once and copies no line. A ragged
array has no flat view, by design.

### sat

The example posts a clause per row of `clause`. Gecode
(`examples/sat.cpp`, l. 112–121) calls `d.size("clause")` in the loop
condition and copies each row with `d.ints("clause", {c})`. The port
iterates the rows as spans, with one lookup and no copy
([sat.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/sat.hpp), l. 93–107). `Clause`
holds variable indices where Gecode builds `BoolVarArgs`.

### tsp

The example reads explicit weights or coordinates and computes distances.
Gecode (`examples/tsp.cpp`, l. 313–316) copies the edge weight type into a
`std::string`, the weights into `IntArgs` and the coordinates into
`ArgArray<double>`.

The port ([tsp.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/tsp.hpp), l. 155–184)
reads the type as a `string_view`, the weights through a flat view and the
coordinates as spans. The type's handle is required, since the spec gives
the type a default (F7). Three of its handles say "may be undefined": the
weights and coordinates, whose presence the spec ties to the type (F9). The
repository's clang-tidy settings reject a bare `.value()` on each of them
(`bugprone-unchecked-optional-access`), so the port unwraps them through
`guaranteed` (l. 130–142), which checks and throws `std::logic_error`. Gecode's own check that a distance cannot overflow the tour cost
becomes a host exception without an input location (F10). The reduced copy
leaves out the `CEIL_2D`, `ATT` and `GEO` distances, whose arithmetic uses
no more of the data.

## Friction points

### F1: Data is 64-bit, and Gecode takes int

- **Status:** addressed by task gecode7-014. `iris::narrow<T>` in
  `<iris/data.hpp>` converts a single `std::int64_t`, a span or a
  `FlatArray` of them, and throws `AccessError` with the value, its indices,
  the target range and the call site for a value that does not fit. The
  ports call it where they called `to_int` and `to_int_args`, which are gone
  from [gecode.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/gecode.hpp); `IntArgs` takes
  the narrowed `std::vector<int>`, as Gecode 6.5.0's does. The rest of this
  entry describes the ports before the change.
- **Seen in:** every port. `to_int` in `gecode.hpp` was called on every
  scalar, such as
  [job_shop.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/job_shop.hpp) l. 100–101, on
  every element read through an accessor (l. 110, l. 114), and on every
  clue and literal ([nonogram.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/nonogram.hpp)
  l. 100, [sat.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/sat.hpp) l. 101–103).
  `to_int_args` copied a span into `IntArgs`
  ([tsptw.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/tsptw.hpp) l. 118–122). Indices
  have the same mismatch: the ports index with `int` as Gecode does, and
  paths and spans take `std::size_t`, so the tests convert each index.
- **Kind:** longer and less safe. A host that writes `static_cast<int>`, as
  Gecode's examples did, trusts the reader spec's checks without a test;
  every host that wants the check writes the helper. Gecode 6.5.0's
  `Data::ints` narrowed each element with a check.
- **Proposed change:** checked narrowing in the data API: a scalar, a span
  and a `FlatArray` of `std::int64_t` to a narrower integer type in one call,
  throwing `AccessError` for a value that does not fit. A span or flat array
  cannot be narrowed in place, so the array forms copy into a container the
  host chooses, with the allocation documented.
- **Language change:** no. Follow-up T1, done. Host-supplied numeric limits
  for Iris 1.0 are task gecode7-011.

### F2: Matrices have no rows

- **Status:** addressed by task gecode7-015. `operator[](i)` of an
  `iris::FlatArray<T, D>` returns element `i` at depth 1 and row `i`, a
  `FlatArray<T, D - 1>` over the same memory, otherwise, in constant time.
  A `FlatArray` is a random-access range of its rows (a contiguous range of
  its elements at depth 1) and a borrowed view. `operator[]` checks its
  index as `at` does and as `ValueRef` and `iris::Array` do, in constant
  time per level, and iterating checks nothing. Both name a negative index as
  negative. The ports use rows and `operator[]`: the job-shop bounds walk
  the rows ([job_shop.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/job_shop.hpp)
  l. 128–151), TSPTW narrows row 0 and reads column 0 by rows
  ([tsptw.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/tsptw.hpp) l. 117–126), and
  sudoku reads `givens[j][i]`
  ([sudoku.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/sudoku.hpp) l. 91). The rest
  of this entry describes the ports before the change.
- **Seen in:** the job-shop bounds read every element through `at`;
  TSPTW read row 0 and column 0 with `at(0, i)` and `at(i, 0)`; sudoku
  read `givens.at(j, i)`.
- **Kind:** slower, or longer. `at` checks every index on every access; the
  alternative, `elements()[i * extents()[1] + j]`, is the unchecked offset
  arithmetic of Gecode's job-shop, `2 + i*machines()*2 + j*2`. A
  `FlatArray` cannot be iterated by rows. A negative index converts to a
  huge `std::size_t`, so `at(-1, 0)` reports index 18446744073709551615.
- **Proposed change:** `operator[](i)` on a `FlatArray`, returning the
  element at depth 1 and the sub-array of depth D − 1 otherwise, in constant
  time; a `FlatArray` as a range of its rows; and a decided out-of-range
  policy for `operator[]`, with a readable message for a negative index in
  `at`.
- **Language change:** no. Follow-up T2, done.

### F3: An instance is selected through a magic parameter

- **Status:** addressed by task gecode7-016. `Params::select_instance(n)`
  selects by number, counted from 1, and `select_instance_named(name)` by
  name; both set the parameter `instance`. `select_instance` throws
  `AccessError` for number 0, and `select_instance_named` for a name that
  the reader would take as a number, such as `2`, `+02` or `-3`, naming the
  call site; an integer too large for 64 bits is a name. The sudoku port
  calls `select_instance(k)`
  ([sudoku.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/sudoku.hpp) l. 111), and
  [from_gecode.cpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/examples/from_gecode.cpp) takes
  `-instance-name NAME` in place of `-param instance=NAME`. The job-shop
  `or-library` case still selects `handmade-or` through the parameter in
  its `params.json`, which every port's test passes on as the conformance
  runner does. The rest of this entry describes the ports before the
  change. The 1.0 library removes these methods with the parameter
  `instance` (task v1-034): `Spec::read` takes an `iris::Selector`, which
  names an instance by its index, counted from 0, or by an int or string
  key, so a number and a name can no longer be confused.
- **Seen in:** [sudoku.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/sudoku.hpp)
  l. 112, `params.set("instance", std::to_string(k))`; the job-shop
  `or-library` case selects `handmade-or` the same way.
- **Kind:** less safe. The selector is the parameter name `instance` spelled
  as a string, and one string carries both a 1-based number and a name, so
  a file whose instances are named `2` and `b` returns `b` for the name `2`.
- **Proposed change:** typed `Params` methods that select by number or by
  name, and reject with `AccessError` a name that Iris 0.1 would read as a
  number.
- **Language change:** the methods need none: follow-up T3. The ambiguity
  itself is the 1.0 ideas
  [Separate ordinal and name selection](1.0-ideas.md#separate-ordinal-and-name-selection)
  and
  [Type parameters and make instances an array of records](1.0-ideas.md#type-parameters-and-make-instances-an-array-of-records).

### F4: Command-line parameters are parsed by hand

- **Status:** addressed by task gecode7-017.
  `Params::set_assignment("NAME=VALUE")` splits at the first `=`, as the
  `iris` CLI's `--param` does, so the value may contain `=` and `,` and may
  be empty, and throws `std::invalid_argument` for an assignment without
  `=` or with an empty name, leaving the parameters unchanged. The error is
  not an `AccessError`, since the text comes from the program's user.
  [from_gecode.cpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/examples/from_gecode.cpp) calls it (l. 53) and
  reports the error as a usage error (l. 56), and its fourth command line
  passes `-param horizon` (l. 95). The rest of this entry describes the
  port before the change.
- **Seen in:** the driver's `-param NAME=VALUE`, which
  [from_gecode.cpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/examples/from_gecode.cpp) splits on `=` itself.
  Without an `=`, `find` returns `npos`, and `substr(npos + 1)` sets the
  parameter `foo` to `foo` without a word.
- **Kind:** longer and less safe. Gecode's `InstanceOptions` parsed the
  assignment for the script.
- **Proposed change:** `Params` takes one `NAME=VALUE` assignment, with a
  defined failure for a missing `=` or an empty name.
- **Language change:** no. Follow-up T4, done.

### F5: Catalog entries are untyped

- **Status:** addressed by task gecode7-018. `<iris/handle.hpp>` declares
  `constexpr` handles to the catalog's entries in the namespace
  `iris::catalog` ([handle.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/include/iris/handle.hpp),
  l. 398–415): `instances` as `Field<std::int64_t>`, and `name` and
  `failed` as `Field<std::string, 1, Presence::Maybe>`, since §9.6 leaves
  them out for some inputs. The sudoku port counts puzzles through
  `iris::catalog::instances`
  ([sudoku.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/sudoku.hpp), l. 118), and its
  test reads the failures through `iris::catalog::failed`
  ([sudoku_test.cpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/sudoku_test.cpp),
  l. 74). The `data-api` test pins the handle types and reads the smoke
  `catalog` and `params-instances/instances-7` cases through them
  ([data_test.cpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/data_test.cpp), l. 997–1053). The rest of
  this entry describes the port before the change.
- **Seen in:** [sudoku.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/sudoku.hpp) l. 118,
  `catalog_text(...).integer("instances")`, and the test's reads of
  `failed`.
- **Kind:** less safe. The catalog's entries are fixed by the Specification
  (§9.6), but a host spells their names and types by hand.
- **Proposed change:** typed handles for `instances`, `name` and `failed` in
  `<iris/handle.hpp>`.
- **Language change:** no. Follow-up T5, done.

### F6: An embedded spec and its handles can drift apart

- **Seen in:** every port embeds a spec and includes handles generated from
  a file. Only `gecode-example-views`, which needs the Rust CLI, and the
  test's comparison with `formats/` keep them together.
- **Kind:** less safe. A handle that no longer matches its spec fails only
  when an input reaches the entry, with `AccessError`, or when a depth
  changes the type, at compile time.
- **Proposed change:** either the C++ library computes the value type, depth
  and presence of each output entry, as Java's `OutputEntries` does, and a
  host checks its handles against the parsed spec once at startup; or
  `iris gen` prints the spec text beside the handles, so that one generated
  file holds both.
- **Language change:** no. Follow-ups T8 and T9, between which the maintainer
  chooses. The 1.0 idea
  [Give every entry and expression a static type](1.0-ideas.md#give-every-entry-and-expression-a-static-type)
  would make the first one part of the language.

### F7: An entry with a default still may be undefined

- **Status:** addressed by task gecode7-020. Presence inference in
  `gecode-iris-sema` (`rust/iris-sema/src/output.rs` at the
  [saved 0.1 revision](1.0-implementation.md#1-confirm-the-basis-for-implementation-m8)) and
  Java's `OutputEntries` treats a name that an `if` defines on every path
  through it as always defined: a branch counts as defining `x` when its
  condition proves `defined(x)` through `!`, `&&`, `||` and parentheses, or
  when its body defines `x` on every path. Any other condition proves
  nothing. [views/tsplib.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/views/tsplib.hpp)
  l. 16 now gives `edge_weight_type` required presence, and
  [tsp.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/tsp.hpp) l. 160 reads it as
  `data.get(tsplib::edge_weight_type)`.
- **Seen in:** [tsp.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/tsp.hpp)
  l. 159–160 before gecode7-020,
  `guaranteed(data.get(tsplib::edge_weight_type), "edge_weight_type")`. The
  spec ends its sections
  with `if !defined(edge_weight_type) { let edge_weight_type = "EXPLICIT" }`,
  so the entry is defined on every path, but
  [views/tsplib.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/views/tsplib.hpp) gave it
  `Presence::Maybe`.
- **Kind:** longer and less safe: a check that cannot fail, which a reader
  must confirm by reading the spec, and which clang-tidy requires because
  `.value()` on an unchecked optional is flagged.
- **Proposed change:** presence inference that treats an entry defined on
  every path, including after `if !defined(x) { let x = ... }`, as required,
  in `gecode-iris-sema`'s model and Java's `OutputEntries`.
- **Language change:** no. Follow-up T7.

### F8: Records arrive as columns

- **Seen in:** TSPTW's `ready` and `due`
  ([tsptw.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/tsptw.hpp) l. 96–98) and
  tsplib's `node`, `x` and `y`.
- **Kind:** longer. The host keeps parallel arrays where the input has one
  record per node.
- **Proposed change:** none in the library.
- **Language change:** yes:
  [Make records values in the data](1.0-ideas.md#make-records-values-in-the-data).

### F9: Presence depends on a string

- **Seen in:** [tsp.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/tsp.hpp) l. 164–165
  and l. 168–169. The checks require `weight` when the type is `EXPLICIT` and
  `x` and `y` otherwise, and no handle type can say so.
- **Kind:** longer and less safe: each host writes its own check, and if the
  reader spec and the host disagree it fails with a host exception, not an
  Iris error.
- **Proposed change:** none in the library.
- **Language change:** yes:
  [Add variant types for values with several forms](1.0-ideas.md#add-variant-types-for-values-with-several-forms).

### F10: A computed bound cannot be a check

- **Seen in:** [tsp.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/tsp.hpp) l. 179–180,
  `throw std::range_error(file + ": distance too large")`. The distance is a
  rounded square root of floats, which no check can compute.
- **Kind:** less safe: the error has no code and no input location, and the
  host must name the file itself.
- **Proposed change:** none in the library.
- **Language change:** yes:
  [Consider arithmetic on float data](1.0-ideas.md#consider-arithmetic-on-float-data).

### F11: Views borrow the data

- **Status:** addressed by documentation in task gecode7-015: the "Flat
  arrays" section of [cpp/README.md](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/README.md) says that a view
  does not keep its `Data` alive, and shows a class that stores a copy of
  the `Data` before its views.
- **Seen in:** every port keeps an `iris::Data` beside its views
  ([job_shop.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/job_shop.hpp) l. 153,
  [tsptw.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/tsptw.hpp) l. 90,
  [sudoku.hpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/tests/gecode_examples/sudoku.hpp) l. 95).
- **Kind:** less safe. A class that stores a `FlatArray` or span and drops
  the last copy of its `Data` dangles without a diagnostic. Copying the
  `Data` is cheap, and copies share the memory, so keeping one is enough.
- **Proposed change:** no API change. Follow-up T2 documents the pattern in
  the "Flat arrays" section of [cpp/README.md](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/README.md); done.
- **Language change:** no.

### F12: Failures arrive through three channels

- **Seen in:** the test support reads with `try_read_text`, which returns an
  `iris::Error` in a `std::expected`; `read_puzzle` throws it; an unreadable
  file throws `std::system_error`; misuse throws `AccessError`; the ports'
  own checks throw `std::range_error` or `std::domain_error`. Gecode's
  `InstanceOptions` had `is_file()` and one `Instance::Error`.
- **Kind:** longer: a solver's `main` catches several types to report a bad
  instance.
- **Proposed change:** none for Iris 0.1: an unreadable file is not a
  language error, and misuse is a programming error. Revisit with the 1.0
  idea
  [Restructure errors around spans paths and fault classes](1.0-ideas.md#restructure-errors-around-spans-paths-and-fault-classes).
- **Language change:** no.

### F13: The Gecode guide still says there is no flat view

- **Seen in:** the site's Gecode guide
  (`site/src/content/docs/guides/gecode.mdx`, the list of differences and
  "A Gecode script, ported") and
  [from_gecode.cpp](https://github.com/Gecode/iris/blob/e32d9f308c9593116505843ef1f3cb432250cd56/cpp/examples/from_gecode.cpp), whose `append_ints`
  flattens by hand. Both predate `flat_ints`.
- **Kind:** longer: they teach Gecode users the copying workaround.
- **Proposed change:** use `flat_ints<2>` in `from_gecode.cpp` and map
  Gecode's flattening `ints` and `numbers` to `flat_ints` and `flat_floats`
  in the guide.
- **Language change:** no. Follow-up T6.
- **Status:** addressed by task gecode7-019. `from_gecode.cpp` reads the
  durations with `flat_ints<2>`, and the guide maps Gecode's flattening
  `ints` and `numbers` to `flat_ints` and `flat_floats` in a section marked
  as not in a C++ release yet.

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

- **Seen in:** the nonogram, sat and tsp ports embed the format library's
  spec, not Gecode's. Gecode's `sat.cpp` spec differs only in the spacing
  before its comments. Gecode's `nonogram.cpp` spec counts rows with
  `size(row)` and `size(col)` in one check, which Iris 0.1 rejects with
  `E-SPEC-CHECK-SCOPE`, and `tsp.cpp` checks `size(x) == n`, which Iris 0.1
  evaluates per coordinate and rejects with `E-FUNCTION-TYPE` on every
  coordinate file (Specification
  [appendix C.5](../spec/0.1/appendix-c-differences.md#c5-direct-names-in-size)).
  The format library names those repeats (`as rows`, `as cols`,
  `as nodes`) and counts them.
- **Kind:** less safe, on Gecode's side: an example's copy of a spec can go
  stale or stop meaning what it did.
- **Proposed change:** Gecode 7's examples take their specs from one place,
  the format library or a generated header (see F6), instead of each keeping
  a copy.
- **Language change:** no. Handed to task gecode7-012.

## What is better than Gecode 6.5.0

- **No copies while reading.** Matrices are flat views and rows are spans
  of the read data. Gecode copied every array it handed out, often twice.
  The ports copy only where the model needs `int` arguments: a narrowed
  `std::vector<int>` and the `IntArgs` made from it.
- **Typed handles.** A handle carries the value type, depth and presence, so
  `data.get(jobshop::duration).flat()` has a type the compiler checks, and a
  wrong depth in a view stops the build (one of the mutation checks below).
- **Checked access.** Every port access is checked: `operator[]` and `at`
  throw `AccessError`, and narrowing throws. Gecode's examples cast and indexed
  without checks.
- **One read, shared.** `iris::Data` copies share the entries, so a class
  keeps the data instead of rebuilding it in an `IntSharedArray`.
- **Ragged rows.** Iterating a ragged array yields spans, with one name
  lookup for the whole array (nonogram, sat).
- **Errors with places.** A rejected instance reports its error code, input
  location, record path and, for a file of several instances, which one
  (`instance [2]`).

The tests were checked against four mutations, none of them kept: swapping
`i` and `j` in job-shop's `machine` fails six accessor checks; changing one
character of an embedded spec fails the comparison with `formats/`; changing
the depth of `ready` in `views/tsptw.hpp` fails `gecode-example-views` and
stops the TSPTW port from compiling, while renaming its entry fails both
the views test and the TSPTW test's accessor checks; and renaming a case in
a table of values worked out by hand fails the check that the case exists.

## Follow-up tasks

Changes that need no language change, for the `gecode7` area. Each names
the friction it removes.

1. **T1: Add checked integer narrowing to the C++ data API** (F1). Done
   in task gecode7-014.
   Outcome: a host converts a scalar, a span or a `FlatArray` of
   `std::int64_t` to a narrower integer type in one call, which throws
   `AccessError` for a value that does not fit, and the example ports drop
   `to_int` and `to_int_args`. Done when: tests in `cpp/tests` specify the
   scalar, span and flat-array forms at the limits of `std::int32_t` and
   beyond; the copy and allocation behaviour is documented and covered by
   the `memory` test; the `gecode_examples` ports use it; `iris-docs` builds
   without warnings. Complexity: standard. AFK: yes.
2. **T2: Give FlatArray sub-arrays and row iteration** (F2, F11). Done in
   task gecode7-015. Outcome: a
   solver walks and indexes a matrix by rows without offset arithmetic or a
   checked `at` per element: `operator[](i)` returns the element at depth 1
   and the sub-array of depth D − 1 otherwise in constant time, a
   `FlatArray` is a range of its rows, and `at` names a negative index as
   negative. Done when: tests cover depths 1 to 3 and empty extents; the
   out-of-range policy of `operator[]` is decided and tested; compile-time
   misuse is covered by `compile_fail` where it applies; the README "Flat
   arrays" section is updated, including keeping the `Data` beside its
   views; the ports use it; `iris-docs` builds without warnings. Complexity:
   standard. AFK: yes.
3. **T3: Select instances through typed Params methods** (F3). Done in
   task gecode7-016. Outcome:
   `Params` sets the selector by 1-based number or by name, and rejects with
   `AccessError` a name that Iris 0.1 would read as a number. Done when:
   tests cover numbers, number 0, names, and integer-like names (`2`, `+02`,
   `-3`, and `99999999999999999999`, which overflows and so is a name); the
   README is updated; the sudoku port and `from_gecode.cpp` use it, with
   re-recorded `.out` files. Complexity: standard. AFK: yes. The 1.0
   library replaces these methods with `iris::Selector` (task v1-034).
4. **T4: Parse NAME=VALUE assignments into Params** (F4). Outcome: a host
   passes one command-line assignment to `Params` in one call, with defined
   failures for a missing `=` and an empty name, and `from_gecode.cpp` stops
   parsing by hand. Done when: tests cover a value with `=` and `,`, an empty
   value, a missing `=` and an empty name; the exception type is chosen and
   documented; `from_gecode.cpp` and its `.out` are updated. Complexity:
   standard. AFK: yes.
5. **T5: Give catalog entries typed handles** (F5). Outcome: `data.get(...)`
   reads `instances`, `name` and `failed` of a catalog through handles in
   the public headers. Done when: the handle types are pinned by
   `static_assert` in `build-types` or `data-api`; tests read the smoke
   `catalog` and `params-instances/instances-7` cases; the README is
   updated; the sudoku port uses them. Complexity: routine. AFK: yes.
6. **T6: Update the Gecode guide and from_gecode.cpp to flat arrays** (F13).
   Outcome: `from_gecode.cpp` uses `flat_ints<2>` in place of `append_ints`,
   and `guides/gecode.mdx` maps Gecode's flattening `ints` and `numbers` to
   `flat_ints` and `flat_floats` and no longer says there is no flattened
   view. Done when: `example-from_gecode` passes with a re-recorded `.out`;
   `npm run check:examples` and the guide's checked example pass in
   `site/`; the guide marks the feature as newer than `cpp-v0.1.0` if the
   site's convention requires it. Complexity: routine. AFK: yes.
7. **T7: Infer that an entry with a default is always defined** (F7).
   Done in task gecode7-020. Outcome: views and Java's `OutputEntries` give required presence to an
   entry defined on every path, including after
   `if !defined(x) { let x = ... }`, so tsplib's `edge_weight_type` handle
   is required. Done when: tests in `gecode-iris-sema` and in Java's
   `OutputEntries`; `view_formats`, `view_soundness`, `generated-views` and
   the Python, TypeScript and Java views tests pass; the regenerated
   `cpp/tests/gecode_examples/views/tsplib.hpp` is checked in and the tsp
   port reads the type without `guaranteed`. Complexity: standard. AFK: yes.
8. **T8: Check typed handles against a reader spec's entries in C++** (F6).
   Outcome: the C++ library knows the value type, depth and presence of each
   output entry, ported from Java's `OutputEntries`, and a host checks its
   handles against a parsed spec once, so drift between an embedded spec and
   its handles fails before any input is read. Done when: the C++ output
   entries equal what `iris gen --lang rust` reports for every spec in
   `conformance/cases/0.1` and `formats`; a check API with a test for each
   kind of mismatch; it is covered by the `memory` test; `iris-docs` builds
   without warnings; the ports call it. Complexity: advanced. AFK: no; the
   maintainer decides between T8 and T9, and whether to add this public API
   on 0.1 or wait for the 1.0 idea "Give every entry and expression a static
   type".
9. **T9: Print the reader spec beside the handles in iris gen** (F6, F15).
   Outcome: an option of `iris gen` adds the spec's text as a constant to
   the module of handles it prints, so a host that embeds a format's spec
   includes one generated file and the text and handles cannot drift.
   Done when: the option is tested for every view language in
   `gecode-iris-gen` and the CLI's `gen` test; the generated constant equals
   the spec file byte for byte, escapes included, for every spec in
   `conformance/cases/0.1` and `formats`; the views tests of each language
   compile the constant; the `gecode_examples` ports use it and drop their
   embedded copies. Complexity: standard. AFK: no; the maintainer decides
   between T8 and T9.
