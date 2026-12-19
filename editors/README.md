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

This directory will also hold the VS Code extension in `vscode/` and
the Zed extension in `zed/`.
`PLAN.md` §8.6, §8.7, and §8.14
describe them; milestone M4b builds them.
