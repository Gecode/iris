# editors

The [TextMate grammar](textmate/README.md) in `textmate/` highlights Iris 0.1
reader specs and includes its scope assertions and snapshot corpus.

The [JetBrains plugin](jetbrains/README.md) in `jetbrains/` registers the
file type and runs the Iris language server through the platform LSP API. It
is built and verified but not yet published.

The [Neovim configuration](nvim/README.md) in `nvim/` and the
[Helix configuration](helix/README.md) in `helix/` register `.iris` files,
run `iris lsp`, and highlight with
[tree-sitter-iris](../tree-sitter-iris/README.md).

The [Zed extension](zed/README.md) in `zed/` highlights Iris 1.0 reader
specs with tree-sitter-iris and runs `iris lsp`. It is installed as a dev
extension and is not yet published. In `zed/`,
`cargo test --locked -- --nocapture` checks its manifests, compiles its
queries against tree-sitter-iris and matches them in the 1.0 reader specs,
and `cargo build --release --target wasm32-wasip2 --locked` builds the
extension's WebAssembly; its README lists the remaining checks.

The [VS Code extension](vscode/README.md) in `vscode/` opens Iris 1.0 reader
specs, highlights them with the 1.0 TextMate grammar, and starts `iris lsp`.
It is built and tested as a local `.vsix` but not yet published.

`PLAN.md` §8.6, §8.7, and §8.14
describe these packages; milestone M4b builds them.
