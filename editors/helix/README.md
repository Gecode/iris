# Iris for Helix

[`languages.toml`](languages.toml) configures Helix for Iris reader specs.
It implements the Helix part of
[PLAN.md §8.7](../../PLAN.md#87-language-server-rustiris-lsp), milestone M4b.
It registers the `.iris` file type with `#` comments, runs the
[language server](../../rust/iris-lsp/README.md) with `iris lsp`, and names
the [tree-sitter-iris](../../tree-sitter-iris/README.md) grammars for
highlighting.

## Install

Install the `iris` command (see [the CLI](../../rust/iris-cli/README.md))
so that it is on `PATH`. Merge `languages.toml` into
`~/.config/helix/languages.toml`, or into a workspace's
`.helix/languages.toml`, and replace `/path/to/iris` with a checkout of
this repository. Then build the grammars and copy their queries into
Helix's runtime directory:

```sh
hx --grammar build
runtime=~/.config/helix/runtime
mkdir -p "$runtime/queries/iris" "$runtime/queries/iris_pattern"
cp tree-sitter-iris/queries/{highlights,injections,locals}.scm "$runtime/queries/iris/"
cp tree-sitter-iris/pattern/queries/highlights.scm "$runtime/queries/iris_pattern/"
```

`hx --health iris` then reports the language server and the grammar.

The server answers diagnostics, hover, completion, definitions, references,
rename, outline, semantic tokens, inlay hints and formatting, and reads the
sample and library files that `# iris:` directives name. The
[server's README](../../rust/iris-lsp/README.md) describes them.

## Checks

Neither Helix nor Neovim runs in CI. The `editor_configs` test of the
server crate checks that this file is TOML that starts `iris lsp` for the
`iris` file type with `#` comments and names the grammars of
`tree-sitter-iris`.
