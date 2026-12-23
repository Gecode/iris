# Iris TextMate grammar

[`iris.tmLanguage.json`](iris.tmLanguage.json) highlights Iris 0.1 reader
specs as `source.iris`. It is the hand-written grammar described in
[`PLAN.md` §8.6](../../PLAN.md#86-textmate-grammar-editorstextmate), delivered
in milestone M4b. There is no generation or build step. Editor extensions
and site highlighters can load the JSON file directly.

The grammar scopes comments, strings and their four escapes, numbers,
reading types, named-type definitions, keywords, names, calls, operators,
and delimiters. Keyword-shaped declaration names take priority when their
colon is visible on the same physical line, including after nested array
dimensions. Statements can share a line, and expressions can continue on
the next line. Expression operands and grouped expressions keep contextual
references such as `check sections` and `check line` out of statement scopes.
Quoted format names include their glued `-` and `.` suffixes.

Pattern strings in `line`, `find`, and sections arms have additional
`meta.capture.iris` and `meta.reference.iris` scopes. Captures such as
`{x:int}`, `{x}`, `{:int}`, and `{_}`, references such as `{$x}`, and the
terminal `...` have distinct scopes. Sections terminators, ordinary
strings, and check messages retain ordinary string scopes. Nested arm
bodies return to statement highlighting. Strings in capture types handle
both the outer source escapes and the decoded string's escapes.

This grammar provides highlighting, not syntax validation or name
resolution. For example, it does not enforce parser nesting limits or
resolve named reading types. TextMate examines one physical line at a
time: a keyword-shaped declaration name whose dimensions or colon occur
on a later line can retain a keyword scope. A reference named `int`,
`until`, `eol`, or `eof` can likewise receive a type or keyword scope
within its statement. Semantic tokens from the language server correct
these classifications. The Rust parser and the language server own
complete syntax and semantic diagnostics.

## Preparing Iris 1.0

[`iris-1.0.tmLanguage.json`](iris-1.0.tmLanguage.json) highlights the
accepted 1.0 draft as `source.iris.1.0`. Select `iris-1.0` explicitly in a
TextMate client. It has no file-extension association here, and the site
continues to use the 0.1 grammar during preparation. The JetBrains plugin
packages this grammar for `.iris` files.

The separate grammar covers read and computed fields, local definitions,
record paths, arrays, choices, sections, ranges, bigint and float literals,
and the 1.0 string escapes. Line patterns, choice patterns and section
terminators highlight `{name:T}` captures and doubled literal braces.
Section labels, check messages and `line of` strings remain ordinary strings.
Strings and incomplete captures recover at the next physical line.

For a local Shiki highlighter, load the JSON explicitly, for example:

```js
import { createHighlighter } from 'shiki';
import grammar from './iris-1.0.tmLanguage.json' with { type: 'json' };

const highlighter = await createHighlighter({
  themes: ['github-dark'],
  langs: [{ ...grammar, name: 'iris-1.0' }],
});
const html = highlighter.codeToHtml(source, { lang: 'iris-1.0', theme: 'github-dark' });
highlighter.dispose();
```

This remains a lexical highlighter. It does not resolve local references or
named readers, validate patterns, or parse captures introduced by decoded
Unicode escapes. Contextual words outside expression groups can retain
keyword scopes. The parser and semantic tokens own those distinctions.

## Tests

With Node LTS and npm, run in this directory:

```sh
npm ci
npm test
```

`npm test` runs:

- Node tests for the repository sweep's grammar-negative rule, failure on
  a deliberately broken grammar copy, and scope containment: each problematic
  statement in [`tests/corpus/containment.iris`](tests/corpus/containment.iris) is followed
  by a pattern whose name and type must retain their capture scopes.
- Scope assertions in [`tests/assertions/scopes.iris`](tests/assertions/scopes.iris),
  including positive name scopes and excluded keyword scopes for
  keyword-shaped declarations, captures versus references, and ordinary
  strings versus patterns.
- The 1.0 assertions in
  [`tests/assertions/scopes-1.0.iris`](tests/assertions/scopes-1.0.iris),
  snapshots in `tests/corpus/1.0/` (including the accepted opening job shop
  case), and a focused test of recovery after broken strings and captures.
- `vscode-tmgrammar-test` snapshots for the twelve reader specs in
  `tests/corpus/`: six focused handwritten files and the six unchanged
  Gecode fixtures. Their [upstream notice](tests/corpus/gecode/README.md)
  accompanies the copies.
- `npm run check-repo-specs`, which uses `git ls-files -z` to select every
  tracked `.iris` file, plus the local test corpus before staging. It follows
  symlinks and tokenizes each real file once, including `formats/` reader
  specs shared by case `spec.iris` symlinks. `spec.bin` is outside this sweep.
  It strictly decodes UTF-8, carries the TextMate state between lines, and
  fails with a path, line, and column for any `invalid` scope.
  Case selection follows conformance-010's classification in
  [Checking the formal grammar](../../conformance/README.md#checking-the-formal-grammar):
  a case under `conformance/cases/` or `formats/` is skipped when its primary
  `error.json` expects `E-SPEC-UTF8`, `E-SPEC-CHARACTER`, `E-SPEC-STRING`,
  `E-SPEC-NUMBER`, `E-SPEC-SYNTAX`, `E-SPEC-PLACEMENT`, `E-SPEC-PATTERN`,
  `E-SPEC-UNKNOWN-TYPE`, or `E-SPEC-NESTING`. All other cases remain covered,
  including read-error, catalog, dzn, and semantic-error cases; operations,
  tags, and driver-specific alternate expectations do not affect selection.
  Matching this classification avoids false failures on deliberately invalid
  syntax, such as an illegal character inside a rejected pattern. The check
  reports tokenized files, grammar negatives skipped, and duplicate paths
  skipped separately. Tokenized counts are per real file rather than per case.
  The invalid scopes currently identify illegal source characters and
  string escapes; absence of those scopes does not establish syntax validity.

The sweep tokenizes every reader spec with the 1.0 grammar except those under
the roots that still hold Iris 0.1, which `iris01Roots` in
[`tests/grammar-negative.mjs`](tests/grammar-negative.mjs) lists:
`conformance/cases/0.1/`, Gecode's examples in
`rust/iris-syntax/tests/fixtures/gecode/`, the suspended `java/release-check/`
and `java/iris-views/`, `site/examples/`, and this grammar's 0.1 corpus and
assertions (`tests/corpus/1.0/` is Iris 1.0). Its 1.0 grammar-negative codes
match the 1.0 formal grammar check: `E-SPEC-UTF8`, `E-SOURCE-CHARACTER`,
`E-SOURCE-STRING` and `E-SOURCE-SYNTAX`. The 0.1 roots keep the 0.1 grammar
and its negative classification.
The report includes separate tokenized counts for each language.

The tokenization check uses the same pinned TextMate and Oniguruma versions
as the assertion and snapshot runner. Its optional grammar-path argument lets
the regression test run the full sweep with a mutated temporary grammar copy.

To inspect an intended highlighting change, run `npm run update-snapshots`
and review the `.iris.snap` diffs. Commit the snapshots with the grammar
change. The [CI workflow](../../.github/workflows/textmate.yml) runs
`npm ci && npm test` when this component, its workflow, any `.iris` file,
or anything under `conformance/` or `formats/` changes.
