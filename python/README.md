# python

The Python package `gecode-iris`, imported as `gecode_iris`, binds the Rust
reference implementation with PyO3 and maturin. Python adds no reader
behavior: parsing, reading, errors, canonical JSON and dzn all come from
`gecode-iris-core`, so a conformance difference is a binding bug. `PLAN.md` §8.2
describes the package; milestone M4a builds it.

```python
import gecode_iris as iris

spec = iris.Spec.load("jobshop.iris")
data = spec.read("jobshop1.txt")
data.n  # int
data.jobs[0].steps[1].duration  # views of the read; no copies
data["jobs", 0, "steps"]  # the same Array view, by path
data.project("jobs", "steps", "duration")  # list[list[int]], one row per job
data.column("jobs", "steps", "duration").to_numpy()  # with numpy
print(data.to_json())
```

## Install

The package is on [PyPI](https://pypi.org/project/gecode-iris/). Add it to a uv
project, install it into an existing environment, or run the `iris` command
without installing it:

```sh
uv add gecode-iris
uv pip install gecode-iris
uvx --from gecode-iris iris --help
```

To use unreleased changes, build it from a checkout instead, which needs the
Rust toolchain. In a uv project beside an Iris checkout named `iris`:

```sh
uv add ../iris/python
```

The site's [Python guide](https://iris.gecode.dev/using/python/) shows these
commands; its build checks that they still appear here.

## API

`LANGUAGE_VERSION: str`, exported by `gecode_iris`, reports `"1.0"` from the
Rust reader. The package reads this one language. The conformance driver
answers any other `--version` with the `E-CALL-VERSION` error document and
exit 1, as the Rust driver does. The spec builder in `gecode_iris.build`
writes Iris 1.0 too, and
[`python-tests.json`](../conformance/gaps/python-tests.json) lists no test
or example that still uses the 0.1 API.

### Specs and libraries

- `Spec.parse(text, origin="<string>", *, libraries=None)` parses a reader
  spec. A `str` is encoded as UTF-8; `bytes` are used as given, so invalid
  UTF-8 is a language error. `Spec.load(path, *, libraries=None)` reads a
  file and uses the path as the origin. `libraries` is an iterable of
  `Library` objects, registered in order before any name resolves; a
  missing, duplicated or reserved namespace and an unknown member are
  language errors of the preparation. `spec.source`, `spec.libraries`,
  `spec.schema` and `spec.key_schema` give the text, the libraries, the `Schema` of the record a read
  gives, and that of the instance key or `None`.
- `Library(namespace, constants)` is a typed table: `constants` is a mapping
  or an iterable of `(name, value)` pairs in declaration order. A `bool` is
  an Iris `bool`, an `int` an Iris `int`, which must fit in 64 signed bits
  (`OverflowError` otherwise), `BigInt(value)` an Iris `bigint` of any size,
  a `float` an Iris `float` and a `str` an Iris `string`; another type
  raises `TypeError`, and an invalid namespace, name or value, such as a
  non-finite float, raises `gecode_iris.Error`. `Library.parse(text,
  origin="<library>")` reads a portable declaration, such as a `--library`
  file. Each library has `namespace`, `origin`, `declaration`, the portable
  text that `Library.parse` and the command line accept, and `constants`, a
  `dict` that keeps bigints as `BigInt`. Libraries compare equal when their
  namespaces, constants, declarations and origins are equal, and are not
  hashable.

### Operations and limits

- `spec.read(source, params=None, *, origin=None, index=None, key=None,
  max_work=None, cancellation=None)` reads one input. `source` is either
  input bytes, whose origin defaults to `"<input>"`, or a path as `str` or
  `os.PathLike`. A `str` is always a path, never input text. `origin`
  applies only to bytes. `params` maps parameter names to string values;
  keys and values must be `str`, and anything else raises `TypeError`, with
  no conversion through `str()`.
- For a spec with `instances`, `index=2` reads the instance at a zero-based
  index and `key="ta001"` the one whose key is that `int` or `str`; without
  either, the input must hold exactly one instance. Both at once, a `bool`
  or another type raise `TypeError`, and a negative index or a value outside
  the signed 64-bit range `ValueError`. A key of the wrong type is the
  language error `E-CALL-SELECTOR`. Whole-file checks run whichever
  instance is selected.
- `spec.read_all(source, params=None, *, origin=None, max_work=None,
  cancellation=None)` reads every instance and returns an `Instances`, a
  sequence of `Data` in input order with `schema` and `to_json()` for the
  canonical document. A rejected instance fails the whole call.
- `spec.catalog(...)`, with the arguments of `read_all`, returns a
  `Catalog`, a sequence of `CatalogEntry` in input order, without instance
  data. An entry has `index`, `key`, an `int`, a `str` or `None`, and
  `rejection`, the instance's first failed check as a `gecode_iris.Error`,
  or `None`. `catalog.to_json()` returns the canonical catalog document.
- `max_work` bounds an operation's work, in implementation-defined units
  that grow with the input read and the values built; it is a nonnegative
  `int` below 2**64 (`TypeError` for another type, `bool` included, and
  `ValueError` outside the range). `cancellation` is a
  `CancellationToken()`, whose `cancel()` stops every operation that holds
  it, from any thread, and whose `cancelled` property tells whether it was
  called. Operations release the GIL, so another thread can cancel a
  running read. Either stop raises `gecode_iris.ResourceStop`, whose
  `reason` is `"work"`, `"cancelled"`, `"size"` for an input or spec too
  large to read, or `"nesting"` for a spec whose readers and expressions nest
  more than 256 levels deep, which `Spec.parse` raises with the location
  ([the rule](https://github.com/Gecode/iris/blob/main/conformance/README.md#nesting)
  says what a level is). A stop is not a language error: it has no code,
  is not a `gecode_iris.Error`, and leaves no partial result. Discarded
  instances count towards the budget of `catalog`. Parsing takes no limits,
  and there is no deadline; a caller can cancel from a timer.

### Views

- A read gives a `Data`, the root record. A record, or the selected arm of a
  variant, is a `Record` view: `data.jobs` and `data["jobs"]` give a field,
  `data["jobs", 0, "steps"]` the value at a path of field names and indices
  relative to the view, and `"$tag"` the tag of a variant's selected arm. A
  negative index counts from the end. An array is an `Array` view, a
  sequence with `len`, indices, slices, which give lists, and iteration; an
  absent optional element is `None`. A matrix of ints, decimals, bigints or
  floats is a `Matrix` view: `shape` is `(rows, columns)`, kept when there
  are no rows, `strides` is `(columns, 1)` in cells, `len` counts rows,
  `matrix[i]` is a row as a list, a slice such as `matrix[1:3]` a list of
  rows, and `matrix[i, j]` a cell.
- A scalar is an `int`, `float`, `bool` or `str`. An exact decimal is an
  `int` in its stored units: with `places` from its `Schema`,
  `Decimal(units).scaleb(-places)` is the exact value. A bigint is an exact
  `int` of any size, converted without Python's limit on long digit
  strings. The type `Value` describes what mapping access gives, and
  `PathStep` a step of a path.
- A `Record` has no public members of its own, so a field named `items`,
  `values`, `rows`, `count` or `name` is an attribute too. `Data` adds
  `project`, `column`, `to_dict`, `to_json`, `to_dzn` and `schema`; a field
  with one of those names is reachable by mapping access, `data["schema"]`.
  `iter(record)`, `len(record)` and `name in record` cover the present
  fields. The module functions inspect views: `fields(record)` gives the
  declared field names of a record or of its selected arm, absent ones
  included, `tag(record)` the arm's tag or `None`, `schema_of(view)` its
  `Schema`, and `to_python(value)` a deep copy.
- An absent optional field is `None` as an attribute, and mapping access
  raises `KeyError` for it, so `record["x"]` means the field is there. A
  path through an absent value raises `KeyError` too.
- Access errors are built-in exceptions that name the path reached:
  `AttributeError` for an unknown attribute, `KeyError` for an unknown field
  or a field of an arm that is not selected, `IndexError` for an index
  outside its array or matrix, and `TypeError` for a step that does not fit
  the value, such as an index into a record or a field of an integer.
- Views share the read's data and copy nothing. They are immutable, threads
  can share them, and they stay valid after the `Spec`, later reads and the
  `Instances` they came from are gone. Each access walks from the root to
  the view's value, so a view deep in the data costs one step per level.

### Copies

- `to_python(view)`, `data.to_dict()`, `array.to_list()`, `matrix.to_list()`
  and `data.project(...)` copy into plain Python values, which the type
  `PlainValue` describes: a `list` for an array, a `list` of rows for a
  matrix, a `dict` in field order for a record without its absent fields,
  and for a variant the `dict` of its selected arm's record with the tag at
  `"$tag"` first, as in the canonical JSON document. A copy shares nothing
  with the data, and copying is iterative, so deep nesting does not exhaust
  the stack.
- `data.project("jobs", "steps", "duration")` follows field names through
  the record and returns one list for each array on the way, so a job with
  no steps gives an empty list. The names are checked against the schema,
  beneath empty arrays too, and a path through a variant of more than one
  arm raises `KeyError`. `data.project()` is the whole record.

### Typed handles

- A typed handle names one entry of the result by its path and says what
  reading it gives. `declared(path, kind)` makes one, where `path` is a
  tuple of field names and `kind` a handle class with its value type:
  `IntField`, `BigIntField`, `FloatField`, `BoolField`, `StrField`,
  `RecordField`, `MatrixField` or `DynField`, all subclasses of `Field`.
  `iris.declared(("jobs", "steps", "machine"), iris.IntField[list[list[int]]])`
  reads a `list[list[int]]`: each array on the path adds a `list[...]`, and
  an entry that can be absent adds `| None`. Deeper than eight arrays, use
  `DynField`, which reads `Any`. A malformed path or kind raises
  `TypeError`.
- `data[handle]` checks the handle against the read's schema and returns
  the entry with the exact type that type checkers see. Each array on the
  handle's path becomes a fresh `list`, and a scalar becomes a Python value,
  but a record or matrix at the end of the path, also through a `DynField`,
  is a view that shares the read's data, as attribute and mapping access
  give. A path that the schema lacks raises `KeyError`, a value type
  or depth that differs from the schema's raises `TypeError`, and an absent
  value read through a handle without `| None` raises `KeyError`.
- Handles are keys with a `path` and nothing more: they have no operators,
  compare by identity and hold no data, so threads can share them. The
  handles that `gecode_iris.build` returns derive from these classes, so
  `data[handle]` reads them too. The views that `iris gen --lang python`
  prints are modules of declared handles and import only `gecode_iris`;
  importing `gecode_iris` never imports `gecode_iris.build`.

### Bulk access and narrowing

- `data.column(*names)` and `array.column(*names)` gather the scalar leaves
  that a path of field names reaches, through arrays, records and variants
  of one arm, in one pass with the GIL released, into a `Column` that owns
  them. A column has `names`, `kind` (`"int"`, `"bigint"`, `"float"`,
  `"bool"` or `"string"`), `places` for decimals, `rank`, the number of
  arrays on the path, `len`, the length of the outermost array, `values`,
  the flat leaves, `offsets`, for each array level below the outermost the
  start of each array's items followed by their number, so a ragged row is
  a range, `shape` and `strides`, in leaves, when every array of a level has
  one length and `None` otherwise, and `mask`, the presence of optional
  leaves or `None`. `to_list()` nests the leaves as `project` does. An
  optional value or a matrix in the middle of the path raises `TypeError`.
- With numpy installed, `column.to_numpy(dtype=None, *, fill=None)` copies
  the leaves once into a numpy array of `shape`, or a flat one for a ragged
  column: `int64` for ints and decimals, `float64`, `bool`, numpy's Unicode
  type for strings and `object` for bigints. `array.to_numpy()` is
  `array.column().to_numpy()`, and `matrix.to_numpy(dtype=None)` has the
  matrix's shape, empty dimensions included. An absent leaf raises
  `ValueError` naming its path unless `fill` replaces it. Without numpy,
  `to_numpy` raises `ImportError`.
- `dtype` narrows ints and bigints to an integer type, `"int8"` to
  `"uint64"` or the numpy type or dtype. Every value is checked first, and
  the first that does not fit raises `gecode_iris.NarrowingError`, an
  `OverflowError` with the value's full `path`, `value`, `target`, `min` and
  `max`; floats take no `dtype`. The message shows the first and last 20
  digits of a value of more than 80, and `value` is always exact.
  `narrow(view, key, target)` checks one int in the same way. The read stays valid after a failed conversion.

### Errors

- A language error raises `gecode_iris.Error`, with the attributes `code`,
  `error_class`, such as `"check"`, `message`, `line`, `column`, `path` and
  `origin`. `path` is the record path as a tuple of field names and
  indices, such as `("jobs", 0, "steps", 1, "machine")`, or `None`. The
  location is the input location when there is one, and otherwise the
  reader spec location; any part may be `None`. `input_location` and
  `spec_location` hold each location separately as a
  `Location(origin, line, column)` or `None`, and `input_span` and
  `spec_span` the byte offsets of each as a `range` or `None`. `context` is
  a tuple of `Witness(path, input_span, input_location)`, the values around
  a failed check's witness, outermost first, and empty for other errors.
  `str(error)` is the full diagnostic and `error.to_json()` the canonical
  error document. `call_site` is a `CallSite(filename, line, function)` for
  a spec built with `gecode_iris.build`, naming the code that added the
  failing statement, and `None` otherwise. `instance` is the zero-based
  index of the instance an error was found in, or `None`. Errors, resource
  stops and narrowing errors pickle.
- Host failures have no error code: `ResourceStop` for a limit, `OSError`
  subclasses such as `FileNotFoundError` for file access,
  `NotImplementedError` for an unimplemented feature, and `RuntimeError`
  otherwise.

The reader releases the GIL, and one `Spec` can be shared between threads.
It works on the caller's stack, on which the deepest reader specs need less
than 512 KiB in a release build, so they fit a thread with
`threading.stack_size(512 * 1024)`.
The Python `Spec` holds the Rust `Spec`, which is `Send` and `Sync`, so the
spec is parsed once and every read on any thread uses it.

## Public API and stability

Until publication the API can change freely; from publication,
[ADR 0025](../docs/adr/0025-public-contracts.md) sets what holds.

- Stable at publication: every name in `gecode_iris.__all__`, the typed
  handle classes and `declared` included, with their documented behavior;
  for an unchanged reader spec and library declarations, the names, handle
  types, nesting and presence of what `iris gen --lang python` prints; and
  the `iris` script under the CLI contract of the
  [CLI README](../rust/iris-cli/README.md).
- Not covered: human messages and `str(error)`, `repr`, docstrings, the
  layout of generated modules and the alias they import `gecode_iris` as.
- Internal: `gecode_iris._native` and every module or attribute whose name
  starts with an underscore, among them `Spec._parse_built`,
  `Spec._call_sites`, `_handle_values`, `run_cli` and the `_iris_read`
  protocol through which `data[handle]` reads a handle.
- The builder, `gecode_iris.build`, has no stability tier yet. Task v1-013
  decides it after the trial recorded in
  [the API inventory](../docs/api-surface.md#61-python); the data and view
  guarantees above hold whichever way a reader spec was written.
- Copies: views copy nothing; `project`, `to_python`, `to_dict` and
  `to_list` copy into plain values; `data[handle]` builds fresh lists for
  the arrays on its path but returns records and matrices as views; a
  `Column` owns the leaves it gathered; `to_numpy` copies once into the
  numpy array.
- Lifetimes and threads: a `Data`, its views and every `Instances` stay
  valid after the `Spec`, later reads and the values they came from are
  gone. `Spec`, `Data`, views, handles and `CancellationToken` can be
  shared between threads.

`release-check/` holds a hand-written client of these contracts, separate
from the generator's tests: it generates views of fixed copies of three
reader specs, type-checks the client against them with mypy and pyright in
strict mode, and runs it on the installed package. Update the client with
each intentional change to the contract until publication; see
[its README](release-check/README.md).

## Spec builders

`gecode_iris.build`, imported as `ib` by convention, writes an Iris 1.0
reader spec from Python code. It follows the
[builder design brief](../docs/builders.md) and the Rust
`gecode_iris::build` module statement for statement: `b.source()` returns
the emitted text, and `b.build()` parses it into an ordinary `Spec`. The
builder is pure Python. The `build_*.py` files in `examples/` build each
reader spec of `formats/` this way.

```python
from gecode_iris import build as ib

b = ib.SpecBuilder()
n = b.field("n").read(ib.int_range(0))
with b.field("pairs").each(n).block() as pair:
    left = pair.field("left").read(ib.int_)
    right = pair.field("right").read(ib.int_)
    pair.check(left <= right, "a pair is ordered")
data = b.build().read(b"2  1 2  3 5")
data[right]  # [2, 5], typed list[int]
```

- A field is `field(name)`, the prefixes `.each(n)`, `.line()` and the
  others, then `.read(reader)`, or a block entered with `with`:
  `.block()`, `.pattern()`, `.keyed(...)` or `.choice()`. `instances()`,
  `sections(...)` and the conditionals are blocks too.
- The scope a `with` gives is one of `Scope0` to `Scope8`, after the number
  of arrays above it. Each definition returns a handle, such as
  `IntField[V]` or `StrField[V]`, where `V` is what `data[handle]`
  returns: each array adds a `list[...]`, and a field that can be absent
  adds `| None`. Deeper than eight arrays, a handle is a `DynField`, which
  reads `Any`. A block's record handle is `scope.record`.
- `required(handle)` asserts presence, and `compute(name, expr,
  as_=ib.IntField[list[int]])` gives a computed field a handle type of its
  own. `build()` checks every handle against the success schema.
- The arms of a choice may give one field different value types or depths.
  Each arm's handle has the types of its own arm, and `data[y.dynamic()]`
  reads the field of whichever arm the input selected.
- Handles are expressions, and Python operators build Iris expressions.
  Iris `/` and `%` are `ib.div` and `ib.rem`, and `/`, `//`, `%` and `**`
  raise `TypeError`. `and`, `or` and `not` cannot build expressions; use
  `&`, `|` and `~`. `x is tag` is `x.is_("tag")`, and a record expression
  reads a field through `get(handle)` or `member(name)`. Since `==` builds
  an expression, compare handles with `is`.
- A line pattern is a t-string on Python 3.14 and later, `t"{n} {m}"`, and a
  tuple of text and parts on every version, `(n, " ", m)`.
- A statement that breaks a builder rule is recorded, with a `kind` such
  as `"scope"` or `"printable"`, and the builder goes on. `b.build()` raises
  the first recorded failure as an `ib.BuildError`, and wraps a language
  error of the emitted text in a `BuildError` of kind `"language"`.
  `error.call_site` names the line of the statement that failed. Frames
  inside `gecode_iris.build` and functions decorated with
  `@ib.track_caller` are skipped, so a helper that adds statements can
  report its caller.

Type checkers read the handle types from the stub
`python/gecode_iris/build/__init__.pyi`, which
`uv run --no-sync python -I scripts/build-stub.py` writes from
`scripts/build-stub.pyi.in`; `tests/test_package.py` checks that it is
current. `iris gen builder --lang python SPEC` prints a builder program
for a spec; an entry that no statement of the program has a handle of,
such as a field of a record type that a whole record reads, gets one by
`iris.declared(path, handle type)`. `rust/gecode-iris`'s ignored
`python_round_trip` test runs
one for every spec in `conformance/cases/1.0` and `formats`; see
[gecode-iris-gen](../rust/iris-gen/README.md#python-views) for its command.

A text spec gets the same handles from `iris gen --lang python SPEC`, which
prints a module with one handle per entry of the result, named after its
path and made by `iris.declared(path, handle type)` from the data API, so a
view imports `gecode_iris` alone:

```python
jobs_steps_machine = iris.declared(("jobs", "steps", "machine"), iris.IntField[list[list[int]]])
```

`data[jobshop.jobs_steps_machine]` then reads and types the entry as a
builder's handle does. A declared handle comes from no builder, so no
builder accepts it: type checkers reject it as an expression, and the
builder raises `TypeError` naming the declared handle. `rust/gecode-iris`'s
ignored `python_views` test checks
the generated views of every spec in `conformance/cases/1.0` and `formats`
with ruff, ty, pyright and mypy, and reads each case through them; see
[gecode-iris-gen](../rust/iris-gen/README.md#python-views) for its command.

## The `iris` command

The package installs an `iris` console script, the same command as the Rust
`iris` binary: `iris check`, `read`, `list`, `fmt`, `gen`, `lsp` and
`conformance` take the same options and produce the same output and exit
statuses (2 for a usage error, 1 for an Iris error or a failure to read a
file). `iris read` selects an instance with `--index N` or `--key K`, reads
every instance with `--all`, takes `--param NAME=VALUE` and `--library FILE`,
and stops at the limits of `--max-work` and `--max-file-bytes`; `iris list
--json` prints the catalog document. The [CLI
README](../rust/iris-cli/README.md#reading-input) describes them.
Installing the package into an environment, or running `uvx --from
gecode-iris iris`, is enough to use it without a Rust toolchain.

The command line is the Rust library function `gecode_iris_cli::run`, which the
extension exposes as `gecode_iris._native.run_cli(argv)`. The script,
`gecode_iris._cli:main`, adds no command logic. It flushes Python's
`sys.stdout` and `sys.stderr`, restores the default `SIGINT` handler so that
Ctrl-C stops a long run such as `iris lsp`, and exits with the status that
`run_cli(sys.argv)` returns. The Rust code reads and writes the process's
standard streams directly, and help and usage messages take the program name
from `sys.argv[0]`. `tests/test_cli.py` runs the installed script and compares
its output with the Rust binary's recorded output.

## Layout

`python/` is a Cargo workspace of its own, with its own `Cargo.lock`. Its
crate, `gecode-iris-python`, depends on `rust/gecode-iris` and
`rust/iris-cli` by path and builds the extension module
`gecode_iris._native`. The Python sources are in
`python/python/gecode_iris`, in maturin's mixed layout, and the tests in
`python/tests`.

The crate's modules in `src/` are `spec` (parsing and the operations),
`library` (`Library`), `limits` (`CancellationToken` and the limits of an
operation), `data` (`Data` and copies), `view` (`Record`, `Array`, `Matrix`
and the module functions), `bulk` (`Column`, numpy transfer and checked
narrowing), `schema` (building `Schema` objects), `instances` (`Instances`
and `Catalog`), `error` (failures as exceptions) and `cli` (the `iris`
script). The pure-Python modules hold the plain value types: `_data`
(`Value`, `PlainValue`, `PathStep` and `BigInt`), `_error` (`Error`,
`Location`, `CallSite`, `Witness`, `ResourceStop` and `NarrowingError`) and
`_schema` (`Schema`). `_native.pyi` types the extension.

`bench/reader.py` is the Python phase program of
[`scripts/reader-benchmark.py`](../scripts/README.md#benchmark-the-readers),
whose results are in [the reader
measurements](../docs/1.0-reader-performance.md).

The crate does not join the `rust/` workspace because:

- The `cargo build`, `clippy` and `test --workspace` commands and the Rust
  CI would then build the PyO3 crate on every platform, and cargo-dist would
  plan it as a release package.
- A member outside `rust/` would need an unusual pointer back to that
  workspace.
- The wheel builds compile only `python/`, inside manylinux and musllinux
  containers.

`Cargo.lock` started as a copy of `rust/Cargo.lock`, so the crates both
workspaces use have the same versions. `pyproject.toml` sets `locked = true`
for maturin, so every build uses the lockfile as committed. When a crate in
`rust/` gains or updates a dependency, the Python build fails until someone
refreshes the lockfile from the repository root:

```sh
cargo update --manifest-path python/Cargo.toml --workspace
```

That command keeps the versions already in the lockfile, but it picks the
newest version of a crate that `python/Cargo.lock` does not list yet. Pin any
such crate that `rust/Cargo.lock` also lists to that version, for example
`cargo update --manifest-path python/Cargo.toml -p toml --precise
1.1.8+spec-1.1.0`.

## Minimum Python version

The package uses the stable ABI (abi3) and supports Python 3.10 and later.
The floor appears in two places: the `abi3-py310` feature of `pyo3` in
`Cargo.toml` decides the ABI, and `requires-python` in `pyproject.toml`
reaches the wheel metadata, since maturin does not derive it.
`tests/test_package.py` fails when they differ. To raise the floor, change
both.

## Build and test

The tools are uv for environments, interpreters, dependencies and running
tools; maturin 1.16.0, through `uvx`, for the extension; ruff for linting and
formatting; ty for type checking; and pyright and mypy for the stub checks.
The `lint` dependency group in `pyproject.toml` pins the exact versions of
ruff, ty, pyright and mypy, and CI installs the same group. The `docs` group
pins pdoc for the [API reference](#api-reference). ruff and ty are
configured in `pyproject.toml`. The Rust crate builds with the toolchain that the
repository's `rust-toolchain.toml` pins, as `rust/` does.

Set up a development environment in `python/`:

```sh
uv venv --python 3.15
uvx maturin@1.16.0 develop --uv
uv pip install --group test --group lint --group docs
uv run --no-sync pytest
```

`maturin develop` builds the extension into `python/gecode_iris/` and
installs the package into `.venv` in editable mode, so Python changes apply
at once. Run it again after a Rust change, and add `--release` before a
conformance run. `--no-sync` keeps `uv run` from creating a `uv.lock` and
reinstalling the package over the development build.

Lint, format and type-check in `python/`, after the setup above, since ty
resolves `pytest` and `pdoc` from `.venv`:

```sh
uv run --no-sync ruff format --check
uv run --no-sync ruff check
uv run --no-sync ty check
```

The package ships `py.typed` and the stub `python/gecode_iris/_native.pyi`
for the compiled module, so type checkers see `Spec` and `Data` with their
full signatures. `tests/test_package.py` fails when the stub and the module
declare different names. The builder's stub names numpy's array type;
numpy is optional, so `[tool.ty.analysis]` lets ty pass without it, and
treats that type as unknown. ty skips `tests/typecheck/data_misuse.py`,
whose errors are intended. `tests/conftest.py` and `tests/test_examples.py`
skip the files that
[`python-tests.json`](../conformance/gaps/python-tests.json) lists, which
are none now, and `tests/test_inventory.py` checks that every listed file
exists, names its task and has a live replacement.

Run the test suite without numpy and with it. `--with` adds numpy for one
run without installing it into `.venv`; the tests that need numpy are
skipped in the first run:

```sh
uv run --no-sync pytest
uv run --no-sync --with numpy pytest
```

pyright and mypy check the stubs through two files in `tests/typecheck/`.
Both checkers must accept `data_usage.py`, which uses the documented API,
and report an error on each line of `data_misuse.py` that ends in an
`# error:` comment:

```sh
uv run --no-sync mypy tests/typecheck/data_usage.py
uv run --no-sync pyright tests/typecheck/data_usage.py
uv run --no-sync mypy tests/typecheck/data_misuse.py
uv run --no-sync pyright tests/typecheck/data_misuse.py
```

The last two commands exit with status 1. Each reports errors on every
marked line and on no other line.

The builder's handle types have the same pair of files, `build_usage.py`,
whose `assert_type` calls pin the type of each value type, depth and
presence, and `build_misuse.py`. `build_tstrings.py` uses t-strings, so the
checkers read it as Python 3.14:

```sh
uv run --no-sync --with numpy mypy tests/typecheck/build_usage.py
uv run --no-sync --with numpy pyright tests/typecheck/build_usage.py
uv run --no-sync --with numpy mypy tests/typecheck/build_misuse.py
uv run --no-sync --with numpy pyright tests/typecheck/build_misuse.py
uv run --no-sync --with numpy mypy --python-version 3.14 tests/typecheck/build_tstrings.py
uv run --no-sync --with numpy pyright --pythonversion 3.14 tests/typecheck/build_tstrings.py
```

ty skips the misuse files and the t-string files; check the t-string files
with `uv run --no-sync ty check --python-version 3.14
tests/test_build_tstrings.py tests/typecheck/build_tstrings.py`.

The format builders in `examples/` give each handle the exact type that
`data[handle]` returns, so both checkers in strict mode check them against
the stub, with the test that reads every format case through them:

```sh
uv run --no-sync mypy examples/build_*.py tests/test_format_builders.py
uv run --no-sync pyright examples/build_*.py tests/test_format_builders.py
```

Check the Rust crate from the repository root:

```sh
cargo fmt --manifest-path python/Cargo.toml --all -- --check
cargo clippy --manifest-path python/Cargo.toml --all-targets --locked -- -D warnings
```

The crate has no Rust tests; pytest, including its conformance test, covers it.

To test the abi3 wheel on the oldest supported Python, build it and install
it into a fresh environment in `python/`. uv downloads a managed Python 3.10
when none is installed:

```sh
uvx maturin@1.16.0 build --release --out target/wheels
uv venv --python 3.10 "$TMPDIR/iris-py3.10"
uv pip install --python "$TMPDIR/iris-py3.10/bin/python" target/wheels/*.whl --group test
"$TMPDIR/iris-py3.10/bin/python" -m pytest
```

`tests/test_cli.py` then runs the `iris` script that the wheel installed into
that environment.

The release check of the [public API](#public-api-and-stability) needs
numpy and the `lint` group, and runs with any interpreter whose environment
has the package installed, the development one included:

```sh
uv run --no-sync --with numpy python -I release-check/check.py
uv pip install --python "$TMPDIR/iris-py3.10/bin/python" numpy --group lint
"$TMPDIR/iris-py3.10/bin/python" -I release-check/check.py
```

## Guide examples

`examples/` holds the examples of the site's
[Python guide](https://iris.gecode.dev/using/python/), each with its recorded
standard output in a `.out` file. `tests/test_examples.py` runs every `.py`
example with the installed package, and every `.sh` example, which is one
`iris` command line, with the installed console script. Both run from the
repository root, since the examples read files under `formats/`, and the test
compares their output with the recording. An example whose first line is
`# Needs numpy.` runs only when numpy can be imported, so run pytest with and
without numpy as above.

The site renders each file with its recorded output, and its build fails when
a file in `examples/` does not appear in the guide or a `.sh` recording
differs from the Rust CLI. After changing an example, run it from the
repository root and update its `.out` file.

The `build_*.py` examples are the format builders, one per directory in
`formats/`. Each function, named after its format, returns a named tuple of
the built `Spec` and the typed handles that a solver needs, and each example
reads real cases of its format. `tests/test_format_builders.py` (part of
pytest) reads every case of every format through the spec the format's
builder builds, with the case's operation, selector and parameters, and
compares the data or error document with the expected one, spec spans
aside: a built spec prints one statement to a line, so its spans differ
from those of the format's text, and the conformance runner, which compares
them, cannot judge it. In their place, an error whose expected document has
a spec span must name its statement's line in the builder's file as
`call_site`, and one without must have none. The test also checks each
error's `code`, `path`, `input_span` and `instance` attributes, and that
each built spec has the schema of the format's text.
Run it alone with `uv run --no-sync pytest tests/test_format_builders.py`.

## API reference

The site hosts an API reference at
[`/using/python/api/`](https://iris.gecode.dev/using/python/api/), and one of
the spec builder `gecode_iris.build` at
[`/using/python/api/build/`](https://iris.gecode.dev/using/python/api/build/),
generated from the stubs and docstrings by pdoc, which the `docs` group pins. pdoc was
chosen over mkdocstrings because it is a library without a site generator:
`docs/reference.py` renders each module into an HTML fragment with the
templates in `docs/templates/`, and the Astro site places the fragment in a
Starlight page with its own outline and Tailwind styles. mkdocstrings runs
inside MkDocs, a second site with its own theme, navigation and build.

pdoc imports the package and reads a `.pyi` stub only for the module it
documents. `Spec` and `Data` come from `_native` but are documented in the
package, so `reference.py` applies `_native.pyi` to them itself. It also names
the `Value` and `NDArray` aliases in signatures instead of expanding them, and
reads `Entry` and `Error` from the modules that define them, since the
package sets their `__module__` to `gecode_iris`. The output does not depend
on whether numpy is installed.

The builder's stub refers to classes before it defines them, which pdoc's
import of a stub does not allow, so `reference.py` runs its statements in an
order that defines each name first. The stub decides what the builder's page
shows: each overload of a statement, typed by the depth of its scope, a class's
bases with private ones replaced by theirs, and the members a scope inherits
from the private `_Statements` and `_Nested` on the page of each scope class.
A link to a member inherited from a public base leads to that base's section.

`npm run build` in `site/` runs `site/scripts/prepare-python-api.mjs`, which
builds a wheel with `uvx maturin@1.16.0 build`, installs it with the `docs`
group into a temporary Python 3.15 environment, and runs `reference.py`. The
output, `site/src/generated/python-api.json`, is an ignored build output. To
render it from the development environment, run
`uv run --no-sync python docs/reference.py OUTPUT.json` in `python/`.

## Conformance

`tests/conformance_driver.py` is the conformance driver. It speaks the
[driver protocol](../conformance/README.md#driver-protocol) through the
public API only. Run the 1.0 cases from the repository root, with `PY` set to
the interpreter of an environment where the package is installed. `-I` keeps
the source tree off `sys.path`, so the installed package is what runs:

```sh
PY="$PWD/python/.venv/bin/python"
(cd rust && cargo run --locked -p gecode-iris-conformance -- run --version 1.0 --driver "\"$PY\" -I \"$PWD/../python/tests/conformance_driver.py\"" ../conformance/cases/1.0)
```

The binding adds no reader behavior, so it fails exactly the unfinished
cases that [`rust.json`](../conformance/gaps/rust.json) lists, and
`tests/test_conformance.py` (part of pytest) requires that through the
installed `iris conformance`. This development accounting is not a
conformance pass.

## Source distribution

The crates in `rust/` that the package depends on are outside `python/`, and
`maturin sdist` copies them into the source distribution. A crate must
therefore not read files outside its own directory at build time;
`gecode-iris-conformance` embeds copies of the two Specification files it needs for
this reason (see [its README](../rust/iris-conformance/README.md)). To check
that the source distribution builds, build a wheel from it outside the
checkout, in `python/`:

```sh
uvx maturin@1.16.0 sdist --out dist
uv build --wheel --out-dir "$TMPDIR/iris-sdist" dist/*.tar.gz
```

## Continuous integration

[`.github/workflows/python.yml`](../.github/workflows/python.yml) runs on
changes to `python/`, `rust/`, `conformance/`, `formats/` and the workflow
itself. It publishes nothing. For a `python-vVERSION` tag,
[`python-release.yml`](../.github/workflows/python-release.yml) runs it and uploads
what it built; see [RELEASING.md](../RELEASING.md#python).

- `lint` installs the `test`, `lint` and `docs` groups and runs the
  formatter, linter and type checks above, the pyright and mypy checks of
  `data_usage.py` and `data_misuse.py`, and `cargo fmt` and `clippy` for the
  crate. For `data_misuse.py` it
  compares the lines each checker reports with the lines marked `# error:`.
- `wheel` builds one abi3 wheel per platform with `PyO3/maturin-action` and
  maturin 1.16.0, using
  the committed `Cargo.lock`: manylinux and musllinux for x86_64 and aarch64,
  macOS for arm64 and x86_64, and Windows for x86_64.
- `sdist` builds the source distribution, then builds a wheel from it outside
  the checkout and imports it.
- `test` installs each wheel into a new uv environment, on Python 3.10 and
  3.15, and runs pytest without and with numpy, which includes the 1.0
  conformance accounting, and the `iris` script. The musllinux wheels run in
  an Alpine container.
- `client` installs the manylinux x86_64 wheel with numpy and the `lint`
  group on Python 3.10 and 3.15 and runs the
  [release check](release-check/README.md).

The [site workflow](../.github/workflows/site.yml) also runs on changes to
`python/`, since its build renders the API reference from the package. Until
the site moves to 1.0 it selects the saved 0.1 `python/` directory, as it
does `rust/`.
