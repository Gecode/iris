# cpp

The C++23 library `iris` parses and checks reader specs and reads data
files with them. It is a native port of Gecode's implementation
(`gecode/instance/spec.cpp`, `resolve.cpp`, `reader.cpp`, `eval.cpp`,
`data.cpp` and `impl.hpp` at commit `599f977b7855`) that does not depend on
Gecode, built with CMake. It is designed so that Gecode 7 can adopt it.
`PLAN.md` §8.4 describes the library; milestone M4c builds it. The
[C++ guide](https://iris.gecode.dev/using/cpp/) on the site shows how to use
it, and its [API reference](https://iris.gecode.dev/using/cpp/api/) lists
every public class and method.

`iris::Spec::language_version()` reports the package's one supported language,
currently `"0.1"`. Parsing, loading, reading, cataloging and spec builders
all derive their language from the package. Following
[ADR 0019](../docs/adr/0019-reading-0-1-after-1-0.md), design-019 adds version
reporting without a version argument or stored per-spec version. The driver
checks `--version` against this accessor before loading files. An unsupported
request, including `1.0`, returns status 2 with empty stdout and a diagnostic
naming the requested and supported versions. No Iris 1.0 behavior is added.

The ported files keep Gecode's copyright notice. Like Gecode and the rest of
this repository, the library is released under the [MIT License](../LICENSE).

```cpp
#include <iris/iris.hpp>

auto spec = iris::Spec::parse(text, "sat.iris"); // throws iris::Error
auto checked = iris::Spec::try_parse(text);      // std::expected<Spec, Error>
auto loaded = iris::Spec::load("sat.iris");      // or try_load

iris::Data data = spec.read("sat.cnf", {{"k", "3"}});
std::int64_t n = data.integer("n");
std::span<const std::int64_t> clause = data.ints("clause", {0});
auto r = spec.try_read("sat.cnf");               // std::expected<Data, Error>
```

Every operation that throws `iris::Error` has a `try_` variant that returns
it in a `std::expected` instead: `parse`, `load`, `read`, `read_text`,
`catalog` and `catalog_text`. A file that cannot be opened throws
`std::system_error` from both variants. `Spec::read_text` and
`catalog_text` read input from memory.

`iris::Error` carries the error code, the message, the reader-spec and input
locations, the excerpt of the input line, the context, the record path of a
failed check, the earlier rejection in the same instance that may explain
the error, and for a spec from the spec builder the host call site of the
statement it belongs to. `details()` returns them as one
`iris::ErrorDetails`, from which an error can be rebuilt. `what()` renders
the diagnostic of Specification §11.1: `origin:line:column: message`, then
the excerpt with a caret, `while reading:`, `spec:`, `call site:` and
`after an earlier error in the instance:` lines when the error has them.

`iris::Data` holds the entries in definition order. Its accessors take a
name and a path of indices, such as `data.ints("clause", {3})`, and throw
`iris::AccessError` on misuse, such as an unknown name or a value of another
type. `find` and `iris::ValueRef` (`type`, `depth`, `size`, `at`) inspect
values without misuse. Rows are `std::span`s, and strings
`std::string_view`s, that stay valid while a copy of the `Data` exists.

`Spec::catalog` reads every instance of a file and returns the catalog of
Specification §9.6: the entries `instances`, `name` and `failed`. The
handles `iris::catalog::instances`, `iris::catalog::name` and
`iris::catalog::failed` in `handle.hpp` read them with `data.get`: the count
as `std::int64_t`, and the names and rejection summaries as a
`std::optional<iris::Array<std::string, 1>>`, empty when the catalog leaves
the entry out.
`Data::dzn()` returns the entries as MiniZinc data, in the bytes of
appendix B. Reading and cataloging enforce the work budgets of chapter 10.

Typed handles (`iris::Field<V, D, P>` in `handle.hpp`) name an entry with
its value type, depth and presence, and `data.get(handle)` returns the entry
as the matching view: `std::int64_t`, `std::span<const std::int64_t>`,
`iris::Array<std::int64_t, 2>`, or a `std::optional` of one of them.
`params.set(handle, value)` sets a parameter through its handle with a
value of the handle's type, formatted as Specification §9.2 converts it.

`params.select_instance(number)` selects an instance by its number, counted
from 1, and `params.select_instance_named(name)` by its name; both set the
parameter `instance` that Specification §9.4 reads. The reader takes a
selector that converts to an integer as a number, so
`select_instance_named` throws `iris::AccessError` for a name such as `2`,
`+02`, `-3` or `0`, and `select_instance` for number 0; each error names the
host call. An integer too large for 64 bits, such as
`99999999999999999999`, is a name.

`params.set_assignment("NAME=VALUE")` sets a parameter from a command-line
assignment, by the rule of the `iris` CLI's `--param`: the name ends at the
first `=`, and the rest is the value, which may contain `=` and `,` and may
be empty. Nothing is trimmed, and a name already set takes the new value in
its place, as with `set`. An assignment without `=` or with an empty name
throws `std::invalid_argument`, whose message quotes the assignment. It is
not an `iris::AccessError`, since the text comes from the program's user
rather than from a mistake in the program, so a host reports it as a usage
error.

`<iris/build.hpp>` is the spec builder. `iris::build::SpecBuilder` writes a
reader spec from C++ statements in nested lambdas, which return handles.
Expressions use the operators, `pattern("{} {}", a, b)` checks its
placeholders at compile time, and `build()` prints the spec and parses it.
Iris `a ^ b` is `pow(a, b)`. Where the C library's `::pow` is declared, as
MSVC's standard headers declare it, `using namespace iris::build;` makes an
unqualified `pow` ambiguous, so add `using iris::build::pow;` beside it.
The same holds for `bind`, the `{x:type}` part of a pattern, where the
socket function `::bind` of `<sys/socket.h>` or `<winsock2.h>` is declared:
add `using iris::build::bind;`.
On macOS, `<ApplicationServices/ApplicationServices.h>` declares a QuickDraw
type `Pattern`: add `using iris::build::Pattern;`. Put each of these
using-declarations inside a function or namespace, since at global scope it
collides with the global declaration.
A mistake throws `iris::build::BuildError`, with the `std::source_location`
of the statement that made it. [`docs/builders.md`](../docs/builders.md)
describes the design.

## Flat arrays

A solver wants a matrix as one contiguous sequence in row-major order.
`flat_ints<D>()` and `flat_floats<D>()` return a rectangular array of depth
`D` as an `iris::FlatArray<T, D>`: `elements()` is a `std::span` of its
leaves row by row, `extents()` a `std::array` of its lengths from the
outermost level, `m[i]` row `i` and `at(i, j)` the element at those
indices.

```cpp
iris::FlatArray<std::int64_t, 2> d = data.flat_ints<2>("duration");
std::size_t jobs = d.size(), machines = d.extents()[1];
std::span<const std::int64_t> all = d.elements(); // all[j * machines + m]
std::int64_t first = d[0][0];                     // or d.at(0, 0)
std::int64_t total = 0;
for (iris::FlatArray<std::int64_t, 1> job : d)    // row by row
  for (std::int64_t step : job)
    total += step;
auto block = data.flat_floats<2>("cost", {1});    // part of a deeper array
```

`m[i]` of a `FlatArray` of depth 1 is element `i`, and of a deeper one row
`i`: the `FlatArray` of depth `D - 1` over the same memory, made in
constant time, so `m[i][j]` is element `(i, j)` and `t[i]` the matrix `i`
of a cube. A `FlatArray` is a random-access range of what `m[i]` returns,
for range-for and `std::ranges` algorithms; at depth 1 it is a contiguous
range of its elements. `size()` is the outermost extent.

`operator[]` and `at` check every index and throw `iris::AccessError` for
one that is out of range, as `ValueRef` and `iris::Array` do, so a typed
view and its flat form fail alike. The check takes constant time per
level; iterating checks nothing. An index is any signed or unsigned integer
type of at most 64 bits, and a negative one is named as negative, as in
`index -1 is negative`; `bool`, the character types and wider types such as
`__int128` are not indices, and the compiler rejects them.

The data stores every array's leaves in one sequence in row-major order, so
the span is the data's own memory: flattening copies nothing and allocates
nothing, from the spec's resource or elsewhere, and the view, its rows and
its iterators stay valid while a copy of the `Data` exists, whether or not
the `FlatArray` does. It checks the array's shape, visiting
each of its lists once and none of its leaves. Where `<mdspan>` exists,
`std::mdspan(d.elements().data(), d.extents())` views the same elements.

The depth is a template argument, so the extents need no allocation and
`at` takes exactly one index per level. Misuse throws `iris::AccessError`,
as the other accessors do: an array of another depth, a ragged array, whose
rows differ in length (read it row by row with `ints` and `floats`), or
leaves of the other type. An array without leaves has none of the wrong
type, so it flattens with either function. An empty array keeps no lengths
below its first empty level, so `[0][3]` has the extents `{0, 0}` and
`[2][0][4]` the extents `{2, 0, 0}`.

Typed handles give the same access: for a handle of depth 2 or more,
`data.get(handle).flat()` returns the `FlatArray` of an `std::int64_t` or
`double` handle, and for `iris::Number` an `iris::FlatNumbers<D>`, a
variant that holds integers unless the leaves are floats. An array of
strings has no `flat()`, and the compiler rejects the call. A handle of
depth 1 already gives a `std::span`.

A `FlatArray`, like a span or an `iris::Array`, borrows the data and does
not keep it alive. A class that stores a view must store a copy of the
`Data` beside it, declared before the view; the copy is cheap, as copies
share the entries, and nothing diagnoses a view that outlives every copy:

```cpp
class Problem {
public:
  explicit Problem(const iris::Data &data)
      : data_(data), duration_(data.flat_ints<2>("duration")) {}

private:
  iris::Data data_;                            // keeps the memory alive
  iris::FlatArray<std::int64_t, 2> duration_;  // views it
};
```

## Narrowing integers

The data holds 64-bit integers, and a solver often takes `int`.
`iris::narrow<T>` converts a `std::int64_t`, a span of them or a
`FlatArray` of them to the integer type `T` in one call, and throws
`iris::AccessError` for a value that does not fit:

```cpp
int n = iris::narrow<int>(data.get(n_handle));             // a single value
std::vector<int> ready = iris::narrow<int>(data.ints("ready")); // a span
std::vector<int> dist = iris::narrow<int>(data.flat_ints<2>("dist"));
```

`T` is a signed or unsigned integer type, as `std::in_range` takes; the
compiler rejects `bool`, the character types and floating-point types, and
a value that is not a `std::int64_t`, such as a `double` that would be
truncated before the check. The error names the value, its index in a span
or its indices in a flat array, the range of `T`, and the host call, which
`AccessError::call_site()` returns and `what()` shows on a line
`call site: file:line:column`. A third argument replaces the call site.

A single value converts without allocating. A span or flat array borrows
the data, and a narrower element type cannot view the same memory, so the
array forms copy: into a `std::vector<T>` allocated once with room for
exactly the elements, and not at all for no elements. The flat form copies
the elements row by row into the same kind of vector, which has no
extents: keep `extents()` of the `FlatArray` for the shape. A row is a
`FlatArray` too, so `iris::narrow<int>(dist[0])` copies row 0 alone, and
its errors count indices from the start of the row. The
vector uses the allocator given as the second argument, `std::allocator`
by default, so pass a `std::pmr::polymorphic_allocator<T>` to copy into a
memory resource. On an error the copy is freed before the exception leaves.

## Allocation

Every allocation the library makes comes from a `std::pmr::memory_resource`.
`Spec::parse` and `Spec::load` take one as their last argument, the default
resource unless given; parsing, reading and cataloging with the spec, and
the data they return, allocate from it, as does the string `Data::dzn()`
returns. `iris::Params` takes its own:

```cpp
std::pmr::synchronized_pool_resource memory;
auto spec = iris::Spec::parse(text, "sat.iris", memory);
iris::Params params({{"k", "3"}}, memory);
iris::Data data = spec.read_text(input, "sat.cnf", params);
```

The resource must outlive the spec, the parameters and the data, and be
thread-safe if threads read with one spec at the same time. Each operation
holds its resource for the thread that runs it, so concurrent reads with
different specs do not mix their resources. The exceptions are deliberate:
`iris::Error`, `iris::AccessError`, `std::system_error` and
`std::invalid_argument`, and their
strings, use the global heap, as they leave the library, and reading a file
opens it with the C library, whose `FILE` may come from `malloc`. The copy
that `iris::narrow` makes of an array uses the allocator the caller gives it
(see Narrowing integers). With
`std::pmr::new_delete_resource()`, the library allocates through
`std::allocator`, which allocates as that resource does.

The spec builder is the other exception. A `SpecBuilder` and its scopes keep
their statements on the global heap and free them when the last object that
shares them is destroyed: the builder, every copy of its scopes, and any
`If` or `Arms` object of a conditional or a match. `build()` parses the printed text as
`Spec::parse` does without a resource: the built spec, and the data read
with it, allocate from the default resource of the time of the call. Every
distinct name a builder is given, of an entry, a type, a record or the
element of a comprehension, is copied once into one table on the global
heap, shared by every builder and never freed, because a handle holds its
name as a `std::string_view` and may outlive the builder and every spec
built with it. Building with the same names again keeps nothing more, so a
program that builds reader specs over and over with fixed names uses
bounded memory; one that makes names from its input keeps each distinct
name until it exits.

## Install and use

Each release publishes a source archive on the
[GitHub releases page](https://github.com/Gecode/iris/releases), tagged
`cpp-vVERSION`: `iris-cpp-VERSION.tar.gz`, with its SHA-256 checksum in
`iris-cpp-VERSION.tar.gz.sha256`. The archive has one top-level directory,
`iris-cpp-VERSION/`, which holds the library's headers and sources, its
`CMakeLists.txt`, the template of the package configuration, the `Doxyfile`,
this README, the changelog and the license. It leaves out the tests, the
conformance driver, the fuzz targets, the examples and the presets, so it
needs no Rust and builds no tests.

A project can build the library with its own build through FetchContent of
the archive, checked against the hash in the `.sha256` file of the release.
For 0.1.0:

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

The version file accepts a request for the same minor version. A project
can also build the library from a copy of this repository, through
FetchContent or `add_subdirectory`:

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
found, and through FetchContent of the archive by URL and hash. [RELEASING.md](../RELEASING.md#c) describes a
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
`-DIRIS_CONFORMANCE_TESTS=OFF` leaves out every test that needs Cargo: the
four conformance tests and `format-builders`, which run the conformance
runner in `rust/`, and `gecode-example-views`, `builder-round-trip` and
`generated-views`, which build Rust code. Without it, configuring fails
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
The four conformance tests and `format-builders` then run the cases with
it; the three tests that build Rust code still need `cargo` and are left
out without it. The runner is either `iris-conformance`, which
`cargo install gecode-iris-conformance --locked` builds on any machine with
Rust, or the `iris` CLI, whose `iris conformance` subcommand runs the same
runner; configuring tells them apart by the subcommand they have. The
`rust-vVERSION` releases on the
[GitHub releases page](https://github.com/Gecode/iris/releases) ship the
`iris` CLI for Linux, macOS and Windows, but not `iris-conformance`. Use a
runner at least as new as the checkout's cases, as newer cases may need a
newer runner.

```sh
cmake -S cpp -B build -G Ninja -DCMAKE_BUILD_TYPE=Release \
  -DIRIS_CONFORMANCE_RUNNER=/path/to/iris
```

## Requirements

- A C++23 compiler and standard library. Apple Clang 21, GCC 14 and
  Clang 20 with GCC 14's libstdc++ are tested; CI also builds with MSVC.
- CMake 3.28 or newer. `uvx --from cmake==4.4.4 cmake` runs a pinned one.
- Ninja, for the presets.
- Stable Rust, for the conformance tests, which run the shared runner in
  `rust/`, unless `-DIRIS_CONFORMANCE_RUNNER` names a built one, and for
  the tests that build Rust code (see [Packaging](#packaging)).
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

`ctest` runs the tests below. `spec-api` and `data-api` check the public
API; `data-api` also checks the driver's JSON of data, and both outputs
under every rounding mode. `budget` checks the exact budget limits that no
conformance case reaches. `dzn-names` checks how dzn spells entry names
that no read gives: quoted when MiniZinc can quote them, and rejected
otherwise. `memory` checks the allocation hook: it replaces
the global `operator new` and checks that parsing, loading, reading,
cataloging and rendering with a counting resource allocate from it alone,
also on several threads and with the default resource, and return all of
it. It also checks that a built spec reads from the default resource alone,
that building with the same names again keeps no memory, and that building
with new names keeps memory in proportion to their number. `headers-compile-alone` compiles each public header by itself, and
`headers-name-no-gecode` checks that none names Gecode. `build-api` checks
the spec builder: its scope, provenance, redefinition, printability and
capture checks and their call sites, the text it prints, and the data it
reads, including the jobshop example against every jobshop case.
`build-call-sites` ports `rust/iris-build/tests/call_sites.rs`: the call
site of every statement, of the language errors that `build()` reports,
including those that lie past their statement, and of the read and catalog
failures of a built spec, and none for a failure that names no statement or
for a spec parsed from text.
`build-types` checks with `static_assert` the types that `get`, the
statements and the expressions give, and the values a parameter handle
takes. Each `compiles-NAME` test builds a
file in `tests/compile_fail`, and its `compile-fails-NAME` test builds it
with `IRIS_EXPECT_FAILURE` defined and passes only when the compiler
rejects it with the expected diagnostic: a value of the wrong type or
depth, a parameter value of the wrong type, a pattern whose placeholders do not match its arguments, and an unqualified `pow` or `bind` that a using-directive makes ambiguous with the C library's `::pow` or the socket function `::bind`.
`consumer-install`
installs the build to `build/dev/tests/consumer/prefix`, checks that it
holds the license and `iris.pc`, and, when pkg-config or pkgconf is found
and the compiler takes GCC's flags, builds and runs the project's
`main.cpp` with the flags that `iris.pc` gives in that prefix, which is not
the configured one, and with `--static` for a static library; otherwise it
says that it skips that part;
`consumer-find-package` then builds and runs the project in
`tests/consumer` against it with `find_package(iris)`, and
`consumer-fetch-content` builds and runs it with FetchContent of this
source tree. Both use this build's compiler and flags. `parse-conformance`, `read-conformance`,
`catalog-conformance` and `dzn-conformance` run the driver `iris-driver` on
every case of their operation in `conformance/cases/0.1` and `formats`, and
fail unless all of them pass. `fuzz-replay-parse` and `fuzz-replay-read`
run the two fuzz targets (see [Fuzzing](#fuzzing)) over every file in
`formats`. `example-read` and the other `example-` tests run the guide's
examples (see [Guide examples](#guide-examples)). `builder-round-trip` runs
the C++ builder round trip of `rust/` with this build's compiler and its
compile and link flags, those of its configuration included: it
generates a builder program with `iris gen builder --lang cpp` for every
accepted spec in `conformance/cases/0.1` and `formats`, checks it with
clang-format and clang-tidy, builds it against this source tree with the
warnings as errors, and compares the spec it prints with the original (see
[gecode-iris-gen](../rust/iris-gen/README.md#the-c-backend)). It needs
clang-format 22.1.8 and is skipped without it; configure with
`-DIRIS_CLANG_FORMAT=PATH` and `-DIRIS_CLANG_TIDY=PATH` to name the tools,
and it skips clang-tidy unless that is 22.1.8 too. `generated-views` runs
the `cpp_views` test of `rust/` in the same way: it prints a view with
`iris gen --lang cpp` for every format and for specs that exercise every
handle type and layout, builds one program that includes them all, pins the
type of `data.get` for each handle with `static_assert`, and compares what
every handle reads with untyped access on each format case (see
[gecode-iris-gen](../rust/iris-gen/README.md#views)). It runs without
clang-format, and checks the views with clang-format and clang-tidy 22.1.8
when they are found. `format-builders` reads every case of every format in
`formats` through the format's builder in `examples/` (see
[Guide examples](#guide-examples)) and fails unless each one passes.
`gecode-example-job-shop`, `-tsptw`, `-sudoku`, `-nonogram`, `-sat` and
`-tsp` run the instance reading of Gecode's examples, ported to this library
in `tests/gecode_examples`: each reads every case of its format through the
port's embedded spec, compares the data or error with the case's canonical
JSON (an error but for its message), and checks the port's accessors against
untyped access and against values worked out by hand
(see [the friction report](../docs/gecode-7-example-friction.md)).
`gecode-example-views` checks that the ports' views are what
`iris gen --lang cpp` prints. `bench-summary` checks what `iris-summary`, the program the
benchmark times, prints for a format case with a parameter (see
[Performance](#performance)). Run one alone with, for
example, `ctest --preset dev -R read-conformance`. The first conformance run builds the
runner with Cargo, unless `-DIRIS_CONFORMANCE_RUNNER` names a built one (see
[Packaging](#packaging)).

To run the runner by hand, from the repository root:

```sh
(cd rust && cargo run --locked -p gecode-iris-conformance -- run --driver "\"$PWD/../cpp/build/dev/iris-driver\"" ../conformance/cases/0.1)
(cd rust && cargo run --locked -p gecode-iris-conformance -- run --driver "\"$PWD/../cpp/build/dev/iris-driver\"" ../formats)
```

The driver implements the `parse`, `read`, `catalog` and `dzn` operations.
`catalog` writes JSON, or dzn with `--format dzn`.

`-DIRIS_BUILD_TESTS=OFF` builds the library alone, and
`-DIRIS_CONFORMANCE_TESTS=OFF` drops the tests that need Cargo (see
[Packaging](#packaging)). `-DIRIS_CONFORMANCE_RUNNER=PATH` runs the
conformance tests with a built runner in place of Cargo.
`-DIRIS_CONFORMANCE_CASE_TIMEOUT=SECONDS` sets the runner's limit for one
case, 30 seconds by default; each conformance test may take 60 times that.

The `shared` preset configures the `dev` build as a shared library (see
[Static and shared libraries](#static-and-shared-libraries)) in
`build/shared`, without the conformance tests, so it needs no Rust:

```sh
cmake --preset shared
cmake --build --preset shared
ctest --preset shared
```

Its tests, examples, fuzz replays and consumer tests use the shared library
through its exported interface; FetchContent builds a shared library for
`consumer-fetch-content`. `dzn-names`, `excerpt` and `build-call-sites`
call internal functions, which the shared library hides, so `excerpt` and
`build-call-sites` are left out, and `internal-symbols-hidden` replaces
`dzn-names`: it builds that test and passes only when the link fails on the
hidden function. On Linux, `exception-types-exported` checks that the
library exports the type information of `iris::Error`, `iris::AccessError`
and `iris::build::BuildError`, without which `catch` does not match them
outside the library on some platforms. On Windows, `memory` is left out: a
DLL links its own `operator new`, so the test's replacement would not see
the library's allocations. The `gecode-example-` tests of the ports run, and
`gecode-example-views`, which needs Cargo, does not.

## Guide examples

The site's C++ guide shows each file in `examples/`, except `from_gecode.cpp`,
which the guide for Gecode users shows. The build compiles every
`.cpp` file there, and its `example-` test runs it from the repository root,
since the examples read files under `formats/`, and compares its output with
the `.out` file of the same name. The site's check fails when the page and the
files disagree, so a new example needs a `.out` recording and a place in
`site/scripts/cpp-examples.mjs` and on the page. After a change, write a
recording from the root with `cpp/build/dev/tests/iris-example-read >
cpp/examples/read.out`.

`build_NAME.hpp` is the hand-written spec builder of the format `formats/NAME`,
with `-` in the directory's name spelled `_`, and `build_NAME.cpp` a program
that reads a case with it. `iris-format-builder-driver`, from
`tests/format_builder_driver.cpp`, speaks the driver protocol with the format
name as its first argument and answers with the spec of that builder in place
of the case's own. The `format-builders` test runs the runner with it on each
format directory and fails unless every case passes, as judged with the case's
operation and parameters, and unless every format directory has a builder. By
hand, from the root:

```sh
(cd rust && cargo run --locked -p gecode-iris-conformance -- run --driver "\"$PWD/../cpp/build/dev/tests/iris-format-builder-driver\" jobshop" ../formats/jobshop)
```

`view.sh` is the `iris gen --lang cpp` command the guide shows, and the
site's check compares `view.out` with what the CLI prints.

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
driver, and `memory` reads with one spec on two threads at once, which TSan
checks. The `tsan` test preset sets `TSAN_OPTIONS=halt_on_error=1`, and
both presets allow the slower sanitized driver 300 seconds a case. A build
directory configured before keeps its cache, so add `--fresh` to the first
command to apply the preset to it again. On Linux, use GCC for `tsan`:
Clang links the TSan runtime statically there, and its `operator new`
clashes with the one the `memory` test defines. TSan may also fail at
startup with "unexpected memory mapping" until
`sudo sysctl vm.mmap_rnd_bits=28`.

## Fuzzing

Two libFuzzer targets in `fuzz/` exercise the library under ASan and UBSan:

- `iris-fuzz-parse` parses arbitrary bytes as a reader spec. It renders
  every error, and aborts unless the spec is rejected with
  `E-SPEC-UTF8` exactly when its bytes are not valid UTF-8.
- `iris-fuzz-read` splits its input at the first NUL byte into a reader
  spec and data input, as Rust's `read` target does. It parses the spec,
  then reads and catalogs the input with no parameters, and renders data
  as the driver's JSON and as dzn, and errors as text and as the driver's
  JSON.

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
compiler fails. The Rust seed corpora serve both implementations: write
them once from the repository root with `python3 -I
rust/fuzz/seed-corpus.py`, then fuzz a target from `cpp/`:

```sh
mkdir -p build/fuzz/corpus/parse build/fuzz/artifacts/parse
build/fuzz/fuzz/iris-fuzz-parse build/fuzz/corpus/parse ../rust/fuzz/corpus/parse \
  -dict=fuzz/iris.dict -max_total_time=300 -max_len=8192 -timeout=60 \
  -artifact_prefix=build/fuzz/artifacts/parse/
```

and the same with `read`. New inputs go to the first corpus directory, in
the ignored build directory, so the Rust corpus stays as written.
`fuzz/iris.dict` lists the keywords, types, functions, layouts and
punctuation of the language. Reproduce a failing input with
`build/fuzz/fuzz/iris-fuzz-parse FILE`. Every other build compiles the
targets with `fuzz/replay.cpp` in place of libFuzzer, as
`build/dev/fuzz/iris-fuzz-parse FILE_OR_DIRECTORY...`, which runs them
with any compiler.

The [assurance workflow](../.github/workflows/assurance.yml) fuzzes each
target for an hour twice a week, and runs the comparison below for half an
hour. Each target's corpus is kept in the Actions cache: a job restores the
newest, fuzzes with the seeds as the second directory, merges the first
into an empty directory with `-merge=1`, and saves the result under a new
key. See [rust/fuzz/README.md](../rust/fuzz/README.md#running) for how a
failure is reported.

### Comparing with Rust

`iris-conformance differential` generates cases, runs them through the Rust
driver and this one, and fails on any difference in outcome. Half the cases
are reader specs generated with matching input; the other half mutate the
conformance cases given as roots. Build the Rust driver in release mode and
the sanitized driver, then from `rust/`:

```sh
cargo build --release --locked -p iris-driver -p gecode-iris-conformance
(cd ../cpp && cmake --preset asan && cmake --build --preset asan --target iris-driver)
ASAN_OPTIONS=abort_on_error=1 UBSAN_OPTIONS=print_stacktrace=1:abort_on_error=1 \
  target/release/iris-conformance differential \
  --driver "\"$PWD/target/release/iris-driver\"" \
  --driver "\"$PWD/../cpp/build/asan/iris-driver\"" \
  --duration 600 --jobs 8 --keep /tmp/iris-differential \
  ../conformance/cases/0.1 ../formats
```

`abort_on_error` matters: without it a sanitizer report exits 1, which the
driver protocol reads as a language error. The run prints its seed and its
counts per strategy, operation and outcome. On a disagreement it reduces
the case, writes `original/` and `reduced/` case directories under `--keep`
with the drivers' output in `drivers.txt`, prints the command that replays
the case alone, and exits 1. See
[`rust/iris-conformance/README.md`](../rust/iris-conformance/README.md#differential-runs).

A crash or disagreement that is a bug here is fixed in `src/`, and its
reduced input becomes a conformance case in the right area of
`conformance/cases/0.1`, which must pass with both drivers and
`check-grammar`. A crash that no case can express becomes a replay input.
If the Rust implementation or the Specification is at fault, report it
rather than changing the reader here.

## Performance

[`scripts/cpp-gecode-benchmark.py`](../scripts/cpp-gecode-benchmark.py)
compares reading with this library and with Gecode 6.5.0 on the inputs of
the [Rust benchmark](../rust/README.md#performance): the fixed-seed 100 MB
DIMACS file of `rust/benches/generate-dimacs.py`, and every accepted case of
the format library. Gecode 6.5.0 is a baseline to beat; nothing here asks
the library to match its behaviour.

Both sides do the same timed work in one process: load the reader spec from
its file once, then read each input file, print its summary and destroy its
data. On Gecode's side that is `gecode-instance -summary`; on this side it is
`iris-summary` in `bench/`, which prints the same summary through the public
API (`Spec::load`, `Spec::read`, `Data`). A format case is a few hundred
bytes, so each run names it 1,000 times on the command line and the times
are of 1,000 reads rather than of process startup. The `bench` preset builds
`iris-summary` and `iris-driver` in release mode (`-O3 -DNDEBUG`) in
`build/bench`, and the Gecode reference is the release build of
`scripts/gecode-reference.sh`. Before timing, `iris-driver` and the pinned
Gecode adapter must write the same canonical JSON for each input, and the
two timed commands the same summary.

As for Rust, Hyperfine runs two warm-ups and ten measured runs, and the
table gives medians of all samples. Hyperfine runs the commands with no
shell (`-N`) and records each run's peak resident set size from the
process's resource usage, the figure `/usr/bin/time -l` prints on macOS and
`/usr/bin/time -v` on Linux. Each input gets two rounds, the second with
Gecode first. From the repository root, with Hyperfine 2 on `PATH`:

```sh
python3 -I scripts/cpp-gecode-benchmark.py /tmp/iris-cpp-gecode --max-load 4
```

`--max-load` waits before each round, at most 30 minutes, for a quiet
machine, and reports a round that times at a higher load. See
[scripts/README.md](../scripts/README.md#benchmark-the-c-library-against-gecode)
for the options.

Measured 2026-11-21 on a MacBook Pro (MacBookPro18,4), Apple M1 Max,
10 cores (8 performance, 2 efficiency), 64 GiB RAM, arm64 macOS 27.0.1
(26A434). Apple Clang 21.0.0 for both sides, CMake 4.4.4 for this library,
Python 3.15.1, Hyperfine 2.0.0. Gecode reference pin:
`599f977b7855dba2a1a5f67db1892722372067d3`. Library commit:
`442cae3e56d76666e059e375d003abd43a9e5a99` with the gecode7-007 changes,
which add `iris-summary` and leave `src/` unchanged. The generated input has
4,724,402 clauses and 100,000,054 bytes, SHA-256
`e2d416ac60ce4d1096a48b21e7d04da3026569d269a91b69404f17a229f822bc`, the
input the Rust benchmark recorded.

| Input | Reads | C++ median | Gecode median | C++/Gecode | C++ peak RSS | Gecode peak RSS | C++/Gecode |
|---|---:|---:|---:|---:|---:|---:|---:|
| dimacs-100mb | 1 | 1.149 s | 1.509 s | 0.762 | 531.0 MiB | 401.6 MiB | 1.322 |
| dimacs-cnf/three-variables | 1000 | 26.7 ms | 28.8 ms | 0.926 | 2.7 MiB | 2.3 MiB | 1.179 |
| jobshop/jsplib | 1000 | 38.4 ms | 41.1 ms | 0.934 | 2.9 MiB | 2.5 MiB | 1.174 |
| jobshop/or-library | 1000 | 40.1 ms | 42.8 ms | 0.938 | 2.9 MiB | 2.5 MiB | 1.177 |
| nonogram/five-by-five | 1000 | 41.3 ms | 43.8 ms | 0.942 | 2.8 MiB | 2.4 MiB | 1.156 |
| sudoku/four-by-four | 1000 | 25.7 ms | 28.3 ms | 0.909 | 2.6 MiB | 2.3 MiB | 1.159 |
| tsplib/euc-2d-five | 1000 | 39.0 ms | 44.8 ms | 0.870 | 2.9 MiB | 2.5 MiB | 1.159 |
| tsplib/explicit-five | 1000 | 29.8 ms | 35.1 ms | 0.850 | 2.8 MiB | 2.5 MiB | 1.125 |
| tsptw/three-nodes | 1000 | 29.2 ms | 31.5 ms | 0.930 | 2.8 MiB | 2.3 MiB | 1.181 |

The library is faster than Gecode on every input: by 24% on the DIMACS file
and by 6% to 15% on the format cases. It used more memory: 32% more at peak
on the DIMACS file, and about 0.4 MiB more for a small input, which is the
size of the process before it reads anything. `/usr/bin/time -l` gives
533 MiB and 402 MiB for one DIMACS read, matching Hyperfine. The next
section explains the peak, and the measurement after it shows the library
with the fix.

This table is the second of two complete runs. Every median of the first
lies within 6% of it, every ratio of times within 0.02, and every peak
within 0.1 MiB. Nothing else that
gecode7-007 started ran during either. The machine was in ordinary use: the
1-minute load average was 4.5 to 5.9 at the start of each round of the
recorded run, and other work raised it above 90 at times during the first,
which timed one round at a load of 73 after 30 minutes of waiting. Both
commands of a round run under the same conditions, so the ratios are
steadier than the times. The generated input, Hyperfine exports and
`results.json` stay outside Git; rerun the script to reproduce them.

### Peak memory of a large read

A heap profile of the DIMACS read explains the 531 MiB of the first
measurement. It counted every allocation through a
`std::pmr::memory_resource` handed to `Spec::load`, and the process's
physical footprint (`ri_phys_footprint` of `proc_pid_rusage`, the figure
behind macOS's peak RSS) after each allocation and free of 1 MiB or more.
The data a read needs is 276 MiB:

| Array | Elements | MiB |
|---|---:|---:|
| Input bytes | 100,000,054 | 95.4 |
| Int leaves of `clause` | 14,173,206 | 108.1 |
| Row offsets of `clause` | 4,724,403 | 36.0 |
| Record starts of the `repeat` | 4,724,402 | 36.0 |

The rest of the peak came from growing these arrays by doubling. The file
was read in 64 KiB chunks into a string that doubled up to 128 MiB, and the three arrays doubled to 192, 64 and 64 MiB. Each doubling
copies the array into a block twice the size and frees the old one, and
macOS's allocator went on counting freed large blocks in the footprint: it
reached 226 MiB once the 95 MiB file was read, 420 MiB just before the
leaves' last doubling, and 532 MiB after it, and did not fall when the
read freed its arrays. On Linux, glibc unmaps a freed block of that size
at once, so there only the doubling in progress should count; this was not
measured.

Since then a read allocates each of these arrays once. Reading a file
reserves the file's size, and a `repeat` with a count reserves the arrays
of the names it defines, and its record starts, for the count times what
the first row holds. A count can be larger than the input holds, so a
reservation takes at most one element per two bytes of input left. A
column whose rows differ, or a repeat without a count, still grows by
doubling. The profile then shows four allocations of the sizes above and
a footprint of 277 MiB, which Hyperfine's peak RSS matches.

Gecode 6.5.0 grows its arrays by doubling too, and reads a file through
an `std::ostringstream` and a copy of its string, but stores row lengths as
32-bit integers and builds the offsets of a value only when an expression
indexes it. The profile did not cover Gecode, so its 402 MiB is not split
into parts here.

### Measurement after the fix

Measured again on 2026-11-21 on the same machine with the same tools,
library commit `bdce3c43d420be73809def540ac7f12e5d876fc4` with the
gecode7-024 changes to `src/spec.cpp`, `src/reader.cpp`, `src/data.cpp`
and `src/value.hpp`, and the same generated input:

| Input | Reads | C++ median | Gecode median | C++/Gecode | C++ peak RSS | Gecode peak RSS | C++/Gecode |
|---|---:|---:|---:|---:|---:|---:|---:|
| dimacs-100mb | 1 | 1.154 s | 1.555 s | 0.742 | 277.7 MiB | 403.9 MiB | 0.688 |
| dimacs-cnf/three-variables | 1000 | 26.8 ms | 30.2 ms | 0.886 | 2.7 MiB | 2.3 MiB | 1.168 |
| jobshop/jsplib | 1000 | 38.8 ms | 42.3 ms | 0.918 | 2.9 MiB | 2.5 MiB | 1.162 |
| jobshop/or-library | 1000 | 40.6 ms | 43.8 ms | 0.925 | 2.9 MiB | 2.5 MiB | 1.171 |
| nonogram/five-by-five | 1000 | 42.0 ms | 44.8 ms | 0.937 | 2.7 MiB | 2.4 MiB | 1.136 |
| sudoku/four-by-four | 1000 | 27.3 ms | 30.7 ms | 0.889 | 2.7 MiB | 2.3 MiB | 1.178 |
| tsplib/euc-2d-five | 1000 | 40.1 ms | 46.1 ms | 0.871 | 3.0 MiB | 2.5 MiB | 1.209 |
| tsplib/explicit-five | 1000 | 31.3 ms | 36.3 ms | 0.864 | 2.9 MiB | 2.5 MiB | 1.158 |
| tsptw/three-nodes | 1000 | 29.7 ms | 32.1 ms | 0.928 | 2.8 MiB | 2.3 MiB | 1.200 |

The DIMACS read now peaks at 31% less than Gecode's, and at 52% of the
library's earlier peak; `/usr/bin/time -l` gives 278 MiB. Every ratio of
times is at or below the earlier one, or within its 0.02 of noise, and the
peaks of the format cases are unchanged. The 1-minute load average was 5.2
to 5.7 at the start of each round.

An earlier run of the change looked the file's size up for every file and
raised the format cases' ratios of times by up to 0.074, as each of
their 1,000 reads made one more system call; Hyperfine timed 1,000 reads
of `dimacs-cnf/three-variables` 4.4% slower than before the change. A file
shorter than one 64 KiB chunk now reads without the size, and the same
1,000 reads time within 2% of the library before the change.

## Format and lint

The clang-format output is the style. From the repository root, with the
tools pinned through PyPI:

```sh
git ls-files 'cpp/*.hpp' 'cpp/*.cpp' | xargs uvx clang-format==22.1.8 --dry-run --Werror
git ls-files 'cpp/*.cpp' | xargs uvx clang-tidy==22.1.8 -p cpp/build/dev --quiet
```

Replace `--dry-run --Werror` with `-i` to rewrite the files. clang-tidy reads
`cpp/build/dev/compile_commands.json`, so build the `dev` preset first. On
macOS, run `export SDKROOT="$(xcrun --show-sdk-path)"` first, so that the
clang-tidy wheel finds the standard library headers. `.clang-tidy` treats
every warning as an error and states why each dropped check is dropped.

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
The container runs all four conformance tests too. The cases in
[`libstdcxx-skips.txt`](../conformance/adapters/gecode/libstdcxx-skips.txt),
which the Gecode reference reads or prints wrongly with libstdc++, must pass
there as they do with libc++.

## Continuous integration

[`.github/workflows/cpp.yml`](../.github/workflows/cpp.yml) runs on changes
to `cpp/`, `conformance/`, `formats/`, `rust/` and the workflow. It builds
the `dev` preset and runs `ctest`, including the four conformance tests,
with GCC 14 and Clang 20 on Ubuntu 24.04, Apple Clang on macOS, and MSVC on
Windows; runs the `asan` preset with Clang 20 and the `tsan` preset with
GCC 14 on Ubuntu, where the Apple Clang, MSVC and sanitizer jobs name
clang-format 22.1.8 so that `ctest` runs `builder-round-trip`;
runs the builder round trip and the generated views with GCC 14 and Clang
20, with clang-format and clang-tidy 22.1.8;
builds the `shared` preset and runs its `ctest` with GCC 14 on Ubuntu,
Apple Clang on macOS and MSVC on Windows;
follows the recipe of [Packaging](#packaging) in an `ubuntu:24.04`
container with only the compiler, Ubuntu's CMake, Ninja and pkg-config,
and no Rust, as a static and as a shared library;
runs each fuzz target for two minutes with Clang 20; compares the Rust
driver with the `asan` driver for five minutes, seeded with the run's ID;
and checks the formatting, runs clang-tidy as above and builds `iris-docs`. A failing fuzz or
differential job uploads its failing inputs or reproducers. CMake 4.4.4 and Ninja
come from PyPI through uv. For a `cpp-vVERSION` tag,
[`.github/workflows/cpp-release.yml`](../.github/workflows/cpp-release.yml)
runs this workflow, builds and checks the source archive, and creates the
GitHub release (see [Install and use](#install-and-use)).

## Layout

- `include/iris/`: the public headers. `iris.hpp` includes `spec.hpp`,
  `data.hpp`, `handle.hpp`, `params.hpp` and `error.hpp`; `build.hpp`, the
  spec builder, is included on its own. `export.hpp` holds the macros that
  mark the interface a shared library exports. None depends on Gecode.
- `CHANGELOG.md`: the changes of each release.
- `Doxyfile`: the settings of the API reference.
- `cmake/`: the templates of the package's `iris-config.cmake` and of the
  pkg-config file `iris.pc`.
- `src/`: the library. `lexer.cpp`, `parser.cpp` and `resolve.cpp` port
  Gecode's lexer, parser and name resolution; `ast.hpp` ports `impl.hpp`.
  `reader.cpp` ports `reader.cpp`, the interpreter that reads input;
  `eval.cpp` and `eval.hpp` port the expression evaluator and checks, and
  `input.hpp` the input cursor. `memory.hpp` holds the allocation hook:
  the allocator of the library's containers and the scope that selects
  its resource. `value.hpp` and `data.cpp` port the values
  of `impl.hpp` and `data.cpp`, and `dzn.cpp` the dzn output of
  `data.cpp`. `budget.hpp` holds the work budgets of Specification chapter
  10. `text.cpp` checks UTF-8, and `numbers.cpp` converts number literals.
  The entry points in `spec.cpp` round to nearest whatever the caller's
  rounding mode, and `dzn.cpp` spells floats with integer arithmetic.
  `builder/` is the spec builder: `state.hpp` and `state.cpp` hold the
  statements a builder records and the checks made as they are written,
  `builder.cpp` holds the statement methods and maps each emitted line to
  a call site, `check.cpp` runs the checks made at `build()`, and
  `print.cpp` prints the text. `call_sites.hpp` and `call_sites.cpp` hold
  the table of call sites that a built spec keeps and the access that
  attaches it and records the statement an error belongs to.
- `driver/`: `iris-driver`, the conformance driver. It speaks the protocol
  in [`conformance/README.md`](../conformance/README.md). `driver.cpp` answers
  a request with the spec that a loader gives, and `main.cpp` loads the
  request's spec file.
- `bench/`: `iris-summary`, which reads files with a spec and prints the
  summary of `gecode-instance -summary`, for the benchmark against Gecode
  (see [Performance](#performance)).
- `fuzz/`: the libFuzzer targets `parse.cpp` and `read.cpp`, the
  dictionary `iris.dict`, and `replay.cpp`, which runs a target without
  libFuzzer.
- `examples/`: the guide's examples and their recorded output, including a
  spec builder for each format.
- `tests/`: the API, builder, budget and memory tests; `compile_fail/`,
  the programs the builder must reject; `conformance.cmake`, which
  selects the cases of one operation and runs them in batches;
  `runner.cmake`, the runner command that it and `format-builders.cmake`
  use; `example.cmake`, which runs an example and compares its output;
  `cpp-programs.cmake`, which runs the builder round trip and the generated
  views of `rust/`; `format_builder_driver.cpp` and `format-builders.cmake`,
  which read the format cases through the format builders;
  `gecode_examples/`, the instance reading of Gecode's examples ported to
  the library, with their tests and views, and `gecode-example-views.cmake`,
  which compares the views with `iris gen`;
  `no-gecode.cmake`; `exported-types.cmake`, which checks the exception
  types a shared library exports; `consumer/`, a project that uses the
  library; and `consumer-install.cmake`, which installs the build, checks
  the license and `iris.pc`, and builds `consumer/main.cpp` through
  pkg-config.
