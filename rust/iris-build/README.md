# gecode-iris-build

The Rust spec builder, described in
[PLAN.md §8.15](../../PLAN.md#815-spec-builders) and designed in
[docs/builders.md](../../docs/builders.md#rust). It builds Iris 1.0 reader
specs. Use it through [gecode-iris](../gecode-iris/README.md), as
`gecode_iris::build`.

A builder writes a reader spec. Calls read like the text they print:
`b.field("jobs").each(n).line().block(|job| ...)` is `jobs: [n] line { ... }`.
`build()` prints deterministic text and parses it with `Spec::parse`, so the
result is an ordinary `Spec` and the language's own checks decide what is
valid.

```rust
use gecode_iris::Params;
use gecode_iris::build::{SpecBuilder, int};

let b = SpecBuilder::new();
let n = b.field("n").read(int());
let row = b.field("row").each(n).read(int());
let spec = b.build()?;

let data = spec.read(b"2 10 20", "input.txt", &Params::new())?;
let length: i64 = data.get(n);
let values: Vec<i64> = data.get(row).iter().collect();
```

Every field statement returns a typed handle, a `Field<V, D, O>`. Its value type
is the field's, its depth is the number of arrays its result path crosses, and
its presence is `Maybe` when the success schema of the built spec leaves the
field absent in some result. `b.required(field)` asserts that it is present, and
`build()` refuses an assertion the schema does not support. A computed field's
handle has its block's depth and presence; `compute_as::<D1, Required, _>` gives
one with arrays of its own, such as a copy of `xs.x`, or one that can be absent,
its own. Depths are static up
to `D8`; deeper fields read as `Values`. Locals, parameters and binders are not
in results and have no field handle. Expressions are typed by their value type,
and Iris 1.0 has no numeric promotion, so an int with a float does not compile;
`.dynamic()` leaves such a choice to `build()`.

The arms of a choice may give one field different value types or depths. Each
arm's handle has the types of its own arm, and `build()` checks it there. To
read such a field, take a dynamic form of either handle: `data.get(y.dynamic())`
leaves the value type to the data and `data.get(y.any_depth())` the depth.

The crate checks scope discipline, provenance, printable text and references,
and leaves the language checks to `Spec::parse`. After parsing, `build()` checks
every handle the builder returned against the success schema, its value type,
depth and presence, and reports one that does not fit at the call that made it. Statements
are one flat list and expressions are flat postfix operations, so printing and
dropping never recurse.

Every statement method takes `#[track_caller]` and records its call site. A
`BuildError` shows its kind, its language code and message, the line of emitted
text and the call site, and a failure while reading, such as `E-CHECK-FAILED`,
names the call site too. A helper function of yours needs `#[track_caller]` to
pass on its caller; [docs/builders.md](../../docs/builders.md#rust) lists where
tracking stops.

Handles are `Copy` and outlive their builder, so the crate interns names as
`&'static str`. Every distinct name supplied stays allocated for the life of the
process, including the names of dropped builders, and so does every distinct
path. Building the same reader spec again retains nothing more, which
`tests/memory.rs` checks for each kind of name. A host that generates names
without limit therefore grows without limit.

From `rust/`:

```sh
cargo test --locked -p gecode-iris-build
cargo test --locked -p gecode-iris --test build_jobshop --test build_corpus --test build_types
```

`build_corpus` compares built specs with conformance cases as syntax trees
through the Iris 1.0 comparison of `gecode-iris-conformance`, so it needs uv.
`cargo test --release --locked -p gecode-iris-build --test memory -- --ignored --nocapture`
prints what 100,000 builds, and 100,000 more, retain.
Bless the `build_types` snapshots with `TRYBUILD=overwrite`. The hand-written
format builders in `gecode-iris/examples` use this API, and `format_builders`
in gecode-iris reads every format case through them.
