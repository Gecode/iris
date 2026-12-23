# gecode-iris-macros

The procedural macro behind `gecode_iris::iris!`, described in
[PLAN.md §8.1](../../PLAN.md#81-rust-rust). It reads Iris 1.0 reader specs.
This is an implementation crate: use the macro through
[gecode-iris](../gecode-iris/README.md), whose `iris!` passes its own crate
path to this one.

```rust
let row = gecode_iris::iris!(r#"
    n: int  # the row length
    row: [n] int
"#);
let data = row.spec.read(b"3 10 20 30", "input.txt", &gecode_iris::Params::new())?;
let n: i64 = data.get(row.n);
let first = row.root(&data).row().next();
let dimacs = gecode_iris::iris!(file = "specs/dimacs-cnf.iris");
```

The macro checks the spec with [gecode-iris-syntax](../iris-syntax/README.md) and
[gecode-iris-sema](../iris-sema/README.md), in the same order as `iris check`, and
reports the first error as a compile error: the error code, then exactly the
text `iris check` prints. The crate never depends on `gecode-iris-core`
([§4.2](../../PLAN.md#42-the-rust-reference-implementation-is-layered)).

A valid spec expands to a block that declares the record views of the spec and
a struct, `TypedSpec`, and returns a value of it. Its `spec` field is
`Spec::parse` on the same bytes and origin, and its `root(&data)` method gives
the record view of a result. Each other field is a typed handle from
[gecode-iris-gen](../iris-gen/README.md)'s `rust_view`, the declarations that
`iris gen --lang rust` prints: the same identifier, the same `Field` type, and
`Field::declared` on the field's result path. A handle is named by that path
joined with `_`, so `jobs.steps.duration` is `jobs_steps_duration`; its depth is
the number of arrays the path crosses, and it is `Maybe` when the success schema
leaves the field absent in some result. A keyword is raw, as `r#fn`, and a name
wider than 40 columns ends in a hash of the whole, as in `iris gen`. A field
whose handle would be named `spec` or `root`, or two paths of one name, such as a
root field `a_b` and the field `b` of a record `a`, are a compile error that
names both, as `iris gen` fails for them, and so are two record views of one
name, such as the arms `one_x` and `oneX` of a choice. The
expansion allows no lint, so it compiles under `#![forbid(dead_code)]`. Code
outside the block cannot name `TypedSpec`; the `gecode-iris` documentation says
how to keep the parts in a named type.

An inline spec has the origin `iris!`. A file path is relative to the calling
package's `CARGO_MANIFEST_DIR` and is its own origin. The expansion embeds the
file with `include_bytes!`, so Cargo rebuilds the caller when the file changes.
A spec that needs host libraries cannot go through the macro.

The crate also implements `pattern!`, which
[gecode-iris-build](../iris-build/README.md) exports. It splits a line pattern literal
into text and `{name}` interpolations, and expands to `Pattern` calls.

On stable Rust the compiler marks the whole literal or file path. On nightly
the macro marks the error's position inside a raw literal, or a cooked literal
without escapes.

From `rust/`:

```sh
cargo test --locked -p gecode-iris-macros
cargo test --locked -p gecode-iris --test macro_errors --test macro_handles
```

The first runs the literal offset unit tests, and compares the handle fields
of the expansion with the declarations that `iris gen --lang rust` prints for
specs with records, choices, and deep and conditional fields. `macro_errors`
compiles the invalid invocations in `gecode-iris/tests/ui` with trybuild and
compares the compiler's messages with the committed `.stderr` snapshots.
`macro_handles` compiles and runs typed reads through the handle fields and the
record views in `gecode-iris/tests/macro-handles/pass`, and checks that a wrong
value type, a maybe handle read as required, an unknown field and a local fail
to compile, against the snapshots in `gecode-iris/tests/macro-handles/fail`.
Rerun either with `TRYBUILD=overwrite` to bless changed messages. The builder
round trip of gecode-iris expands `iris!(file = ...)` for every 1.0 case spec
without libraries and checks that its handles are those of the builder and the
view.
