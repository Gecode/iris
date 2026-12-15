# 0013. Raw lines and character matrices

## Status

Proposed, 2026-11-03. Revised proposal, 2026-12-15, for
[Iris 1.0](../../PLAN.md#10-toward-iris-10). Review together with
[ADR 0015](0015-line-local-reads.md).

## Points for maintainer review

The brief settles Unicode scalar strings as character cells, explicit
index mapping, blank physical rows counting by default, global blank
ignoring before raw reads, and input requirements preserved through named
readers. Iris 1.0 has no compatibility requirement with 0.1
([ADR 0018](0018-no-compatibility-requirement-for-1-0.md)).

Approve these remaining details of the [draft](../../spec/1.0/reading.md):

- Read raw text with `line raw` and character rows with `line chars`.
  Preserve spaces and tabs without normalization, expansion or padding.
- Apply comment and stop prefixes before selecting raw lines. A picture
  that needs comment-like rows omits those settings.
- Require a blank delimiter for `[until blank]`, including the last group.
  Use explicit counts when a blank row belongs to the picture.
- Remove the earlier `picture`, width and padding options and raw-line
  string sentinels. Check widths with ordinary expressions.

This proposal replaces the earlier body. It follows proposed
[ADR 0023](0023-format-decisions.md) and the [triage](../1.0-triage.md).
There is no whole-program search for names such as `eof` or `blank` and
no active 0.1 compatibility rule.

## Context

Text lines, groups separated by blank lines and drawings need physical
lines with their spaces intact. The [survey evidence](../1.0-ideas.md#read-lines-and-pictures-with-their-spaces)
includes glyphs, board frames and peg boards. Understanding a drawing
belongs to the host. Iris must preserve its cells and row boundaries.

The library's sudoku reader exercises a restricted character vocabulary.
Its other formats do not exercise arbitrary raw text or blank-delimited
pictures. The small examples below fill that evidence gap.

## Proposal

### Raw text and character rows

Use the [shared cursor rules](0015-line-local-reads.md#physical-lines-and-the-cursor).
`line` selects one physical line and bounds its reader. `raw` takes the
entire bounded line as a string. `chars` splits that same text into
Unicode scalar strings. Both require the start of the bounded line and
accept empty text. `rest` instead takes the unconsumed suffix, trimming
outer spaces and tabs. A named reader preserves these requirements.

Remove only the selected LF or CRLF break. Keep a lone CR, even at logical
end. Keep spaces, tabs and additional token separators. A tab is one cell,
and a combining mark is a separate cell. Do no normalization, tab expansion,
width inference or padding. Explicit matrix dimensions belong to the matrix
reader. Repeating character rows gives nested arrays, possibly ragged.

With a vocabulary, `chars "roygbv"` checks each scalar and keeps strings.
`as indices from b` returns the scalar's zero-based vocabulary position
plus b. Require nonempty distinct symbols and a representable last index.
Reject an unlisted scalar at its original bytes. The indices are int in
every host. For `obbvb`, the mapped result is `[1,4,4,5,4]`.

```iris
separators ","
title: line raw
suffix: line { label: word, text: rest }
```

On `  a,\tb  \r\nlabel  tail \t\n`, title is `"  a,\tb  "` and
suffix is `{"label":"label","text":"tail"}`. Raw text retains the
comma despite the token separator setting. On `x\r` a raw line gives
`"x\r"`. On `x\r\n` it gives `"x"`. A raw read cannot start after
label has consumed a token in that bounded line.

```iris
rows: [3] line chars
check all(row in rows: size(row) == 3) "wrong width"
```

On `# é\ne\u0301\t\n   \n`, rows is
`[["#"," ","é"],["e","\u0301","\t"],[" "," "," "]]`.
Each row has three scalars. The decomposed accent stays two scalars, and
the final space-only row stays three cells. This picture deliberately has
no comment, stop or blank-ignore setting. A width error rejects through
the ordinary check rules, with no manufactured cells.

### Blank groups, comments and stops

A blank delimiter is an empty or space/tab-only physical line. It is not
a line made solely of additional token separators. `[until blank]` tests
before each whole-line element, consumes one delimiter and omits it from
the result. End of input without that delimiter fails. A leading delimiter
therefore gives an empty group. For example:

```iris
groups: [] {
  rows: [until blank] line raw
}
```

On `a\n \t\nb\n\n`, groups is
`[{"rows":["a"]},{"rows":["b"]}]`. Each iteration consumes its blank
delimiter, so even an empty group advances. On `\n\n`, the result is two
records with empty rows arrays. Empty input yields no groups. On `a\n`,
the first group fails for a missing blank delimiter at logical end.
A counted picture can retain a space-only row that this delimiter would
consume. `[until "END"] raw` is invalid: string sentinels are token
readers only. Use a section terminator for a labelled whole-line boundary.

Comment and stop handling happens at unbounded physical line boundaries,
before raw selection and lookahead. Under `comment "#"`, a line starting
with # after horizontal padding is skipped. Inside selected raw text an
internal # has no special meaning. A required line after a stop prefix is
missing input. Omit a comment setting to retain # wall rows, and omit a
stop setting when such a prefix belongs to the picture.

`skip blank lines` consumes the blank run only where written.
`ignore blank lines` removes blank rows at every boundary, including before
`line raw`. Reject that setting together with `[until blank]` anywhere,
including through aliases. Neither policy changes source positions.

### Boundary predictions and failures

These are hand-derived predictions, independent of grammar recognition
and current 0.1 implementations.

| Reader or setting | Input, with escapes | Expected result or first failure |
|---|---|---|
| `rows: [] line raw` | Empty | `[]` |
| Same | `\n \t\n` | `[""," \t"]` |
| Same | `x\n` | `["x"]`, no phantom row |
| Same | `x\n\n` | `["x",""]` |
| Same | `x\r\ny` | `["x","y"]` |
| Same | `x\ry` | `["x\ry"]` |
| `row: line raw` | Empty | Missing line at logical end |
| `comment "#"`, then `rows: [] line raw` | ` # wall\n x # y \n` | `[" x # y "]` |
| `stop "END"`, then `rows: [] line raw` | `a\n END\nignored\n` | `["a"]`, physical tail still validated |
| `ignore blank lines`, then `title: line raw` | `\n  x \n` | `"  x "` |
| `rows: [until blank] line raw` | `a\n \t\n` | `["a"]` |
| Same | `a\n` or empty input | Missing blank delimiter |
| Same | `\n` | `[]`, delimiter consumed |
| `row: line chars "é"` | `é?\n` | Unknown scalar at line 1 byte column 3, bytes [2,3) |

Use the draft's [failure classes and spans](../../spec/1.0/operations.md#failures-and-locations).
Raw or chars outside a bounded line, use after a token, nested line reads
through aliases and conflicting blank policies are source errors. A bad
character is an input error at that scalar. A missing required line or
blank delimiter is an input error at the zero-width logical-end gap.
Keep paths through every array level. The no-progress rule and operation-wide
host limits from [ADR 0021](0021-resource-limits.md) apply equally to raw
rows, empty groups, lookahead and discarded reads. Bound a long line before
buffer growth. A resource stop is separate from invalid text or a rejected
width check. Leave code registration to
[ADR 0020](0020-conformance-cases-and-error-codes-across-versions.md).

## Alternatives and consequences

Implicit padding loses the distinction between omitted cells and spaces
present in the file. A width check is already expressible. Automatic
comment bypass only for raw text would give the same physical line two
meanings under the same settings. Keeping one selection rule makes that
choice visible in the reader spec.

Byte cells would split non-ASCII text into invalid strings. Grapheme cells
would require segmentation rules and obscure the original scalar positions.
Unicode scalars give a precise portable contract. Hosts can interpret
visible glyphs or pad a drawing after reading it.

Required blank delimiters make truncation observable. A count or eof-driven
line array is available when the last group needs no delimiter. The shared
cursor and existing array and check forms cover these cases without another
picture reader or a second set of scanner rules.
