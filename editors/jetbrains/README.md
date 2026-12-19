# Iris for JetBrains IDEs

This plugin implements [PLAN.md §8.14](../../PLAN.md#814-jetbrains-plugin-editorsjetbrains),
part of milestone M4b. It registers `.iris` reader specs and their icon,
highlights them with the shared Iris 1.0 TextMate grammar, and starts
`iris lsp` through the IntelliJ Platform LSP API. The plugin supplies no
native parser or PSI implementation. Like the language server, it presents
Iris 1.0 only.

## Build

Run in this directory:

```sh
./gradlew build verifyPlugin
```

The checked-in Gradle 9.8.2 wrapper verifies its distribution checksum.
Gradle can run on the installed Java 27; the Foojay toolchain resolver
downloads Java 21 for compilation and tests. The plugin targets the IDE's
Java 21 runtime, independently of the Iris Java library's Java 27 baseline.
The default integration test needs a Unix shell and Python 3.10+ on `PATH`
for the stub. The first build needs network access and several GiB for
IDEs and caches.

The build uses Kotlin 2.2.20 and IntelliJ Platform Gradle Plugin 2.19.0,
compiling against IntelliJ IDEA 2025.3.3. The descriptor accepts builds
253–262 (2025.3, 2026.1, and 2026.2), covering the past-year major release
lines as of 2026-11-01. Intended products are IntelliJ IDEA, CLion,
PyCharm, RustRover, and other IDEs providing `com.intellij.modules.lsp`
and the bundled `org.jetbrains.plugins.textmate` plugin. Android Studio
and open-source IDEA builds lack the LSP module.

The plugin deliberately compiles against the older, server-named API
(`LspServerSupportProvider`, `LspServerManager`, and
`ProjectWideLspServerDescriptor`). The client-named API introduced in
2026.1.4 is unavailable in 2025.3. Newer IDEs retain the old API as
deprecated compatibility shims; no reflection or per-version adapter is
needed. Rename needs IDE 2026.1.1 and range formatting needs 2026.1.

`verifyPlugin` checks one IDEA release of each supported line, 2025.3.3,
2026.1.4, and 2026.2.4, including resolution of the bundled TextMate
dependency. Verifier reports are in `build/reports/pluginVerifier/`; JUnit
reports are in `build/reports/tests/test/`. The installable ZIP is
`build/distributions/iris-0.1.0-SNAPSHOT.zip`. Build output, Gradle and
Kotlin caches, and the sandbox under `build/sandbox/` are ignored by Git.

## Shared grammar and artwork

`prepareTextMateBundle` copies
[`editors/textmate/iris-1.0.tmLanguage.json`](../textmate/iris-1.0.tmLanguage.json)
and the small bundle manifest in `src/main/textmate/package.json` into
`build/textmate/iris/`. The manifest associates `.iris` with the grammar's
`source.iris.1.0` scope. The 0.1 grammar, `iris.tmLanguage.json`, is not
packaged. Every sandbox preparation task copies that directory
into the plugin's `textmate/iris/` directory, which also goes into the ZIP.
There is one tracked copy of the grammar. The platform TextMate bundle provider reads
this directory; the Iris file type delegates syntax and editor highlighting
to the bundled TextMate implementation.

The resource task copies the tuned mark from
[`brand/favicon/favicon.svg`](../../brand/favicon/favicon.svg), setting
only the SVG display size: 16 pixels for the file type, 40 for the plugin.
Kotlin's standard library comes from the IDE.

## Server settings and restart

In **Settings → Languages & Frameworks → Iris**, set **Executable path**
to the absolute path of the `iris` binary, for example
`/opt/iris/bin/iris`. Paths containing spaces need no
quotes. Enter only the path: the plugin adds the `lsp` argument and starts
the process directly. Shell expressions and command-line arguments do not
belong in this field.

An empty field searches for `iris` (`iris.exe` on Windows) on the IDE's
console `PATH`, then uses a previously downloaded release matching the
plugin version and server host. A configured path takes precedence; an unusable configured
file produces the install notification rather than silently selecting a
different binary. The process inherits the console environment and uses
the project directory as its working directory. Settings are stored in
the project's workspace settings.

Applying a changed setting restarts the server for open reader specs.
**Find Action → Restart Iris Language Server** also stops and restarts it,
using the latest setting, `PATH`, and downloaded release. The platform owns the server process
and reopens documents after initialization.

When no usable binary is found, a warning explains how to build `iris`:

```sh
# In rust/ at the root of this repository:
cargo build --locked -p gecode-iris-cli --bin iris
```

The notification names `rust/target/debug/iris` (`iris.exe` on Windows),
the executable-path setting, the `PATH` fallback, and the restart action.
**Configure Iris** opens the settings page. Repeated file opens share one
notification until it expires or lookup succeeds.

The plugin starts only an `iris` that reads Iris 1.0. Before it starts a
configured, `PATH` or downloaded executable it runs `iris --version`, for
example `iris 0.1.0 (languages: 1.0)`, and requires `1.0` in the language
list. It runs that check once for each executable file, and again after the
file changes. The IDE opens files under a read lock, where a process could
hold up edits, so the first look at an executable runs the check on a
background thread and then restarts the Iris server, which finds the
remembered answer. An executable that did not answer is asked again after
**Restart Iris Language Server** or a change of settings. A configured or `PATH` executable without Iris 1.0, or one that
does not answer, produces the warning **Iris executable does not read Iris
1.0**, with the path, its answer and the same build instructions, instead of
a server that would report every reader spec as an error. The plugin does not
fall back from such an executable to a download.

## Language services

The plugin forwards every service that `iris lsp` advertises to the
platform: diagnostics, hover, completion, definitions, references, rename,
semantic tokens, inlay hints and formatting. Diagnostics include those of
the `# iris: sample PATH [index=N | key=K]` and `# iris: library PATH`
directives; `instance=` is an error that names `index=` and `key=`.
Paths are relative to the reader spec's directory. See
[`gecode-iris-lsp`](../../rust/iris-lsp/README.md) for server behavior.

## Downloading the server

If the executable setting is empty and neither `PATH` nor the downloaded
release supplies `iris`, the warning offers **Download iris VERSION** and
**Not now**, provided that the release reads Iris 1.0. The offer names the
version, the language, the release URL, and the server host's target triple. The IDE reports transfer size during download; the plugin
does not fetch release metadata before consent. **Not now** hides the
balloon and leaves the warning and manual-install instructions available.
Opening another reader spec does not repeat the offer. An invalid configured
path must be corrected or cleared before a download is offered.

The plugin version selects the Rust release: `0.1.0` maps to `rust-v0.1.0`.
Development builds strip the `-SNAPSHOT` suffix, so `0.1.0-SNAPSHOT` also
selects that release. The `rust-v0.1.0` release reads only Iris 0.1, so the
plugin lists it as a release without Iris 1.0 and offers no download of it.
Its warning says so, and keeps the instructions for building `iris` from this
repository. Assets and their sibling `.sha256` files follow the
[documented release layout](../../rust/README.md#release-binaries). Supported
hosts are Linux and macOS on x86_64 or aarch64, and Windows on x86_64.
Selection uses the OS and architecture of the JVM running the LSP provider,
where the server process runs, including in remote development. Unsupported
hosts get a message with their OS and architecture and manual-install guidance.

Only accepting the download action starts network requests. The plugin uses
the IntelliJ Platform's HTTP download API and proxy settings in a cancellable
background task with progress. It verifies the archive's SHA-256 against the
entry naming that exact asset before extracting any files. It extracts only
the regular files `iris` (or `iris.exe`), `LICENSE`, and `README.md`, sets
executable permissions, and checks that `iris --version` reports the release
version and lists Iris 1.0.
Only then does it atomically install the directory and restart the server for
open reader specs. A failed or cancelled attempt removes its temporary files.
Failures retain the warning and explain how to retry or configure a manual
installation. No dependencies are added for downloading or extraction.

Downloads live in `iris/VERSION/TARGET` under the IDE's system directory,
outside the installed plugin. A verified installation is reused without
network access, as long as its `iris --version` still lists Iris 1.0.
Updating the plugin selects a separate version directory;
older downloads remain until removed. To remove them, stop the Iris language
server and delete the corresponding version directory (or the entire `iris`
cache directory). The next lookup offers a download again. Release signing
and Marketplace publication remain release-preparation work.

For local release testing, the IDE VM property
`-Diris.release.baseUrl=http://127.0.0.1:PORT` overrides
`https://github.com/Gecode/iris/releases/download`. The version directory
`rust-vVERSION` and asset names stay the same. Production uses HTTPS.
No release needs to exist for the tests: they build tar.gz and ZIP fixtures
with checksum files and serve them from an in-process loopback HTTP server.

## Automated checks

The headless IDE tests cover file recognition and the 16-pixel icon,
configured-path precedence and `PATH` lookup, command construction with
spaces, settings UI apply/reset and XML persistence, and the missing-binary
notification with an injected empty search path. The integration test opens
a reader spec with an unresolved type, asserts a TextMate highlighter and
non-default token attributes, receives a server diagnostic in the platform
and editor, invokes the registered restart action, and receives a diagnostic
from the replacement session. Both sessions shut down normally.

Download tests invoke the notification actions and cover acceptance, declining
with the warning retained, checksum mismatch and incorrect asset names,
incompatible server versions, unsupported platforms, cached reuse, and
configured-path and `PATH` precedence. They also cover the language check:
no offer for a release without Iris 1.0, a refused download and an unused
cached installation whose `--version` lists only Iris 0.1, the warning for a
`PATH` or configured executable that lists only Iris 0.1 or no languages,
recovery once a server that reads Iris 1.0 is configured, and the parsing of
the language list. They open files under a read action, as the IDE does, and
check that the version check runs on another thread, that no server
starts before its answer, that callers waiting on one check all continue
after it, and that a restart forgets a failed check. They check the documented tar.gz and
Windows ZIP layouts, retain license notices, and assert temporary-file cleanup.
Waits dispatch IDE events with bounded timeouts; no sleeps synchronize the tests.

By default the integration test uses `src/test/resources/stub_server.py`
through a temporary executable launcher. The stub is absent from the ZIP;
its diagnostic checks transport and editor integration, not Iris semantics.
To run against the real server, build with a
separate target directory and pass the executable:

```sh
(cd ../../rust && CARGO_TARGET_DIR=/tmp/iris-jetbrains-test-target cargo build --locked -p gecode-iris-cli --bin iris)
IRIS_TEST_EXECUTABLE=/tmp/iris-jetbrains-test-target/debug/iris ./gradlew test verifyPlugin
```

With that variable set, the stub integration test runs against the real
server, which reports `unknown reader` for the undefined type. An additional
test copies the Iris 1.0 DIMACS CNF reader spec
[`src/test/resources/dimacs-cnf/dimacs-cnf.iris`](src/test/resources/dimacs-cnf/dimacs-cnf.iris)
and its sample into a temporary directory and opens it. The reader spec reads
the sample through `# iris: sample sample.cnf`. The test checks that the
packaged grammar has the `source.iris.1.0` scope, TextMate highlighting,
and no diagnostics once the sample has been read. It checks the advertised
hover, definition, references, rename, completion, semantic token and inlay
hint services, and that a definition request through the plugin's session
resolves `vars` in `-vars..vars` to its capture. It then adds an unknown
reader and waits for its diagnostic, restores the document and waits for it
to clear. Finally it adds `instance=0` to the sample directive, waits for the
diagnostic that names `index=`, and waits again after restoring. While it
adds the reader, a document listener holds the edit for a second, so the server
publishes before the document reaches the version that the platform has
already sent. The plugin applies such a publish after the edit; the
platform would otherwise discard it. Each wait
dispatches IDE events and has a bounded timeout. The original document is
also restored on failure.

Without `IRIS_TEST_EXECUTABLE`, Gradle excludes the real-server DIMACS test
and prints its name and skip reason. CI requires a nonempty value and fails
during test-task configuration if it is absent. All tests run with
`java.awt.headless=true`; no display server or Xvfb is needed.

The [JetBrains workflow](../../.github/workflows/jetbrains.yml) builds the
live `iris` from `rust/`, which reads Iris 1.0, sets up Java 21, and runs
`./gradlew build verifyPlugin` with the real executable. It runs on Ubuntu
with Rust and Gradle caches, a 45-minute timeout, and cancellation of
superseded runs. Changes to the plugin, the TextMate grammars, the crates
behind the `iris` binary, the Rust toolchain, the icon, or the workflow
trigger it. On failure it uploads JUnit reports, verifier reports,
and test IDE logs. Linux covers this platform-independent client integration;
the verifier checks every supported release line. A macOS CI job would
repeat that coverage; manual product and OS checks remain in jetbrains-006.

The test IDE log is
`build/sandbox/iris/IU-2025.3.3/log-test/idea.log`. Its language-service logs
record initialization, document diagnostics, restart, and shutdown.

## Validation evidence (2026-12-19)

With the Iris 1.0 grammar and server, `./gradlew build verifyPlugin` passed
with 20 headless tests and printed the real-server DIMACS test's skip
reason. A server built in `rust/` with
`cargo build --locked -p gecode-iris-cli --bin iris` then passed
`IRIS_TEST_EXECUTABLE=/absolute/path/to/rust/target/debug/iris ./gradlew test verifyPlugin`:
21 tests, zero failures, errors, or skips. This includes the fifteen download
tests, the missing-executable notification, transport and restart, and the
real-server DIMACS test with its edit and recovery steps in AWT headless
mode. Plugin Verifier reported IDEA 2025.3.3 (build `253.31033.145`)
compatible, and IDEA 2026.1.4 (build `261.26222.65`) and 2026.2.4 (build
`262.11879.100`) compatible with 19 deprecated LSP API usages each. The
bundled TextMate dependency resolved on all three; no internal API usages
were reported. `./gradlew buildPlugin` wrote a ZIP holding the plugin JAR,
`textmate/iris/iris-1.0.tmLanguage.json`, identical to the tracked grammar,
and the manifest that names `source.iris.1.0`; it holds no test resources.
`scripts/check-repo.sh` and `actionlint .github/workflows/jetbrains.yml`
also passed.

The earlier `CI=true` check without a server failed as required during
jetbrains-003.
During jetbrains-003, a brief `runIde` check logged application startup, loading Iris, and opening
an ignored stub project, then shutdown after SIGTERM. It did not establish
a sandbox LSP session; session evidence comes from the headless test. No GUI
inspection was performed.

## Sandbox and remaining checks

```sh
./gradlew runIde
```

Set the executable path, open a reader spec with an error, and use
**Restart Iris Language Server** to retry after an installation or path
change. The sandbox IDE log is
`build/sandbox/iris/IU-2025.3.3/log_runIde/idea.log`.

Manual visual checks are waived for unattended jetbrains-003 work.
jetbrains-006 still needs IntelliJ IDEA and CLion checks of the visible
highlighting, icon, warning underline, Problems view and diagnostic code
links, plus the §8.7 feature walkthrough. Headless token and diagnostic
assertions do not establish their visual presentation. The other target
products and release lines still need compatibility checks.
