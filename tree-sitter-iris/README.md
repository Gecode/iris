# tree-sitter-iris

A standalone Tree-sitter grammar for Iris 1.0 reader specs, following
[the draft grammar](../spec/1.0/grammar.lark) and the
[Specification text](../spec/1.0/reading.md). This implements
[PLAN.md §8.5](../PLAN.md#85-tree-sitter-grammar-tree-sitter-iris).
It recognizes syntax and supports incremental editor parsing. It does not
perform name, type, placement or decoded-pattern validation. It does not
change the language read by any Iris package or the published highlighting.
Host-language injections remain later work.

The outer `iris` language names declarations, readers, expressions, paths,
section arms, choice branches and layouts. Statements use newline or comma
separators; horizontal whitespace and comments do not consume newlines.
A small external scanner reads the breaks and counts the open brackets: inside
`(...)` and `[...]` a break is a blank, and elsewhere it stands only where the
grammar permits it.
Declaration names include contextual and reserved keywords so semantic errors
can still have useful syntax trees. Open ranges end before delimiters and
reader options. Error recovery can retain later statements after malformed text.

The companion `iris_pattern` language recognizes `{name:reader}` captures and
`{{` / `}}` literal braces. Its small stateless external scanner decodes
source-string escapes while retaining original source ranges. Inject it into
`string_content` of `pattern_string` nodes with `queries/injections.scm`,
including child escape nodes. Patterns occur in line reads, token and line
choices, and quoted section terminators. Ordinary strings such as section
labels are not injected. A malformed pattern can have errors in its injected
tree while its outer tree stays clean.
Node indices use the binding's UTF-16 coordinates; Rust ranges are UTF-8 bytes.

The six outer query sets provide highlights, syntactic locals, folds, indents,
tags and pattern injections. Locals describe scopes and definition/reference
sites; they do not implement Iris's sequential name resolution. The pattern
language has its own highlights. Editor consumers can use the `.scm` files
directly. Folding and indentation capture conventions may need mapping to the
consumer's editor.

## Build and test

Use Tree-sitter CLI **0.25.3**, Node 22.22.0 and the repository's Rust toolchain.
The Node runtime binding is pinned to 0.25.0, the Rust binding to 0.25.3.
From this directory:

```sh
cargo install tree-sitter-cli --locked --version 0.25.3
npm ci
npm run generate
npm run check:generated
npm test
npm run check:corpus
npm run test:package
cargo build --locked
cargo test --locked -- --nocapture
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
test/rust-package.sh
```

On Node 26, building node-tree-sitter 0.25.0 from source needs
`CXXFLAGS=-std=c++20`; the pinned CI Node 22 needs no override.
After editing generated-parser inputs, regenerate and rebuild the native Node
binding (`npm_config_build_from_source=true npm run install`). Generated C, node types and parser headers are checked in.
`check:generated` compares both languages' generated files byte for byte.

`check:corpus` discovers the draft cases, uses Lark 1.3.1 through `uv` and the
existing independent grammar checker, and checks outer acceptance, all six
query sets, pattern injections, and incremental/fresh trees and captures.
It classifies referenced libraries separately, including `E-LIBRARY-SYNTAX`.
The Rust tests edit every draft source as bytes, including `spec.bin`, and
compare every node's kind, range, error/missing flags and query ranges.
Node tests reject invalid UTF-8 before parsing, exercise decoded injections,
assert useful query captures and test edits within tokens and delimiters.
A Rust test runs the actual Tree-sitter highlighter with pattern injections
and checks capture ranges in the original UTF-8 bytes.
The corpus `.txt` files and embedded fixtures avoid adding draft `.iris` files
to the existing 0.1 repository sweeps.

## Local consumers

Both package versions are 0.1.0; this is independent of the Iris language
version. These packages have only been prepared and tested locally.

```js
const Parser = require('tree-sitter');
const { iris, pattern } = require('tree-sitter-iris');
const parser = new Parser().setLanguage(iris);
const tree = parser.parse('n: int\n');
const patternParser = new Parser().setLanguage(pattern);
```

```rust
let mut parser = tree_sitter::Parser::new();
parser.set_language(&tree_sitter_iris::LANGUAGE.into()).unwrap();
let tree = parser.parse("n: int\n", None).unwrap();
parser.set_language(&tree_sitter_iris::PATTERN_LANGUAGE.into()).unwrap();
```

`npm run test:package` packs and installs an isolated consumer, loads both
languages and compiles every packaged query. `test/rust-package.sh` runs
`cargo package --locked --allow-dirty` with verification, then compiles and
runs an isolated consumer against the extracted crate. Neither command
publishes anything. The component is outside the Rust reader workspace.
