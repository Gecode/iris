# Iris

Iris is a declarative language for reading text instance files, such as
benchmark files for constraint and SAT solvers. A program in Iris, called a
reader spec, describes the layout of a file. An implementation reads the file
with it and returns a record of named, typed fields, or an error with its line
and column.

The language comes from Gecode 6.5.0, which added it as `gecode/instance`
([Gecode/gecode#270](https://github.com/Gecode/gecode/pull/270)). This
repository makes it a standalone project with its own versions:

- **Iris 0.1** is the Gecode 6.5.0 language, written down precisely, with
  the few deliberate differences listed in the Specification's appendix C.
- **Iris 1.0** is the language of Gecode 7, a new design informed by 0.1 with
  no compatibility requirement.

## Status

The code on `main` reads Iris 1.0 in Rust, Python, TypeScript and C++. Java and
Kotlin read the language of its first example so far. Nothing that reads
Iris 1.0 is released.

The released packages have version 0.1.0 and read Iris 0.1: Rust (crates on
crates.io and CLI binaries on GitHub), Python (PyPI), TypeScript (npm), and
C++ (a source archive on GitHub). The Java and Kotlin libraries, the JetBrains
plugin, the VS Code extension, and the skill package are not released yet.
[`RELEASING.md`](RELEASING.md) lists the state of each component, and
[`PLAN.md`](PLAN.md) describes the goals, the architecture, every
deliverable, and the milestones.

## An example

This Iris 1.0 reader spec reads DIMACS CNF files, the input format of SAT
solvers:

```
comment "c"
stop "%"
line "p cnf {vars:0..} {n:0..}"
clauses: [n] [until 0] -vars..vars
```

A line that starts with `c` is a comment. A line that starts with `%` ends the
data, as in the SATLIB files. The problem line gives `vars` and `n`, the number
of clauses. Each clause is an array of literals between `-vars` and `vars`,
ended by a `0` that is not stored. The data is a record of the integers `vars`
and `n` and the array `clauses`, whose elements are arrays of their own lengths.

## Repository layout

| Directory | Contents |
|---|---|
| [`spec/`](spec/) | The Iris Language Specification (normative) |
| [`conformance/`](conformance/) | The conformance suite, its runner, and the Gecode adapter for Iris 0.1 |
| [`formats/`](formats/) | Reader specs for standard benchmark formats |
| [`rust/`](rust/) | The Rust reference implementation, the `iris` CLI, and the language server |
| [`python/`](python/) | The Python package, a binding to the Rust crate |
| [`typescript/`](typescript/) | The TypeScript package, a WebAssembly binding to the Rust crate |
| [`cpp/`](cpp/) | The C++ library |
| [`java/`](java/) | The Java library and its Kotlin module |
| [`tree-sitter-iris/`](tree-sitter-iris/) | The tree-sitter grammar |
| [`editors/`](editors/) | The TextMate grammar and editor packages |
| [`skill/`](skill/) | The agent skill for writing reader specs |
| [`site/`](site/) | The documentation site |
| [`brand/`](brand/) | The logo and favicon |
| [`docs/adr/`](docs/adr/) | Architecture decision records |

`CONTEXT.md` defines the terms used across the project.
[`docs/1.0-ideas.md`](docs/1.0-ideas.md) collects candidate changes for Iris
1.0. [`AGENTS.md`](AGENTS.md) has the conventions for contributors and coding
agents.
[`RELEASING.md`](RELEASING.md) is the entry point for component releases and
site deployment.

## License

Iris is released under the [MIT License](LICENSE), as is Gecode.
