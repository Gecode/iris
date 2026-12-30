# typescript

The npm package `gecode-iris` gives JavaScript and TypeScript the Rust
reference implementation, compiled to WebAssembly from the crate
[`rust/iris-js`](../rust/iris-js/README.md). It reads Iris 1.0. The package
adds no reader behavior: parsing, reading and errors come from
gecode-iris-core, and the package only copies the record of a read into
JavaScript values, so a conformance difference is a binding bug. `PLAN.md`
§8.16 describes the package; milestone M4f builds it.

```ts
import { readFileSync } from "node:fs";
import { Spec } from "gecode-iris";

const spec = Spec.parse(readFileSync("jobshop.iris"), "jobshop.iris");
const data = spec.read(readFileSync("jobs.txt"), "jobs.txt");
data.get(["jobs", 0, "steps", 1, "duration"]); // 3
data.project(["jobs", "steps", "duration"]); // [[4, 3], []]
process.stdout.write(data.toCanonicalJSON());
```

The [spec builder](#spec-builder) builds Iris 1.0 reader specs, and
`examples/` holds a builder for every format of the format library.

The package is ESM only and needs Node 22.12 or later. It runs in Node,
browsers, workerd (Cloudflare Workers) and other edge runtimes; see
[Runtimes](#runtimes).

## Install

The package is on [npm](https://www.npmjs.com/package/gecode-iris). Install it
with:

```sh
npm install gecode-iris
```

To use unreleased changes, build it from a checkout as described in
[Build](#build). In an npm project beside an Iris checkout named `iris`:

```sh
(cd ../iris/typescript && npm ci && npm run build)
npm install ../iris/typescript
```

npm links the checkout's package directory, so rerun the build after updating
the checkout. The site's
[TypeScript guide](https://iris.gecode.dev/using/typescript/) shows these
commands; its build checks that they still appear here.

## Build

Building needs stable Rust with the `wasm32-unknown-unknown` target,
wasm-bindgen-cli 0.2.129 and Node 22.18 or later, which runs the TypeScript
build script and tests directly. npm installs Binaryen's `wasm-opt`, the
TypeScript compiler, and Playwright and Wrangler for the smoke tests.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --locked --version 0.2.129
npm ci
npm run build
```

`npm run build` runs [`scripts/build.ts`](scripts/build.ts). It checks the
wasm-bindgen version against the pin in `rust/iris-js/Cargo.toml`, builds the
crate with the workspace's `wasm` profile, generates the glue into `wasm/` with
`--target web --omit-default-module-path`, optimizes the module with `wasm-opt
-Oz`, validates it and prints its raw and gzip sizes, writes the base64 module
of the inline entry and prints its sizes, and compiles `src/` into `dist/`. `wasm/` and `dist/` are build output and are not committed. The build
respects `CARGO_TARGET_DIR`.

## Language version

`languageVersion(): string` reports `"1.0"` from the Rust reader through every
package entry point. With `gecode-iris/manual`, await `initialize()` before
calling it, as for `Spec.parse`. Under
[ADR 0019](../docs/adr/0019-reading-0-1-after-1-0.md), the package reads one
language version and offers no host version selection. The conformance driver
checks `--version` against the report before opening the reader spec, and
refuses another version with an `E-CALL-VERSION` error document and exit
status 1.

## Runtimes

Spec builders define specs at module scope, so every entry point loads the
WebAssembly module before an importing module evaluates: `Spec.parse` works
in the importing module's top level, with no `await` and no `initialize()`.
The export conditions of `gecode-iris` choose the entry point:

| Condition | Entry point | How it loads the module |
|---|---|---|
| `workerd`, `edge-light` | `dist/workerd.js` | A static import of `wasm/iris_js_bg.wasm`, which the runtime's bundler compiles; then synchronous instantiation |
| `node` | `dist/node.js` | Reads the file and compiles it synchronously, so `require("gecode-iris")` works as well as `import` |
| `browser`, and `default` for other runtimes | `dist/browser.js` | Top-level `await` fetches `new URL("../wasm/iris_js_bg.wasm", import.meta.url)` |

- **Node**, and Deno and Bun through their `node` condition: `import` and
  `require()` both load the module synchronously. `require()` of an ES module
  needs Node 22.12 or later.
- **Browsers:** an importing module waits for the browser entry's top-level
  `await`, so its own top level runs after the module is loaded. Bundlers
  differ in how they handle the `new URL(..., import.meta.url)` pattern:
  - `vite build` (Vite 7) and webpack 5 recognize it and emit the `.wasm` file
    as an asset. Vite's dev server pre-bundles dependencies and leaves the
    URL pointing at a missing file, so exclude the package with
    `optimizeDeps: { exclude: ["gecode-iris"] }` in `vite.config.js`.
  - esbuild (0.28) bundles the JavaScript but neither emits the `.wasm` file
    nor rewrites the URL, even with a `file` loader for `.wasm`
    ([esbuild#795](https://github.com/evanw/esbuild/issues/795)). With esbuild
    and other bundlers that do not support the pattern, import
    `gecode-iris/inline`, which needs no asset; or copy
    `wasm/iris_js_bg.wasm` into your output yourself and load it with
    `gecode-iris/manual` and `initialize()` from its URL.

  Without a bundler, serve the package directory and map `gecode-iris` to
  `dist/browser.js` in an import map.
- **workerd and edge runtimes:** Wrangler resolves the `workerd` condition and
  uploads the `.wasm` file as a compiled module, the only way workerd allows
  WebAssembly. `edge-light` uses the same entry point but has no test; a
  bundler that needs a suffix such as `?module` on `.wasm` imports cannot use
  it.

### `gecode-iris/inline`

The `inline` entry point embeds the module as base64 in
`wasm/iris_js_inline.js` and compiles it synchronously, so it needs no file
access, `fetch` or bundler support, and it works anywhere that compiles
WebAssembly from bytes; workerd does not. The embedded module is 840,131
bytes (820 KiB) raw and 358,706 bytes gzipped, a third more than the 630,083
bytes (615 KiB) raw and 272,736 bytes gzipped of the `.wasm` file; `npm run
build` prints both. Chrome compiles modules up to 8 MB synchronously on the
main thread, so the inline entry also works in a page.

### `gecode-iris/manual` and `initialize()`

`gecode-iris/manual` exports the same API but loads nothing. Await
`initialize(source)` before the first `Spec.parse`, which throws until then.
The source is a `WebAssembly.Module`, the module's bytes, a `Response`, or a
URL to fetch, or a promise of any of these; for example the module on a CDN:

```ts
import { initialize, Spec } from "gecode-iris/manual";

await initialize(new URL("https://cdn.example.com/iris_js_bg.wasm"));
const spec = Spec.parse(text);
```

Every entry point exports `initialize`. Once one load has started, later calls
return its promise and ignore their source, so calling it after an entry point
has loaded the module does nothing. Exactly one module instance is ever
installed: if an entry point that loads synchronously, such as
`gecode-iris/inline`, is imported while a load is pending, the pending load
resolves without replacing it. A failed load may be retried.

### Content Security Policy

WebAssembly compilation is governed by `script-src`. A page with a strict
Content-Security-Policy must allow it with `'wasm-unsafe-eval'`, for both the
browser and the inline entry points:

```text
Content-Security-Policy: script-src 'self' 'wasm-unsafe-eval'
```

Without it, loading the package fails with a `CompileError` that names the
policy.

## API

- `Spec.parse(text, origin = "<string>", { libraries })` parses and checks a
  reader spec. A string is encoded as UTF-8; a `Uint8Array` is used as given,
  so invalid UTF-8 throws `E-SPEC-UTF8`. `libraries` is an iterable of
  [`Library`](#libraries) objects, registered in order, whose constants
  qualified names such as `Gecode.max_int` use. `spec.libraries` returns
  them, `spec.source` the text, `spec.schema` the `RecordSchema` of a read's root record, and
  `spec.keySchema` the `Schema` of an instance key, or `null` for a spec
  without `instances`.
- `spec.read(input, origin = "<input>", { params, maxWork, signal })` reads
  one instance from a string or a `Uint8Array`. `params` is an object of
  strings or an iterable of `[name, value]` pairs, such as a `Map`; pairs are
  applied in order, and an unknown name is the language error
  `E-CALL-PARAMETER`. `maxWork` and `signal` are described in
  [Work budgets and cancellation](#work-budgets-and-cancellation).
- For a spec with `instances`, `{ selector: { index } }` reads the instance
  at an index counted from 0 and `{ selector: { key } }` the one whose key is
  that int, a `number` or `bigint`, or that string; without a selector, the
  input must hold exactly one instance. A malformed selector throws
  `TypeError`, a negative index or a value outside the signed 64-bit range
  `RangeError`, and a key of the wrong type is the language error
  `E-CALL-SELECTOR`.
- `spec.readAll(input, origin, options)` returns `Instances`, every
  instance as `Data` in input order, with `length`, `at(index)` (which, like
  a catalog's, throws `TypeError` for an index that is not an integer),
  iteration, `schema`, `toJSON()` for the plain JSON value of each instance, whose
  `NarrowingError` path starts with the instance's index, `toPlainJSON()`
  for their plain JSON text as an array, and `toCanonicalJSON()` for the
  canonical document. A rejected instance fails the whole call.
- `spec.catalog(input, origin, options)` returns a `Catalog` of
  `CatalogEntry` objects in input order, without instance data. An entry has
  `index`, `key`, an `InstanceKey` such as `{ type: "int", value: 7n }` or
  `null`, and `rejection`, the instance's first failed check as an
  `IrisError`, or `null`. `catalog.toCanonicalJSON()` returns the canonical
  catalog document, and `catalog.toJSON()` the same document as a plain
  object, with an int key as a `number`: a key beyond
  `Number.MAX_SAFE_INTEGER` in magnitude throws `NarrowingError` with the
  path `["catalog", index, "key", "value"]`, as an int does in
  `data.toJSON()`.
- `spec.dzn(input, origin, { params, selector, maxWork, signal })` reads one
  instance as `spec.read` does and returns the dzn text of the
  Specification's export. The WebAssembly module renders it, since `Data`
  keeps no handle into the module. A schema without a dzn form throws
  `E-EXPORT-SCHEMA`, colliding names `E-EXPORT-NAME`, and a string that
  contains NUL `E-EXPORT-VALUE`.
- A read gives `Data`, the root record, and `data.schema` its
  `RecordSchema`. A `Path` is an array of field names and indices, such as
  `["jobs", 0, "steps", 1]`; a negative index counts from the end.
  `data.get(path)` returns a copy of the value that `path` selects, and
  `data.get([])` the whole record. An index also selects a row of a matrix,
  and a second index a cell. A path that ends at an absent optional value
  gives `null`, and a step past one throws `RangeError`. `data.has(name)`
  tests for a field of the root record.
- `data.project(names)` follows field names through every array on the way
  and keeps one JavaScript array per Iris array, so
  `data.project(["jobs", "steps", "duration"])` gives `[[4, 3], []]` with the
  empty job in place, and `null` for each absent optional value at the end.
  The names are checked against the schema, so a wrong name, or one past an
  optional value, fails even beneath an empty array.
- `data.toObject()` returns the root record. Values copy into `number`,
  `boolean`, `string`, arrays, and objects whose own properties are the
  fields in declaration order, a field named `__proto__` included. A matrix
  copies into an array of rows. An absent optional value copies into `null`,
  and an absent field has no property, as in the canonical JSON document. A
  float copies into `number`, and an exact decimal into the integer of its
  stored units. A `bigint` value copies into an integer as an int does. A
  variant copies into the object of its selected arm's record, with the
  arm's tag as the property `$tag` before the fields, so `$tag`
  discriminates the arms. A path step `"$tag"` selects the tag, a path to a
  field that only another arm declares throws `RangeError`, and a
  projection passes only through a variant of one arm. With the option
  `{ bigint: true }`, `get`, `project` and `toObject` return integers and
  bigints as `bigint`.
- `data.root` is the root record as a [view](#views), and
  `data.column(names)` gathers the leaves of a projection at once into a
  [column](#columns).
- `data.toJSON()` returns the plain JSON value of the Specification's data
  chapter, so `JSON.stringify(data)` writes the record once as structured
  JSON: a copy as `toObject()` gives it, except that a `bigint` value is a
  string of its digits. An int beyond `Number.MAX_SAFE_INTEGER` in
  magnitude throws `NarrowingError` with its path, rather than round.
  `JSON.stringify` also writes negative zero as `0` and an integral float
  without its fraction.
- `data.toPlainJSON()` returns the same plain JSON as text, without a
  trailing newline, with every int as its exact integer token across the
  64-bit range, floats as their shortest round-trip decimals with negative
  zero kept, and bigints as strings. Read it back with a lossless JSON
  parser, since `JSON.parse` rounds large integer tokens.
- `data.toCanonicalJSON()` returns the canonical JSON document, ending in a
  newline: the schema and the data, with matrices as
  `{"shape": [rows, columns], "rows": [...]}`, which keeps the shape of a
  matrix without rows, and bigints as strings of their digits. The package
  writes both texts from the decoded columns, in schema order. Dzn text
  comes from `spec.dzn`.
- Every copying accessor returns a copy, so changing a returned value never
  changes the data. Views and columns never change either, and a later read,
  or disposing of the spec, never changes data read before it.
- `schemaJSON(schema)` writes a schema as the canonical document writes it.
  A `Schema` is a tagged object such as `{ kind: "array", element: ... }`,
  `{ kind: "record", fields: [[name, schema], ...] }` or
  `{ kind: "variant", arms: [[tag, record], ...] }`; a decimal is
  `{ kind: "int", places }`.

### Views

`data.root` is a `RecordView`, a read-only object whose fields are getters
on its prototype, in declaration order, so `data.root.jobs.at(0).steps`
works without copying. Views share the decoded columns and copy nothing
until asked. A view's values are `ViewValue`s: an int, decimal (in its
stored units) or bigint is a `bigint`, a float a `number`, a bool or
string itself, a record or the selected arm of a variant a `RecordView`, an
array an `ArrayView`, and a matrix a `MatrixView`.

- A `RecordView` of a variant's arm has the arm's tag as `$tag`. An absent
  optional field is `undefined` and keeps its name in `fields(view)`; a
  field that the record does not declare is `undefined` and not `in` it.
  `tag(view)` returns the arm's tag or `null`, `schemaOf(view)` the schema
  of a view's value, and `toPlain(view, options)` copies it as `data.get`
  does.
- An `ArrayView` has `length`, `at(index)`, which counts from the end when
  negative and gives `undefined` past either end, iteration, `toArray()` and
  `column(names)`. An absent optional element is `null`.
- A `MatrixView` has `shape` (`[rows, columns]`, kept when there are no
  rows), `strides` (`[columns, 1]` in cells), `length` (the rows),
  `at(row)` and iteration (copies of rows), `cell(row, column)`, `toArray()`
  and `toTypedArray(target)`.
- `narrow(view, path, target)` gives the int or bigint at `path` from a view,
  checked to fit `target`, as `number` or, for `int64` and `uint64`,
  `bigint`.

Setting a field or element fails, and throws `TypeError` in strict code.
`util.inspect` in Node shows a view's values. A view's fields are getters on
its prototype, not own properties, so `JSON.stringify` and `structuredClone`
of a view give `{}`; copy it with `toPlain` first, or write the whole read
with `JSON.stringify(data)`. Schemas are frozen.

### Columns

`data.column(names)` and `arrayView.column(names)` gather the scalar leaves
that a path of field names reaches through arrays, records and variants of
one arm into a `Column`, which owns its arrays. `values` holds the leaves in
document order: a `BigInt64Array` for ints and decimals, `bigint[]` for
bigints, a `Float64Array` for floats, a `Uint8Array` of 0 and 1 for bools,
or `string[]`, with a placeholder (zero, `false` or the empty string) for
each absent leaf. `kind`, `places`, `rank` (the arrays on the path),
`length` (the items of the outermost array) and `offsets` (one array of
starts and a total per level below the outermost) describe them; `shape`
and `strides` are given when every array of a level has the same length.
`mask` marks present leaves with 1, or is `null` when all are present.
`column.toArray()` nests the leaves as `data.project` does, and
`column.toTypedArray(target, { fill })` narrows them into one typed array,
with `fill` for each absent leaf.

### 64-bit integers

Iris ints are signed 64-bit, and `bigint` values have any size. The copying
accessors, `get`, `project`, `toObject`, `toArray` and `toPlain`, give
`number` by default and throw `NarrowingError` for a value beyond
`Number.MAX_SAFE_INTEGER` (2^53 - 1) in magnitude, rather than round it;
with `{ bigint: true }` they are always exact. Views give `bigint` always.
`data.toJSON()`, and so `JSON.stringify(data)`, gives ints as `number` and
throws `NarrowingError` in the same way; `toPlainJSON()` and
`toCanonicalJSON()` write every int exactly.

`NarrowTarget` names the types a conversion narrows to: `int8`, `uint8`,
`int16`, `uint16`, `int32`, `uint32`, `int64`, `uint64` and `number`, each
with its typed array (`Float64Array` for `number`). `toTypedArray` and
`narrow` check every value against the target, and `toTypedArray` without a
target gives a `BigInt64Array` of ints or a `Float64Array` of floats.

`NarrowingError` is a `RangeError` and not an `IrisError`: the data stays
valid. It has the exact `value` as a `bigint`, the `target`, its `min` and
`max`, and the `path` of the value from the root record, also through
views, columns and matrix cells. The message shows the first and last 20
digits of a value of more than 80, with the digit count, such as
`jobs[0].steps[1].duration: 9007199254740993 does not fit number
(-9007199254740991 to 9007199254740991)`.

### Libraries

A `Library` is a namespace of typed constants for a spec's qualified names.
`Library.parse(text, origin = "<library>")` reads a portable declaration, as
`iris read --library` does, and `Library.fromConstants(namespace,
constants)` builds the table from an object or from name/value pairs:

```ts
const gecode = Library.fromConstants("Gecode", {
  max_int: { type: "int", value: 2147483646n },
});
const spec = Spec.parse(text, "jobshop.iris", { libraries: [gecode] });
```

A value is tagged with its Iris type: `{ type: "int", value }` and
`{ type: "bigint", value }` with a `bigint`, `{ type: "float", value }`
with a finite `number`, `{ type: "string", value }` and
`{ type: "bool", value }`. A library has `namespace`, `origin`,
`declaration`, its portable text, and `constants`, a read-only `Map` in
declaration order; `library.equals(other)` compares them. An untagged value
throws `TypeError`, an `int` outside 64 signed bits `RangeError`, and an
invalid namespace, name or value an `IrisError`.

### Errors

A language error throws `IrisError`, a subclass of `Error`. Its fields come
from the canonical error document:

- `code`, such as `E-CHECK-FAILED`, and `message`, without a location;
- `inputSpan` and `specSpan`, each a `Span`
  (`{ origin, start, end, line, column }`, with byte offsets and a byte
  column counted from 1) or `null`. A spec error has only a spec span; a read
  error has an input span and usually the spec span of the responsible
  statement. A missing token has an empty span where it should be. `origin`
  is the origin given to `Spec.parse` or `read`, which the canonical document
  leaves out;
- `path`, the `Path` of the value the error is about, such as
  `["jobs", 0, "steps", 1, "machine"]`, or `null`;
- `instance`, the index of the instance being read, or `null`;
- `context`, the other values that took part, each a `Witness`
  (`{ path, inputSpan }`);
- `diagnostic`, the text `iris read` prints: location, message, input excerpt
  with a caret and spec line;
- `callSite`, for a spec made by the [spec builder](#spec-builder), the
  `{ file, line, column, function }` of the builder call that wrote the
  responsible statement, or `null`; the diagnostic then ends with a
  `call site:` line;
- `errorClass`, the class the Specification registers for the code:
  `"source"`, `"caller"`, `"input"`, `"structure"`, `"check"`,
  `"evaluation"` or `"export"`;
- `toCanonicalJSON()`, the canonical error document, and `toJSON()`, the
  same document as a plain object, so `JSON.stringify(error)` writes it.
  Its spans have no origin, which the fields above add.

A resource stop throws `ResourceStop`, which is not an `IrisError` and has no
code. Its `reason` is `"work"` for a spent work budget, `"cancelled"` for an
aborted signal, `"size"` for a source, input or result too large for the
reader or the transfer format's 32-bit counts, or `"nesting"` for a reader
spec that nests deeper than the package follows, which `Spec.parse` throws
with the location. A stop leaves no partial
result. A conversion that does not fit throws `NarrowingError`; see
[64-bit integers](#64-bit-integers).

Other failures use built-in errors. A path step that names no field or an
index out of bounds throws `RangeError`, as does a projection off the
schema; a name step on an array, an index on a record or scalar, or a step
that is neither a name nor an integer throws `TypeError`. Each message names
the path so far, such as `jobs[2]: index out of bounds`. A string with a lone
surrogate, or a parameter that is not a string, throws `TypeError` instead of
being changed to U+FFFD. Using a disposed spec throws `TypeError`.

A trap in the WebAssembly module, which only a bug in the package can cause,
throws `IrisInternalError`. It is a subclass of `Error`, not of `IrisError`, and
its `cause` is the original `WebAssembly.RuntimeError`, or the `RangeError` of
a JavaScript engine whose own stack ran out inside the module. The package then
replaces the WebAssembly instance with a fresh one from the same compiled
module, so later calls work, including calls on specs parsed before the trap.

Readers and expressions nest up to 256 levels deep, with named readers in
place of their names, in Node.js, in a page and in workerd, through every
entry point; [the rule](../conformance/README.md#nesting) says what a level
is. A deeper reader spec throws a `ResourceStop` with the reason `"nesting"`.
The deepest take at most about 500 KB of the engine's stack, of which V8
gives 984 KB by default.

If creating the fresh instance fails, the call still throws its own error, or
returns its result after a call that leaves memory past the threshold. The replacement stays pending and is
retried before the next call, which throws the failure if the retry fails too.

### Memory

`Data` is copied out of WebAssembly memory into JavaScript columns, one per
schema node, so it never needs to be freed and no later call touches it. Views
and gathered columns share or copy those columns, never WebAssembly memory.
Only `Spec` holds WebAssembly memory. It is released
when the spec is garbage-collected; to release it earlier, dispose of the spec
with `using` or `spec[Symbol.dispose]()`. Calling `free()` is never required.

```ts
{
  using spec = Spec.parse(text);
  process.stdout.write(spec.read(input).toCanonicalJSON());
} // the spec's memory is released here
```

WebAssembly memory grows but never shrinks. When memory exceeds 64 MiB after
any call into the module, successful or not, including `Spec.parse`, `read`
and `catalog`, the package replaces the instance with a
fresh one, which releases the old memory. The threshold is
`MEMORY_THRESHOLD` in [`src/backend.ts`](src/backend.ts). A replacement is
invisible to callers: each `Spec` keeps its text and origin, and parses them
again in the new instance before its next call.

### Work budgets and cancellation

The package sets no limits unless a call asks for them. Every reading call,
`read`, `readAll`, `catalog` and `dzn`, takes two options under
[ADR 0021](../docs/adr/0021-resource-limits.md):

- `maxWork`, a work budget given as a nonnegative `number` or `bigint`
  within 64 bits, which the Rust reader spends on reading, checks, discarded
  instances and rendering. An operation that spends it throws
  `ResourceStop` with the reason `"work"`. A non-integer throws `TypeError`,
  and a value outside the range `RangeError`.
- `signal`, an `AbortSignal`. The package checks it once, on entry: a signal
  that is already aborted throws `ResourceStop` with the reason
  `"cancelled"` before any reading. Every call into WebAssembly is
  synchronous and uninterruptible, so aborting the signal while a call runs
  has no effect on that call; a `maxWork` budget bounds its length instead.

```ts
const signal = AbortSignal.timeout(1000);
spec.read(input, "jobs.txt", { maxWork: 1_000_000, signal });
```

Calls into WebAssembly cannot be interrupted on their own thread. For a
wall-clock deadline, read in a worker and terminate it when the
deadline passes, as the playground does. In Node, use `node:worker_threads`:

```ts
// read-worker.ts
import { parentPort, workerData } from "node:worker_threads";
import { Spec } from "gecode-iris";

const { spec, input } = workerData;
parentPort?.postMessage(Spec.parse(spec).read(input).toCanonicalJSON());
```

```ts
import { Worker } from "node:worker_threads";

function readWithDeadline(spec: string, input: string, milliseconds: number): Promise<string> {
  const worker = new Worker(new URL("./read-worker.ts", import.meta.url), {
    workerData: { spec, input },
  });
  const timer = setTimeout(() => void worker.terminate(), milliseconds);
  return new Promise<string>((resolve, reject) => {
    worker.once("message", resolve);
    worker.once("error", reject);
    worker.once("exit", () => reject(new Error("read stopped at the deadline")));
  }).finally(() => clearTimeout(timer));
}
```

In a browser, use a Web Worker the same way.

## Public API and stability

[ADR 0025](../docs/adr/0025-public-contracts.md) sets what publication
protects, and [the API surface report](../docs/api-surface.md) records the
review of this package.

- **Stable at publication:** the entry points `gecode-iris`,
  `gecode-iris/inline` and `gecode-iris/manual`, every export of
  [`src/index.ts`](src/index.ts) with the members its declarations show, the
  JSON methods (`toPlainJSON` and `toCanonicalJSON` are spellings still
  under review), and the views of `iris gen --lang typescript`, whose export
  names, `Handle` type arguments and presence stay the same for an
  unchanged reader spec and library.
- **Not covered yet:** `gecode-iris/build` and its `inline` and `manual`
  variants, whose stability is decided after the builder trials. The data
  API that the build entry points re-export is the same objects as the
  stable one. Views import only the `Handle` type of `gecode-iris`, never
  the builder.
- **Internal:** members marked `@internal`, which the published
  declarations leave out (`Data.fromTransfer`, `Data.dataJSON`,
  `Instances.fromFrame`, `Catalog.fromJSON`, `IrisError.fromDocument`,
  `IrisError.locate`, the `create` methods of `ResourceStop` and
  `NarrowingError`, and `Spec.parseBuilt`); the files in `wasm/`; the
  transfer layout between `rust/iris-js` and the package; and the file
  layout of `dist/`.
- **Lifetimes and copies:** a `Spec` holds WebAssembly memory until it is
  disposed or collected (see [Memory](#memory)). `Data`, `Instances` and
  `Catalog` own JavaScript copies of their results and never touch
  WebAssembly memory again. Views and columns borrow from or copy those
  columns, and they stay valid after later reads and after the spec is
  disposed (see [Views](#views)). `get`, `project`, `toObject`, `toPlain`,
  `toArray` and `toJSON` return new copies that share nothing with the
  data.
- **Threads:** objects are used on one thread. Each worker initializes its
  own module and parses its own `Spec`. `Data`, views, columns and errors
  lose their classes under `structuredClone` and `postMessage`, so send
  `toCanonicalJSON()` or `toPlainJSON()` text, or the value of `toJSON()`.

## Spec builder

`gecode-iris/build` builds an Iris 1.0 reader spec in TypeScript instead of
in `.iris` text. It exports the whole package API too, and has the same
export conditions as `gecode-iris`; `gecode-iris/build/inline` and
`gecode-iris/build/manual` pair it with the other loaders. The builder is
pure TypeScript: it prints the reader spec and parses it with `Spec`.

```ts
import { float, p, range, SpecBuilder } from "gecode-iris/build";

const b = new SpecBuilder();
const rows = b.capture("rows", range(1));
const columns = b.capture("columns", range(1));
b.line(p`${rows} x ${columns}`);
const cells = b.field("cells").each(rows).line().each(columns).read(float());
b.check(rows.le(100), "too many rows");
const matrix = b.build();

const data = matrix.read("2 x 2\n1 2\n3 4\n");
data.get(cells); // number[][]
b.source(); // the reader spec as Iris text
```

- A field reads like its text: `field(name)` or `discard()`, then the
  prefixes `each(n)`, `eachAs(n)`, `open()`, `until(...)`,
  `untilNumber(...)`, `untilBlank()` and `line()`, then a finish:
  `read(reader)`, `block(body)`, `keyed(...)`, `choice(body)` or
  `if(condition, then, otherwise)`. The other statements are methods of a
  scope: `compute`, `let`, `defineType`, `check`, `checkAt`, `capture`,
  `line`, `lineBlock`, `lineOf`, `expect`, `skipBlankLines`, `sections`
  and, on the builder, `format`, `comment`, `stop`, `ignoreBlankLines`,
  `separators`, `param`, `paramOr` and `instances`. A callback returns what
  it wants to keep, and must not be `async`.
- A handle is `Field<V, D, P>`: value type `"int"`, `"bigint"`, `"float"`,
  `"bool"`, `"string"`, `"record"`, a matrix type or `"dyn"`; the number of
  arrays its path crosses, 0 to 8, or `null` past 8; and `"required"` or
  `"maybe"`, from the reader spec's success schema. `required(handle)`
  asserts that a check makes a field present, and `compute(name, value,
  { depth, presence })` gives a computed field its own shape. `build()`
  checks every handle the builder returned against the success schema.
  The arms of a choice may give one field different value types or depths:
  each arm's handle has the types of its own arm, `y.dynamic()` leaves the
  value type to the data, and `y.anyDepth()` the depth.
- `data.get(handle)` returns the entry's data with the handle's type, such
  as `number[][]`, with `null` for an element an array can leave absent and
  `undefined` for an absent `"maybe"` entry; add `{ bigint: true }` for
  `bigint` integers. Any object with the shape of the `Handle` interface
  (`path`, `valueType`, `depth`, `presence`) works as a handle, and a handle
  that does not fit the entry throws `TypeError`.
- Readers are functions: `int()`, `range(lo)`, `range(lo).below(hi)`,
  `range(lo).to(hi)`, `range().to(hi)`, `floatRange`, `bigintRange`,
  `decimal(places)`, `oneOf([...])`, `charsOf(text)`, `word()`, `rest()`,
  `raw()`, `matrix(rows, columns, reader)` with `strict()`, `wrapped()` and
  `layout(...)`, and `ty(named)` for a `defineType`. Arms of `sections` are
  fluent: `a.arm(name, labels)` with `optional()`, `many()`,
  `requiredWhen(...)`, then `read`, `readOr`, `after`, `block` or `keyed`.
- Expressions are methods of handles and other operands (`plus`, `minus`,
  `times`, `div`, `rem`, `neg`, `eq`, `lt`, `and`, `not`, `is`, `get`, ...)
  and functions (`sum`, `min`, `max`, `size`, `distinct`, `present`,
  `round`, `floor`, `ceil`, `over(xs).all(...)`). Operands must have one
  type. `lit(1)` makes a literal receiver, `intLit(9007199254740993n)` an
  int beyond the safe integers and `floatLit(3.0)` a float that prints
  with its point.
- Patterns are tagged templates, `` p`instance ${name}` ``, whose
  interpolations are captures, `discardCapture(reader)` or expressions.
- A builder check throws `BuildError` at the call that broke it, with a
  `kind` (`"scope"`, `"provenance"`, `"printable"`, `"reference"`,
  `"presence"`, `"handle"`, or `"language"` for text that Iris rejects) and
  the caller's `callSite`. An `IrisError` from reading or cataloging a
  built spec names the builder call of the responsible statement as
  `callSite`. Wrap a helper that writes statements for its caller in
  `trackCaller` to record the caller's line instead of the helper's.

`iris gen builder --lang typescript SPEC` prints a builder program for a
reader spec: a `Handles` interface, an exported `builder()` function that
returns the builder and its handles, and a block that prints the text when
Node runs the file.

`iris gen --lang typescript SPEC` prints typed handles for a reader spec
written as `.iris` text: a module of object literals typed as `Handle`,
named by their result path joined with `_`, read with
`data.get(view.jobs_steps_machine)` after
`import * as view from "./view.ts"`. A reserved word, or a name with a
leading or trailing `_`, is exported through an alias,
`export { $if as if }`, and a field named `then` or two paths of one name
are an error. The module imports only the `Handle` type, as `$Handle`, so it
works with every entry point.
[`examples/view.sh`](examples/view.sh) shows the command and `view.out` its
output for the opening job shop.

Each format in [`formats/`](../formats/README.md) has a builder in
[`examples/`](examples/), `build-FORMAT.ts`. It exports a function named
after the format in lower camel case, such as `dimacsCnf(b)`, which writes
the statements of the format's reader spec into a `SpecBuilder` and returns
the handles a program needs; `spec(dimacsCnf)` builds it. When Node runs the
file, it reads cases of the format and prints their data through the
handles. Helpers that write a repeated fragment, such as the coordinate
sections of TSPLIB and the resource labels of PSPLIB, are wrapped in
`trackCaller`, so their statements name the helper's caller.

The [design brief](../docs/builders.md#typescript) explains the choices.

## Tests

From this directory, after `npm run build`:

```sh
npm test
npm run test:types
```

`npm test` runs [`scripts/test.ts`](scripts/test.ts), which first builds the test build into the ignored `test-build/`
directory: `node scripts/build.ts --fault-injection` builds `rust/iris-js` with
its `fault-injection` feature, which adds the internal `armTrap` and
`armStackOverflow` exports, into
`test-build/wasm/` and copies `dist/` beside it. The package code is the same,
but it loads the module that can force a trap; the published module has no
such export. It then runs every `test/**/*.test.ts` file with `node:test`
against the built package.
[`test/runtimes.test.ts`](test/runtimes.test.ts) runs each fixture in
[`test/smoke/`](test/smoke/) in its own Node process: the Node entry from ESM
and from `require()`, the inline entry, and the manual entry with
`initialize()` from bytes, from a promised data URL after a failed load, and
while the inline entry installs its module before the pending bytes arrive.
Each reads the opening job shop case of the Specification, in
`conformance/cases/1.0/spec-examples/README--opening-jobshop`, and must print
the case's expected JSON, and then checked conversions from
[`test/smoke/checked.js`](test/smoke/checked.js): `Int32Array` and
`BigInt64Array` copies, a view's `bigint`, and the path of a value that does
not fit `number`.
[`test/resilience.test.ts`](test/resilience.test.ts) reads past the memory
threshold with the published module and checks that specs parsed earlier and
data read earlier keep working, that memory returns to a fresh instance's
size, and that the old memory is garbage-collected; `npm test` runs
Node with `--expose-gc` for it. It also checks that only the test build's
module exports `armTrap` and `armStackOverflow`. [`test/traps.test.ts`](test/traps.test.ts) forces
traps and an exhausted engine stack through the test build in parsing and
reading, checks that data read before a trap keeps its values, checks that
every call replaces an instance whose memory is past the threshold, and makes
instantiation fail to check that a failed replacement never hides a call's
result or error. Both use the internal `instanceMemory` export of
`rust/iris-js`, which the published declarations omit.
[`test/examples.test.ts`](test/examples.test.ts) checks the examples of the
site's [TypeScript guide](https://iris.gecode.dev/using/typescript/), which
live in [`examples/`](examples/). It type-checks all of them with
[`examples/tsconfig.json`](examples/tsconfig.json) against `dist/`, and runs
each one from the repository root and compares its output with the recorded
`.out` file. Three examples are only type-checked: `browser.ts` needs a page,
`worker.ts` needs workerd, and `deadline-worker.ts` runs inside `deadline.ts`.
After changing an example, record its output from the repository root, for
example with `node typescript/examples/read.ts > typescript/examples/read.out`.
The site's build checks that the guide shows every file in `examples/`.
`view.out` must equal the CLI's recording `rust/iris-cli/tests/fixtures/jobshop-view.ts`
of the same command, which the CLI's tests keep current.
[`test/data.test.ts`](test/data.test.ts) checks paths, projections, copies,
matrices, 64-bit integers, access errors, deep arrays on a small stack, and
that a second read leaves the values of the first intact;
[`test/json.test.ts`](test/json.test.ts) checks that `JSON.stringify` writes
reads, instances, catalogs and errors once, the plain JSON text with exact
ints, the paths of ints and int keys that do not fit `number`, and, for every case of `conformance/cases/1.0` and `formats/` that
reads one instance without a selector, parameters or libraries, that the
plain JSON is the canonical data with matrices as rows and that
`JSON.stringify` writes it or names the int that does not fit;
[`test/views.test.ts`](test/views.test.ts) checks views of records, arms,
arrays and matrices, empty matrix dimensions, schemas and retained views;
[`test/columns.test.ts`](test/columns.test.ts) checks gathered columns,
masks, ragged offsets and narrowing to every target with the path of the
first misfit; [`test/libraries.test.ts`](test/libraries.test.ts) checks
parsed and typed libraries and their misuse;
[`test/limits.test.ts`](test/limits.test.ts) checks work budgets and
cancellation on every reading call;
[`test/errors.test.ts`](test/errors.test.ts) checks the fields of spec and
read errors against the opening failure cases, the class of each code, and
that stops and narrowing failures are not language errors.
[`test/conformance.test.ts`](test/conformance.test.ts) runs the Iris 1.0
suite in `conformance/cases/1.0` through the Rust conformance runner, through
Cargo, with the Node driver. The opening job shop cases must pass, and the
failures must be exactly the unfinished cases of
[`conformance/gaps/rust.json`](../conformance/gaps/rust.json); a case the
driver refuses must be a transport gap there. It needs Cargo, and builds the
runner on its first run.
[`test/format-builders.test.ts`](test/format-builders.test.ts) checks that
every format in `formats/` has a builder in `examples/`, and runs every case
of each format through the Rust conformance runner, through Cargo, with
[`test/format-builder-driver.ts`](test/format-builder-driver.ts). That driver
answers each request with the spec the format's builder builds in place of
the case's own, so all of a format's cases must pass with none skipped. A
builder prints its own layout, so the spec span of an error selects other
bytes than in the format's file, which the case records. The driver also
answers with the case's own spec, and gives the builder's answer that
answer's spec spans only when the two are equal everywhere else and each
pair of spans selects the same text; every error with a spec span must name
a line of the builder's file as its call site. A unit test checks that
answers that differ elsewhere, or spans that select other text, are left as
they are.
`npm run test:types` type-checks the sources, the tests,
[`test/types/api.ts`](test/types/api.ts) and
[`test/types/build.ts`](test/types/build.ts) against the published
declarations in `dist/`; each `@ts-expect-error` line in those files must
report an error. `api.ts` checks paths, values, views, columns, libraries,
limits and error fields, and
`build.ts` checks the types of handles and their data and rejects misuse of
the builder.

`npm run test:package` packs the package with `npm pack`, installs the
tarball into a temporary consumer, type-checks an import of `gecode-iris`,
`gecode-iris/inline`, `gecode-iris/manual` and the three `gecode-iris/build`
entry points with `strict` on and `skipLibCheck` off, imports each in Node,
reads the opening job shop, its projection and both opening errors,
converts numbers checked and uses a library and a work budget, and builds
and reads a reader spec through `gecode-iris/build`, whose failed
check must name the consumer's line. It catches declarations and
files that the repository has but the tarball lacks.

`npm run test:release` runs the [release check](release-check/README.md): a
hand-written client of the packed package and of fresh views of fixed
reader specs, type-checked, linted and run in a strict consumer. It needs
Cargo, or an `iris` executable named by `IRIS_EXECUTABLE`, and is separate
from the generator and round-trip tests.

Two smoke tests read the same case outside Node:

```sh
npx playwright install chromium   # once
npm run test:browser
npm run test:workerd
```

`npm run test:browser` serves the package and opens pages in Chromium through
the pinned Playwright, with an import map that resolves `gecode-iris` to the
`browser` export and then to the `inline` export. Each page sends a strict
Content-Security-Policy with `'wasm-unsafe-eval'`; a third page omits it and
must fail. Each page also reports the checked conversions. Two more pages resolve `gecode-iris/build` to its `browser` and
`inline` exports, build a reader spec in
[`test/smoke/build-page.js`](test/smoke/build-page.js), and check that its
failed check names that file's line. Set `BROWSER_CHANNEL=chrome` to use an installed Chrome instead of
Playwright's Chromium. `npm run test:workerd` serves
[`test/smoke/workerd`](test/smoke/workerd/wrangler.jsonc) with the pinned
Wrangler's `wrangler dev`, which bundles the package with the `workerd`
condition and imports the case's files as text modules. The worker reads the
case at module scope, and builds a reader spec through `gecode-iris/build`;
the test fetches the case's JSON, from `/checked` the checked conversions,
and, from `/build`, the built spec's read
and call site. The configuration turns
Wrangler's usage metrics off.

[`test/conformance-driver.ts`](test/conformance-driver.ts) speaks the
[driver protocol](../conformance/README.md#driver-protocol) through the
public API, with each `--library` file read by `Library.parse` and passed
to `Spec.parse` in order, and `dzn` through `spec.dzn`. It refuses catalog dzn, which has no form in Iris 1.0
([data.md](../spec/1.0/data.md)), with exit status 2, as the Rust driver does. Its exported `respond` answers one
request without writing anything, for the format builder driver. From the
repository root:

```sh
(cd rust && cargo run --locked -p gecode-iris-conformance -- run --version 1.0 --driver "\"$(command -v node)\" \"$PWD/../typescript/test/conformance-driver.ts\"" ../conformance/cases/1.0)
```

## Code style

The formatter's output is the style. The package does not build with Vite, so
it pins oxfmt and type-aware oxlint as devDependencies rather than using Vite+.
[`.oxfmtrc.json`](.oxfmtrc.json) sets the repository's line width of 100, and
[`.oxlintrc.json`](.oxlintrc.json) enables the correctness, suspicious and perf
rules as errors. `node:test` handles the promises that `test()` returns, so
`no-floating-promises` is off in test files. Lint and type tests need the
generated glue, so run them after the build:

```sh
npm run format        # rewrite files
npm run format:check  # check without writing
npm run lint          # oxlint --type-aware --deny-warnings
```

The Rust crate follows the workspace's rustfmt and Clippy settings.

## Layout

- `src/index.ts` is the runtime-neutral API and the `gecode-iris/manual`
  entry. `src/node.ts`, `src/browser.ts`, `src/workerd.ts` and `src/inline.ts`
  are the entry points of [Runtimes](#runtimes); each loads the module and
  re-exports the API.
- `src/loading.ts` loads the module. Every loading path installs its instance
  through one synchronous step, and a replacement swaps it synchronously
  through the glue's reset function, so only one instance is ever live. Its
  declarations name no glue type, so the public declarations never import the
  glue.
- `src/backend.ts` calls the glue's exports once a module is loaded, turns
  failure envelopes into errors, replaces the instance after a trap or after
  any call that leaves memory past the threshold, and parses specs again in a new instance. A handle from a replaced
  instance is never freed into the new one.
- `src/transfer.ts` decodes the columnar layout documented in
  [`rust/iris-js/src/transfer.rs`](../rust/iris-js/src/transfer.rs) into one
  column per schema node, and `src/schema.ts` declares the schemas and
  writes their JSON.
- `src/spec.ts`, `src/data.ts`, `src/instances.ts`, `src/library.ts` and
  `src/errors.ts` hold the classes. `src/navigate.ts` follows paths and
  projections through the columns, `src/copy.ts` copies values out of them,
  and `src/json.ts` writes the canonical JSON. `src/view.ts` holds the views,
  `src/column.ts` gathers columns, and `src/narrowing.ts` checks narrowing
  conversions and the paths of misfits. `src/text.ts` rejects text that is
  not well-formed Unicode before it is encoded as UTF-8.
  `src/handle.ts` declares handles and the data types they give, and
  `src/call-sites.ts` the call sites that errors carry.
- `src/build/` is the spec builder. `scope.ts` holds the scopes, their
  statements and `spec()`; `expr.ts`, `types.ts` and `pattern.ts` the
  expressions, types and patterns; `ops.ts` the expression trees;
  `statement.ts` and `print.ts` the
  statement stream and its printing; `check.ts` the binding checks;
  `site.ts` the call sites; and `error.ts` `BuildError`. `index.ts` is the
  builder's API, and `node.ts`, `browser.ts`, `workerd.ts`, `inline.ts` and
  `manual.ts` pair it with each entry point.
- `examples/` holds the TypeScript guide's examples and their recorded output.
- `bench/reader.ts` is the phase program of
  [`scripts/reader-benchmark.py`](../scripts/README.md#benchmark-the-readers),
  whose results are in [the reader
  measurements](../docs/1.0-reader-performance.md).
- `scripts/build.ts` builds the package, and `scripts/test.ts` runs the
  tests.
