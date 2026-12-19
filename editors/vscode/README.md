# Iris for VS Code

This extension implements the VS Code package of
[PLAN.md §8.7](../../PLAN.md#87-language-server-rustiris-lsp), part of
milestone M4b. It opens Iris 1.0 reader specs (`.iris` files) as the language
`iris`, highlights them with the shared
[TextMate grammar](../textmate/README.md), and starts the Iris language server,
`iris lsp`, for diagnostics, formatting, navigation and the other features in
[`gecode-iris-lsp`](../../rust/iris-lsp/README.md). Like the
[JetBrains plugin](../jetbrains/README.md), it is a thin client: everything
beyond highlighting and bracket handling comes from the server.

The extension ID is `gecode.iris`. It is built and tested as a local `.vsix`
and is not published to the Marketplace or Open VSX yet.

## Installing

Build the package (see [Building and testing](#building-and-testing)), then
install `build/gecode-iris-0.1.0.vsix` with **Extensions: Install from
VSIX...** in the Command Palette, or from a shell:

```sh
code --install-extension build/gecode-iris-0.1.0.vsix
```

The extension needs VS Code 1.107 or later.

## The language server

The extension needs an `iris` binary that reads Iris 1.0. Build one from this
repository:

```sh
# In rust/ at the root of this repository:
cargo build --locked -p gecode-iris-cli --bin iris
```

It writes `rust/target/debug/iris` (`iris.exe` on Windows). The released
0.1.0 binary reads only Iris 0.1, and would report every 1.0 reader spec as
an error, so the extension checks the version before it starts a server (see
[The version check](#the-version-check)).

There is no download offer, unlike the JetBrains plugin: the extension uses
the binary that the setting or `PATH` names.

### Settings

- `iris.server.path`: the absolute path of the `iris` executable, for example
  `/opt/iris/bin/iris`. Paths containing spaces need no quotes. Enter only
  the path: the extension adds the `lsp` argument and starts the process
  directly, without a shell, so shell expressions and arguments do not belong
  here. A path that is not absolute, does not exist, is not a regular file or
  is not executable is reported; the extension then does not fall back to
  `PATH`, so a mistyped path never silently selects another binary.
- When `iris.server.path` is empty, the extension searches the directories on
  `PATH` in order for `iris` (`iris.exe` on Windows). It considers only
  absolute entries, so a relative entry such as `.` can never start an `iris`
  from the workspace. It takes the first executable it finds there, and does
  not look further when that one fails the version check.
- `iris.trace.server` (`off`, `messages` or `verbose`) logs the protocol
  messages in the **Iris Language Server** output channel.

The server process inherits VS Code's environment and runs in the first
workspace folder on disk, if there is one. Its standard error goes to the
**Iris Language Server** output channel.

### The version check

Before it starts a configured or `PATH` executable, the extension runs it as
`iris --version`, directly and without a shell, and gives it five seconds to
answer. It starts the server only when the command exits with status 0 and
the language list it prints, as in `iris 0.1.0 (languages: 1.0)` or
`iris 0.2.0 (languages: 0.1, 1.0)`, has the entry `1.0` itself. It refuses
`(languages: 0.1)`, an entry such as `1.0.1`, output without a list, an
executable that cannot run or does not answer in time, and a nonzero exit.
The check runs in the background, so it never holds up the window.

The extension remembers each answer for the executable file, by its path,
modification time and size, so a rebuilt binary is asked again. **Iris:
Restart Language Server** and a change of `iris.server.path` forget every
answer and ask again.

### Restart and failures

Changing `iris.server.path` restarts the server. **Iris: Restart Language
Server** in the Command Palette also stops and restarts it, with the current
setting and `PATH`; use it after building or installing `iris`. Stopping sends
the protocol's `shutdown` and `exit`, so the server ends by itself; a process
that is still running two seconds later is terminated. Closing the window or
disabling the extension stops the server the same way. The language client
restarts a server that crashes, up to four times in three minutes.

When no usable binary is found, a warning names the reason. When the binary
found fails the version check, a different warning names its path and what
`iris --version` did, for example `printed "iris 0.1.0 (languages: 0.1)"`.
Both offer **Open Settings**, which opens `iris.server.path`, and **Show
Output**. The output channel holds the build command above, the setting, the
`PATH` fallback and the restart command. Each warning appears once per window
until an executable passes the checks, so restarting or editing the setting
does not stack warnings; each failure is still written to the output channel.
Highlighting, comments and bracket handling keep working without a server.

### Untitled documents and workspace trust

Untitled documents in the `iris` language get diagnostics and formatting too.
With no file there is no `.editorconfig`, so they are formatted at width 100.
`# iris:` sample and library directives need a document saved on disk,
because their paths are relative to the file.

In Restricted Mode the extension ignores a workspace's `iris.server.path` and
uses the user setting or `PATH`. Virtual workspaces are supported only for
files on disk and untitled documents.

## Building and testing

The tools need Node 24.5 or later (`@vscode/test-electron` requires it); the
extension itself runs in VS Code's own Node. Every tool is pinned in
`package.json` and `package-lock.json`. In this directory:

```sh
npm ci
npm run format:check   # oxfmt; npm run format rewrites
npm run lint           # oxlint, type-aware
npm run typecheck      # tsc over src, test and scripts
npm run test:unit      # executable lookup and version check, with node:test
```

`npm run build` writes `dist/`: the bundled client `extension.js`, a
byte-for-byte copy of
[`editors/textmate/iris-1.0.tmLanguage.json`](../textmate/iris-1.0.tmLanguage.json)
as `syntaxes/iris.tmLanguage.json` (scope `source.iris.1.0`), the icons from
[`brand/`](../../brand/README.md), and `THIRD-PARTY-NOTICES.txt` with the
licences of the npm packages the bundle includes, together with every
package in their production dependency closure in `package-lock.json`, so
the packages that a prebuilt file inlines are listed too. There is one tracked
grammar. It also bundles the tests into `build/test/`.

The host tests run in a VS Code that `@vscode/test-electron` downloads into
`.vscode-test/`, against a real `iris` binary. Build one with its own target
directory, so other builds are not disturbed:

```sh
(cd ../../rust && CARGO_TARGET_DIR="$TMPDIR/iris-vscode-target" cargo build --locked -p gecode-iris-cli --bin iris)
IRIS_TEST_EXECUTABLE="$TMPDIR/iris-vscode-target/debug/iris" npm run test:host
IRIS_TEST_EXECUTABLE="$TMPDIR/iris-vscode-target/debug/iris" IRIS_VSCODE_VERSION=1.107.0 npm run test:host
```

`IRIS_VSCODE_VERSION` selects the VS Code release; the default is the pinned
1.151.1, and 1.107.0 is the oldest the extension supports. The tests fail with
a message, rather than skip, when `IRIS_TEST_EXECUTABLE` is not an absolute
executable. Each run uses a fresh temporary workspace, user data and
extensions directory, removed afterwards, and copies
`conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris` into
the workspace, so no reader spec is tracked here. The tests cover:

- activation by opening an `.iris` file, the language ID, a running server,
  and TextMate scopes from the 1.0 grammar;
- a diagnostic that appears on an edit, with its code and its link into the
  Specification's errors, and clears when the edit is undone;
- document formatting that gives exactly what `iris fmt` prints and then has
  nothing more to change, and range formatting that changes only one statement;
- restart through the command and through the setting, where the old server
  exits with status 0 and no signal, proving `shutdown` and `exit`, and the
  new server publishes diagnostics;
- a configured path that does not exist: one warning, which reopening files
  and restarting do not repeat, the old server shut down, and highlighting
  intact; and the `PATH` lookup with an empty setting;
- a configured stub, written into the scratch workspace, that prints
  `iris 0.1.0 (languages: 0.1)`: the server does not start, the version
  warning appears once, and the stub is run with nothing but `--version`,
  again after a restart (skipped on Windows, where the stub cannot be a shell
  script).

The extension returns a status accessor and event from `activate`, which the
tests read because VS Code gives each extension its own API object. They are
for these tests only and not a public contract; they can change in any
release.

On macOS and Windows the tests open a real VS Code window. On Linux without a
display, wrap them in `xvfb-run -a`.

### The package

```sh
npm run package        # writes build/gecode-iris-0.1.0.vsix
npx vsce ls --no-dependencies
unzip -l build/gecode-iris-0.1.0.vsix
IRIS_TEST_EXECUTABLE="$TMPDIR/iris-vscode-target/debug/iris" npm run test:package
```

`npm run test:package` packs the extension and checks the exact file list,
the manifest's publisher, name and version, a grammar byte-identical to the
shared one, the licence and icons, a notice with a licence text for exactly
the packages the bundle includes or inlines, at their installed versions, and
a size under 1 MiB. It
installs the `.vsix` into a scratch VS Code and checks that
`gecode.iris@0.1.0` is listed, then runs the host tests again against the
unpacked extension. `npm test` runs every check above.

The [VS Code workflow](../../.github/workflows/vscode.yml) builds `iris` and
runs these checks on Ubuntu under `xvfb-run`, at VS Code 1.107.0 and 1.151.1,
and keeps the `.vsix` as a workflow artifact. Nothing is published.
