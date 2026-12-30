# cpp

The C++23 library `iris` prepares Iris 1.0 reader specs and reads data
files with them. It is a native implementation that does not depend on
Gecode, built with CMake, and is designed so that Gecode 7 can adopt it.
`PLAN.md` §8.4 describes the library; milestone M9 brings it to Iris 1.0.
The [implementation plan](../docs/1.0-implementation.md) and the
[reader tasks by example](../docs/1.0-reader-cases.md) give the order of
the work.

`iris::Spec::language_version()` is `"1.0"`. The library reads the opening
job shop, DIMACS CNF, PSPLIB, QAPLIB, TSP with time windows, Nonogram,
DIMACS colouring, TSPLIB, CVRPLIB, WCNF, the Taillard headers, job shop
instances, Sudoku, bin packing and Taillard catalogs of the
[Specification](../spec/1.0/README.md): the settings `format`, `comment`,
`stop`, `separators` and `ignore blank lines`; fields read with `int`,
integer ranges such as `0..<m` with `subtract`, exact `bigint` and bigint
ranges such as `1n..`, `float` and float ranges such as `-1e9..1e9`,
`decimal places p`, `word`, `rest`, `raw`, `chars "alphabet"`, the
vocabulary reader `one of "a" | "b"`, `as indices from n` on both, and the
`layouts` table of matrix layouts, and
discarded reads `_: reader`; blocks, `line` readers, line patterns such as
`line "p cnf {vars:0..} {n:0..}"` and readers named with `type`;
repetitions with a count, a read count `[0..]`, an open `[]`,
`until blank`, `until blank or eof` or a sentinel, and an index `as i`;
`keyed n by id from 1` repetitions in key order; conditional readers
`if condition then reader else reader`; ordered choices
`choice { "pattern" => tag { ... } otherwise => tag { ... } }` of token or
`line` patterns, which commit to the first branch whose pattern spells the
item; matrices `matrix[r, c]` of integers, bigints, decimals or floats
with free, `strict` or `wrapped` rows and a full or packed `layout`;
`expect`, `skip blank lines`, `line of` and bare `line` statements;
`sections` until `eof` or a line pattern, with `skip other`, label
aliases, `after` labels, `optional`, `many` and `required when` arms and
`keyed` arms with a `default`, also of floats and decimals; computed
fields and `let` bindings of any value, records and arrays included, and
`check` statements, with an explicit location `at path` of any value, and
computed booleans;
integer, bigint, float and string literals, `true`, `false`, names, field
paths with subscripts and members of variants, checked integer, exact
bigint and finite binary64 arithmetic, comparisons, `!`, `&&` and `||`,
tag tests `v is tag`, binders over the rows of a matrix, a matrix indexed
by row and cell, `size`, `sum`, `min`, `max`, `distinct`, `floor`,
`ceil`, `round`, `present`, `flatten`, `all` and `any` with a binder and a
`where` filter, and `sum` over a binder; checks and tests that hold, which
narrow `required when` arms and the arms of variants; the int, bigint,
float, string and boolean constants of host libraries, such as
`Gecode.max_int`, and the integer and float limits of the intrinsic `iris`
namespace; `param` declarations, which the caller sets; a last
`instances [count] [key path] { ... }` statement, whose body the reader
reads once per instance after the prefix; and the export of data as dzn.
This is the whole of Iris 1.0: every draft conformance case passes. The
released 0.1.0 and the saved revision
`e32d9f308c9593116505843ef1f3cb432250cd56` read Iris 0.1, with the
caller budgets that the 1.0 library does not have yet;
[conformance/gaps](../conformance/gaps/README.md) lists the tasks that port
them.

The library is released under the [MIT License](../LICENSE), like the rest
of this repository.

```cpp
#include <iris/iris.hpp>

// The host binds the constants of its libraries when it prepares a spec.
const std::array libraries{
    iris::Library("Gecode").constant("max_int", 1'000'000)};
auto spec = iris::Spec::parse(text, "jobshop.iris", libraries); // throws iris::Error
auto checked = iris::Spec::try_parse(text, "jobshop.iris", libraries); // std::expected
auto loaded = iris::Spec::load("jobshop.iris", libraries);       // or try_load

iris::Data data = spec.read("jobs.txt");            // or read_text, try_read
for (const iris::Value job : data["jobs"])
  for (const iris::Value step : job["steps"])
    use(step["machine"].integer(), step["duration"].integer());

// A projection selects one field through every array on its path, and
// through the arrays after its last field, as rows of integers that share
// the result's storage.
iris::IntRows durations = data.project("jobs.steps.duration").int_rows();
std::span<const std::int64_t> first = durations[0];

// A matrix keeps its shape, even without rows, and its cells in row order.
iris::Data qap = qaplib.read("qap.dat"); // a: matrix[n, n] int wrapped
iris::IntMatrix flows = qap["a"].int_matrix();
std::span<const std::int64_t> row = flows[0]; // flows.columns() cells
```

Preparing parses the reader spec, checks the libraries, resolves every
name, checks types and contexts and derives the schema before any input is
opened; an error there is never an input error. A prepared `Spec` never
changes: copies share it, threads can read with it at the same time, and
each read returns `Data` of its own, which outlives the spec and later
reads. `Spec::source()` returns the text of the
reader spec. `Data::schema()` and `Spec::schema()` describe the result as
records, arrays, matrices, variants, integers, bigints, floats, strings
and booleans in declaration
order, and `Schema::places()` gives the places of a decimal, an integer
scaled by a power of ten; `Value::number()` is a float,
`Value::bigint()` the canonical decimal text of a bigint,
`Value::boolean()` a computed boolean,
`Value::text()` the UTF-8 text of a string, `Value::int_matrix()` an
`iris::IntMatrix`, `Value::float_matrix()` an `iris::FloatMatrix` and
`Value::bigint_matrix()` an `iris::BigIntMatrix` of
the rows, columns and cells of a matrix, `Projection::floats()` the floats
of a projection, and `Value`, `IntMatrix`, `FloatMatrix`, `BigIntMatrix`
and `Projection` are views into `Data` that stay valid while a
copy of it lives. Misuse of a view, such as a field of an integer or an index out of
range, throws `iris::AccessError`.

A value of an optional schema, such as an `optional` arm of `sections` or
an element of a `keyed` array without a default, may be absent.
`Schema::optional()` says that the values may be absent, which the
canonical schema shows as `{"optional": S}`, and a check that establishes
their presence clears it. `Value::present()` says whether one value is
present; `kind()` and `schema()` describe an absent value, and every other
access to it throws `AccessError`. A projection through an optional schema
has `Projection::optional()`, and its `ints()` and `int_rows()` throw
`AccessError`, since its values are not all there; its `operator[]` and
`row()` still give each value, absent ones included.

A variant, which a choice reads, has the tag of its arm, `Value::tag()`,
and the record of that arm, `Value::arm()`; `operator[]`, `field()`,
`fields()` and `size()` reach the fields of that record, and a field that
only another arm has throws `AccessError`. `Schema::arms()`, `tag(i)` and
`arm(i)` or `arm(tag)` describe the arms in branch order. A check that
establishes the tag of every value, such as `check all(c in clauses: c.cost
is soft)`, leaves that arm alone in the schema, and a projection passes
through a variant only when it shows one arm.

```cpp
// formula: choice { "p" => legacy { ... } ... }
iris::Data wcnf = weighted.read("formula.wcnf");
iris::Value formula = wcnf["formula"];
if (formula.tag() == "legacy")
  use(formula["top"].bigint()); // "18446744073709551615"
```

```cpp
iris::Data colouring = sparse.read("graph.col"); // weights: "n" keyed 1..4 of 1..
iris::Value weights = colouring["weights"];
if (weights[2].present())
  use(weights[2].integer());
```

`<iris/narrow.hpp>` converts the integers of a result to a narrower host
type, such as the `int` of a Gecode model. `iris::narrow<int>(value)`
converts one integer, and the same with a span of integers or the
`IntRows` of a projection copies them, row after row, into a
`std::vector`, from an allocator the caller may give. A value that does not
fit throws `iris::NarrowingError`, an `AccessError` that names the value,
its position among the values narrowed, the range of the target type and
the caller's line. The read stays successful and its `Data` unchanged.
Narrowing through a required integer handle reads the handle's values, of
depth 0, 1 or 2, and its error also names their path in the result,
`NarrowingError::path()`, such as `jobs[1].steps[0].duration`.

```cpp
const int jobs = iris::narrow<int>(data["n"].integer());
std::vector<int> durations =
    iris::narrow<int>(data.project("jobs.steps.duration").int_rows());
std::vector<int> same = iris::narrow<int>(data, view::jobs_steps_duration);
```

Every language error is an `iris::Error` with the members of the canonical
error document of [errors.md](../spec/1.0/errors.md): a code of the 1.0
registry, its class, the reader-spec span, the input span, the path of the
value and the further values that explain a check. `what()` renders a
diagnostic with an excerpt for people, and `canonical_json()` returns the
canonical document itself. A read that exceeds the
implementation's maximum of work, or a reader spec that nests too deeply,
throws `iris::ResourceStop`, which is not a language error and says nothing
about the input. The maximum covers parameter defaults, the instances that
a selection discards, and rendering dzn, which continues from the work its
read left. A caller sets a lower maximum of its own with the last argument
of every read, `iris::ReadOptions{.max_work = units}`; a unit is a step of
this implementation, not comparable with others.

### Limits

No reader and no expression stands inside more than 256 levels, with named
readers in place of their names; [the
rule](../conformance/README.md#nesting), which the Rust reader shares, says
what a level is. A deeper reader spec stops `Spec::parse` with
`iris::ResourceStop`. Preparing and reading work on the caller's stack, on
which the deepest reader specs need less than 512 KiB with Clang and GCC,
optimized or not, the stack of a secondary thread on macOS, and less than
the 1 MiB of a thread on Windows in an optimized build. Sanitizers need more.
Named readers that double one another stop at 2^18 fields, and the maximum of
work applies to every read.

`Data::canonical_json()`, `Instances::canonical_json()` and
`Catalog::canonical_json()` return the documents of `read`, `read_all` and
`catalog` in [data.md](../spec/1.0/data.md#operation-documents), as the
conformance driver prints them, without a trailing newline: absent fields
left out, bigints as strings. They allocate from the spec's memory resource
and are not metered.

## Typed handles and the spec builder

A handle, `iris::Field<V, D, P>` in `<iris/handle.hpp>`, names an entry of
the result by its path, with its value type `V`, the number `D` of arrays
the path crosses, and its presence `P`, `Presence::Required` or
`Presence::Maybe`. `data.get(handle)` returns what the type says: a
`std::int64_t`, `double`, `bool`, `std::string_view`, `Value` or matrix at
depth 0, an `iris::Column` at depth 1, `iris::Rows` deeper down,
`iris::Values` when the depth is `iris::dynamic_depth`, and a
`std::optional` at each position that may be absent. `get` throws
`AccessError` when the data has another shape, and `try_get` returns a
`std::expected`. `iris::narrow<int>` takes a required int `Column` or
`Rows` of depth 2, and `params.set(handle, value)` sets a parameter
through its handle with a value of its type. When the arms of a choice give
one field different value types or depths, `y.dynamic()` leaves the value
type of a handle to the data and `y.any_depth()` its depth; a handle that a
builder returns from an arm has the types of its own arm.

```cpp
constexpr iris::Field<std::int64_t, 2> duration{"jobs.steps.duration"};
std::int64_t first = data.get(duration)[0][0];
std::vector<int> durations = iris::narrow<int>(data.get(duration));
```

`iris gen --lang cpp SPEC` prints a header of such handles for a 1.0 spec,
one `inline constexpr` handle per entry of the success schema, named by its
path joined with `_`, in a namespace named after the spec's file.
`<iris/build.hpp>` is the spec builder: `iris::build::SpecBuilder` writes a
1.0 reader spec from C++ statements in nested lambdas, which return the
same handles. Expressions are typed and use the operators,
`pattern("{} {}", a, b)` checks its placeholders at compile time, and
`build()` prints the spec and parses it. A mistake throws
`iris::build::BuildError` with the `std::source_location` of the statement
that made it, and an error while reading with a built spec carries it as
`iris::Error::call_site()`. Give each field statement its own C++ statement:
the spec holds them in the order in which they run, and MSVC runs the
elements of a braced `std::tuple{...}` in another order than the one written.
`iris gen builder --lang cpp SPEC` prints a
builder program for a spec. `<iris/iris.hpp>` includes the handles but not
the builder. [`docs/builders.md`](../docs/builders.md#c) describes the
design.

## Libraries, parameters and dzn

An `iris::Library` is a namespace of constants that the host binds when it
prepares a reader spec: ints, bigints, floats, strings and booleans, built
with `constant` and `bigint_constant` or parsed from the portable
declaration that `Library::declaration()` writes. A reader spec names them
as `Gecode.max_int`; a local name shadows a namespace.

```cpp
const std::array libraries{
    iris::Library::parse("library Shop\nlet max_jobs = 3\n", "shop.lib")};
const iris::Spec spec = iris::Spec::parse(
    "param jobs: 1..Shop.max_jobs = 1\ndurations: [jobs] line [] 0..\n",
    "jobs.iris", libraries);
const iris::Data data =
    spec.read_text("4 3\n\n2\n", "jobs.txt", iris::Params{{"jobs", "3"}});
std::pmr::string dzn = data.dzn(); // durations_offsets = [0, 2, 2, 3]; ...
```

A `param` declaration binds a value before the input is read: the
caller's, converted by its one-token reader, or else its default, which is
evaluated only when it is needed. An undeclared name, a value that its
reader rejects or a missing value without a default fails with
`E-CALL-PARAMETER` before the input is read. `Data::dzn()` writes the data
as MiniZinc data, with nested arrays split into columns with shared
offsets, and throws an `E-EXPORT-SCHEMA`, `E-EXPORT-NAME` or
`E-EXPORT-VALUE` error before it writes anything when the data has no dzn form; `try_dzn()` returns it. The
text is allocated from the memory resource of the spec that read the data.

## Instances

A reader spec with an `instances` statement reads a file of several
instances: the prefix before the statement once, and its body once for
each instance, which has the fields of the prefix and its own. A reader
spec without one reads a file as a single instance, at index 0 without a
key. `read` returns the record of the only instance, or of the one an
`iris::Selector` names by its index, counted from 0, or by its key, the
int or string value of the path after `key`; `Spec::key_kind()` gives the
kind of the key, if there is one. `read_all` returns the records of every
instance as `iris::Instances`, and `catalog` returns an `iris::Catalog`
with the index, key and first failed check of each, the rejection, while
it reads the rest of the file. Selecting keeps one instance in memory at a
time.

```cpp
// instances key name { ... }
iris::Data ft06 = jobshop.read("shops.txt", iris::Selector::key("ft06"));
iris::Data first = jobshop.read("shops.txt", iris::Selector::index(0));
iris::Instances all = jobshop.read_all("shops.txt");
for (const iris::Data shop : all)
  use(shop["name"].text(), shop["jobs"].size());
for (const iris::CatalogEntry &entry : jobshop.catalog("shops.txt"))
  if (entry.rejection())
    report(entry.index(), entry.rejection()->what());
```

A key selector of another kind than the key, or for a reader spec without
one, fails with `E-CALL-SELECTOR` before any input is read. A file with
several instances and no selector, an index past the last instance, a key
that no instance has and a key that several have fail with
`E-CALL-SELECTION`. A failed check in an instance fails `read` and
`read_all`, after the rest of the file has been read, as `catalog` reports
it. Every error from inside an instance has its index in
`Error::instance()`.

## Allocation

Every allocation the library makes for a spec and the data it reads comes
from a `std::pmr::memory_resource`. `Spec::parse` and `Spec::load` take one
as their last argument, the default resource unless given; reading with the
spec, and the data and projections it returns, allocate from it.
`iris::Params` takes its own.

```cpp
std::pmr::synchronized_pool_resource memory;
auto spec = iris::Spec::parse(text, "jobshop.iris", libraries, memory);
iris::Data data = spec.read_text(input, "jobs.txt");
```

The resource must outlive the spec and the data, and be thread-safe if
threads read with one spec at the same time. Each operation holds its
resource for the thread that runs it, so concurrent reads with different
specs do not mix their resources. The exceptions are deliberate:
`iris::Error`, `iris::AccessError`, `iris::ResourceStop` and
`std::system_error`, and their strings, use the global heap, as they leave
the library; an `iris::Library` is the caller's and uses its own; and
reading a file opens it with the C library, whose `FILE` may come from
`malloc`. With `std::pmr::new_delete_resource()`, the library allocates
through `std::allocator`, which allocates as that resource does.

## Public API and stability

Until publication the API can change freely; from publication,
[ADR 0025](../docs/adr/0025-public-contracts.md) sets what holds. The C++
promise has two parts, stated apart: the source contract and the ABI.

The source contract, from publication: code that compiles against 1.0.0
compiles against every 1.x and behaves as documented.

- Stable at publication: every name of `<iris/iris.hpp>` and the headers it
  includes outside `iris::detail` and private members, with its documented
  behavior: `Spec`, `ReadOptions`, `Library`, `Params`, `Data`, `Value`,
  `Schema`, `Fields`, `FieldValue`, `Projection`, `IntRows`, the matrices,
  `Instances`, `Catalog`, `CatalogEntry`, `InstanceKey`, `Selector`, the
  handles `Field`, `Column`, `Rows`, `Values`, `Presence` and
  `dynamic_depth`, `narrow` with `NarrowTarget` and `AllocatorOf`, `Error`,
  `ErrorDetails`, `Span`, `Witness`, `Path`, `ErrorCode`, `ErrorClass`,
  `ResourceStop`, `AccessError`, `NarrowingError` and the canonical JSON of
  `canonical_json()`. For an unchanged reader spec and library
  declarations, the namespace, names, value types, depths and presence of
  the handles that `iris gen --lang cpp` prints are stable too.
- Proposed, for review before publication: the spellings
  `canonical_json()`, `ReadOptions` and its member `max_work`,
  `NarrowingError::path()` and `narrow` through a handle. Their behavior
  follows [the data interface](../spec/1.0/data.md#the-interface); their
  names may still change.
- Open to additions: `ErrorCode` and `ErrorClass` gain enumerators in minor
  releases, as the registry of [spec/1.0/errors.md](../spec/1.0/errors.md)
  grows, and `Kind` gains them as the data model grows. A `switch` over
  them needs a `default` branch, and code that stores or compares codes
  uses the enumerators or `code_name()`, never their integer values, which
  are outside the contract. Removing or renaming a code is a major release.
  The `error-codes` test checks that the enum has exactly the registry's
  codes, in its order and with their classes. `ReadOptions` and `ErrorDetails` gain members at their end,
  so set them by name with designated initializers, and functions gain
  trailing parameters with defaults.
- Not covered: taking the address of a library function, which a new
  defaulted parameter changes; declaring library names yourself instead of
  including the headers; specializing the library's templates; the
  concrete types of iterators, which only their `iterator` aliases name;
  the wording of messages and of `what()`; and the layout of a generated
  view.
- Not covered yet: the spec builder `<iris/build.hpp>` and `iris::build`
  have no stability tier. The maintainer decides it after trying the
  builders, with the C++ trial recorded in
  [the API inventory](../docs/api-surface.md#64-c); the data and view
  guarantees above hold however a reader spec was written.
- Internal: `iris::detail`, which the headers must show; the macros of
  `export.hpp`, apart from `IRIS_SHARED` for a shared library used without
  CMake or pkg-config; the conformance driver; and the files of `src/`.

The ABI, apart: within 0.x the shared library's soname is
`libiris.so.MAJOR.MINOR`, and the CMake package accepts only the same minor
version, so a program links the minor version it was built against, with
the same compiler and standard library. The soname rule stays in 1.x, which
promises no ABI between minor versions; from 1.0 the CMake package accepts any
later minor version of the same major version.

- Copies and lifetimes: copies of a `Spec`, `Data`, `Instances` and
  `Catalog` share their immutable state. `Value`, `Schema`, `Projection`,
  the matrices, the `std::string_view`s of strings and bigints, and
  `Column`, `Rows` and `Values` borrow the `Data` they came from, and the
  handle's path too: a `Field` made from a temporary string dangles. A
  result stays valid after its spec and later reads are gone. `narrow`,
  `dzn()` and `canonical_json()` copy. The memory resource must outlive the
  spec and its results, and errors own what they hold.
- Threads: a `Spec`, its results and their views may be used from many
  threads at once through `const` members. Distinct `Params` and `Library`
  objects may be used on different threads.

`tests/release-client` holds a hand-written client of these contracts,
separate from the generator's tests: it builds against the installed
package with views generated fresh from fixed reader specs, and runs (see
[its README](tests/release-client/README.md)). Update it with each
intentional change to the contract until publication.

## Install and use

Each release publishes a source archive on the
[GitHub releases page](https://github.com/Gecode/iris/releases), tagged
`cpp-vVERSION`: `iris-cpp-VERSION.tar.gz`, with its SHA-256 checksum in
`iris-cpp-VERSION.tar.gz.sha256`. The archive has one top-level directory,
`iris-cpp-VERSION/`, which holds the library's headers and sources, its
`CMakeLists.txt`, the template of the package configuration, the `Doxyfile`,
this README, the changelog and the license. It leaves out the tests, the
conformance driver, the fuzz targets and the presets, so it needs no Rust
and builds no tests.

A project can build the library with its own build through FetchContent of
the archive, checked against the hash in the `.sha256` file of the release.
For 0.1.0, which reads Iris 0.1:

```cmake
include(FetchContent)
FetchContent_Declare(iris
  URL https://github.com/Gecode/iris/releases/download/cpp-v0.1.0/iris-cpp-0.1.0.tar.gz
  URL_HASH SHA256=2b254835daa29a896ebb80db49a264941f4529bff0085cc076a6696fcd328f6d)
FetchContent_MakeAvailable(iris)
target_link_libraries(app PRIVATE iris::iris)
```

Or it can build and install the library once, and find the installed CMake
package. From the extracted archive, or from `cpp/` in a checkout of this
repository:

```sh
cmake -S . -B build/release -G Ninja -DCMAKE_BUILD_TYPE=Release -DIRIS_BUILD_TESTS=OFF
cmake --build build/release
cmake --install build/release --prefix /opt/iris
```

The prefix then holds the headers in `include/iris`, the library in `lib`,
`lib/cmake/iris` with `iris-config.cmake`, `iris-config-version.cmake`
and the exported target, the pkg-config file `lib/pkgconfig/iris.pc`, and
the license in `share/doc/iris` (see [Packaging](#packaging)). A project
finds it with `-DCMAKE_PREFIX_PATH=/opt/iris`:

```cmake
find_package(iris 0.1 REQUIRED CONFIG)
target_link_libraries(app PRIVATE iris::iris)
```

Within 0.x the version file accepts a request for the same minor version
only. From 1.0 it accepts a request for any earlier minor version of the
same major version. A project can also build the library from a copy of
this repository, through FetchContent or `add_subdirectory`:

```cmake
include(FetchContent)
FetchContent_Declare(iris SOURCE_DIR "${PROJECT_SOURCE_DIR}/third_party/iris/cpp")
FetchContent_MakeAvailable(iris)
target_link_libraries(app PRIVATE iris::iris)
```

A Git source of this repository works the same with `SOURCE_SUBDIR cpp`.

A vendored copy builds no tests and has no install rules unless
`-DIRIS_INSTALL=ON`, which a project that installs targets linking
`iris::iris` needs.

`scripts/cpp-dist.sh VERSION OUTDIR` at the repository root builds the
archive and its checksum from the tree of a commit, `HEAD` unless a third
argument names another, and fails unless `CMakeLists.txt` there declares
`VERSION`. The same commit gives the same bytes. `scripts/check-cpp-dist.sh
ARCHIVE` builds and installs the archive as a project of its own, checks that
the install holds the license and `iris.pc`, then builds and runs
`tests/consumer` against the installed copy, through pkg-config when it is
found, and through FetchContent of the archive by URL and hash,
`tests/jobshop-consumer` against the installed static library, and the
ports of Gecode's examples in `tests/gecode_examples` against the installed
copy. [RELEASING.md](../RELEASING.md#c) describes a
release.

### Static and shared libraries

The library builds as a static library by default, and as a shared library
with `-DBUILD_SHARED_LIBS=ON`. A project that builds it through FetchContent
or `add_subdirectory` sets `BUILD_SHARED_LIBS` in its own build, and
`find_package(iris)` finds the kind that was installed.

Both kinds export only the interface, which `IRIS_API` and `IRIS_EXCEPTION`
mark in `<iris/export.hpp>`, and hide the rest. The library compiles with
hidden visibility in both kinds, so a shared library that embeds the static
one exports Iris's interface but not its internals. `iris::iris` gives the
users of a shared library the definition `IRIS_SHARED`. A build without
CMake defines `IRIS_SHARED` where it uses the shared library and
`IRIS_BUILDING` where it compiles it; on Windows they make `IRIS_API`
import and export. The static library needs neither.

Windows looks for `iris.dll` beside the executable or on `PATH`. A CMake
project can copy it beside its executable after each build:

```cmake
add_custom_command(TARGET app POST_BUILD
  COMMAND "${CMAKE_COMMAND}" -E copy_if_different
    $<TARGET_RUNTIME_DLLS:app> $<TARGET_FILE_DIR:app>
  COMMAND_EXPAND_LISTS)
```

A shared library is always position independent. A static library is
position independent with `-DCMAKE_POSITION_INDEPENDENT_CODE=ON`, which a
project needs on most platforms to link it into a shared library of its own.
Through FetchContent, set `CMAKE_POSITION_INDEPENDENT_CODE` before
`FetchContent_MakeAvailable(iris)`, or the target's
`POSITION_INDEPENDENT_CODE` property after it.

The interface passes standard-library types, such as `std::string`,
`std::string_view`, `std::filesystem::path`, `std::expected`,
`std::optional`, `std::shared_ptr`, `std::pmr::string` and
`std::pmr::memory_resource`, and throws exceptions that hold them. A program
that uses the shared library must therefore be built with the same compiler
and standard library as the library, and with the same settings that change
their layouts, such as `_GLIBCXX_USE_CXX11_ABI` and the debug modes of the
standard library. On Windows it must also use the same dynamic C runtime
(`/MD`, CMake's default) and the same configuration, as Debug and Release
differ in their runtime and `_ITERATOR_DEBUG_LEVEL`: the program frees the
errors that the library allocates, which is safe only with one runtime.

## Packaging

A packager builds, tests and installs the library with a C++23 compiler,
CMake 3.28 or newer and Ninja, without Rust; pkg-config is optional. The
tests need a checkout of this repository, or GitHub's source archive of a
tag, as the release archive holds no tests. From the repository root:

```sh
cmake -S cpp -B build -G Ninja -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_INSTALL_PREFIX=/usr -DIRIS_CONFORMANCE_TESTS=OFF
cmake --build build
ctest --test-dir build --output-on-failure
DESTDIR="$PWD/stage" cmake --install build
```

Add `-DBUILD_SHARED_LIBS=ON` for a shared library (see
[Static and shared libraries](#static-and-shared-libraries)).
`-DIRIS_CONFORMANCE_TESTS=OFF` leaves out the tests that run the
conformance runner in `rust/` or need Cargo: the two conformance tests,
`format-builders`, `format-builder-sources`, `example-view`,
`builder-round-trip`, `generated-views`, `release-client-views`,
`release-client`, `gecode-example-views` and `formatted-specs`. Without it, configuring fails
when it finds no `cargo` and no runner is named (see below). Every other
test of [Build and test](#build-and-test) needs only the compiler and CMake.

The install holds:

- the headers in `include/iris`;
- the library in `CMAKE_INSTALL_LIBDIR`: `libiris.a`, or `libiris.so` with
  the soname `libiris.so.0.1`, as every 0.x minor version may break the
  interface;
- the CMake package in `CMAKE_INSTALL_LIBDIR/cmake/iris`, for
  `find_package(iris 0.1 CONFIG)`;
- the pkg-config file `CMAKE_INSTALL_LIBDIR/pkgconfig/iris.pc`;
- the license `LICENSE` in `CMAKE_INSTALL_DOCDIR`, `share/doc/iris` by
  default. That is the documentation directory of GNUInstallDirs, so a
  distribution that keeps licenses elsewhere moves it with, for example,
  `-DCMAKE_INSTALL_DOCDIR=share/licenses/iris`; GNUInstallDirs has no
  variable for `share/licenses`.

`pkg-config --cflags --libs iris` gives the include directory and
`-liris`, and for a shared library `-DIRIS_SHARED`, which `iris::iris` gives
CMake users. It gives no `-std` flag, which would override a newer standard
that the user chose: compile with `-std=c++23` or newer. The library needs
nothing at link time beyond the C++ standard library, so `iris.pc` has no
`Libs.private`, and `--static` gives the same flags. With the usual relative
`CMAKE_INSTALL_LIBDIR` and `CMAKE_INSTALL_INCLUDEDIR`, `iris.pc` finds the
prefix from its own place through `${pcfiledir}`, so the installed tree
works from a staging directory or after a move; absolute directories go in
as they are.

```sh
c++ -std=c++23 app.cpp $(pkg-config --cflags --libs iris)
```

To run the conformance tests without Rust, name a built runner with
`-DIRIS_CONFORMANCE_RUNNER=PATH` in place of `-DIRIS_CONFORMANCE_TESTS=OFF`.
The runner must be an `iris-conformance` whose `run` subcommand has
`--gaps`, which `cargo install --locked --path rust/iris-conformance` builds
from this checkout on any machine with Rust. The `iris` CLI's
`iris conformance` subcommand runs cases without the development
accounting, so configuring rejects it with a message that the 1.0
accounting needs iris-conformance or cargo.

```sh
cmake -S cpp -B build -G Ninja -DCMAKE_BUILD_TYPE=Release \
  -DIRIS_CONFORMANCE_RUNNER=/path/to/iris-conformance
```

## Requirements

- A C++23 compiler and standard library. Apple Clang 21, GCC 14 and
  Clang 20 with GCC 14's libstdc++ are tested; CI also builds with MSVC.
- CMake 3.28 or newer. `uvx --from cmake==4.4.4 cmake` runs a pinned one.
- Ninja, for the presets.
- Stable Rust, for the conformance tests, which run the shared runner in
  `rust/`, unless `-DIRIS_CONFORMANCE_RUNNER` names a built one (see
  [Packaging](#packaging)).
- pkg-config or pkgconf, optionally, for the part of `consumer-install`
  that builds through `iris.pc`.
- Doxygen 1.9.8 or newer, for the `iris-docs` target alone.

## Build and test

From `cpp/`, the `dev` preset configures a Debug build in `build/dev` with
warnings as errors and writes `compile_commands.json`:

```sh
cmake --preset dev
cmake --build --preset dev
ctest --preset dev
```

`ctest` runs the tests below. `spec-api` checks preparation and its errors
and spans, the library constants and the `iris` namespace, the errors of
reads, files and parameters, two reads with one spec, and the resource
stop, the caller's maximum of work, `ReadOptions::max_work`, in reads,
discarded instances, `read_all`, `catalog` and dzn, the spans of pattern
captures and the cursor's settings, the source
and read errors of matrices, check locations that are evaluated only
when the check fails, the preparation errors of sections, defaults and
keys that settle while reading, the preparation and read errors of
decimals, float ranges, layouts, conditionals, keyed rows and `required
when` sections, the preparation errors of choices, bigints, tag tests and
members of variants, a committed branch that never tries the next one,
computed booleans and a sum over a binder, a prompt resource stop for
long bigint arithmetic and in instances that a selection discards, typed
library constants and their portable declaration, a record that shadows a
library, parameters with their defaults, contexts and caller errors, the
witnesses of sizes and literal checks with dynamic subscripts as context,
a matrix indexed by row and cell, copied records, float and decimal
defaults, the narrowing of `required when` arms by a check, the work of
comparing long strings and bigints, syntax errors before the other source
errors, subnormal literals, captures before a padded colon, the blanks of a
pattern's colon, the readers of section arms, the starts of values, the
types that checks leave to computed fields, a vocabulary of 2,000 words, and
the resource stop of nesting far beyond the maximum.
`nesting` reads every form of [`conformance/nesting.toml`](../conformance/nesting.toml)
at the deepest that the maximum admits and requires the resource stop one
deeper, on a 512 KiB thread stack in debug and optimized builds. An
optimized build on Windows gets the 1 MiB of a thread there; an unoptimized
one, and a build with sanitizers, gets more.
`data-api`
checks the values, schemas and projections of the opening job shop,
including the empty job and rows `[[4, 3], []]`, strings and discarded
reads, matrices with and without rows, floats, decimals and packed float
matrices, absent values and optional
projections, bigints, booleans and variants of the WCNF reader with the
exact sum of weights beyond 64 bits, the arms of variant schemas before
and after a check establishes a tag, a bigint matrix, the Taillard headers
in both matrix layouts with their strict rows, the misuse that
`AccessError` reports, data that outlives its spec, reads on threads, and
the canonical JSON of data, instances, catalogs and errors against the
opening case, the cases of WCNF and of empty and nested variants, an empty
`read_all` and errors whose origin or message is not UTF-8, and the dzn of scalars, offsets, empty levels
and simple choices with its export errors. `narrow` checks narrowing at
the bounds of 8-, 32- and 64-bit targets, negative values to unsigned
types, empty spans and rows, the position of the first value that does not
fit after an empty row, a copy into a memory resource, the caller's line
and the read that stays intact, and narrowing through handles of depth 0,
1 and 2, whose error names the path of the value, such as
`jobs[1].steps[0].duration`. `error-codes` compares `ErrorCode`, its
spellings and classes with the registry table of `spec/1.0/errors.md`; a
copy of `cpp/` without the repository around it leaves it out. `driver-version` checks that the
driver reads 1.0 whether or not it is requested, answers another version
with an `E-CALL-VERSION` document, renders `dzn`, binds `--library`
declarations with their errors, and declines `catalog --format dzn` as
driver misuse, since catalog data has no dzn form. `front-end` checks the
lexer's tokens and the parser's nesting maximum through the internal headers.
`excerpt` checks the excerpts of diagnostics. `scaling` checks that the time
of preparation, and the work of finding headers and branches, stay near
linear in the size of a reader spec, with the errors, matches and facts of
the indexes behind that. `memory` checks the
allocation hook: it replaces the global `operator new` and checks that
preparing, loading, reading and projecting with a counting resource
allocate from it alone, also for strings, sections and the readers of
TSPLIB, CVRPLIB and WCNF, parameters, narrowing, dzn and canonical JSON, on several
threads and with the default resource, that a large declared count or matrix allocates
nothing before its elements, that accessing values, also through every kind of handle and
with narrowing, allocates nothing, and that all of it is
returned. `headers-compile-alone` compiles each public header by itself,
and `headers-name-no-gecode` checks that none names Gecode. `build-api`
checks the text of the builder's productions, reads through its handles,
handles that outlive the builder and its spec, narrowing through handles,
handles that do not fit the data, `required`, locals without handles, the
builder's own checks with their kinds and call sites, and the call sites of
read errors. `build-call-sites` checks, through the public API alone, the
call site of a language error in a nested block, of a failed check in
`read` and `try_read`, of `read_all_text` and of an unknown library, and
that a spec parsed from text has none. `build-types` pins the type that
`get` returns for every handle form with `static_assert`. `build-memory`
replaces the global `operator new` and `delete` and checks that building one
reader spec again retains no memory, and that the builder keeps each kind of
name and path once; `iris-build-memory-test 100000` measures that many
builds. The
`compiles-NAME` and `compile-fails-NAME` pairs compile each of the 18
cases in `tests/compile_fail`, with and without the misuse, and require
the second to fail with the expected diagnostic: operands of different
types, checks that are not booleans, handles of the wrong type, depth or
presence, a local as a handle, parameters set with a value of another
type, malformed patterns, narrowing to or from types it does not take,
and positional error details.
`consumer-install` installs the build to `build/dev/tests/consumer/prefix`,
checks that it holds the license and `iris.pc`, and, when pkg-config or
pkgconf is found and the compiler takes GCC's flags, builds and runs the
project's `main.cpp` with the flags that `iris.pc` gives in that prefix,
and with `--static` for a static library; otherwise it says that it skips
that part. `consumer-find-package` then builds and runs the project in
`tests/consumer`, which reads the opening job shop with a bound library,
DIMACS CNF with a wrapped clause, PSPLIB, QAPLIB with wrapped rows, TSP
with time windows with a window that fails its check, a Nonogram with label
aliases, DIMACS colouring with defaulted weights and sparse weights with an
absent value and a duplicate key, TSPLIB with float coordinates in key
order, CVRPLIB with a packed matrix and a depot that has a demand, WCNF in
both forms with its exact sum and flattened soft weights, the Taillard
headers in both layouts, and a job shop bounded by a portable library and a
parameter, exported as dzn,
against it with `find_package(iris)`, and `consumer-fetch-content` builds
and runs it with FetchContent of this source tree. `jobshop-consumer`
builds and runs the project in `tests/jobshop-consumer` against the same
prefix, the way a Gecode-style application would use the package: with
C++23, through `find_package(iris)` alone, and with the
`IRIS_EXPECTED_LINKAGE` of this build, `STATIC` or `SHARED`, so that
configuring fails unless the installed library is of that kind and depends
on nothing. It binds Gecode's integer limits as the library `Gecode`, reads
the opening job shop into a `JobShop` class of `int`s, and checks the
(machine, duration) pairs around an empty job, a duration beyond `int` that
only narrowing rejects, the bound on the number of jobs, the error codes,
paths and input spans of the opening failure inputs, and that results and
views outlive their spec and later reads. `gecode-examples` builds the
project in `tests/gecode_examples` against the same prefix: the ports of
six of Gecode's examples, each reading the cases of its format in
`formats/` from the repository root through the format's embedded spec and
generated views, and checking the data and errors against the cases, the
ports' accessors against untyped access, values worked out by hand,
numbers beyond `int`, and the allocations of the read and of each port
(see [docs/gecode-7-example-friction.md](../docs/gecode-7-example-friction.md)).
`gecode-example-views`, which needs Cargo, checks that the ports' views are
what `iris gen --lang cpp` prints. `fuzz-replay-parse` and
`fuzz-replay-read` run the two fuzz targets (see [Fuzzing](#fuzzing)) over
every file in `conformance/cases/1.0`. When the configure step finds
`IRIS_MINIZINC`, as a CMake variable or in the environment, naming a
MiniZinc 2.11 executable, `dzn-minizinc` loads the driver's dzn of the
offset, choice, bigint and float cases into small models, and checks that a
name collision fails before any text is written.

`example-NAME` builds each program `examples/NAME.cpp`, runs it from the
repository root and requires it to print `examples/NAME.out`. The thirteen
format builders, `examples/build_NAME.hpp`, each write a reader of
`formats/` into a `SpecBuilder` and return its handles; their programs
`build_NAME.cpp` read the format's cases through those handles and print a
failure's code, input position, token, path and call site, the file and
line of the builder statement. `read`, `files`, `access`, `output`,
`errors`, `expected` and `memory` are the programs of the C++ guide, and
`from_gecode` that of its Gecode guide.
`format-builder-spans` checks how the format builder driver below
translates spec spans.

`conformance-required` runs the cases of the finished steps of the
[reader-case table](../docs/1.0-reader-cases.md), the opening job shop,
DIMACS CNF and PSPLIB, QAPLIB and time windows, Nonogram and DIMACS
colouring, TSPLIB and CVRPLIB, WCNF and ordered choices, whole files and
instances, and libraries, parameters and dzn, with the hand-written cases
in `conformance/cases/1.0/read`: 272 cases, which
must all pass. `conformance-gaps` runs every case in `conformance/cases/1.0`
with `--gaps ../conformance/gaps/cpp.json`, which accounts for each
failure with the task that owns it and fails on an unlisted failure, a
listed pass or a stale entry (see
[conformance/gaps](../conformance/gaps/README.md)). That is development
accounting, not a conformance pass. Run one alone with, for example,
`ctest --preset dev -R conformance-required`. The first conformance run
builds the runner with Cargo, unless `-DIRIS_CONFORMANCE_RUNNER` names a
built one (see [Packaging](#packaging)).

`format-builders` runs every case of every format in `formats/` through
`iris-format-builder-driver`, which answers with the spec that the format's
builder builds in place of the case's own, and prints the cases of each
format and `Format builders: 13 formats, 52 cases, 0 skipped`. Every case
must pass, none may be skipped, and each format needs a builder, a program
and a recording. The built text has its own layout, so the driver takes the
spec spans of the format's reader spec only where both select the same
text, and it requires each error with a spec span to name a line of the
builder's header as its call site. When uv is found,
`format-builder-sources` compares each built text with the format's reader
spec as a syntax tree, through the grammar of `spec/1.0`. When Cargo is
found, `example-view` runs the `iris` command of `examples/view.sh` and
requires it to print `examples/view.out`. One format by hand, from the
repository root:

```sh
(cd rust && cargo run --locked -p gecode-iris-conformance -- run --version 1.0 --driver "\"$PWD/../cpp/build/dev/tests/iris-format-builder-driver\" jobshop" ../formats/jobshop)
cpp/build/dev/tests/iris-format-builder-driver --source jobshop
```

To run the runner by hand, from the repository root:

```sh
(cd rust && cargo run --locked -p gecode-iris-conformance -- run --driver "\"$PWD/../cpp/build/dev/iris-driver\"" --version 1.0 --gaps ../conformance/gaps/cpp.json ../conformance/cases/1.0)
```

The driver implements `parse`, `read`, `read_all`, `catalog` and `dzn`,
with `--selector` for `read` and `dzn`, `--format json` for `catalog`,
`--params` for the reads, and a repeatable `--library FILE`, whose portable
declarations it binds in order. It reads Iris 1.0, and answers a request
for another `--version` with an `E-CALL-VERSION` error document. A
malformed selector, or an option of another operation, is driver misuse,
with exit status 2. `catalog --format dzn` is driver misuse too, since
catalog data has no dzn form in Iris 1.0, and its message says so ("no dzn
form"); a library file that cannot be read
and a resource stop exit 3.

`-DIRIS_BUILD_TESTS=OFF` builds the library alone, and
`-DIRIS_CONFORMANCE_TESTS=OFF` drops the tests that need Cargo (see
[Packaging](#packaging)). `-DIRIS_CONFORMANCE_CASE_TIMEOUT=SECONDS` sets the
runner's limit for one case, 30 seconds by default; each conformance test
may take 60 times that.

The `shared` preset configures the `dev` build as a shared library (see
[Static and shared libraries](#static-and-shared-libraries)) in
`build/shared`, without the conformance tests, so it needs no Rust:

```sh
cmake --preset shared
cmake --build --preset shared
ctest --preset shared
```

Its tests, fuzz replays and consumer tests use the shared library through
its exported interface; FetchContent builds a shared library for
`consumer-fetch-content`. `front-end` and `excerpt` call internal
functions, which the shared library hides, so `excerpt` is left out, and
`internal-symbols-hidden` replaces `front-end`: it builds that test and
passes only when the link fails on the hidden `tokenize`. On Linux,
`exception-types-exported` checks that the library exports the type
information of `iris::Error`, `iris::AccessError`,
`iris::NarrowingError` and `iris::ResourceStop`, without which `catch`
does not match them outside the library on some platforms. On Windows, `memory` and
`build-memory` are left out: a DLL links its own `operator new`, so the
tests' replacements would not see the library's allocations.

When Cargo is found, `builder-round-trip` runs the C++ round trip of the
`rust/` row of [AGENTS.md](../AGENTS.md) with this build's compiler and its
compile and link flags; it is skipped unless `-DIRIS_CLANG_FORMAT=PATH`
names clang-format 22.1.8, and `-DIRIS_CLANG_TIDY=PATH` adds clang-tidy.
`generated-views` runs the C++ views test of that row the same way: it
compiles the views of every accepted spec of `conformance/cases/1.0` and
`formats` in one program, pins each `get` type and compares every entry
with untyped access on each case. `formatted-specs` runs the
`formatted_specs_cpp` test of `iris-driver`: it formats every reader spec of
the repository that Rust accepts at each width from 20 to 100 and requires
the driver to accept each distinct text. `release-client-views` generates the
views of the release client with the `iris` CLI, and `release-client`
builds the client in `tests/release-client` against the prefix of
`consumer-install` and runs it, with clang-tidy when `IRIS_CLANG_TIDY`
names clang-tidy 22.1.8; with another version, the client's build says
that it skips clang-tidy (see
[Public API and stability](#public-api-and-stability)).

`reader-benchmark` runs [the benchmark script](../scripts/README.md#benchmark-the-readers)
on tiny workloads with the programs of `bench/`, which requires their results
and tests the script itself. It needs Python 3.11 or later and is left out on
Windows.

The 0.1 library's tests and benchmark are not in this tree. The C++ workflow runs them at the
saved revision, and [conformance/gaps](../conformance/gaps/README.md#c)
lists the tasks that port each family.

## API reference

The `iris-docs` target runs Doxygen over the public headers and writes HTML
to `build/dev/docs/html`:

```sh
cmake --build --preset dev --target iris-docs
```

`Doxyfile` treats every warning as an error, and an undocumented public
member is a warning. The target fails with a message if CMake found no
`doxygen`. The site build runs the same `Doxyfile`; see the
[site README](../site/README.md#c-guide-and-api-reference).

## Sanitizers

The `asan` preset builds the `dev` configuration in `build/asan` under
AddressSanitizer and UndefinedBehaviorSanitizer, which stop at the first
error, and the `tsan` preset in `build/tsan` under ThreadSanitizer. Both
need GCC or Clang. From `cpp/`:

```sh
cmake --preset asan
cmake --build --preset asan
ctest --preset asan
```

and the same with `tsan`. The conformance tests then run the sanitized
driver, and `data-api` and `memory` read with one spec on several threads
at once, which TSan checks. The `tsan` test preset sets
`TSAN_OPTIONS=halt_on_error=1`, and both presets allow the slower sanitized
driver 300 seconds a case. A build directory configured before keeps its
cache, so add `--fresh` to the first command to apply the preset to it
again. On Linux, use GCC for `tsan`: Clang links the TSan runtime
statically there, and its `operator new` clashes with the one that
`memory` and `build-memory` define. TSan may also fail at startup with "unexpected memory
mapping" until `sudo sysctl vm.mmap_rnd_bits=28`.

## Fuzzing

Two libFuzzer targets in `fuzz/` exercise the library under ASan and UBSan:

- `iris-fuzz-parse` prepares arbitrary bytes as a reader spec. It renders
  every error, and aborts unless the spec is rejected with `E-SPEC-UTF8`
  exactly when its bytes are not valid UTF-8. A resource stop ends the
  input.
- `iris-fuzz-read` splits its input at the first NUL byte into a reader
  spec and data input, as Rust's `read` target does. It prepares the spec,
  reads the input, and renders data and errors as the driver's JSON. A
  resource stop ends the input, so a slow but legal input stops at the
  maximum of work rather than timing out.

libFuzzer comes with LLVM Clang. Apple Clang lacks it, so on macOS use
Homebrew LLVM; on Ubuntu 24.04 install `clang-20` and
`libclang-rt-20-dev`. From `cpp/`:

```sh
export SDKROOT="$(xcrun --show-sdk-path)"           # macOS only
CXX=/opt/homebrew/opt/llvm/bin/clang++ cmake --preset fuzz   # or CXX=clang++-20
cmake --build --preset fuzz
```

The `fuzz` preset builds with `-O1`, assertions, and ASan and UBSan, which
stop at the first error, in `build/fuzz`. Configuring it with another
compiler fails. The Rust seed corpora, from every case in
`conformance/cases/1.0`, serve both implementations: write them once from
the repository root with `python3 -I rust/fuzz/seed-corpus.py`, then fuzz a
target from `cpp/`:

```sh
mkdir -p build/fuzz/corpus/parse build/fuzz/artifacts/parse
build/fuzz/fuzz/iris-fuzz-parse build/fuzz/corpus/parse ../rust/fuzz/corpus/parse \
  -dict=fuzz/iris.dict -max_total_time=300 -max_len=8192 -timeout=60 \
  -artifact_prefix=build/fuzz/artifacts/parse/
```

and the same with `read`. New inputs go to the first corpus directory, in
the ignored build directory, so the Rust corpus stays as written.
`fuzz/iris.dict` lists the keywords and punctuation of
[grammar.lark](../spec/1.0/grammar.lark), the built-in functions, library
constants and the edges of the lexical rules. Reproduce a failing input
with `build/fuzz/fuzz/iris-fuzz-parse FILE`. Every other build compiles the
targets with `fuzz/replay.cpp` in place of libFuzzer, as
`build/dev/fuzz/iris-fuzz-parse FILE_OR_DIRECTORY...`, which runs them
with any compiler.

The [assurance workflow](../.github/workflows/assurance.yml) fuzzes each
target for an hour twice a week. Each target's corpus is kept in the
Actions cache: a job restores the newest, fuzzes with the seeds as the
second directory, merges the first into an empty directory with
`-merge=1`, and saves the result under a new key. See
[rust/fuzz/README.md](../rust/fuzz/README.md#running) for how a failure is
reported.

### Comparing with Rust

`iris-conformance differential --version 1.0` compares the live drivers on
generated and mutated 1.0 cases, which the assurance workflow does for half an hour with the
`asan` driver. Without `--version` it generates and mutates Iris 0.1 cases, so
the C++ and assurance workflows run that at the saved revision, against the
0.1 drivers of both languages. See
[`rust/iris-conformance/README.md`](../rust/iris-conformance/README.md#differential-runs).

## Performance

[`scripts/reader-benchmark.py`](../scripts/README.md#benchmark-the-readers)
measures preparation, reading, access and rendering through the programs of
`bench/`, beside the other languages and the saved Iris 0.1 library.
[The reader measurements](../docs/1.0-reader-performance.md) record the
results. The benchmark against Gecode 6.5.0, `scripts/cpp-gecode-benchmark.py`,
times the 0.1 library at the saved revision (see
[scripts/README.md](../scripts/README.md#benchmark-the-c-library-against-gecode)).
A read charges work for every token, line
and repetition, and stops with `iris::ResourceStop` past
2^22 + 16 × (input bytes + 1) × (plan size + 1), so a large declared count
alone cannot force unbounded work; storage grows with the values read.

## Format and lint

The clang-format output is the style. From the repository root, with the
tools pinned through PyPI:

```sh
git ls-files 'cpp/*.hpp' 'cpp/*.cpp' | xargs uvx clang-format==22.1.8 --dry-run --Werror
git ls-files 'cpp/*.cpp' ':!:cpp/tests/release-client/*' | xargs uvx clang-tidy==22.1.8 -p cpp/build/dev --quiet
```

Replace `--dry-run --Werror` with `-i` to rewrite the files. clang-tidy reads
`cpp/build/dev/compile_commands.json`, so build the `dev` preset first. On
macOS, run `export SDKROOT="$(xcrun --show-sdk-path)"` first, so that the
clang-tidy wheel finds the standard library headers. `.clang-tidy` treats
every warning as an error and states why each dropped check is dropped.
The release client includes views that exist only in its test's build, so
the second command leaves it out; its test runs clang-tidy on it when
`IRIS_CLANG_TIDY` names clang-tidy 22.1.8.

## Linux

To build and test with GCC 14 on Ubuntu 24.04 in a container, from the
repository root:

```sh
docker run --rm -v "$PWD":/iris:ro -w /iris ubuntu:24.04 bash -c '
  set -eo pipefail
  apt-get update && apt-get install -y --no-install-recommends gcc g++-14 cmake ninja-build ca-certificates curl
  curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal && . "$HOME/.cargo/env"
  CXX=g++-14 cmake -S cpp -B /tmp/build -G Ninja -DCMAKE_COMPILE_WARNING_AS_ERROR=ON
  cmake --build /tmp/build
  CARGO_TARGET_DIR=/tmp/cargo ctest --test-dir /tmp/build --output-on-failure'
```

The `gcc` package provides the `cc` that Cargo links build scripts with.
The container runs both conformance tests too.

## Continuous integration

[`.github/workflows/cpp.yml`](../.github/workflows/cpp.yml) runs on changes
to `cpp/`, `conformance/`, the reader-case table, `rust/` and the workflow.
It builds the `dev` preset and runs `ctest`, including both conformance
tests, with GCC 14 and Clang 20 on Ubuntu 24.04, Apple Clang on macOS, and
MSVC on Windows; runs the `asan` preset with Clang 20 and the `tsan` preset
with GCC 14 on Ubuntu; builds the `shared` preset and runs its `ctest` with
GCC 14 on Ubuntu, Apple Clang on macOS and MSVC on Windows; follows the
recipe of [Packaging](#packaging) in an `ubuntu:24.04` container with only
the compiler, Ubuntu's CMake, Ninja and pkg-config, and no Rust, as a
static and as a shared library; runs each fuzz target for two minutes with
Clang 20; and checks the formatting, runs clang-tidy as above and builds
`iris-docs`. It runs the builder round trip and the generated views with
GCC 14 and Clang 20, with clang-format and clang-tidy. At the saved
revision `e32d9f308c9593116505843ef1f3cb432250cd56`, it runs the 0.1 library's
`ctest` with GCC 14 and checks its frozen counts in
`conformance/results/cpp.json` and compares the 0.1 Rust driver
with the `asan` driver for five minutes. A failing fuzz or differential job
uploads its failing inputs or reproducers. CMake 4.4.4 and Ninja come from
PyPI through uv. For a `cpp-vVERSION` tag,
[`.github/workflows/cpp-release.yml`](../.github/workflows/cpp-release.yml)
runs this workflow, builds and checks the source archive, and creates the
GitHub release (see [Install and use](#install-and-use)).

## Layout

- `include/iris/`: the public headers. `iris.hpp` includes `spec.hpp`, the
  prepared spec; `library.hpp`, the constants a host binds and their
  portable declaration; `data.hpp`, the schema, values and projections of a
  result and its dzn; `handle.hpp`, typed handles and the views
  `Data::get` returns through them; `narrow.hpp`, checked
  conversions to narrower integers; `params.hpp`; and
  `error.hpp`, the error registry, `Error` and `ResourceStop`.
  `build.hpp`, the spec builder, is included on its own. `export.hpp`
  holds the macros that mark the interface a shared library exports. None
  depends on Gecode.
- `CHANGELOG.md`: the changes of each release.
- `Doxyfile`: the settings of the API reference.
- `cmake/`: the templates of the package's `iris-config.cmake` and of the
  pkg-config file `iris.pc`.
- `src/`: the library, in the order of a read. `text.cpp` checks UTF-8 and
  `lexer.cpp` splits a reader spec into tokens; `parser.cpp` parses them
  into the syntax of `syntax.hpp`, the whole of Iris 1.0, with
  `pattern.cpp` for line patterns. `library.cpp` parses the portable
  declaration of a library, and `libraries.hpp` gives the preparer the
  constants of each library and where they are declared. `prepare.cpp`,
  `prepare_conditional.cpp`, `prepare_sections.cpp`, `prepare_choice.cpp`
  and `prepare_expressions.cpp` check the libraries, resolve names, check
  types and contexts, prepare the parameters and derive the schema and the
  plan of `plan.hpp`; `prepare_settle.cpp` gives the fields of each record the
  types that its checks leave; `facts.cpp` holds the facts that checks and
  tests establish, presence, tags, equality with literals and integer bounds,
  and decides the conditions of `required when` arms through them.
  `prefixes.hpp` holds the sorted leading text of labels and patterns, through
  which reading finds headers and branches. The
  executor of `executor.hpp` runs the plan over the input through the
  cursor of `cursor.cpp`: `execute.cpp` the parameters, statements,
  records, lines and scalars, `repeat.cpp` the repetitions, `matrix.cpp`
  the matrices, `keyed.cpp` keyed rows and conditionals, `choice.cpp` the
  choices, `sections.cpp` the sections, `evaluate.cpp` the expressions,
  with the exact arithmetic of `bigint.cpp`, and `copy.cpp` the copies of
  computed fields. It stores the result in the columns of `columns.cpp`,
  which `data.cpp` views and `instances.cpp` collects for `read_all` and
  `catalog`, and `json.cpp` writes as canonical JSON; `dzn.cpp` plans and writes the dzn export of a result. `diagnostics.cpp` and `excerpt.cpp` make errors and their
  excerpts, and `error.cpp` holds the registry. `memory.hpp` holds the
  allocation hook: the allocator of the library's containers and the scope
  that selects its resource. `spec.cpp` holds the entry points, and
  `params.cpp` and `numbers.cpp` the parameters and number conversions,
  and `narrow.cpp` the error of narrowing and the path of its value.
  `work.hpp` counts the work of a read against both maximums. `handle.cpp` walks a handle's
  path through a result. `builder/` holds the spec builder: `state.cpp`
  records its statements, handles and checks, `print.cpp` prints them as
  Iris text, and `builder.cpp` builds the spec, checks its handles against
  the success schema and maps errors to call sites; `spec_access.hpp`
  lets it prepare a spec that keeps the call site of each statement.
- `driver/`: `iris-driver`, the conformance driver. It speaks the protocol
  in [`conformance/README.md`](../conformance/README.md). `driver.cpp`
  answers a request with the library's canonical JSON, and `json.cpp`
  decodes the JSON of its `--params` and `--selector` options.
- `examples/`: the programs of the C++ guide and the format builders
  `build_NAME.hpp` with their programs `build_NAME.cpp`, each with the
  recording `NAME.out` of what it prints; `print.hpp`, which prints lists
  and the members of an error; and `view.sh`, the command that prints the
  view `view.out`.
- `fuzz/`: the libFuzzer targets `parse.cpp` and `read.cpp`, the
  dictionary `iris.dict`, and `replay.cpp`, which runs a target without
  libFuzzer.
- `tests/`: the API, scaling, narrowing, error-code, front-end, excerpt and memory
  tests; the
  builder tests `build_test.cpp`, `build_call_sites_test.cpp`,
  `build_types_test.cpp` and `build_memory_test.cpp`, and the misuse cases of `compile_fail/`;
  `cpp-programs.cmake`, which runs the builder round trip and the views
  test through Cargo;
  `conformance.cmake`, which runs the required cases and the development
  accounting, and `runner.cmake`, the runner commands it uses;
  `example.cmake` and `example-view.cmake`, which run the examples;
  `format_builder_driver.cpp`, a driver that answers with the format
  builders, with the span translation of `format_builder_spans.cpp`;
  `format-builders.cmake` and `format-builder-sources.cmake`, which run the
  format cases through it and compare the built texts;
  `driver-version.cmake`; `dzn-minizinc.cmake`, which loads exported dzn
into MiniZinc; `no-gecode.cmake`; `exported-types.cmake`, which
  checks the exception types a shared library exports; `consumer/`, a
  project that uses the library; and `consumer-install.cmake`, which
  installs the build, checks the license and `iris.pc`, and builds
  `consumer/main.cpp` through pkg-config; and `jobshop-consumer/`, an
  external project that reads the opening job shop into a Gecode-style
  class against the installed package; `gecode_examples/`, the ports of
  Gecode's examples and their tests, with `gecode-example-views.cmake`,
  which checks their views; and `release-client/`, the
  hand-written release check, with `release-client-views.cmake`, which
  generates its views.
