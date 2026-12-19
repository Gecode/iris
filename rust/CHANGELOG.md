# Rust changelog

## Unreleased

### Breaking changes

- gecode-iris-core reads `instances [count] [key path] { ... }` of Iris 1.0.
  `Spec::catalog` and `Spec::catalog_path` return a `Catalog` of
  `CatalogEntry` values, each with its zero-based `index`, its `key` (an
  `InstanceKey`) and its first failed check as `rejection`, in place of a
  `Data`. The new `Spec::read_instance` reads the instance a `Selector`
  picks, by index or by typed key, and `Spec::read_all`,
  `Spec::read_all_with_options` and `Spec::read_all_path` return every
  instance as `Instances`. `Error::instance` names the instance an error was
  found in. iris-driver takes `read_all` and `--selector`, and `iris list`
  prints zero-based indices and keys.

- `gecode_iris_cli::protocol::PARSE_SUCCESS` is replaced by `parse_success()`,
  which returns the same JSON bytes using the supported language version.
  Call the function instead of copying the constant.

- An entry that an `if` defines on every path through it is required in
  gecode-iris-sema's output entries (`possibly_absent` is `false`), and so in
  the handles of `iris gen` in every language and of `gecode_iris::iris!`.
  A branch defines a name when its condition proves `defined(x)` through
  `!`, `&&`, `||` and parentheses, or when its body defines the name on every
  path; any other condition proves nothing. After
  `if !defined(x) {let x = 0}`, or `if c {let x = 1} else {let x = 2}`, `x`
  has a `Required` handle where it had a `Maybe` one. To migrate, read such
  an entry without unwrapping an `Option`.
- `gecode_iris::iris!` now expands to a value with a `spec` field, the `Spec`,
  and one field per typed handle: the handles that `iris gen --lang rust`
  prints for the spec, with the same names, types and depths. An entry named
  `spec` is the field `spec_2`. To migrate, replace `iris!(...)` with
  `iris!(...).spec` where a `Spec` is needed, or read through the handles:
  `data.get(value.n)` in place of `data.int("n")?`.
- gecode-iris-syntax's `SyntaxNode`, `SyntaxToken` and `SyntaxElement` are
  now types of the crate instead of aliases of rowan's, so that a node kept
  after its `Parse` no longer overflows the stack when it frees a deep tree.
  Each node, token and text keeps its `SyntaxTree`, and the last owner of a
  tree deeper than 256 levels frees it without recursion. `SyntaxElement` is
  an enum with `Node` and `Token` variants, `SyntaxNode::text` returns the
  crate's `SyntaxText`, and the iterators of nodes and tokens are named types
  of the crate that keep the tree too: `ancestors` and `parent_ancestors`
  return `Ancestors`, `children` returns `Children`, `children_with_tokens`
  returns `ChildrenWithTokens`, `descendants` returns `Descendants`,
  `descendants_with_tokens` returns `DescendantsWithTokens`, and `preorder`
  and `preorder_with_tokens` return `Preorder` and `PreorderWithTokens`. The
  read-only navigation that the Iris crates use remains, with the same names;
  rowan's access to green nodes, `clone_subtree`, the mutable-tree methods,
  `siblings`, `token_at_offset` and `covering_element` are gone. To migrate, replace
  `rowan::NodeOrToken::Node` and `Token` with `SyntaxElement::Node` and
  `Token`.

### Library

- `Spec::read_path` and `Spec::catalog_path` name the file when it cannot be
  read. They report the new `HostError::File { path, error }`, whose message
  starts with the path and whose `error` is the operating system's
  `std::io::Error`, unchanged; they used to report `HostError::Io`, so code
  that matches `HostError::Io` for these calls also needs `HostError::File`.
  `HostError` implements `source()` for both variants.
- Error excerpts follow one policy, `gecode_iris_syntax::Excerpt`, for read
  errors and reader-spec errors alike: at most the first 100 bytes of the
  line, cut at a character boundary, with tabs expanded to stops every 8
  cells and other control characters escaped. The caret goes under the
  character at the reported column, also when the column falls inside that
  character, counting a character whose East_Asian_Width is W or F in
  Unicode 17.0.0 as two cells, or under the `...` when the column lies past
  the cut. `Error::caret` returns the caret's offset in cells, and the
  language server's sample diagnostics place their caret by it. A read
  error used to show a tab as `\t` and pad the caret with one space per byte
  of the column, so an error at column 1,000,000 printed a million spaces.
  Reported columns still count bytes.
- An error message quotes at most the first 100 bytes of each input token or
  value, reader-spec token, name, pattern, literal and check text it names,
  followed by `...` when cut (`gecode_iris_syntax::shown_text` and
  `SHOWN_BYTES`), and lists at most six record fields or repeat terminators,
  so its text, its JSON, a language server diagnostic and a catalog's summary
  of a rejection have a bounded length whatever the input's or reader spec's.
- Fix gecode-iris-syntax's `format` and `format_range` taking time
  exponential in the nesting depth on nested index expressions, and on array
  dimensions that hold them, that still overflow the line after wrapping. A
  wrapped subscript or dimension that still overflows on its own lines now
  keeps its breaks, two columns deeper, instead of being laid out again, so
  output can differ for such expressions at narrow widths. No reader spec in
  the repository changes.
- Fix `Data::write_dzn` and `Data::to_dzn` for entry names that a host gave
  and that are not identifiers: such a name, like `a b`, was written bare,
  which is not valid dzn. It is now quoted, and a name that MiniZinc cannot
  quote (empty, or with an apostrophe, line feed, carriage return, or NUL)
  fails with `io::ErrorKind::InvalidInput` before anything is written. Read
  data is unchanged.
- Add Python, C++, Java, Kotlin and TypeScript printers to
  `gecode_iris_gen::view_code`, so that `Language::has_view` is true for every
  language. `view_code` takes the `Parse` beside the `Analysis`, since the C++
  header's namespace is named after the spec's origin.
- Add `gecode_iris_gen::rust_view`, `RustView` and `RustHandle`: the
  declarations that `view_code` prints for Rust, as data. gecode-iris-macros
  now depends on gecode-iris-gen, which is published before it.

- Add `SemanticModel::output_entries` and `OutputEntry` to gecode-iris-sema: each
  output entry's depth, value type, possible absence and definitions.
- Add `gecode_iris_gen::view` and `view_code`, which turn a reader spec into a
  list of typed handles and print it, with a Rust printer.
- In gecode-iris-build, a `param` whose default is a bare handle of depth 0,
  outside every repeat, keeps depth 0, so its handle has the type that
  `iris gen` gives. Before, its handle had `DynDepth`. Literal and
  scalar-expression defaults already kept the scope's depth. The choice is
  the new `ParamShape` trait and its `ParamDepth`; `ExprShape` is unchanged.
- Add `Host::ex` to gecode-iris-build, so that a host constant can bound a range
  beside another expression: `lit(0)..=gecode::INT_MAX.ex()`.
- Add `Error::owner` to gecode-iris-core: where the statement an error belongs
  to starts, so that a host can find its call site as `CallSites::locate` does.
- Add a hand-written spec builder for each format in the format library, as
  gecode-iris examples. A test reads every case of each format through its
  builder and judges the result as the conformance runner does.
- Fix gecode-iris-build printing a capture whose type uses a record or a
  comprehension: the builder panicked, or omitted the repeat's `each` or `as`
  name. Such a type now names them like any other expression.
- Add a Python backend to gecode-iris-gen, `Language::Python`, whose programs
  use `gecode_iris.build` and pass `ruff format`, `ruff check` and ty
  unchanged, and a test that round-trips every accepted corpus spec through it.
- Add `Language::has_view` and `ViewError`. `view_code` returns a `ViewError`:
  the spec's first error, or `ViewError::NoPrinter` for a language without a
  view printer. Every language now has one.
- Add a C++ backend to gecode-iris-gen, `Language::Cpp`, whose programs use
  `<iris/build.hpp>`, compile without warnings under the flags of `cpp/`, and
  pass clang-format and clang-tidy 22.1.8 unchanged, and a test that
  round-trips every accepted corpus spec through it.
- Add a Java backend to gecode-iris-gen, `Language::Java`, whose programs use
  `dev.gecode.iris.build`, compile without warnings under the flags of `java/`,
  Error Prone and NullAway included, and pass google-java-format unchanged, and
  a test that round-trips every accepted corpus spec through it.
- Add a Kotlin backend to gecode-iris-gen, `Language::Kotlin`, whose programs
  use `dev.gecode.iris.kotlin.build`, compile without warnings under the flags
  of `java/` and pass ktfmt in kotlinlang style unchanged, and a test that
  round-trips every accepted corpus spec through it.
- Add a TypeScript backend to gecode-iris-gen, `Language::TypeScript`, whose
  programs use `gecode-iris/build` and pass oxfmt, oxlint with
  `--type-aware --deny-warnings` and strict tsc unchanged, and a test that
  round-trips every accepted corpus spec through it.

- Read-time type errors name the types they found, and point at the
  reader-spec text they are about: `'+' needs integers, found int and float`,
  `'<' compares numbers, found string and int`, `array index must be an
  integer, found float`, `'size' needs an array, found int`, `the bounds of
  a range must be integers, found float`, and likewise for offsets, array
  sizes, repeat and line counts, index bases, matrix layouts, list
  terminators and pattern references. Unary `-` on a
  string or array reports `'-' needs a number, found string`, since it also
  accepts floats. The new `Error::spec_focus` returns the operator, call or
  index expression such an error is about, and `Error::with_spec` writes the
  error with an excerpt of the reader spec under the reader-spec location,
  the caret under `spec_focus` or else the start of `spec_span`;
  gecode-iris-sema's new `render_excerpt` writes that excerpt as
  `render_error` does.
- A misspelled name gets a suggestion when a known one is close:
  `unknown type 'wrd' (did you mean 'word'?)`, `unknown function 'smu' (did
  you mean 'sum'?)`, `unknown statement 'reapeat' (did you mean 'repeat'?)`,
  and `'cuont' is not defined yet (did you mean 'count'?)` when no statement
  of the spec defines `cuont`. Close means at most one edit for every three
  bytes of the name, where an edit inserts, deletes, replaces or swaps
  adjacent bytes (gecode-iris-syntax's new `closest_name`); equally close
  names give the one that sorts first, and with more than
  `SUGGESTION_CANDIDATES` (1,024) names to choose among there is no
  suggestion, so the result does not depend on their order and the search
  costs a bounded amount. Error codes and locations are unchanged.
- The range of `E-SPEC-UNKNOWN-TYPE`, and so its excerpt, its `spec_span` and
  its language server diagnostic, covers the unknown type name. Its reported
  line stays the line of the token after the name, where Gecode 6.5.0
  reports it, so `x: wrd` followed by a blank line and `y: int` still
  reports line 3.

### CLI

- `iris read` and `iris list` name the input file they cannot read, as in
  `input.txt: No such file or directory (os error 2)`.
- `iris check`, `read`, `list` and `gen` end the first line of a diagnostic
  with the error code, as in `input.txt:2:3: expected an int in -3..3, found '4'
  [E-EXPECTED-VALUE]` (one line in the output). Scripts that match the whole
  first line need updating; the rest of the text is unchanged.
- Add `--error-format json` to `iris check`, `read` and `list`, which prints
  an Iris error as the canonical error document of `spec/schema`, the one the
  conformance driver writes, on one line of standard error. Failures without
  a code, such as an unreadable file, stay text. `--error-format human` is the
  default. Exit statuses are unchanged: 0 for success, 1 for a failure, 2 for
  a usage error.
- `iris read` and `iris list` show a reader-spec error with the excerpt and
  caret that `iris check` shows. A read-time error also shows the reader spec
  under its `spec:` line, with the caret under the statement or under the
  operator, call, index or other expression that the error is about.
- Add `iris gen --lang rust SPEC`, which prints a module of declared handles of
  a text spec, of the types the spec builder returns. A name without one value
  type and depth gets a `DynField`. No handle is named `spec`, the field of
  `iris!` that holds the `Spec`, so an entry `spec` is `spec_2`.
- Add `iris gen builder --lang python SPEC`, which prints a Python builder
  program.
- Add `iris gen --lang python SPEC`, which prints a Python module of handles
  declared with `gecode_iris.build.declared`, of the types the Python spec
  builder returns. Identifiers follow the builder program's rules without a
  leading underscore, and a depth above 8 gets an `ib.DynField`.
- Add `iris gen builder --lang cpp SPEC`, which prints a C++ builder program.
- Add `iris gen --lang cpp SPEC`, which prints a C++ header of
  `inline constexpr` handles of the types the C++ spec builder returns, in a
  namespace named after the spec's file, laid out as clang-format 22.1.8
  writes them. Every depth gets a typed handle.
- Add `iris gen builder --lang java SPEC`, which prints a Java builder program.
- Add `iris gen builder --lang kotlin SPEC`, which prints a Kotlin builder
  program.
- Add `iris gen --lang java SPEC`, which prints a Java class of
  `public static final` handles of the types the Java spec builder returns,
  named after the spec's file in upper camel case, without a package, laid out
  as google-java-format writes it. Above depth 3 a handle reads a `Value`.
  The types of `java.lang` are qualified, so that classes of the same name in
  the user's package cannot take their place.
- Add `iris gen --lang kotlin SPEC`, which prints a Kotlin object of the same
  handles, laid out as ktfmt writes it in kotlinlang style. It imports the
  standard library types it names, for the same reason.
- Add `iris gen builder --lang typescript SPEC`, which prints a TypeScript
  builder program.
- Add `iris gen --lang typescript SPEC`, which prints a TypeScript module of
  object literals typed as the `Handle` of `gecode-iris`, the types the
  TypeScript spec builder returns, laid out as oxfmt writes it. It imports
  only the `Handle` type, and an entry named `then` gets the identifier
  `then2`.
- The release archives include `THIRD-PARTY-NOTICES.txt`, with the licences
  of the crates compiled into `iris`.
- `iris check`, `read`, `list`, `gen` and `gen builder` read standard input
  for the operand `-`, which may be the reader spec or one input, at most once
  per command. Diagnostics and output name it `<stdin>`, or the path that the
  new `--stdin-filepath PATH` gives, as for `iris fmt`.
- Add `iris completions SHELL`, which prints a completion script for bash,
  zsh, fish, PowerShell or Elvish, and `iris man-pages DIR`, which writes a man
  page for `iris` and each of its commands. The release archives include the
  bash, zsh and fish completions and the man pages in `share/`.
- Add `--counts-json PATH` to `iris conformance` and `iris-conformance run`,
  which writes the run's passed, failed, exempted and skipped cases by
  operation and area as JSON, with the roots, the driver ID and a digest of
  the case set (see `conformance/results/README.md`). gecode-iris-conformance
  adds `run_with_counts`, which returns the report with these `Counts`. Cases
  that `--skip` selects are now loaded like the others, so an invalid one
  stops the run.

## 0.1.0 - 2026-11-06

### Library

- Add the `gecode-iris-gen` crate, which generates spec builder programs
  from reader specs, with a Rust backend. `iris gen builder --lang rust SPEC`
  prints one.
- Add `iris-conformance compare`, which compares two reader specs as syntax
  trees, and a test that round-trips every accepted reader spec of the
  conformance cases and format library through the Rust builder.
- Add the unpublished `iris-wasm` browser boundary for reading, checking and
  formatting, with exact integer table values and bounded output previews.
- Add streaming `Data::write_json`; preserve `to_json` and its canonical bytes.
- Add validated column constructors and views to gecode-iris-core: `Value::from_ints`,
  `from_floats` and `from_strings`, `Value::leaves` and `levels`, `Entry::new`,
  and `Data::from_entries`, which return `ColumnError` for malformed columns or
  duplicate names.
- Add the unpublished `iris-js` crate, the WebAssembly boundary of the
  TypeScript package, with a parsed-spec handle and a binary data transfer.
- Share source diagnostic and formatter rendering through `gecode-iris-sema`, keeping
  `gecode_iris_cli::render_error` available as a re-export.
- Add `gecode_iris::iris!`, which checks an inline or file reader spec at
  compile time, reports its first error as a compile error with the code and
  the `iris check` text, and expands to a `Spec`. The new `gecode-iris-macros` crate
  implements it without depending on `gecode-iris-core`.
- Add `gecode_iris::build`, the spec builder of the new `gecode-iris-build` crate. It
  builds any Iris 0.1 reader spec from typed handles, prints deterministic text
  and parses it with `Spec::parse`; `pattern!` writes line patterns.
- Point builder errors at the caller's code. Every statement of
  `gecode_iris::build` records its call site with `#[track_caller]`, and
  `BuildError` shows the language code and message, the line of emitted text and
  the call site. `Error::call_site` gives the call site of a failure while
  reading a built spec, through the new `CallSites` map; a spec parsed from text
  has none, and its errors are unchanged.
- Add typed access: `Data::get` and `Data::try_get` read through a `Handle`, and
  `ValueRef` gains `as_floats`, `as_strs`, `len`, `is_empty`, `get`, `row` and
  `rows`. `Spec::source` returns the text of a spec, and `Params::set` accepts a
  handle and a formatted value.

- Implement Iris 0.1 parsing, name resolution, type and shape analysis, reading,
  and expression evaluation, including arrays, repeats, line patterns,
  sections, checks over records, parameters, instances, and catalogs.
- Provide a lossless, error-tolerant syntax tree and source diagnostics with
  stable error codes, input locations, and record paths for failed checks.
- Expose the reader through `gecode-iris`, with columnar data, zero-copy row
  slices, canonical JSON, and MiniZinc dzn output.
- Enforce language work budgets and support host limits and cancellation;
  distinguish language diagnostics, host failures, and invalid data access.

### CLI and language server

- Add `iris check`, `read`, `list`, and `conformance`, with summary, JSON, and
  dzn output, parameters, instance selection, and documented exit statuses.
- Add `iris fmt` with EditorConfig line widths, recursive directory formatting,
  standard input, check mode, and unified diffs.
- Add `iris lsp` with diagnostics, definition and reference navigation, rename,
  hover, completion, inlay hints, symbols, folding, semantic tokens, document
  and range formatting, and live reading of sample files.

### Conformance, performance, and distribution

- Provide an independent conformance runner and the Rust `iris-driver`; pass
  the full Iris 0.1 suite and format cases, alongside pinned Gecode checks in CI.
- Add parser and reader fuzzing, formatter equivalence checks, and benchmarks.
  Meet the pinned Gecode reference's speed on the documented 100 MB DIMACS
  comparison.
- Prepare cargo-dist CLI archives and installers for Linux, macOS, and Windows
  under `rust-v` tags. Homebrew publication remains disabled.
- Prepare the ten `gecode-iris` crates for crates.io, with metadata, versioned
  internal dependencies and the license text. `iris-driver`, `iris-wasm`,
  `iris-js` and the fuzz crate stay unpublished. Set the minimum supported Rust
  version to 1.88 and document API stability.
