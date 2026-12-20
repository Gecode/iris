# TypeScript release check

This checks the published contract of the npm package `gecode-iris` as a
caller sees it: the documented reading, data, JSON and error API of the main
entry point, and the views that `iris gen --lang typescript` writes. It is
the TypeScript counterpart of the Python package's release check and of
`rust/gecode-iris/tests/opening_consumer.rs`.

[`client.ts`](client.ts) is written by hand. It spells out the expected
name of every handle in each view, its `Handle` type, what `data.get`
returns through it as `ViewOf` and `BigIntViewOf`, and its presence, both as
compile-time pins and at run time. It reads fixed inputs through typed and
dynamic access and compares the results. It covers the opening job shop
bounded by a `Gecode` library, from the parsed declaration and from typed
constants, with an empty job; a QAPLIB matrix with its shape and strides;
and WCNF bigints, its arm tags and the weights that only dynamic paths
reach. It also checks errors with their paths and spans, bulk narrowing
with the first value that does not fit, results that outlive a later read
and the spec, `JSON.stringify` against the canonical document, and
selection by index and by typed key. It imports only `gecode-iris` and the
views.

`specs/` holds the client's own copies of the reader specs and the library
declaration, so a change to `formats/` cannot silently change the contract:

- `jobshop.iris`, the opening job shop with `n: 1..Gecode.max_int`;
- `gecode.iris-library`, the portable declaration of Gecode's integer limits;
- `qaplib.iris` and `wcnf.iris`, copied from `formats/`.

This check is separate from the generator's output tests (`iris-gen`'s
`typescript_view`), the corpus check of views (`gecode-iris`'s
`typescript_views`) and the builder round trip. Those compare the generator
with itself; this one compares it with what callers wrote. Until
publication, update the client with each intentional change of the API or
the generated interfaces. After publication a failure here is a breaking
change.

## Recipe

In `typescript/`, after `npm ci` and `npm run build`:

```sh
npm run test:release
```

[`check.ts`](check.ts) packs the package with `npm pack` and installs the
tarball into a new temporary consumer. It writes the views of `specs/` with
`iris gen --lang typescript`, using the executable that `IRIS_EXECUTABLE`
names or else the CLI of this checkout through Cargo, and checks that each view
imports only the `Handle` type from `gecode-iris`. It copies `client.ts` and
`specs/` beside them, type-checks them with the package's `tsc` under
`strict`, `noUncheckedIndexedAccess` and `exactOptionalPropertyTypes` with
`skipLibCheck` off, lints them with the package's oxlint configuration
(`--type-aware --deny-warnings`), and runs the client. It fails, rather than
skipping, when `dist/`, npm, Cargo or a step fails. The `client` job of
`.github/workflows/typescript.yml` runs it on Node 22 and 26.
