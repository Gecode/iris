# gecode-iris

The umbrella crate for the Iris reader API, part of milestone M3 in
[PLAN.md §8.1](../../PLAN.md#81-rust-rust), above the runtime layer in
[§4.2](../../PLAN.md#42-the-rust-reference-implementation-is-layered). It reads
Iris 1.0 through `Spec::parse` and `Spec::read`. Results provide borrowed record
and projection access, and generated Rust views use the same schema and storage.
It re-exports all public items from [gecode-iris-core](../iris-core/README.md) and
provides the `iris!` macro from [gecode-iris-macros](../iris-macros/README.md), and
`gecode_iris::build` from [gecode-iris-build](../iris-build/README.md); these are its
three direct dependencies. The package name is `gecode-iris`; Rust imports it as
`gecode_iris`. No library-name override is needed. Version 0.1.0, which reads
Iris 0.1, is published on crates.io, as are the other publishable crates of the
workspace.

The crate-level example parses a reader spec, reads input, and accesses an
integer scalar and a borrowed integer row. The `iris!` examples check a spec
at compile time and read through its typed handles. From `rust/`:

```sh
cargo test --locked -p gecode-iris --doc
```

The `iris!` compile-fail and handle tests are described in the
[gecode-iris-macros README](../iris-macros/README.md). The builder's tests here are
`build_jobshop`, `build_corpus` and `build_types`; see the
[gecode-iris-build README](../iris-build/README.md). `builder_round_trip` and
`view_soundness` are described in the
[gecode-iris-gen README](../iris-gen/README.md).

The thirteen format builders in `examples` build Iris 1.0 reader specs, and
`format_builders` reads every format case through them, compares each built
text with its format and runs each example against its `.out` recording. The
views and round trips of the other languages still use the 0.1 API until their
tasks; see [development checks](../../conformance/gaps/README.md).
