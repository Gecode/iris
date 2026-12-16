# Architecture decision records

These records capture the architecture decisions settled in
[PLAN.md](../../PLAN.md). Use [the template](0000-template.md) for a new
record. Every Iris 1.0 change starts with an ADR, followed by a change to
the Specification and new conformance cases
([PLAN.md §10.1](../../PLAN.md#101-where-the-changes-come-from)).

| Number | Title | Status |
|---|---|---|
| 0001 | [Language and package versions](0001-language-and-package-versions.md) | Accepted; its 1.0 consequence replaced by 0019 |
| 0002 | [Name spelling](0002-name-spelling.md) | Accepted |
| 0003 | [Rust reference implementation and lossless parser](0003-rust-reference-and-lossless-parser.md) | Accepted |
| 0004 | [Native C++ and Java, Python binding Rust](0004-native-cpp-java-python-binding.md) | Accepted |
| 0005 | [Conformance suite and canonical JSON](0005-conformance-and-canonical-json.md) | Accepted |
| 0006 | [Stable error codes](0006-stable-error-codes.md) | Accepted |
| 0007 | [Gecode integration](0007-gecode-integration.md) | Accepted |
| 0008 | [Monorepo layout](0008-monorepo-layout.md) | Accepted |
| 0009 | [C++23 and Java 27 baselines](0009-cpp23-and-java27-baselines.md) | Accepted |
| 0010 | [MIT license](0010-mit-license.md) | Accepted |
| 0011 | [UTF-8 input, reader specs, and strings](0011-utf8-strings.md) | Accepted |
| 0012 | [Variant types for values with several forms](0012-variant-types.md) | Accepted |
| 0013 | [Raw lines and character matrices](0013-raw-lines-and-character-matrices.md) | Accepted |
| 0014 | [Exact decimal integers beyond 64 bits](0014-integers-beyond-64-bits.md) | Accepted |
| 0015 | [Line blocks for reads confined to one line](0015-line-local-reads.md) | Accepted |
| 0016 | [`size` lifts in checks like `count`](0016-size-lifts-like-count.md) | Accepted |
| 0017 | [TypeScript binds Rust through WebAssembly](0017-typescript-binds-rust-through-webassembly.md) | Accepted |
| 0018 | [Iris 1.0 has no compatibility requirement](0018-no-compatibility-requirement-for-1-0.md) | Accepted |
| 0019 | [Reading Iris 0.1 after Iris 1.0](0019-reading-0-1-after-1-0.md) | Accepted with amendments |
| 0020 | [Conformance cases and error codes across language versions](0020-conformance-cases-and-error-codes-across-versions.md) | Accepted |
| 0021 | [Resource limits belong to the host](0021-resource-limits.md) | Accepted |
| 0022 | [A reader produces one value](0022-readers-and-data.md) | Accepted |
| 0023 | [Decide what to read before reading the body](0023-format-decisions.md) | Accepted |
| 0024 | [Host libraries declare typed constants](0024-host-libraries.md) | Accepted |
| 0025 | [Public contracts at publication](0025-public-contracts.md) | Accepted |
