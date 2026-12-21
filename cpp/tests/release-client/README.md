# C++ release client

The release check of the C++ API: `main.cpp` is a client written by hand
against the reading, data, error, narrowing and view interfaces, as a user
of the installed package writes one. It includes `<iris/iris.hpp>` and four
views, and nothing of the spec builder or of `iris::detail`.

The views are generated fresh for each run, so a change of the generator
that renames or retypes a handle fails here. Every handle name, value type,
depth and presence the client relies on is written out in a `static_assert`.

## Files

- `main.cpp`: the client. Its one argument is the directory of the specs
  and inputs.
- `CMakeLists.txt`: a project of its own that finds the installed package
  with `find_package(iris 0.1)`, builds with C++23, takes the views from the
  directory that `IRIS_RELEASE_VIEWS` names, and runs clang-tidy as it
  compiles when `IRIS_CLANG_TIDY` names clang-tidy 22.1.8. With another
  version, configuring says that it skips clang-tidy, since another
  version's checks differ.
- `specs/`: the fixed reader specs `jobshop.iris` and `suite.iris`, the
  library declaration `gecode.iris-library` that bounds them, and the inputs
  `jobs.txt`, `wide.txt` and `suite.txt`. They are those of the Rust release
  client in `rust/gecode-iris/tests/release-client`. The QAPLIB and WCNF
  readers come from `formats/`.

## What it checks

- Preparation with the library declaration and with an equal typed table,
  and the errors of a missing library, a missing member and a malformed
  declaration, with their spans.
- The job shop through the handles of its view, through dynamic records and
  through a projection, which agree, and checked narrowing through handles.
- Results that outlive a later read and the spec that read them, and a
  narrowing error with the path `jobs[1].steps[0].duration`.
- A keyed file: selection by key and by index, `E-CALL-SELECTION` for a key
  that no instance has, `E-CALL-SELECTOR` for a key of the other kind, the
  rejected instance with its path and spans, `read_all`, the catalog and
  the canonical JSON documents.
- A missing input file, which throws `std::system_error`, and the caller's
  maximum of work, `ReadOptions::max_work`, which throws `ResourceStop`.
- One spec read on four threads.
- WCNF: exact bigints, a field that one arm of a choice lacks, and a handle
  whose depth is left to the data. QAPLIB: a matrix keeps its shape.

## Running it

`ctest --preset dev -R release-client` in `cpp/` runs it: the test
`release-client-views` generates the views with the `iris` CLI through
Cargo into `build/dev/tests/release-client/views`, copies the specs beside
them and checks that the views include `<iris/handle.hpp>` alone; the test
`release-client` then builds the client against the copy that
`consumer-install` installs, and runs it. Both need Cargo and the
conformance tests, so the packager recipe leaves them out.

Until publication, update the client with each intentional change of the
API it uses, and record the change in `cpp/CHANGELOG.md`.
