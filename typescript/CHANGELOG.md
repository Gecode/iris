# TypeScript changelog

## Unreleased

- The views that `iris gen --lang typescript` prints give a required handle
  to an entry that an `if` defines on every path through it, such as `x`
  after `if !defined(x) {let x = 0}`, where the handle used to allow
  `undefined`.

- In `gecode-iris/build`, a `param` whose default is a bare handle of depth 0,
  outside every repeat, keeps depth 0, so its handle has the type that
  `iris gen --lang typescript` gives. Before, its handle had an open depth.
  Literal and scalar-expression defaults already kept the scope's depth.
- Release WebAssembly memory after `Spec.parse`, `Data.toJSON()` and
  `Data.toDzn()`, as after `read` and `catalog`: when memory exceeds 64 MiB
  after any call, the package replaces the instance. Rendering large data no
  longer keeps memory until the next read.

- Document that `Data.toDzn()` quotes an entry name that is not an identifier
  and throws for one that MiniZinc cannot quote. This follows a fix in the
  Rust renderer for data a host builds; a read gives only Iris names, so read
  data is unchanged.
- The package includes `THIRD-PARTY-NOTICES.txt`, with the licences of the
  Rust crates compiled into the WebAssembly module.

## 0.1.0 - 2026-11-08

- Add the `gecode-iris` package, which runs the Rust reference implementation
  through WebAssembly and adds no reader behavior of its own.
- Support Node 22.12 and later, browsers, and workerd and other edge runtimes. The
  package is ESM only and ships its declarations.
- Add the spec builder, `gecode-iris/build`, which builds reader specs in
  TypeScript with typed handles, callback blocks and `p` tagged-template
  patterns, and names the caller's line in its errors and in the errors of
  reading a built spec. `data.get(handle)` reads an entry with the handle's
  type, and `IrisError` gains `callSite`.
- Add a builder for each format of the format library to the examples, and
  typed handles for `.iris` specs through `iris gen --lang typescript`, which
  prints a module of `Handle` object literals.

Rust 0.1.0 (`rust-v0.1.0`, commit `1e60202`) and this release (`e8db718`)
were built from different Rust sources; the reader behavior is the same.
`git diff rust-v0.1.0 typescript-v0.1.0 -- rust/` shows the difference:

- `iris-js` adds a `statement` field to the envelope of a language error, the
  offset of the statement that owns it, taken from gecode-iris-core's new
  `Error::owner`. The spec builder maps it to the caller's line.
- `iris gen --lang typescript`, named above, is not in the `iris` of Rust
  0.1.0, which has only `iris gen builder --lang rust`. Install `iris` from
  a later Rust release, or build it from this release's commit.
- gecode-iris-build rejects a second `record_as` on one repeat, prints the
  expressions in a typed capture's type, and has `Host::ex`. These change
  only the Rust builder; `gecode-iris/build` is separate.
