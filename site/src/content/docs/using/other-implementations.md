---
title: Other implementations
description: How the implementations of Iris relate, and the status of Gecode.
editUrl: false
prev: false
next: false
---

Rust is the reference implementation. Use the [CLI](/tools/cli/) to read
input into JSON or dzn, or embed the [Rust API](/using/rust/) in a host
program. The [Python package](/using/python/) binds the Rust implementation
and installs the same `iris` command. The
[TypeScript package](/using/typescript/) runs the Rust implementation as
WebAssembly in Node, browsers and edge runtimes. The
[C++ library](/using/cpp/) is a native implementation for C++23, and the
[Java library](/using/java/) a native implementation for Java 27, with a Kotlin
module.

The
[conformance suite](https://github.com/Gecode/iris/blob/main/conformance/README.md)
holds the language-neutral cases that every implementation must pass. The
[conformance page](/using/conformance/) shows how many of them each
implementation and Gecode 6.5.0 pass, by operation.

## Gecode

Gecode 6.5.0 reads Iris 0.1 through its own reader. Iris 0.1 is the Gecode
6.5.0 language, apart from the
[documented differences](/specification/0.1/appendix-c-differences/). The
reference is the Gecode `release-6.5.0` tag, commit
`599f977b7855dba2a1a5f67db1892722372067d3`. Language versions are separate
from package versions.

Gecode 7 will use Iris 1.0. That integration is planned, without a release
date.
