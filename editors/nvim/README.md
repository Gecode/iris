# Iris for Neovim

[`iris.lua`](iris.lua) configures Neovim 0.11 or later for Iris reader
specs. It implements the Neovim part of
[PLAN.md §8.7](../../PLAN.md#87-language-server-rustiris-lsp), milestone M4b.
It registers the `.iris` file type, sets `#` comments, starts tree-sitter
highlighting when the parser is installed, and runs the
[language server](../../rust/iris-lsp/README.md) with `iris lsp` through
Neovim's built-in client.

## Install

Install the `iris` command (see [the CLI](../../rust/iris-cli/README.md))
so that it is on `PATH`. Then source the file from `init.lua`:

```lua
dofile('/path/to/iris/editors/nvim/iris.lua')
```

or copy its contents into your configuration. Open a `.iris` file;
`:checkhealth vim.lsp` lists the attached `iris` client.

The server answers diagnostics, hover, completion, definitions, references,
rename, outline, folding, semantic tokens, inlay hints and formatting, and
reads the sample and library files that `# iris:` directives name. The
[server's README](../../rust/iris-lsp/README.md) describes them.

## Tree-sitter highlighting

Highlighting comes from [tree-sitter-iris](../../tree-sitter-iris/README.md),
which Neovim loads from a directory on its `runtimepath`. With the
Tree-sitter CLI, from a checkout of this repository:

```sh
site=~/.local/share/nvim/site
mkdir -p "$site/parser" "$site/queries/iris" "$site/queries/iris_pattern"
(cd tree-sitter-iris && tree-sitter build -o "$site/parser/iris.so")
(cd tree-sitter-iris/pattern && tree-sitter build -o "$site/parser/iris_pattern.so")
cp tree-sitter-iris/queries/*.scm "$site/queries/iris/"
cp tree-sitter-iris/pattern/queries/*.scm "$site/queries/iris_pattern/"
```

Without the parser, `iris.lua` leaves highlighting to the language
server's semantic tokens.

## Checks

Neither Neovim nor Helix runs in CI. The `editor_configs` test of the
server crate checks that this file starts `iris lsp` for the `iris` file
type with `#` comments. By hand, with the `iris` command on `PATH`:

```sh
nvim --headless -u editors/nvim/iris.lua \
  -c 'edit conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris' \
  -c 'sleep 2' -c 'lua print(#vim.lsp.get_clients({ name = "iris" }))' -c 'qa'
```

prints `1` when the server has attached.
