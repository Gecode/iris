# C++ changelog

## Unreleased

- `Spec::source()` returns the text that a reader spec was parsed from.
- `CatalogEntry::rejection()` returns a `const Error *`, null for a valid
  instance, in place of a reference to a `std::optional<Error>`. The entry
  keeps the error outside itself and takes 72 bytes instead of 328 with Apple
  Clang. `if (entry.rejection())` and `entry.rejection()->what()`
  compile as before.
- The first forbidden character of a reader spec is reported, where NUL used
  to win, and a vertical tab, form feed or lone CR in a string is one too.
- After `check n > 0` an arm `required when n > 0` is required in the
  schema. A check's comparison of an int, a bigint or a `size` with a literal
  bounds it, and bounds combine through `!`, `&&` and `||`. Only literals
  give bounds: the range of a reader and another value decide nothing.
  `-(5)` counts as a literal, as `-5` does.
- Of facts that contradict each other, as in `check k < 3 && k > 5` or
  `check v is a` before `check v is b`, the first one decides the later
  conditions and the arm of v in the schema. The schema used to keep
  the last arm, although no result can pass both checks.
- Facts that checks establish one after another count together. After
  `check present(x)` and `check n > 0`, an arm `required when present(x) && n > 0`
  is required in the schema, as after one check of both, and so is an arm
  whose condition names another arm that a check makes required.
- A fact about `rows[0]` serves later conditions and expressions. After
  `check rows[0] is cap`, `rows[0].limit` has the type that the arm `cap` gives
  it, `required when rows[0] is cap` is known true, and a computed field that
  names the element shows its arm. The type of the array's elements stays as
  it is.
- A use of an earlier section arm that can be absent or repeat is reported at
  its place in source order. Any other error in the sections used to come
  before it.
- `param _` is an `E-SOURCE-NAME` error at the `_`, as Rust and Java report:
  only a read can discard its result. It used to be accepted, so the first
  error of such a reader spec was a later one or none.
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
- A checked type follows a value further. A computed field whose expression is
  a path has the type that the checks of its record leave, whether they stand
  before or after it: after `x = v.limit` and `check present(x)`, x is required
  too. A comparison of `size(xs)` establishes that xs is present. A fact about
  every element holds for `rows[0]`, and `rows.x[0]` is the path `rows[0].x`.
- The context of a failed check lists each input value that a computed
  subscript of the witness uses, so `check xs[n - 1] > 5` names `n`, also for
  a witness that `size` selects. A local value adds the input value it selects,
  and a local bool keeps the context of its condition unless it is compared.
- `at` can name a value that a default supplied, which has a path and no input
  span. Outside a binder a direct path comes before a selected extremum on
  either side of a comparison.
- The error of an earlier statement of a reader spec comes before one that a
  later statement puts into the definition of a named reader, such as a nested
  line, whatever kind the errors are.
- The span of an `E-SOURCE-NUMBER` error for a float literal includes its sign,
  as for an integer: `x = -1e309` is reported at the `-`.
- The span of an error in an operation includes the parentheses around its
  first and last operand, as in `x + (2.0)`.
- A long chain of `let` tests that each use the one before is prepared
  without recursion, where 20,000 of them overflowed a small stack.
- The CMake package accepts, from version 1.0, a request for any earlier
  minor version of the same major version. Within 0.x it still accepts only
  the same minor version.
- The spec builder accepts a choice whose arms give one field different value
  types or depths: `build()` checks a handle against the arm it was made in,
  where it refused the handle of every such field. The new
  `Field::any_depth()` leaves the depth to the data, as `dynamic()` leaves the
  value type, and either reads the field of whichever arm was selected. A
  field below a record of one arm is absent where the selected arm has another
  value in its place.
- `read_or` on a sections arm, keyed or not, returns a handle with the
  presence of the block that holds the sections: `Presence::Maybe` inside a
  choice arm or an optional section, where it was `Presence::Required` and
  `build()` refused a field that another arm of the choice lacks. Pass the
  handle of a field that every arm has to `required`.
- A view and a builder program have one handle for a field that several arms
  of a choice reach by one path, also below an array that each arm has: the
  WCNF view reads the clauses of either form with precise handles, where
  `formula_clauses` was one dynamic handle.
- The parser follows the line break rule of the Specification. A break stands
  after `{`, a comma, a binary operator, the `:` or `=` of a declaration and
  the `|` between labels, anywhere inside `(...)` and `[...]`, and before a
  check's message or the body of an `after` arm. A break anywhere else is an
  `E-SOURCE-SYNTAX` error at the end of its line or ends the statement, so
  `x = 1` and a line `- 2` are no longer one expression.
- An empty final `rest` needs no blank before it. A portable library cannot
  declare a constant with a reserved name (`E-LIBRARY-CONSTANT`).
- A string that holds NUL fails dzn export with the new code
  `E-EXPORT-VALUE` (`ErrorCode::ExportValue`) at its path; it used to be
  written as `\x00`, where MiniZinc ends the string.
- `layout` takes a path, as in the grammar, so another expression there is a
  syntax error, and `true` or `false` as a binder is one at its `in`.
- The name of a library used as a value is a type error (`E-SOURCE-TYPE`)
  rather than an unknown name.
- A `param` inside a block is reported before an error of the repetition that
  holds the block, as a misplaced setting is.
- An unknown function, or a call with the wrong arguments, is reported before
  the type of the expression around it, such as a quantifier.
- An error in the body of `instances` comes before one in its key path, which
  is resolved after the body. A number beyond its type in a capture no longer
  hides an earlier error of the pattern, and a misplaced `ignore blank lines`
  no longer reaches the statements before it.
- Bound nesting without crashing. Every recursive form, including flat
  chains of `+`, `*`, `&&` or `||` and named readers expanded inside one
  another, counts against the nesting maximum of 256 levels, which the Rust
  reader shares ([the rule](../conformance/README.md#nesting)), and a reader
  spec beyond it throws `iris::ResourceStop` (driver exit status 3); a sum of
  200,000 terms used to overflow the stack. Readers, statements and
  expressions are built in place, so that the deepest accepted reader specs
  prepare and read on a 512 KiB thread stack, optimized or not.
- A syntax error anywhere in a reader spec or library declaration comes
  before its name, type, number, placement and constant errors, as
  spec/1.0/errors.md orders them. `sum(v in xs where p: v, 1)` is a syntax
  error at the comma, `type _` and `let _` are `E-SOURCE-NAME` errors, and
  `1e` in a library declaration is a syntax error at the `e`.
- Subnormal float literals, and literals that underflow to a signed zero,
  are values in reader specs, library declarations and the typed library
  and spec builders; only overflow is `E-SOURCE-NUMBER` or
  `E-LIBRARY-CONSTANT`.
- A capture followed by blanks and a pattern text that starts with `:`
  ends at the token's first `:`, so `"{k:word} : {v:int}"` reads `x:5`.
- Words and layouts are found through a sorted index made at preparation,
  so a vocabulary of n words reads a word in O(log n) instead of O(n), and
  a repeated word is found in O(n log n).
- Preparation takes time near linear in the arms, branches, labels, names,
  named tests, computed fields and comment prefixes of a reader spec: 4,000 arms with a
  `required when` condition took over six seconds and take 40 ms. A chain of
  tests that each use the one before twice no longer doubles the time per
  test. A section header is found by one walk of its line, and a branch of a
  choice with more than eight by one walk of the text that its pattern starts
  with. The work charged for both bounds the bytes compared.
- `layout` with the path of a word is an `E-SOURCE-TYPE` error also when a
  `type` before it reads a layouts field, which used to stand in for the word.
- Comparing strings, and taking their maximum, minimum or distinctness, is
  charged to the maximum of work by their bytes, as bigints are by their
  digits, so a read with long strings stops at the caller's limit.
- `Data::get` and `iris::narrow` through a handle allocate nothing on the
  global heap; they used to allocate once per access.
- The spec builder checks every name a function takes: `name`, both parts of
  `library`, `is`, each part of `member`, the binder of `over(...).named`
  and the key field of `keyed`. Text that is not an Iris name, or is `_`,
  fails `build()` with `BuildErrorKind::Printable`, where it used to be
  printed into the reader spec as written.
- The span of a malformed `\u{...}` escape ends after the whole character
  that ends the escape, not inside a character of several bytes.
- An error excerpt of a line longer than 100 bytes shows the 100 bytes
  around the error's column, from 50 bytes before it, with `...` on each
  side that is cut, so an error late in a long line has its caret in the
  excerpt.
- A vertical tab or form feed inside a comment is `E-SOURCE-CHARACTER` at
  that character, as it is elsewhere in a reader spec; a comment used to
  skip it.
- Pattern, number, name, type and placement errors are reported in the order
  of the source, and a syntax error after an invalid pattern wins over it.
  A binder named `_` is an error at the binder, before the array it ranges
  over is resolved, and a parenthesized name is not a reader.
- `until_bigint` of the spec builder takes digits only; other text fails
  `build()` with `BuildErrorKind::Printable`, where it used to be printed into
  the reader spec as written.

- The library reads Iris 1.0, and `iris::Spec::language_version()` is
  `"1.0"`. It reads the opening job shop: `format`, `int` and integer
  ranges, blocks, counted repetitions and `line` readers, computed fields,
  `let`, `check`, comparisons, `distinct` and integer library constants.
  `Spec::parse`, `try_parse`, `load` and `try_load` take the host's
  libraries as a `std::span<const iris::Library>`, and preparation checks
  them and every name and type before any input is read. A form of the
  language that a later task brings is an `E-SOURCE-SYNTAX` error naming
  that task. `iris::Data` owns its result, with `Value` and `Projection`
  views into it, and errors carry the 1.0 codes, classes, spans and paths;
  a read past the maximum of work throws `iris::ResourceStop`.

  The 0.1 features the 1.0 library does not have yet are removed, with the
  tasks that bring them back: the ports of Gecode's examples, with
  `examples/from_gecode.cpp` (v1-079), dzn, parameters, library
  declarations and budgets (v1-035), and the benchmark preset (v1-076).
  The driver reads 1.0 when `--version` is 1.0 or omitted, answers another
  version with an `E-CALL-VERSION` document and exit status 1, and declines
  the operations and options of later tasks as misuse with exit status 2.

- The spec builder `<iris/build.hpp>` builds Iris 1.0 reader specs, and
  typed handles `<iris/handle.hpp>`, which `<iris/iris.hpp>` includes,
  read their results. `iris::build::SpecBuilder` writes statements that
  read like the text: `b.field("jobs").each(n).line().block(...)` is
  `jobs: [n] line { ... }`, with `read`, `capture`, `sections(...).arms(...)`,
  `instances`, `if_`, `choice`, `check`, `let` (a `Local`, which has no
  handle), `compute`, `compute_as`, `required` and `param`. A handle
  `iris::Field<V, D, P>` is named by its result path, its depth is the
  number of arrays the path crosses and its presence comes from the success
  schema, and `iris::Data::get` returns the view its type gives: a value,
  an `iris::Column`, `iris::Rows` or `iris::Values`, with `std::optional`
  where the entry may be absent; `try_get` returns a `std::expected`.
  Below an arm of a choice, also inside its arrays, a field that the
  selected arm lacks reads as absent. `build()` checks every handle against the schema and throws
  `iris::build::BuildError`, with the call site of the statement, for one
  that does not fit and for the builder's own and the language's errors.
- In the builder a section arm takes every reader that the language gives it:
  `a.arm("xs", {"X"}).inline_([&](auto r) { return r.each(n).read(int_()); })`
  is `xs: "X" [n] int`, and a scalar, a matrix, `raw()`, `chars()` or a named
  reader goes through `.read(...)`. The payload of `.keyed(low, high)` does the
  same, and a discarded arm has `.inline_`, `.after` and `.keyed`, which it
  lacked although `iris gen builder` printed the last two.

- The examples return for Iris 1.0. `cpp/examples` has a hand-written
  builder for each of the thirteen formats in `formats/`, a header with a
  function that writes the reader into a `SpecBuilder` and returns its
  handles, with a program that reads the format's cases through them and
  prints an error's call site in the header. The guide programs `read`,
  `files`, `access`, `output`, `errors`, `expected` and `memory` and the
  view `view.sh` are back too. `ctest` runs each program against its
  recording and every format case through its builder.
  An error while reading with a built spec carries the call site of its
  statement as the new `iris::Error::call_site()`. Expressions have one
  value type, without numeric promotion. `iris::narrow<T>` takes a
  required int `Column` or `Rows` of depth 2, and `Params::set` through a
  handle takes a float handle's integers too. The element of
  `Value::fields()` and `Value::field_at()`, `iris::Field`, is renamed
  `iris::FieldValue`, since `iris::Field` is the handle now.
  `iris gen builder --lang cpp` and `iris gen --lang cpp` generate
  builders and views of 1.0 specs.

- The ports of Gecode's examples return for Iris 1.0: job shop, TSPTW,
  Sudoku, Nonogram, SAT and TSP in `tests/gecode_examples`, a project of
  its own that `ctest` builds against the installed package and that
  `scripts/check-cpp-dist.sh` builds against the release archive.
  `examples/from_gecode.cpp` reads a job shop as a Gecode script does, with
  `iris::Selector::key` for `-instance-name`.

- The 1.0 library reads DIMACS CNF and PSPLIB: the settings `comment`,
  `stop`, `separators` and `ignore blank lines`; `word`, `rest`, `raw`,
  `subtract` and discarded reads `_: reader`; line patterns, readers named
  with `type`, `expect`, `skip blank lines`, `line of` and bare `line`
  statements; repetitions with a read count, an open `[]`, a blank line or
  a sentinel as delimiter, and an index `as i`; and string literals,
  subscripts, checked arithmetic, `&&`, `||`, `size`, `sum`, `min` and
  `max`. Strings are values of the new `iris::Kind::String`, and
  `Value::text()` returns the UTF-8 text of one as a `std::string_view`
  that stays valid while the `Data` lives; other accessors throw
  `iris::AccessError` on a string, and `text()` on another kind. A
  discarded read is checked like any other but has no field.

- The 1.0 library reads QAPLIB and TSP with time windows: integer matrices
  `matrix[r, c] int` whose rows are the next tokens, one line each with
  `strict`, or start on a fresh line and may wrap with `wrapped`; and a
  check's location `check condition at path "message"`, which is evaluated
  only when the check fails and gives its error's input span and path.
  Matrices are values of the new `iris::Kind::Matrix`, and
  `Value::int_matrix()` returns an `iris::IntMatrix`, a view of its rows,
  columns and cells in row order that keeps the number of columns of a
  matrix without rows. A negative dimension is `E-EVAL-COUNT`. Packed
  layouts, indexing matrices and functions of them, and a location at an
  array or record are `E-SOURCE-SYNTAX` errors naming their tasks.

- The 1.0 library reads Nonogram and DIMACS colouring: `sections` with
  `until eof` or a line pattern and `skip other`, arms with label aliases,
  `after` labels, the modifiers `optional` and `many`, and `keyed lo..hi
  of` arms with an optional `default`; the vocabulary reader `one of "a" |
  "b"`; and `true`, `false`, `!`, `present`, `flatten`, and `all` and `any`
  with a binder `x in path` and an optional `where` filter. A check that
  establishes presence makes a value no longer optional, and a value that
  stays optional may be absent. `Schema::optional()` says whether values
  may be absent, `Value::present()` whether one is present, and
  `Projection::optional()` whether a projection crosses an optional
  schema. Every access to the payload of an absent value throws
  `iris::AccessError`, and so do `ints()` and `int_rows()` on an optional
  projection. A computed array or record that is not a projection,
  computed booleans and `required when` are `E-SOURCE-SYNTAX` errors naming
  their tasks.

- The 1.0 library reads TSPLIB and CVRPLIB: `float` and float ranges,
  exact decimals `decimal places p`, finite binary64 arithmetic with
  `floor`, `ceil` and `round`, and `min`, `max` and `distinct` of floats
  and strings; the `layouts` table and matrices of integers, decimals or
  floats with a full or packed `layout`; `keyed n by id from k` repetitions,
  which store their rows in key order and keep each row's input location;
  conditional readers `if condition then reader else reader`, whose arms
  must have one schema; and `required when` arms of `sections`. Floats are
  values of the new `iris::Kind::Float`, read with `Value::number()`,
  `Value::float_matrix()`, which returns an `iris::FloatMatrix`, and
  `Projection::floats()`; a decimal is an integer scaled by
  `10^Schema::places()`. `int_matrix()` on a float matrix, and
  `float_matrix()` on an integer one, throw `iris::AccessError`. Defaults of
  float and decimal readers, a layout through a field path and
  `iris.min_float` and `iris.max_float` are `E-SOURCE-SYNTAX` errors naming
  v1-035.

- The 1.0 library reads WCNF and the Taillard headers: ordered choices
  `choice { "pattern" => tag { ... } otherwise => tag { ... } }`, which
  test their token or `line` patterns by spelling alone and commit to the
  first branch that matches, without trying a later one when its block
  fails; exact `bigint` readers, ranges and literals such as `1n..`, with
  `+`, `-`, comparisons, `sum`, `min`, `max` and sentinels; tag tests `v
  is tag`, which a check, the right side of `&&` or `||` and a `where`
  filter take as established; members of a variant `v.field`, absent where
  the selected arm lacks them; the sum `sum(x in a where p: e)` over a
  binder; and computed booleans. Variants, bigints and booleans are values
  of the new `iris::Kind::Variant`, `iris::Kind::BigInt` and
  `iris::Kind::Bool`. `Value::tag()` gives the tag of a variant,
  `Value::arm()` its record, and its fields are reached as a record's are,
  while a field of another arm throws `iris::AccessError`;
  `Schema::arms()`, `tag(i)` and `arm(i)` describe the arms, and show only
  the arm that a check establishes, through which a projection may then
  pass. `Value::bigint()` returns the canonical decimal text of a bigint,
  `Value::bigint_matrix()` an `iris::BigIntMatrix`, and `Value::boolean()`
  a computed boolean. A `default` of a `sections` arm may be a bigint
  literal, as in Rust, though no conformance case reads one yet. `distinct`
  takes every scalar type, as the Specification says, where Rust's takes
  ints.

- The 1.0 library reads files of several instances, such as job shop
  instances, Sudoku, bin packing and Taillard catalogs: a last
  `instances [count] [key path] { ... }` statement, whose prefix is read
  once and whose body is read for each instance; the `chars "alphabet"`
  reader, which reads the rest of a line as characters of the alphabet;
  `as indices from n` on `chars` and vocabularies; and binders over the
  rows of a matrix. `Spec::read`, `read_text` and their `try_` forms take
  an optional `iris::Selector`, which names an instance by its index or
  by its int or string `iris::InstanceKey`, and `Spec::key_kind()` gives
  the kind of the key. `Spec::read_all` returns the records of every
  instance as `iris::Instances`, and `Spec::catalog` an `iris::Catalog` of
  `iris::CatalogEntry` values with the index, key and rejection of each.
  A read without a selector of a file with several instances, or a
  selector that names no instance or several, is `E-CALL-SELECTION`, and
  a key selector that does not fit the key is `E-CALL-SELECTOR`, reported
  before any input is read. `Error::instance()` gives the index of the
  instance an error comes from. Selection keeps one instance in memory at
  a time. The driver implements `read_all`, `catalog --format json` and
  `read --selector`, and declines a malformed selector as misuse. Indexing
  a matrix, its size and flattening it are `E-SOURCE-SYNTAX` errors naming
  v1-035.

- The 1.0 library reads the whole of Iris 1.0, and every draft
  conformance case passes. `iris::Library` holds int, bigint, float, string
  and boolean constants: `constant` takes a bool, an integer, a float or a
  string, `bigint_constant` the digits of a bigint, `Library::parse` and
  `try_parse` read a portable declaration `library NAME` with `let name =
  literal` lines, and `declaration()` writes one. `iris.min_float` and
  `iris.max_float` are the float limits, and `library` is an ordinary name.
  `param name: reader [= default]` declarations bind the values that an
  `iris::Params` gives, converted by their one-token reader, or their
  defaults, which are evaluated only when needed; an undeclared name, a
  value its reader rejects or a missing value is `E-CALL-PARAMETER`.
  `Data::dzn()` and `try_dzn()` export a result as MiniZinc data, with
  `E-EXPORT-SCHEMA` and `E-EXPORT-NAME` before any text; the text is
  allocated from the memory resource of the spec that read the data.
  Matrices are indexed by row and cell, and `size`, `flatten` and binders
  take their rows; computed fields and `let` copy records and arrays; a
  check location may name any value; a layout may be a field path;
  `sections` defaults may be floats and decimals; checks and
  tests that hold, also through `let` names and comparisons with literals,
  make `required when` arms required. The size of a string or array in a
  failed check now selects that value as the witness, and the dynamic
  subscripts of the witness are the error's context. The work limit covers
  parameter defaults, discarded instances and rendering dzn; caller budgets
  came with v1-004. The driver implements `dzn` with `--selector` and a
  repeatable `--library FILE`; `catalog --format dzn` is misuse, since
  catalog data has no dzn form.

- The public API for Iris 1.0 is checked against 1.0 consumers. The new
  spellings below are proposals for review before publication, and may
  still change:
  - `Data::canonical_json()`, `Instances::canonical_json()`,
    `Catalog::canonical_json()` and `Error::canonical_json()` return the
    canonical documents of `spec/1.0/data.md` and `errors.md` without a
    trailing newline. The first three allocate from the spec's memory
    resource and are not metered; an error's origin, message or path name
    that is not UTF-8 is repaired to U+FFFD. The conformance driver and the
    fuzz targets now print the library's documents, byte for byte as
    before.
  - `iris::ReadOptions{.max_work = units}`, a new last parameter of every
    read, `read_all` and `catalog`, sets the caller's maximum of work below
    the implementation's. It covers discarded instances and the dzn of the
    data, and a read past it throws `iris::ResourceStop` naming the
    caller's maximum.
  - `iris::narrow<T>(data, handle)` narrows through a required integer
    handle of depth 0, 1 or 2, and `NarrowingError::path()` gives the path
    of the value that does not fit, such as `jobs[1].steps[0].duration`,
    which its message names.

  Adding a defaulted parameter changes the ABI and the type of a read's
  address; code compiled against an earlier build must be rebuilt. The
  README's new section "Public API and stability" states the source
  contract, what is internal and the ABI separately, and that `ErrorCode`
  grows. The test `error-codes` compares `ErrorCode` with the registry, and
  `release-client` builds a hand-written client against the installed
  package and views generated fresh, as the release check.

- `Value::project` and `Data::project` continue through the arrays after
  the last field of their path, as the Specification and Rust do, so
  `project("sizes").ints()` gives the integers of an array and
  `project("cells").int_rows()` the rows of an array of arrays. A path
  that ends at an array of records now has one more rank.

- Remove `iris::Params::select_instance` and `select_instance_named`, which
  set the 0.1 parameter `instance`; every parameter is `E-CALL-PARAMETER`
  in 1.0. Select an instance with an `iris::Selector` instead.

- Convert the integers of a 1.0 result to a narrower host type with
  `<iris/narrow.hpp>`: `iris::narrow<int>(value)` converts one integer, and
  the same with a `std::span` of integers or `iris::IntRows` copies them,
  row after row, into a `std::vector` from an optional allocator. A value
  that does not fit throws `iris::NarrowingError`, an `iris::AccessError`
  whose `value()`, `min()`, `max()` and `indices()` give the value, the
  range of the target type and its position among the values narrowed, and
  whose `what()` names the caller's line. The read stays successful.

- Reading a large input takes less memory at its peak: the 100 MB DIMACS
  file of the benchmark against Gecode peaks at 278 MiB rather than 531 MiB
  on macOS. Reading a file allocates its bytes once, sized by the file's
  size, and a `repeat` with a count sizes the arrays of the names it defines
  and its record starts from the count and the first row, at most one
  element per two bytes of input left, rather than growing them by
  doubling. Results and errors are unchanged. See Performance in the
  README.

- Read a catalog through typed handles in `<iris/handle.hpp>`:
  `data.get(iris::catalog::instances)` returns the number of instances as
  `std::int64_t`, and `iris::catalog::name` and `iris::catalog::failed`
  return a `std::optional<iris::Array<std::string, 1>>`, empty when the
  catalog leaves the entry out, as Specification §9.6 allows.

- The headers that `iris gen --lang cpp` prints give required presence to an
  entry that an `if` defines on every path through it, such as `x` after
  `if !defined(x) {let x = 0}`, where they gave `iris::Presence::Maybe`.
  Reading such an entry no longer needs a check for an empty
  `std::optional`. The C++ library itself is unchanged.

- Set a parameter from a command-line assignment with
  `iris::Params::set_assignment("NAME=VALUE")`. The name ends at the first
  `=`, so the value may contain `=` and `,`, and may be empty; nothing is
  trimmed, and a name already set takes the new value in its place. An
  assignment without `=` or with an empty name throws
  `std::invalid_argument` and leaves the parameters unchanged.

- Select an instance through typed `iris::Params` methods:
  `select_instance(number)` by its number, counted from 1, and
  `select_instance_named(name)` by its name. Both set the parameter
  `instance`. `select_instance` throws `iris::AccessError` for number 0, and
  `select_instance_named` for a name that the reader would take as a number,
  such as `2`, `+02` or `-3`; the error names the call site. An integer too
  large for 64 bits is a name, as in reading.

- Install the license as `LICENSE` in `CMAKE_INSTALL_DOCDIR`
  (`share/doc/iris` by default) and a pkg-config file, `iris.pc`, in
  `CMAKE_INSTALL_LIBDIR/pkgconfig`. It finds its prefix through
  `${pcfiledir}`, so an installed tree can move, and gives a shared
  library's users `-DIRIS_SHARED`. The README's new Packaging section gives
  the commands that build, test and install the library with a C++
  compiler and CMake alone, without Rust.
- Name a built conformance runner, `iris-conformance` or the `iris` CLI,
  with `-DIRIS_CONFORMANCE_RUNNER=PATH` to run the conformance and
  format-builders tests without Cargo. The tests that build Rust code are
  left out when no `cargo` is found.

- Index and walk an `iris::FlatArray` by rows: `operator[](i)` returns
  element `i` at depth 1 and otherwise row `i`, a `FlatArray` of depth
  `D - 1` over the same memory, in constant time, and `size()` the
  outermost extent. A `FlatArray` is a random-access range of its rows, a
  contiguous range of its elements at depth 1, and a borrowed
  `std::ranges::view`; it is default-constructible as an empty array.
  `operator[]` throws `iris::AccessError` for an index out of range, as
  `at` does. Both take the integer types of the new concept
  `iris::ArrayIndex`, which leaves out `bool` and the character types, and
  name a negative index as negative instead of as a huge unsigned value.

- Add checked integer narrowing: `iris::narrow<T>` converts a `std::int64_t`,
  a span of them or an `iris::FlatArray` of them to the integer type `T`,
  and throws `iris::AccessError` for a value that does not fit, naming the
  value, its indices, the range of `T` and the call site. The array forms
  copy into a `std::vector<T>`, allocated once from the allocator given,
  `std::allocator` by default. The concept `iris::NarrowTarget` rejects
  `bool`, character and floating-point targets at compile time.
- `iris::AccessError` gains `call_site()`, the host call of an error from
  `iris::narrow` and absent otherwise, and a constructor that takes it. The
  class holds the call site, so code compiled against an earlier release
  must be rebuilt (ABI change).

- Add flat access to rectangular arrays of numbers: `ValueRef::flat_ints<D>()`
  and `flat_floats<D>()`, the same on `Data` with a name and path, and
  `flat()` on the `iris::Array` views of numeric handles, return an
  `iris::FlatArray<T, D>` with the leaves as one contiguous row-major
  `std::span` and the extents as a `std::array`. They neither copy nor
  allocate, and throw `iris::AccessError` for a ragged array or one of
  another depth or type. `iris::FlatNumbers<D>` holds the flat form of a
  `num` array.
- Build the library as a shared library with `-DBUILD_SHARED_LIBS=ON`. It
  exports only the interface, which the macros of the new
  `<iris/export.hpp>` mark, and `iris::iris` gives its users `IRIS_SHARED`.
  The static library is the default and needs no definition. It now
  compiles with hidden visibility too, so a shared library that embeds it
  no longer exports its internal functions.
- Show an error's input excerpt and caret as the Rust implementation does:
  the excerpt keeps trailing blanks, cuts at character boundaries, expands
  tabs to stops every 8 cells and escapes other control characters, and the
  caret goes under the character at the column, counting an East Asian wide
  character as two cells, or after the excerpt at the end of the line. A wide character is one whose East_Asian_Width is W or F in Unicode
  17.0.0. The caret used to be padded with one space per byte of the column.
- The new `ErrorDetails::caret` holds the caret's offset in cells. It is the
  last member, so positional and designated aggregate initializers written
  for the previous members still compile, but `ErrorDetails`, and with it
  `Error`, is larger: code compiled against an earlier release must be
  rebuilt (ABI change).
- An error message quotes at most the first 100 bytes of each input token or
  value, reader-spec token, name, pattern, literal and check text it names,
  followed by `...` when cut, and lists at most six record fields or repeat
  terminators, so its text, and the catalog's summary of a rejection, has a
  bounded length whatever the input's or reader spec's.
- The unexpected-symbol error of an alphabet joins only the quoted start of
  the alphabet and its blank, so it allocates a bounded amount however large
  the alphabet is.
- Make `Data::dzn()` quote an entry name that is not an identifier, and throw
  `std::invalid_argument` for a name that MiniZinc cannot quote (empty, or
  with an apostrophe, line feed, carriage return, or NUL), as the Rust
  renderer does. A read gives only Iris names, so read data is unchanged.
- Reads take less time. The elements of an array share the bounds that no
  element can change, evaluated once and charged once. A line is scanned for its
  end and for ASCII together, and a token that a condition finds is not found
  again. An array sets aside room for its count, but for no more than the rest
  of the input could fill.
- `canonical_json()` and `dzn()` write from the columns of the result, which
  takes about half and a quarter of the time.

## 0.1.0 - 2026-11-09

- Add the C++23 library `iris`, a native port of Gecode 6.5.0's reader that
  does not depend on Gecode. `iris::Spec` parses and loads reader specs and
  reads and catalogs data files and text; each operation that throws
  `iris::Error` has a `try_` variant that returns `std::expected`.
- Add `iris::Data`, whose accessors return `std::span` rows and
  `std::string_view` strings, `iris::ValueRef` for inspecting values without
  misuse, and `Data::dzn()` for MiniZinc data. Reading enforces the work
  budgets of the Iris Language Specification.
- Give `iris::Error` every part of a diagnostic, from the code and locations
  to the excerpt, context, record path and earlier rejection, as
  `iris::ErrorDetails`, and render the diagnostic of the Specification from
  `what()`.
- Allocate from a `std::pmr::memory_resource` that the caller supplies, so
  that a host such as Gecode can give the library its heap.
- Add typed handles, `iris::Field`, which `data.get` and `params.set` take,
  and print them for any reader spec with `iris gen --lang cpp`.
- Add the spec builder, `<iris/build.hpp>`, which writes reader specs from C++
  statements, checks pattern placeholders at compile time, and names the
  `std::source_location` of the statement in its errors and in the errors of
  reading a built spec.
- Install a CMake package that `find_package(iris)` finds, with the target
  `iris::iris`, and support FetchContent and `add_subdirectory`. Each release
  publishes a source archive, `iris-cpp-VERSION.tar.gz`, with its SHA-256
  checksum.
- Test with GCC 14, Clang 20, Apple Clang and MSVC, under ASan, UBSan and
  TSan, with libFuzzer, and against the whole conformance suite.
