# iris-js

The WebAssembly boundary of the npm package `gecode-iris`, delivered in
milestone M4f ([PLAN.md §8.16](../../PLAN.md#816-typescript-typescript)).
The unpublished crate is built for `wasm32-unknown-unknown` by
`typescript/scripts/build.ts`; the [package guide](../../typescript/README.md)
covers the build and the TypeScript API. It reads Iris 1.0 through the live
gecode-iris-core.

The crate adds no semantics. Parsing, reading and errors come from
gecode-iris-core; the crate encodes the record of a read so that JavaScript can
copy it, and the package writes the canonical JSON from that copy. Dzn text
is rendered in Rust by `dzn`, since the copy keeps no handle.

See [development checks](../../conformance/gaps/README.md) for active checks
and unfinished cases.

## Boundary contract

- `SpecHandle.parse(source, origin, libraries)` parses the host libraries,
  then parses and checks a reader spec once. `libraries` is a frame of
  unsigned 32-bit little-endian lengths and bytes, `(origin-length origin
  text-length text)*`, registered in frame order; an empty frame registers
  none. A library that fails to parse is a language failure, and a malformed
  frame an `internal` one.
- `read(input, origin, params, selector, max_work)` returns the root record
  in the transfer layout. `params` is a flat list of name/value pairs in
  caller order. `selector` is `{"index":N}`, `{"key_int":N}` or
  `{"key_string":S}` as JSON text, or absent to require exactly one
  instance; a malformed one is an `internal` failure. `max_work` is an
  optional unsigned 64-bit work budget, which gecode-iris-core charges as it
  reads; every reading export takes it last.
- `readAll(input, origin, params, max_work)` returns a frame of unsigned
  32-bit little-endian numbers and bytes: the instance count, the length and
  bytes of the instance schema in the schema layout that `schema` gives, then
  the length and transfer bytes of each instance.
- `dzn(input, origin, params, selector, max_work)` reads one instance as
  `read` does and returns the dzn text of the Specification's export; an
  export error is a language failure, and rendering continues the read's
  work budget.
- `schema()` returns the schema of a read's root record, and `keySchema()`
  the schema of an instance key or nothing, in the schema layout of
  `transfer::encode_schema`, the pre-order schema that starts a transfer.
- `catalog(input, origin, params, max_work)` returns JSON text
  `{"document":D,"entries":[{"index":I,"key":K,"rejection":R}]}`, with the
  canonical catalog document `D` as text, `K` as `{"int":"DIGITS"}`,
  `{"string":S}` or `null`, and `R` as a language envelope, below, or
  `null`.
- A failure is thrown as a JSON envelope string:
  `{"kind":"language","document":D,"diagnostic":T,"statement":S}`
  carries the canonical error document `D` as text, the error's display text
  `T`, and the byte offset `S` of the statement that owns the error
  (`Error::owner`, else the start of the spec span) or `null`; the spec
  builder maps `S` to the call site that wrote the statement;
  `{"kind":"stop","reason":R,"message":M}` is a resource stop, with the
  reason `work` for a spent budget, `cancelled` for a cancellation, or
  `size` for a source, input or result beyond what the reader or the
  layout's 32-bit counts hold, and leaves no partial result;
  `{"kind":"host","category":C,"message":M}` has the category `internal`. A trap is a `WebAssembly.RuntimeError`, never a string.
- `parseLibrary(text, origin)` parses a portable library declaration, and
  `libraryFromConstants(namespace, constants)` builds a typed table from
  JSON `[[NAME,VALUE]...]`. Both return the description
  `{"namespace":N,"origin":O,"declaration":D,"constants":[[NAME,VALUE]...]}`,
  whose values are `{"type":T,"value":V}` with ints and bigints as decimal
  strings; [`src/library.rs`](src/library.rs) documents the request form of
  a float. The package passes `O` and `D` back to `parse` in its library
  frame. A synchronous call sees no JavaScript event, so the package checks
  its cancellation signal only before a call.
- The wasm32 export `instanceMemory()` is internal to the package and absent
  from its published declarations. It returns the instance's
  `WebAssembly.Memory`, which the package measures after each call.
- The off-by-default `fault-injection` feature adds the internal export
  `armTrap()`, which makes the next `parse`, `read`, `dzn` or `catalog` trap with
  `unreachable`, as a panic does, and `armStackOverflow()`, which makes the
  next such call recurse until the JavaScript engine's stack runs out. Only
  the package's test build enables it, so the published module has no such
  export.
- [`build.rs`](build.rs) links the wasm32 module with an 8 MiB stack in
  place of the default 1 MiB, which leaves room above what the deepest
  reader specs, of 256 levels, need. The JavaScript engine's own stack holds
  the calls: those reader specs take at most about 500 KB of it, of the
  984 KB that V8 gives by default.

[`src/transfer.rs`](src/transfer.rs) documents the transfer layout: the
schema in pre-order, then one column per schema node in pre-order, as
gecode-iris-core stores the record. Every numeric array starts on an 8-byte
boundary, so JavaScript views integers and offsets in place as
`BigInt64Array` and `Uint32Array`. A bigint column holds the canonical
decimal digits of each value as a string column does. A variant column holds
the arm index and the row within that arm's record of each value, and the
record columns of its arms follow it in arm order. Format version 5 adds
these two columns. A column larger than the layout's 32-bit counts is a
`size` stop.

On wasm32, a matrix whose dimensions do not fit the target's 32-bit `usize`
stops in gecode-iris-core with the reason `work`, not `size`, since the core
reports the overflow as a resource limit; native targets read such
dimensions without cells.

Compared with [iris-wasm](../iris-wasm/README.md), the playground's crate, it
keeps a parsed spec in a handle instead of taking strings per call, sets no
size limits or memory cap and no work budget unless the caller passes one, offers no summary, table, check or format, and
returns binary data instead of rendered documents.

## Checks

From `rust/`:

```sh
cargo test --locked -p iris-js
cargo clippy -p iris-js --all-targets --locked -- -D warnings
cargo clippy -p iris-js --target wasm32-unknown-unknown --locked -- -D warnings
cargo +1.88.0 check -p iris-js --target wasm32-unknown-unknown --locked
```

Native tests call the same API without a JavaScript engine. Native clippy does
not compile the wasm-bindgen exports, so the wasm32 clippy run is needed too.
The binding dependency and the CLI must both be wasm-bindgen 0.2.129. The crate
builds with the workspace's `wasm` profile, which aborts on panic.
