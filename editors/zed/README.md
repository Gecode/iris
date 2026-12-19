# Iris for Zed

This directory is a [Zed](https://zed.dev) extension for Iris 1.0 reader
specs. It implements the Zed part of
[PLAN.md §8.7](../../PLAN.md#87-language-server-rustiris-lsp), on top of the
grammar of [§8.5](../../PLAN.md#85-tree-sitter-grammar-tree-sitter-iris),
milestones M4b and M7a. It is built and tested locally but not published.

- [`extension.toml`](extension.toml) names the two grammars of
  [tree-sitter-iris](../../tree-sitter-iris/README.md), the language
  server, and the capability to run `iris --version`.
- [`languages/iris`](languages/iris) registers the Iris language for `.iris`
  files with `#` line comments, and holds its queries: highlights, brackets,
  indents, outline, injections and overrides.
- [`languages/iris-pattern`](languages/iris-pattern) is the hidden Iris
  Pattern language. `injections.scm` injects it into pattern strings such as
  `"{n:1..} {m:1..}"`, where it highlights captures and literal braces.
- [`src/lib.rs`](src/lib.rs) is the Rust code that Zed compiles to
  WebAssembly. It tells Zed how to start the
  [language server](../../rust/iris-lsp/README.md), `iris lsp`, and
  refuses an `iris` that does not read Iris 1.0.

The highlights are those of `tree-sitter-iris/queries`, with `otherwise`
added to the keywords. Zed folds by indentation and has no use for the
grammar's folds, locals or tags queries.

## Install

Zed installs a directory as a dev extension and compiles it itself. It
needs Rust installed through rustup, and it fetches the grammars at a pinned
commit. That commit is not yet on GitHub, so until `main` is pushed, use the
local form in [the grammar reference](#the-grammar-reference) before
installing.

1. Build the `iris` command from this repository; the released 0.1 command
   reads Iris 0.1 only, and the extension refuses it. In `rust/`:

   ```sh
   cargo build --locked -p gecode-iris-cli --bin iris
   ```

   Put `rust/target/debug/iris` on the `PATH` that Zed sees, or name it in
   Zed's settings as below.
2. In Zed, run **zed: install dev extension** from the command palette (or
   **Install Dev Extension** on the Extensions page) and choose this
   `editors/zed` directory. Zed writes `extension.wasm` and `grammars/`
   here; `.gitignore` leaves them out.
3. Open a `.iris` file, for example
   `conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris`.
   The status bar names the language Iris, and **dev: open language server
   logs** lists `iris`.

The server answers diagnostics, hover, completion, definitions, references,
rename, document symbols, folding, semantic tokens, inlay hints and
formatting, and reads the sample and library files that `# iris:`
directives name.

## Finding the server

The extension looks for the server in this order:

1. `lsp.iris.binary.path` in Zed's settings;
2. `iris` on the `PATH` of the worktree's shell environment.

It starts the command with the argument `lsp`, in the worktree's shell
environment. `lsp.iris.binary.arguments` replaces the arguments and
`lsp.iris.binary.env` adds or replaces environment variables:

```json
{
  "lsp": {
    "iris": {
      "binary": { "path": "/opt/iris/bin/iris" }
    }
  }
}
```

When neither gives a command, the server does not start, and Zed reports
it as a failed language server with this message:

> The Iris language server needs the `iris` command, and none is on PATH.
> Build it in rust/ of the Iris repository with
> `cargo build --locked -p gecode-iris-cli --bin iris` and put it on PATH,
> or set `lsp.iris.binary.path` in Zed's settings, then reopen the reader
> spec.

The released `iris` 0.1.0 reads Iris 0.1 only, and its server reports
false errors on every 1.0 reader spec. So before starting a command, the
extension runs it as `COMMAND --version` and requires `1.0` among the
versions in the `(languages: ...)` list it prints, such as
`iris 0.1.0 (languages: 1.0)`; `1.0.1` does not count. Otherwise the server
does not start, and Zed reports a failed language server with a message
that names the command, what it printed and how to build a 1.0 `iris`, for
example:

> The Iris language server needs an `iris` that reads Iris 1.0, but
> `/opt/iris-0.1/bin/iris --version` printed
> `iris 0.1.0 (languages: 0.1)`. Build it in rust/ of the Iris repository
> with `cargo build --locked -p gecode-iris-cli --bin iris` and put it on
> PATH, or set `lsp.iris.binary.path` in Zed's settings, then reopen the
> reader spec.

A command that fails to run, or exits with an error, is refused the same
way. When `lsp.iris.binary.arguments` is set, the command may be a wrapper
that `--version` does not describe, so the extension starts it unchecked.

Running `--version` needs the `process:exec` capability that
`extension.toml` declares: any command, with the single argument
`--version`. Zed grants extensions this capability unless
`granted_extension_capabilities` in its settings withholds it; without it,
the check fails and the server does not start.

Highlighting, bracket matching, indentation, the outline and comment toggling
come from the grammar and keep working without the server. After installing
a 1.0 `iris`, reopen the file or run **editor: restart language server**.

## The grammar reference

Zed clones a grammar's `repository` at the commit `rev` and compiles the
grammar in its `path`. Both grammars point at this repository,
`https://github.com/Gecode/iris`, with the paths `tree-sitter-iris` and
`tree-sitter-iris/pattern`, at `e32d9f308c9593116505843ef1f3cb432250cd56`.
That is the last commit to change `tree-sitter-iris/`, on this
repository's local `main`. It is not yet on GitHub, which is behind that
`main`, so Zed cannot fetch it from there today: until `main` is pushed,
install with the local form below. Zed requires a commit, so the reference
cannot follow a branch or the checkout that holds the extension. Two
consequences follow:

- Zed must be able to fetch that repository at that commit; without
  GitHub, or before the commit is pushed, it needs the local form below.
- A change to the grammar reaches Zed only after it is committed and `rev`
  moves to that commit. The test `the_pinned_commit_has_the_grammars_of_this_checkout`
  fails while `tree-sitter-iris/src` or `tree-sitter-iris/pattern/src`
  differs from the pinned commit.

The local form names a checkout that has the commit. For both grammars,
set `repository = "file:///path/to/iris"` and keep `rev`, or, to try an
uncommitted grammar, commit it locally and set `rev` to that commit. Then
reinstall the dev extension. Do not commit that form.

## Build and test

This crate is outside the Rust reader workspace, with its own `Cargo.lock`.
The repository's `rust-toolchain.toml` applies; add the WebAssembly target
that Zed compiles for to it once:

```sh
rustup target add --toolchain 1.99.1 wasm32-wasip2
```

From this directory:

```sh
cargo test --locked -- --nocapture
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo clippy --target wasm32-wasip2 --locked -- -D warnings
cargo build --release --target wasm32-wasip2 --locked
```

The unit tests check the command that `src/lib.rs` builds: `iris lsp` from
`PATH`, a configured path, arguments and environment, and the message for a
missing server. They also check the parsing of `iris --version`: `1.0`,
`0.1`, `0.1, 1.0`, `1.0.1`, no list and garbage, and the message for a
refused server. `tests/extension.rs` reads the manifests and checks the
names, the `process:exec` capability, the file type, the comment token and
the injected language. It
compiles every query against tree-sitter-iris, accepts only the captures
Zed reads, and requires every query pattern to match in the reader specs of
`conformance/cases/1.0`, the patterns they inject, and one supplementary
reader. It also checks that the pinned commit holds this checkout's grammar
sources, so it needs the whole Git history. In `rust/`,
`cargo test --locked -p gecode-iris-lsp --test editor_configs` checks that
the extension starts `iris lsp` for `.iris` files with `#` comments, checks
`--version` for Iris 1.0, and that the CLI prints that version in the
`(languages: ...)` form the extension parses.
The [Zed workflow](../../.github/workflows/zed.yml) runs these commands.

Zed itself runs in none of these checks. By hand, install the dev
extension as above, open the opening job shop reader, and check that its
keywords and pattern captures are highlighted, that **dev: open language
server logs** shows `iris`, and that a misspelled field gets a diagnostic.
Then put the released 0.1.0 `iris` first on `PATH`, restart Zed, and check
that the language server status shows the refusal above; remove `iris` from
`PATH` and check for the missing-server message.
