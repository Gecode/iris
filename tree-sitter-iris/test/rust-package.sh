#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo package --locked --allow-dirty
consumer=$(mktemp -d)
trap 'rm -rf "$consumer"' EXIT
tar -xf target/package/tree-sitter-iris-0.1.0.crate -C "$consumer"
mkdir -p "$consumer/src"
cat > "$consumer/Cargo.toml" <<'TOML'
[package]
name = "iris-tree-consumer"
version = "0.0.0"
edition = "2021"
[dependencies]
tree-sitter-iris = { path = "tree-sitter-iris-0.1.0" }
tree-sitter = "=0.25.3"
[workspace]
TOML
cat > "$consumer/src/main.rs" <<'RUST'
use tree_sitter::{Parser, Query};
use tree_sitter_iris::*;
fn main() {
    for (language, source) in [(LANGUAGE, "n: int\n"), (PATTERN_LANGUAGE, "{n:int}")] {
        let mut parser = Parser::new();
        parser.set_language(&language.into()).unwrap();
        assert!(!parser.parse(source, None).unwrap().root_node().has_error());
    }
    for text in [HIGHLIGHTS_QUERY, LOCALS_QUERY, FOLDS_QUERY, INDENTS_QUERY, TAGS_QUERY, INJECTIONS_QUERY] {
        Query::new(&LANGUAGE.into(), text).unwrap();
    }
    Query::new(&PATTERN_LANGUAGE.into(), PATTERN_HIGHLIGHTS_QUERY).unwrap();
}
RUST
# Keep the repository toolchain pin while building the isolated consumer.
cargo run --offline --manifest-path "$consumer/Cargo.toml"
