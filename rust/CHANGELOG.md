# Rust changelog

## Unreleased

### Breaking changes

- The parser follows the line break rule of the Specification. A break stands
  after `{`, a comma, a binary operator, the `:` or `=` of a declaration and
  the `|` between labels, anywhere inside `(...)` and `[...]`, and before a
  check's message or the body of an `after` arm. A break anywhere else is an
  `E-SOURCE-SYNTAX` error at the end of its line or ends the statement, so
  `x = 1` and a line `- 2` are no longer one expression. `iris fmt` breaks
  only there: options, the strings of `comment`, `then` and `else` stay on the
  line of their statement, which can exceed the width.
- A failed check on a computed field names the field in its path. An empty
  final `rest` needs no blank before it. A portable library cannot declare a
  constant with a reserved name (`E-LIBRARY-CONSTANT`). A comparison is no
  longer accepted as the bound of a range.
- The span of an `E-SOURCE-NUMBER` error for a float literal includes its sign,
  as for an integer: `x = -1e309` is reported at the `-`.
- A string that holds NUL fails dzn export with the new code
  `E-EXPORT-VALUE` at its path; it used to be written as `\x00`, where
  MiniZinc ends the string.
- A key path of `instances` and the location of a check cannot be `true` or
  `false` (`E-SOURCE-NAME`), and a call there is a syntax error at its
  bracket.
- `true` and `false` are literals where an expression can start, so a call, a
  field, a subscript or an `in` after one is a syntax error, and so is one
  alone where a reader is expected. `layout` takes a path, so another
  expression there is a syntax error too. Each error is at the first token
  that cannot continue, also when an option word such as `layout` or a bound
  comes before a `:` or `=`.
- The first forbidden character of a reader spec is reported, where NUL used
  to win, and a vertical tab, form feed or lone CR in a string is one too.
- Without `after` a section arm, and the payload of a keyed arm, takes any
  reader that `line` accepts, so `xs: "X" [] int` reads the rest of the label's
  line. A `line` or a dense `keyed` there is an error, and only a scalar has a
  `default`. A matrix element and a parameter take a scalar reader; another
  reader there is a syntax error at its first token, and so is the token after
  an `after` without a label.
- A colon in a pattern matches blanks beside it only where the pattern has
  them: `line "a:{x:int}"` no longer reads `a : 5`, which `"a : {x:int}"`
  does. A section label still allows blanks on both sides of a colon.
- A record starts at the first token that it reads, an array or matrix at its
  first element that has input, and a row of a matrix at its first such cell.
  A failed check without a better witness points there.
- A library cannot have a reserved word or `_` as its name, nor a constant the
  name `_`. An invalid library is reported after the syntax errors of the
  reader spec and before its other errors. A tag cannot be `_`.
- The `at` path of a check does not know what the condition tests, so
  `check x is a at x.w` is a type error where the arms differ on `w`.
- A name that denotes no scalar reader is the span of the type error where a
  matrix element or a parameter needs one.
- The context of a failed check lists each input value that a computed
  subscript of the witness uses, so `check xs[n - 1] > 5` names `n`, also for
  a witness that `size` selects. A local value adds the input value it selects,
  and a local bool keeps the context of its condition unless it is compared.
- A subscript of a value that is no array is reported before an error inside
  the brackets, so `n[missing]` is a type error for an int `n`.
- `row = m[1]` keeps the path `m[1]` in a failed `check size(row)`.
- The error of an earlier statement of a reader spec comes before one that a
  later statement puts into the definition of a named reader, such as a nested
  line, whatever kind the errors are.
- `true` as a layout path or before a subscript in a path is an unknown name,
  and a boolean constant of a library as a check's location is a type error.
- An instance key may be an exact decimal, whose key is the int in units.

- gecode-iris names no type of a parser library or of an implementation crate
  that it does not re-export, and its options and schemas can grow:
  - `ReadOptions` is `#[non_exhaustive]`, with the chaining setters `max_work`
    and `cancellation`. To migrate, replace `ReadOptions { max_work: Some(n),
    ..ReadOptions::default() }` with `ReadOptions::default().max_work(n)`.
  - `record::Schema` and `LanguageVersion` are `#[non_exhaustive]`. To
    migrate, add a wildcard arm.
  - `Error::spec_span` and `Error::spec_focus` return
    `Option<std::ops::Range<usize>>` and `Error::owner` returns
    `Option<usize>`, in place of rowan's `TextRange` and `TextSize`.
    `Library::namespace_range` and `Library::constant_range` return
    `Range<usize>` too.
  - `ErrorCode` is an opaque type rather than an enum over the codes of
    gecode-iris-sema. To migrate, compare `error.code.as_str()` with the
    code's text.
  - `Library::parse` and `Library::new` return the new `LibraryError`, with
    `code()` and `message()`. It converts into `Error` and `Failure`.
  - `UnsupportedLanguageVersion`, the error of parsing a `LanguageVersion`, is
    re-exported.
- The new `display_path` displays the whole path of an `Error` or a
  `NarrowingError`, as in `jobs[1].steps[0].duration`.
- The 0.1 entry API of `Data` is gone: `Data::from_entries`, `entries`,
  `value`, `int` and `ints`, and the types `Value`, `ValueRef`, `Entry`,
  `Leaves` and `ColumnError`. `Data::record` returns `&RecordData` in place of
  an `Option`, and `Data` has no `Default`. To migrate, read through
  `data.record().root()` or a handle, and drop the `unwrap` after `record()`.
- `Failure::Unsupported`, `UnsupportedFeature` and `AccessError::Unsupported`
  are gone, since the reader supports the whole language.
- gecode-iris-sema's `ErrorCode` and gecode-iris-syntax's `DiagnosticCode` are
  `#[non_exhaustive]`, since later language versions add codes.

- `gecode_iris_core::handle::check` takes the tags of the choice arms that
  define the field, and checks the value type and depth in those arms alone.
  To migrate, pass `&[]` for a handle that must fit every arm.

- gecode-iris-syntax no longer has the names of Iris 0.1 forms that its parser
  never gives: `SyntaxKind::{List, Find, Index, Repeat, Each, Offset,
  Terminators, If, CurrentValue, Ellipsis, HostConstant, Power,
  AlphabetOption}`, `ParseCheckKind::{ReadForm, Offset}` and
  `DiagnosticCode::Placement`. To migrate, delete the match arms for them.

- Plumbing of the builder and the CLI is hidden from the documentation and
  outside the API contract: `Spec::with_call_sites`, `Spec::call_sites`,
  `CallSites`, the `summary` module and `Error::from_spec`. `Debug` on
  `Column` and `Rows` shows their values, so it requires `Debug` of the value
  views, and `RecordRef`'s `Debug` writes the record as JSON.

- Generated Rust views and `iris!` import their handle types from the new
  `gecode_iris::handle` module, which holds core's handle markers and the
  `Field` type that `gecode_iris::build` re-exports. Code that names
  `gecode_iris::build::Field` still compiles.

- Language contract, apart from the API: gecode-iris-syntax's
  `LanguageVersion` has the one variant `V1_0` in place of `V0_1`, and
  `LanguageVersion::SUPPORTED.as_str()` is `"1.0"`. To migrate, name
  `LanguageVersion::V1_0` or `LanguageVersion::SUPPORTED`.

- gecode-iris-core finishes the Iris 1.0 reader: libraries, parameters and
  record dzn export, so every draft case passes and `conformance/gaps/rust.json`
  is empty. `Data::to_dzn` now returns `Result<String, Error>` and
  `Data::write_dzn` returns `Result<(), Failure>`, with an I/O failure as
  `HostError::Io`; both used to return `io::Result`. Read data renders the
  translation of the Specification's dzn section, planned from the result
  schema before anything is rendered: top-level native values, `_offsets`
  with one column per field (or `_values`) for a nested repetition,
  `array2d` for a scalar matrix, a tuple record for a record of scalars,
  `<>` for absence, `(tag: "arm", ...)` for a choice whose arms hold
  scalars, a bigint as a string of its digits and a float through the
  shortest round-trip formatter with a decimal point and a fractional
  digit, so negative zero is `-0.0` and 10^300 is `1.0e+300`. Any other
  shape, an empty record and a top-level record that is not a record of
  scalars included, fails with `E-EXPORT-SCHEMA`, and a reserved, invalid or colliding name with
  `E-EXPORT-NAME`, both at the first such path, with class `export`, null
  spans and nothing written. The new `Data::to_dzn_with_options`
  renders under the read's `ReadOptions`, continuing the work budget the
  read left, one unit per value, and stops with `HostError::ResourceLimit`
  or `HostError::Cancelled`; iris-driver and `iris read --dzn` render
  under their read limits. To migrate, handle a `gecode_iris::Error` from
  `to_dzn` and a `Failure` from `write_dzn`.

- gecode-iris-build builds Iris 1.0 reader specs, and `iris gen builder
  --lang rust`, `iris gen --lang rust` and `gecode_iris::iris!` generate
  1.0 builders, views and handles. Statements read like the text:
  `b.field("jobs").each(n).line().block(|s| ...)` is `jobs: [n] line { ... }`,
  with `read`, `each_as`, `open`, `until_number`, `until_blank`, `keyed`,
  `choice`, `if_`, `sections(...).arms(...)` with `arm` and `discard`,
  `instances`, `let_` (a `Local`, which has no field handle), `compute`,
  `compute_as`, `capture`, `check`, `check_at` and `required`. A
  `Field<V, D, O>` is named by its result path, its depth is the number of
  arrays the path crosses, and its presence comes from the success schema of
  the built spec, so `b.required(field)` asserts presence. `build()` checks
  every handle the builder returned against that schema and reports one that
  does not fit at the call that made it: `BuildErrorKind::Presence` for a
  required handle of an optional field and the new `BuildErrorKind::Handle`
  for another value type or depth, such as `compute("copy", xs_x)` where
  `compute_as::<D1, Required, _>` gives the projection its arrays. A typed
  read through a choice fits every arm that has the field, and a field the
  selected arm lacks is absent. Expressions
  have one value type, as Iris 1.0 has no numeric promotion; `.dynamic()`
  leaves a choice to `build()`. `float_range` and `bigint_range` read ranges
  of those types. Generated handle names join the result path with `_`
  (`jobs_steps_duration`), raw for a keyword (`r#fn`) and ending in a hash
  past 40 columns. Two paths of one name, or a field named `spec` or `root`,
  are the new `ViewError::HandleName`, and a compile error of `iris!`,
  naming both, in place of a numeric suffix; the record views bind `data_`
  and `value_`, so fields `data` and `value` keep their names. `iris!` also
  gives `root(&data)`, the record view of a result, and allows
  no lint in its expansion. `gecode-iris-conformance compare --version 1.0`
  compares 1.0 specs through the Lark grammar of `spec/1.0` and uv. To
  migrate, rewrite builders of the 0.1 API with the 1.0 statements, or
  generate them with `iris gen builder --lang rust`, and rename handles to
  their paths.
- In the builder a section arm takes every reader that the language gives it:
  `.inline(|r| r.each(n).read(int()))` is `xs: "X" [n] int`, and a scalar, a
  matrix, `raw`, `chars` or a named reader goes through `.read(...)`. The
  payload of `.keyed(low, high)` does the same, and a discarded arm has
  `.inline`, `.after` and `.keyed`, which it lacked although `iris gen
  builder` printed the last two.

- `iris gen builder --lang typescript` and `iris gen --lang typescript`
  print builder programs and views of Iris 1.0 specs for the 1.0 API of
  `gecode-iris/build`. Handles are named by the result path joined with
  `_`, a reserved word is exported through an alias, and a field named
  `then` or two paths of one name are `ViewError::HandleName`.

- gecode-iris-gen's Python backend and view printer generate Iris 1.0
  programs and views for `gecode_iris.build`, so `iris gen builder --lang
  python` and `iris gen --lang python` work for 1.0 specs and
  `Language::Python.has_view()` is true. A Python handle is named by its
  result path joined with `_`, with a `_` after a name that Python has, and
  is declared as `iris.declared(("jobs", "steps", "machine"), ...)`; two
  paths of one name, or the name `ib` or `iris`, are a `ViewError::HandleName`.

- `iris gen builder --lang cpp` and `iris gen --lang cpp` generate C++
  builder programs and headers of handles for Iris 1.0 specs, through the
  1.0 `<iris/build.hpp>` and `<iris/handle.hpp>` of `cpp/`. A C++ handle is
  named by its result path joined with `_`, like a Rust one, ends in
  `_field` where it would be a C++ keyword, a common macro or `iris` or
  `std`, and in a hash past 40 columns; two paths of one identifier are a
  `ViewError::HandleName` that names both. The new
  `gecode_iris_gen::view_code_from` takes the file a spec was read from,
  which names the namespace of a C++ header (`job-shop.iris` gives
  `job_shop`), and `iris gen --lang cpp` passes it; `view_code` passes
  `spec`. To migrate, regenerate C++ builders and views of 0.1 specs from
  their 1.0 ports, and rename handles to their paths.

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

- `iris lsp` reads Iris 1.0 reader specs. The sample directive selects an
  instance with `index=N`, zero-based, or `key=K`, an int when the
  instances' key is an int and a string otherwise, in place of
  `instance=SEL`, which is now a directive error that names them. A sample
  read stops at the editor's finite limits, 10,000,000 work units and a
  64 MiB sample file, with the tooling code `sample-limit` in place of
  `sample-file`. To migrate, write `# iris: sample PATH index=0` for the
  first instance. Both directive spellings are tooling choices that can
  still change before the 1.0 packages are published.

- gecode-iris-sema's prepared label sets index their labels:
  `Reader::OneOf` holds `words: Labels<String>`, `Reader::Chars` holds
  `alphabet: Option<Labels<char>>`, and `LayoutTable` keeps its words
  private behind `insert` and `order`, in place of the public `entries`.
  `Labels` keeps the labels in order (`as_slice`) and finds a label's
  position in constant time (`position`, `contains`), so a word, character
  or layout lookup no longer scans every label. To migrate, read the labels
  through `as_slice`.

- Record views name their accessors as the handles are named, `r#fn`,
  `self_` and `fn_2` for fields `fn`, `self` and `fn_2`, never with a
  numeric suffix. Their types join the path's words in upper camel case,
  end in a hash past 60 columns and are `Self_` for a path `self`, in place
  of `Self2`. Two views or two arms of one variant that would share a name
  are the new `ViewError::RecordViewName`, naming both. To migrate, call
  the accessors by their handle names and rename one of two clashing
  fields or arms.

### Library

- A checked type follows a value further. A computed field whose expression is
  a path has the type that the checks of its record leave, whether they stand
  before or after it: after `x = v.limit` and `check present(x)`, x is required
  too. A comparison of `size(xs)` establishes that xs is present. A fact about
  every element holds for `rows[0]`, and `rows.x[0]` is the path `rows[0].x`.
- A capture of a pattern may have a `layouts` type, whose table a `layout` then
  selects.
- A packed matrix takes time for the cells that its layout keeps, whatever size
  its header declares. The empty first row of a strict lower triangle of 2^53
  columns kept a read busy without end.
- Preparation takes time near linear in the arms, branches, labels, names,
  named tests and comment prefixes of a reader spec: 4,000 arms with a
  `required when` condition took over six seconds and take 60 ms. A chain of
  tests that each use the one before twice no longer doubles the time per
  test, and a long chain no longer overflows the stack. A section header is
  found by one walk of its line, and a branch of a choice with more than
  eight by one walk of the text that its pattern starts with. The work charged
  for both bounds the bytes compared.
- `gecode_iris::build` accepts a choice whose arms give one field different
  value types or depths: `build()` checks a handle against the arm it was made
  in, where it refused the handle of every such field. The new
  `Field::any_depth()` leaves the depth to the data, as `dynamic()` leaves the
  value type, and either reads the field of whichever arm was selected. A field
  below a record of one arm is absent where the selected arm has another value
  in its place.
- `read_or` on a sections arm, keyed or not, returns a handle with the
  presence of the block that holds the sections: `Maybe` inside a choice arm
  or an optional section, where it was `Required` and `build()` refused a
  field that another arm of the choice lacks. To migrate, pass the handle of a
  field that every arm has to `required`.
- A view merges the records that one path reaches through several arms of a
  choice, in every language and in `iris!` and builder programs: the WCNF
  reader's `formula_clauses` is a list of records with handles for its
  weights, literals, costs and marks of hard clauses, where it was one dynamic
  handle. To migrate, regenerate the view and read `formula_clauses` as
  records. Only a field whose arms disagree on its value type or depth keeps a
  dynamic handle.
- The helper functions of a generated Python builder program have parameter
  and return annotations, so pyright and mypy accept the program in strict
  mode.
- The spans of an error document name their origin, the name that the reader
  spec, library or input was given; `origin` used to be null.
- gecode-iris-conformance compares the message of a failed check in Iris 1.0,
  which the reader spec states: a case may leave it empty, and the runner
  takes it from the check statement. It validates the stop document of a
  driver that exits with status 3 and shows its kind and message, and it
  refuses a 1.0 catalog case with dzn output.
- The front end follows the Specification where it did not. Only space,
  tab, LF and CRLF separate tokens: NUL anywhere, comments included, a lone
  CR, a vertical tab or a form feed is `E-SOURCE-CHARACTER`, and a raw
  control character in a string is `E-SOURCE-STRING`. Numbers lex exactly
  as the grammar's INT, FLOAT and BIG, so `1.`, `1.5e` and `2else` are
  syntax errors at the unexpected token. Float literals in reader specs,
  library declarations, `Library::new` and the builders may be subnormal or
  underflow to signed zero, as input may. Comparisons do not chain, and
  only a path takes fields and indices, so `(xs)[0]` is a syntax error. Every
  function call admits the binder form, and a built-in that takes no binder
  is a type error at its name. The name of `format` is a string, so
  `format dimacs-cnf` is a syntax error. `gecode` is an ordinary name, so a field
  `gecode` and its members resolve. A syntax error anywhere wins over name,
  number, pattern and placement errors before it, those errors are reported
  in source order, and the error after a statement's name is at the
  unexpected token. A float or decimal capture no longer
  conflicts with a word capture in a choice, and the numbers of a capture's
  reader may be spelled with escapes. A malformed `\u{...}` escape
  no longer panics, and preparing a pattern with many captures takes linear
  time.

- Nesting deeper than this implementation follows is a resource stop, never
  a language error or a stack overflow: `Spec::parse` fails with the new
  `HostError::Nesting`, whose `Error` has the location. No reader and no
  expression may stand inside more than 256 levels, the public
  `gecode_iris_syntax::MAX_NESTING`, where readers, branches, arms and
  operators count alike and named readers count with the readers they name.
  The C++ library has the same maximum. Preparation also stops at 2^20 schema
  nodes copied for the uses of named readers, which double when each named
  reader uses another twice. Preparing, reading and exporting the deepest
  reader specs fits a stack of 512 KiB in a release build and of 2 MiB in a
  debug build. `iris`, `iris lsp` and `iris-driver` run on a thread with a
  stack of 8 MiB, since the main thread has only 1 MiB on Windows.
  gecode-iris-syntax reports the stop as
  `DiagnosticCode::Nesting`, whose `as_str()` is now `resource-stop` rather
  than `E-SOURCE-CONTEXT`, and gecode-iris-sema as
  `ErrorCode::Syntax(DiagnosticCode::Nesting)`.

- `until_bigint` of gecode-iris-build takes digits only; other text fails
  `build()` with a printable error, where it used to be printed into the spec
  as written.

- Reads charge the work of comparing, copying and scanning text: a
  comparison of two strings or bigints charges the bytes of the shorter, a
  computed string or bigint the bytes it copies, `size`, `distinct`, the
  extrema and arithmetic on bigints the bytes they visit, and a choice or
  pattern the bytes each branch scans before it fails. A comparison of two
  stored values no longer copies them.
- A token capture followed by optional blanks and a literal starting with `:`
  ends at its first `:`, as the Specification's pattern rules say:
  `"{k:word} : {v:int}"` reads `x:5`. It used to take `x:5` as the word and
  fail.
- `Spec::key_selector` turns a key from the command line or an editor into
  a selector: an int when the instances' key is an int and the text spells
  one, a string otherwise. `iris read --key` and the language server's
  `key=K` share it, so the language server now selects an optional int key
  by its number.
- The JSON error of data built with `Data::from_entries` no longer names a
  pending task.

- `Data::narrow` converts an integer or bigint handle of fixed depth into
  `i8` to `i64`, `u8` to `u64`, `isize` or `usize` in one pass, keeping its
  shape and `Option` slots. A value that does not fit is a `NarrowingError`
  naming its path, such as `jobs[1].steps[0].duration`, the value and the
  target's bounds; the data stays readable.

- `Spec::read_instance_path` reads a selected instance from a file.
  `Selector::key` takes an `i64` or a string, `InstanceKey` converts from
  both, and `InstanceKey` and each `PathElement` display in Iris notation.
  Library failures convert into `Error` and `Failure` through `From`.
  Catalog rejections carry builder call sites, as read errors do. The
  iterators of `Column` and `Rows` borrow only the data, so they outlive
  their view.

- The gecode-iris crate documentation states the stable surface, lifetimes,
  copies and thread sharing. Each implementation crate states that it is
  outside that contract, apart from the items of gecode-iris-syntax and
  gecode-iris-sema that gecode-iris re-exports or names in its signatures.

- `Spec::parse_with_libraries` registers host libraries, in order, before
  any name of the reader spec resolves; `Spec::parse` registers none.
  `Library::parse` reads a portable `library NAME` declaration of `let`
  constants, and `Library::new` builds a typed table of `LibraryValue`s whose
  `declaration()` other hosts can parse back. A malformed declaration fails
  with `E-LIBRARY-SYNTAX` and a bad constant (a repeated name, a name that
  is not one, an int outside 64 bits or a float that is not finite) with
  `E-LIBRARY-CONSTANT`, and invalid UTF-8 with `E-SPEC-UTF8`, at spans in
  the library's origin. Every library is checked before the reader spec's
  names resolve. A repeated,
  reserved (`iris`) or malformed namespace fails with `E-SOURCE-LIBRARY` at
  the later library's name, and so does a qualified name whose namespace or
  member is missing. A spec binding with a library's name shadows the whole
  library. The intrinsic `iris` namespace gains `min_float` and `max_float`.
  gecode-iris-sema exports `Library`, `LibraryValue` and
  `analyze_with_libraries`, and `gecode_iris_cli::check_spec_with_libraries`
  checks a spec with them.
- Reader specs take 1.0 parameters, `param NAME: READER [= DEFAULT]`, before
  the first statement that reads, in declaration order. The reader is a
  single-token scalar (int, bigint, float, word or `one of` literals, with
  bounds); any other reader fails with `E-SOURCE-TYPE` at the reader, and
  `subtract`, `decimal` and `as indices` with `E-SOURCE-CONTEXT`. A
  `param` after reading starts, or inside a block, is `E-SOURCE-CONTEXT`. A
  supplied argument must be one token of the reader. A missing parameter
  evaluates its default once, in declaration order, before any input is
  read, and an evaluation failure keeps its code with the path `[name]`. A missing parameter without a default, an
  argument that does not convert, an argument or default outside the bounds
  or vocabulary, and an argument the spec does not declare are
  `E-CALL-PARAMETER`, the last with a null span. Parameters are not fields
  of the result.
- `min` and `max` take arrays of int, bigint, float or string, `distinct`
  an array of any scalar (floats compare by value, so the two zeros are
  equal) and `size` a matrix or a string, whose size is its count of
  Unicode scalar values. `size` and `distinct` charge a string's work by
  its length. A call with several arguments is `E-SOURCE-TYPE`,
  an unknown function, `count` included, is `E-SOURCE-NAME`, and `^` is
  `E-SOURCE-SYNTAX`.
- A matrix indexed once gives that row as an array. `flatten(matrix)` gives
  its cells in row order, and `flatten` of an array of matrices is
  `E-SOURCE-TYPE`. A computed field can copy a matrix, and a `check ... at`
  path can name a collection or a record, located at the zero-width start
  of its input.
- A float default is any int or float literal that converts to a finite
  float, and a decimal default converts exactly in the reader's places, so
  `default 2.55` with one place is `E-SOURCE-TYPE`. A matrix `layout` path
  can run through record fields, as `layout header.packing`.
- A check's equality with a literal is a fact, as are presence and tags,
  and a passed check makes a `required when` arm required in the result
  schema when the facts decide its condition true: `check metric ==
  "EXPLICIT"` after a TSPLIB `required when metric == "EXPLICIT" weights`
  arm makes `weights` required, and `check metric == "EUC"` decides
  `metric != "EXPLICIT"`. Facts known before the `sections` decide such a
  condition when they close.
- A check's comparison of an int, a bigint or a `size` with a literal bounds
  it, so after `check n > 0` an arm `required when n > 0`, `0 < n` or
  `n != 0` is required in the result schema and has a required handle in
  generated views. The complement, `&&` and `||` combine bounds. Only
  literals give bounds: the range of a reader, another value and a
  vocabulary decide nothing. `-(5)` counts as a literal, as `-5` does.
- Of facts that contradict each other, as in `check k < 3 && k > 5` or
  `check v is a` before `check v is b`, the first one decides the later
  conditions and the arm of v in the schema. The schema used to show v
  without any arm, although no result can pass both checks.
- Facts that checks establish one after another count together. After
  `check present(x)` and `check n > 0`, an arm `required when present(x) && n > 0`
  is required in the result schema, as after one check of both, and so is an arm
  whose condition names another arm that a check makes required.
- A fact about `rows[0]` serves later conditions and expressions. After
  `check rows[0] is cap`, `rows[0].limit` has the type that the arm `cap` gives
  it, `required when rows[0] is cap` is known true, and a computed field that
  names the element shows its arm. The type of the array's elements stays as
  it is.
- A use of an earlier section arm that can be absent or repeat is reported at
  its place in source order. Any other error in the sections used to come
  before it. In a type definition that nothing uses, it used to be
  accepted, and a valid use there did not make the arm a prerequisite.
- A failed check's `context` lists, after the elements of its enclosing
  binders, the input values that computed dynamic subscripts on the selected
  path, in evaluation order and without repeats: `check m[k][j] > 0` fails
  with `k` and `j` as context.

- `Spec::read_path` and `Spec::catalog_path` name the file when it cannot be
  read. They report the new `HostError::File { path, error }`, whose message
  starts with the path and whose `error` is the operating system's
  `std::io::Error`, unchanged; they used to report `HostError::Io`, so code
  that matches `HostError::Io` for these calls also needs `HostError::File`.
  `HostError` implements `source()` for both variants.
- Error excerpts follow one policy, `gecode_iris_syntax::Excerpt`, for read
  errors and reader-spec errors alike: a line of at most 100 bytes whole,
  and of a longer line a window of at most 100 bytes that starts 50 bytes
  before the reported offset, kept within the line, with each end moved
  inward to a character boundary and `...` on each cut side, with tabs expanded to stops every 8
  cells and other control characters escaped. The caret goes under the
  character at the reported column, also when the column falls inside that
  character, counting a character whose East_Asian_Width is W or F in
  Unicode 17.0.0 as two cells. `Error::caret` returns the caret's offset in cells, and the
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
- Add a hand-written Iris 1.0 spec builder for each of the thirteen formats
  in the format library, as gecode-iris examples. A test reads every case of
  each format through its builder and judges the result as the conformance
  runner does, with each error's call site in the example, compares each
  built text with its format's reader spec as a syntax tree and runs each
  example against its recording.
- Fix gecode-iris-core panicking with `UnknownEntry` when `Data::get` reads
  a handle through an array below one arm of a choice, on data whose arm's
  elements lack the field. Such a value is now absent, as it is above the
  array.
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

- gecode-iris-sema adds `analyze_with_names`, which returns the analysis
  with a `names::NameIndex` of every definition and reference that
  preparation resolved: fields, locals, parameters, named readers,
  captures, repetition indices, binders, choice tags and library
  namespaces and constants, with the range each name spells, the
  definitions each reference can stand for and where each binding is
  visible. A named reader's fields keep one definition across its uses,
  and projections refer to the field they select. The index holds the
  names up to the first error. `analyze` and `analyze_with_libraries` are
  unchanged. `Library::namespace_range` and `Library::constant_range` give
  the spans of a declaration's names.

- gecode-iris-build checks every name a method takes: `name`, both parts of
  `library`, `is`, each part of `member`, a binder of `over(...).named` and
  the key field of `keyed`. Text that is not an Iris name, or is `_`, fails
  `build()` with `BuildErrorKind::Printable` at the call, where it used to
  be printed into the spec as written.

- gecode-iris-gen decodes escapes in the blanks of a pattern, so a builder
  program for `line "a\tb {n:int}"` writes a tab where it wrote `\\t`, and
  the Rust and C++ backends print `!` on a boolean literal as `!lit(false)`,
  where they used to fold it into the host literal `lit(!false)`.

- `iris gen builder --lang rust` writes builders for deeply nested choices,
  where it used to overflow its stack once the indentation left no room for
  a call.

- Reads, catalogs and exports take less time. The elements of an array share
  the bounds that no element can change, evaluated once and charged once; a line
  is scanned once for its end and for ASCII; and a token that a condition finds is
  not found again. An array sets aside room for its count, but for no more than
  the rest of the input could fill. JSON and dzn write arrays of ints from their
  column, and a catalog its rejections, without a list or a tree in between.

### CLI

- With `--error-format json`, `iris check`, `read` and `list` print a stop at a
  limit and a file that cannot be read as the stop document of the
  Specification, `{"iris":"1.0","stop":{"kind":"resource","message":"..."}}`
  with kind `"io"` for the file, where they printed text. The exit status is
  still 1, and usage errors stay text. To migrate, look for the member `stop`
  or `code` of the document.
- A result that cannot be written, as when standard output is closed or full,
  exits 1, and 2 for `iris conformance`, whose status 1 means a failed case.
  `iris check` and `iris conformance` used to panic with status 101. A
  diagnostic that cannot be written no longer changes the status. iris-driver
  refuses `catalog --format dzn` with status 2 before it reads a file.

- `iris conformance` runs as many cases at once as the machine has processors,
  each in a driver process of its own. The report keeps its order. A driver or
  wrapper that writes to a fixed file must stop doing so.

- A reader spec nested deeper than the implementation follows stops `iris
  check`, `read`, `list`, `fmt` and `gen` with its location as text and exit
  status 1, and `iris-driver` with exit status 3. `iris lsp` shows it as
  one diagnostic with the tooling code `nesting-limit` and no documentation
  link.

- `iris list` escapes only control characters in the message of a rejected
  instance; it used to put a backslash before quotes and backslashes too.

- `iris read` selects an instance with `--index N` or `--key K`, where K is
  an int when the declared key is an int and K spells one, and reads every
  instance with `--all`: `--json` prints an array of plain records and the
  summary each instance under `INPUT instance I`. `iris list --json` prints
  the canonical catalog document. `check`, `read`, `list`, `gen` and `gen
  builder` register each `--library FILE` in order, and a library error is
  shown with an excerpt of that library. Reads and catalogs stop at
  `--max-work UNITS`, 10000000 by default, and every file read stops at
  `--max-file-bytes BYTES`, 64 MiB by default; a stop exits 1 with text that
  names the file and the option, and `iris list` now honours the work
  limit. A caller error without a location names its input. Breaking: a
  `--param` name given twice is a usage error (exit 2), where a later value
  used to replace an earlier one, and `iris list --dzn` is removed, since
  Iris 1.0 gives catalog data no dzn form; iris-driver's `catalog --format
  dzn` still exits 2 and now says so.
- `iris read --dzn` renders the record translation and reports an export
  error like any other error. iris-driver registers each `--library FILE`
  in order for every operation and answers `dzn`, with `--selector`;
  `catalog --format dzn` exits with status 2.
- `iris lsp` answers hover, completion, definitions, references, rename,
  semantic tokens and declaration shape hints for Iris 1.0 reader specs,
  through reused named readers, library constants, locals, binders,
  choice tags and projected fields. While an edit is incomplete, such as
  `check jobs.`, an unclosed brace or an unterminated string, it shows the
  checker's original error and keeps navigating the rest of the buffer.
  The outline lists fields, named readers, parameters, locals, instances,
  sections and choice tags. A new `# iris: library PATH` directive
  registers a host library declaration beside the reader spec for
  diagnostics, navigation and sample reads; a file it cannot read has the
  tooling code `library-file`, and a malformed directive `library-directive`.
  A sample error carries its input token, and a library error its place in
  the declaration, as related information. `editors/nvim` and
  `editors/helix` configure Neovim and Helix to run it.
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
- `iris list` writes a string key quoted and escaped, as the summary does,
  and escapes a rejection's message, so a key such as `7` or one with a
  control character is shown unambiguously.
- `iris fmt` follows an operand that is a symbolic link and formats the file
  it names, keeping the link; links met while walking a directory are still
  skipped. A read-only file is refused with the error "the file is
  read-only" and exit status 1, in place of being replaced.
- `iris conformance` runs `conformance/cases/1.0` with `--version 1.0` by
  default, in place of the 0.1 suite.
- `iris lsp` publishes the diagnostics of an edit at once when they differ
  from those shown, so a corrected error disappears before a queued sample
  read ends, and the read publishes again with its outcome.
- Add `--counts-json PATH` to `iris conformance` and `iris-conformance run`,
  which writes the run's passed, failed, exempted and skipped cases by
  operation and area as JSON, with the roots, the driver ID and a digest of
  the case set (see `conformance/results/README.md`). gecode-iris-conformance
  adds `run_with_counts`, which returns the report with these `Counts`. Cases
  that `--skip` selects are now loaded like the others, so an invalid one
  stops the run.
- `iris-conformance differential --version 1.0` mutates the reader specs,
  inputs, parameters and library declarations of the 1.0 cases and compares
  the drivers on parse, read, read_all, catalog and dzn. Named rules excuse
  only the differences that `docs/1.0-open-questions.md` leaves open, and the
  report counts the cases each one excused.
- `iris-conformance differential --version 1.0` also generates reader specs
  with inputs that match them, so a run no longer needs a case directory.
  `--server COMMAND` compares a driver that answers many requests in one
  process, one JSON line each, and a run may mix it with `--driver`. The report
  counts the cases in which a maximum of a reader stopped a request.
- A timeout of `iris-conformance` kills the driver with every process it
  started, and on Unix no driver outlives a runner that is interrupted or
  killed.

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
