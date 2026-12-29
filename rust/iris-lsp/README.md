# gecode-iris-lsp

The Iris language server, part of milestone M4b in
[PLAN.md §8.7](../../PLAN.md#87-language-server-rustiris-lsp). It serves
Iris 1.0 reader specs: diagnostics, hover, completion, definitions,
references, rename, outline, folding, semantic tokens, inlay hints,
formatting, and live reading of sample files. The library serves an LSP
connection; the `iris` binary starts it with `iris lsp`.

See [development checks](../../conformance/gaps/README.md) for active checks,
unfinished cases and the saved 0.1 test run.

## Starting the server

Build and start from `rust/`:

```sh
cargo build --locked -p gecode-iris-cli --bin iris
./target/debug/iris lsp
```

Configure an editor's language-server executable as `iris` and its arguments
as `["lsp"]`, or use the absolute path to the built binary. An installed
executable uses the same command:

```sh
iris lsp
```

The process reads framed LSP messages from stdin and writes them to stdout.
Errors go to stderr. Unframed text typed into a terminal is not an LSP client.
The editor may start it in the project directory; document identity comes from
URIs, including `untitled:` URIs, without relying on the working directory.
The editor owns executable discovery and installation.
[`editors/nvim`](../../editors/nvim/README.md) and
[`editors/helix`](../../editors/helix/README.md) configure Neovim and Helix.

## Diagnostics and synchronization

The server advertises incremental synchronization with open/close support.
Open buffers are authoritative: it does not read reader specs from disk.
Opening analyzes immediately. Without runnable samples it publishes diagnostics
immediately; with samples it schedules reading immediately and waits for that
version's merged result. Changes apply in order and start analysis and reading
after a 150 ms trailing debounce for each document. Closing clears
diagnostics and removes pending work. Each publication for an open document
includes its version; stale and duplicate changes are ignored.

Positions use UTF-16 by default. The server chooses UTF-8 when the client
explicitly offers it in `general.positionEncodings`. Both edits and diagnostics
use the negotiated encoding and physical source lines, including CRLF and
lone CR. Invalid edits leave the previous buffer and version intact and log
an error; a full replacement or close/open can resynchronize the buffer.

The server reuses `gecode-iris-syntax` and `gecode-iris-sema`. It publishes at
most one checker error, the one `iris check` reports, with its registered
code, message, source range, and a `codeDescription` link, followed by the
diagnostics of `# iris:` directives and sample reads. A reader spec nested
deeper than the 256 levels of this implementation has, in place of the checker error,
one diagnostic with the tooling code `nesting-limit`, a resource stop rather
than a language error. The Specification lets
an editor report several errors in no portable order; this server keeps the
first, so every published diagnostic is one the buffer itself has. LSP
document text is Unicode, so invalid file bytes cannot produce
`E-SOURCE-UTF8` through document notifications.

Diagnostic links target each code in the rendered Specification, for example
`https://iris.gecode.dev/specification/1.0/errors/#e-source-syntax`.
The documentation base is one constant in `src/diagnostic.rs`; the anchor is
the error code in lowercase. Tooling codes have no link.

Analysis runs on the server thread using complete reparses; the document cache
retains each tree, analysis and name index together and invalidates them on
accepted changes. Sample reading runs on one separate worker thread.

## Incomplete edits

Preparation stops at the first error, so while an edit is incomplete the
buffer's own name index holds only the names before it. For requests, the
server prepares a repaired copy without moving any offset: it appends the
closing brackets the buffer lacks at its end, and blanks the statement that
holds the error, turning every byte but line endings into spaces, for at most
eight rounds. The index with the most names wins. Names outside the blanked
statements keep their exact positions, so definitions, references, hover,
completion and semantic tokens keep working on the rest of the buffer while
`check jobs.`, an unclosed brace or an unterminated string is being typed.
A bare name in the statement being edited resolves by its spelling among
the names visible there. Repair never adds diagnostics: the published error
is the buffer's own. Rename requires a buffer without errors.

## Directives

Directive comments are a tooling convention, not language syntax. Every
implementation ignores them like any comment.

```iris
# iris: library gecode.iris-library
# iris: sample samples/small.txt
# iris: sample "samples/with spaces.txt" index=2 param scale=3
# iris: sample samples/catalog.txt key="ft 06" param label="a b"
```

`# iris: sample PATH [index=N | key=K] [param NAME=VALUE]...` reads a sample
file with the whole reader spec. `index=N` selects the zero-based instance N
of an `instances` reader spec. `key=K` selects the instance with key K: an
int when the prepared instances key is an int, and a string otherwise. A
sample gives at most one of them. `instance=` is an error that names
`index=` and `key=`. Parameter values remain text, and an empty parameter
value is allowed; repeated parameters use the last value.

`# iris: library PATH` registers the host library declared in PATH, a
`library NAME` of `let` constants, for that buffer's analysis, navigation
and every sample read, in directive order. The file is read when the buffer
is opened and when its edits settle; requests never read files. Only regular
files of at most 1 MiB are read. Without the directive a name such as
`Gecode.max_int` is unknown, as it is to a host that registers no library.

Both spellings are tooling choices made for Iris 1.0 and can change until
the 1.0 packages are published.

Double quotes delimit whitespace-containing components of paths, selectors,
and parameter values. Only those delimiting quotes are removed. Backslashes
are literal; there are no escapes, shell expansion, expressions, single
quotes, or trailing shell comments. An unmatched double quote is an error.

Directives can appear anywhere a comment is legal, including inline and inside
blocks. Each applies to the whole spec. Text inside a string is not a
directive. Several sample directives read independently, in source order,
with their own parameters; repeated paths are not deduplicated. Labels
include the relative path, selection when supplied, and directive line.
Unknown commands and sample suffix words produce a warning; a sample with an
unknown suffix still runs. Malformed recognized clauses produce an error and
skip that sample or library.

PATH must be nonempty and relative; `..` is permitted. It is resolved against
the decoded local `file:` URI's parent directory, without canonicalization or
cwd fallback. File URI decoding follows the formatting rules below, including
spaces and supported platform paths. Non-file documents such as `untitled:`
receive a directive diagnostic explaining the required file URI.

### Diagnostic codes

Directive and sample diagnostics sit on the directive line unless the read
failed at a statement of the reader spec. Language errors keep their codes
and documentation links. Tooling problems use these codes:

| Code | Meaning |
|---|---|
| `sample-directive` | A malformed or unknown sample directive. |
| `sample-file` | A sample file that is missing, unreadable or not a regular file. |
| `sample-limit` | A sample read stopped at the editor's work limit, or a sample file larger than its byte limit. |
| `library-directive` | A malformed library directive. |
| `library-file` | A library file that is missing, unreadable, not a regular file or larger than its limit. |

A library declaration error (`E-LIBRARY-SYNTAX`, `E-LIBRARY-CONSTANT`) and a
namespace that two libraries declare (`E-SOURCE-LIBRARY`) are shown on the
library's directive, with the span in the declaration file as related
information. A repeated namespace is shown on the later directive, also when
two directives name the same file.

## Live sample reading

Runtime language errors highlight their exact reader-spec span when
available, using negotiated positions. Errors without such a location,
including unknown parameters, trailing input, and input-wide invalid UTF-8,
highlight the directive. Messages identify the sample and include its input
line/column, bounded excerpt, context and record path when available. The
input token, and up to eight values the read was inside, are related
information at their places in the sample file, in the negotiated encoding.
The excerpt and caret are those of the CLI: the caret counts display cells,
so it stays under the character at the column. Each sample diagnostic is
limited to 4 KiB.

### Limits

Sample reads use finite editor limits, as the Specification requires of an
editor: at most 10,000,000 units of read work, and sample files of at most
64 MiB, checked before and while reading. A read that reaches either is
reported as `sample-limit`, naming the limit, and is not evidence that the
input is invalid. Library files are limited to 1 MiB. Previews inspect at
most 64 entries, 1,024 second-level rows in total, and 16 dimensions. Names,
labels and scalar strings are capped at 160 Unicode scalars before quoting,
and the preview at 16 KiB UTF-8. Omission markers identify entry, dimension
and output limits. A shape that exceeds the row budget is explicitly
truncated rather than reporting a prefix's min/max as the full shape. The
read itself is complete.

### Cancellation

One worker reads serially across documents and samples. Every accepted edit
immediately cancels obsolete work and removes cached summaries; replacement
work starts after debounce. Stale, duplicate or invalid changes leave current
work intact. Requests answer from the current cache without waiting for I/O.
A buffer version publishes one merged diagnostic list after all its runnable
samples finish. Superseded versions publish nothing; closing clears
diagnostics and prevents late results from restoring the document. Shutdown
cancels reading and responds immediately. Cancellation is cooperative:
blocked OS acquisition, parser analysis, allocation and standard-library
conversion can delay it and worker teardown. No thread is forcibly
terminated. Requests are answered synchronously from the cache, so
`$/cancelRequest` has nothing to cancel.

A successful directive's hover shows its sample identity, optional format
name, and entry names, types, scalar values and shapes in definition order;
a library directive's hover shows its namespace and constant count. A
sample's inlay hint appears at the end of the physical directive line,
before CR/LF, with the bounded preview as tooltip. Clients advertising
`workspace.inlayHint.refreshSupport` receive refresh requests after hint
installation and invalidation; other clients see the cache on their next
hint request.

Sample and library files are reread on open and accepted reader-spec
changes. There are no file watches, save triggers or background polling: a
disk edit is picked up by the next spec edit or close/reopen.

## Hover, completion, and inlay hints

Hover on a name describes its definition: a field, captured field, local
value, parameter, repetition index, binder, named reader, choice tag,
library or intrinsic (`iris`) namespace or constant, with its schema as Iris spells shapes (for
example `field steps: [{ machine: int, duration: int }]`) and a constant's
value. A reference that can stand for several definitions lists them all.
Hover on a keyword, built-in reader or function shows a summary with a link
to its section of the Iris 1.0 Specification, listed in `src/builtins.rs`.
Elsewhere hover returns null.

Completion reads the cursor's place in the buffer's syntax tree:

- at the start of a statement, the statement keywords, and the settings at
  the top level;
- after a field's `:`, a `type NAME =`, an array's `]` or `line`, the
  built-in readers and the named readers visible there;
- in an expression, the visible values, the functions, `true`, `false`,
  `iris` and the registered library namespaces;
- after `.`, the fields of the record before it, through arrays and
  optional values, the members of its choice arms, or the constants of a
  namespace;
- after `is`, the tags of the choice before it.

It filters by the typed prefix and replaces the current word, and it
triggers on `.`. Function snippets are used only when the client advertises
`snippetSupport`. Hover and completion documentation use the client's first
supported markup format, defaulting to plaintext.

Inlay hints show the shapes that the reader spec does not spell: those of
locals, binders and computed fields, after their names, merged in source
order with the sample hints.

## Navigation and rename

Definitions, references and rename use the name index that preparation
records (see [gecode-iris-sema](../iris-sema/README.md#names)). A reused
named reader keeps one definition for each of its fields, so a field
selected through a projection such as `jobs.steps.duration` leads to its
declaration in the `type`, and a tag after `is` leads to its choice arm.
Library constants and namespaces lead into the library file; `iris` names
have no definition to show.

Definition returns every possible definition of the selected reference.
References returns the uses of the selected definitions in source order,
and honors `includeDeclaration`. Rename follows shared references
transitively: every possible definition of every affected reference joins
the rename group. It refuses library and `iris` names, invalid identifiers
(as parameter errors), and buffers with errors. It applies the edits,
prepares the result again, and refuses a name that would change what any
reference stands for, such as one that collides with another name or is a
keyword.

Requests for unknown or closed documents and invalid positions return parameter
errors. Definition and references return empty arrays on non-name positions or
unresolved names; prepare-rename returns null there. All edits concern the
selected open document; the server does not search files on disk or modify
the buffer itself.

## Outline, folding, and semantic tokens

Document symbols outline fields (`Field`), named readers (`Class`),
parameters (`Constant`), locals (`Variable`), instances (`Module`), sections
(`Namespace`) and choice tags, nested as the reader spec nests them. Section
arms are fields. Tags are `EnumMember` symbols for clients that list it in
`symbolKind.valueSet`, and `Enum` symbols otherwise. Clients offering
`hierarchicalDocumentSymbolSupport` receive nested symbols; other clients
receive a flat list of locations.

Folding ranges cover brace blocks, sections, choices, and consecutive
comment lines. Blank lines separate comment runs. With `lineFoldingOnly`,
block folds leave the closing brace visible; otherwise ranges include
character positions.

Full semantic tokens use this ordered legend (indices start at zero):

```text
variable, parameter, type, function, keyword, string, number, comment,
operator, property
```

The modifier legend is `declaration`, `readonly`, `defaultLibrary`, with bits
1, 2, and 4 respectively. Names take their roles from the name index: named
readers and tags are types, parameters are parameters, selected fields are
properties, and library names are read-only default-library variables.
Built-in readers and functions carry `defaultLibrary`. Tokens use relative
deltas in source order, split at physical line endings even when the client
supports multiline tokens. Token range and delta requests are not
advertised.

Bulk positions are indexed once per request. Syntax walks are iterative or
bounded by the nesting maximum, and semantic names use a range index rather than
repeated searches, so each request's work is linear in the document and
index size, in addition to cached analysis.

## Formatting

The server advertises document and range formatting using the existing
`gecode-iris-syntax` formatter and [fixed style](../../docs/formatting.md). It ignores
client `tabSize`, `insertSpaces`, and other formatting options. For `file:`
URIs, `FormatOptions::for_path` reads `max_line_length` from the document path's
`.editorconfig` hierarchy on each request, with the same behavior as `iris fmt`.
Unset or `off` means width 100. Invalid values and unreadable configurations
return request failures. Non-file URIs, including `untitled:`, use width 100.
File URI authorities must be empty or `localhost`; other authorities return
parameter errors. Paths are percent-decoded, including `%2F` as `/`, matching
the former Unix URL conversion. NUL bytes and relative paths are refused. Unix
paths retain decoded bytes, including non-UTF-8 names. Windows accepts UTF-8
`/C:/...` drive paths and converts separators; unsupported forms are refused.
The source always comes from the latest open buffer.

Document formatting returns one whole-document replacement when text changes.
Range formatting forwards the formatter's zero or one replacement, within its
reported extent: the smallest complete statement sequence covering the request,
including attached comments and surrounding whitespace. Bytes outside that
extent remain unchanged. No protocol position lies between the CR and LF of a
CRLF pair, so an extent boundary there widens the edit by that one byte and
the replacement restores it. Already formatted input returns an empty edit
array.
A syntax error returns no document edits; range formatting still accepts a
clean statement when errors occur elsewhere, and returns no edits for a
selection it cannot format because of syntax errors. Resolution errors do not
prevent formatting.

Edits use the negotiated position encoding and the shared position table,
indexed once per request that returns edits. They preserve the formatter's
exact output, including LF normalization outside protected text when the source
uses CRLF or lone CR. Unknown or closed documents, reversed ranges, nonexistent
lines, and positions splitting Unicode scalars return parameter errors.
Characters beyond a line's length clamp to its end, as for other requests.
The server does not modify the buffer or write the reader spec to disk.

## Validation

From `rust/`:

```sh
cargo test --locked -p gecode-iris-lsp
cargo test --locked -p gecode-iris-cli --test lsp_stdio
```

The in-process client in `tests/support/mod.rs` uses the production server
entry point; its 60 s timeout only guards against a hung server. The suites
cover synchronization, diagnostic links and ranges against every 1.0
conformance case without libraries, Unicode encodings, atomic edits,
document isolation, lifecycle errors (`diagnostics`); navigation and rename
through reused readers, binders, tags and projections (`navigation`); hover,
completion contexts, snippets and inlay hints (`assist`); incomplete edits
in both encodings and a bad sample until its correction (`partial_edits`);
library directives (`libraries`); outline, folding and semantic tokens
(`structure`, and `deep_structure` at the nesting maximum); sample
selection and limits (`sample`); formatting (`formatting`); and the Neovim
and Helix configurations (`editor_configs`). Server unit tests stop a
sample at a small injected work budget and byte limit. The CLI test starts
the real binary and checks framing, a bad sample, navigation during a
partial edit, its correction, and orderly exit.
