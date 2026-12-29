# Formatter rule snapshots

`rules.iris` combines the [formatting rules](../../../../../docs/formatting.md)
in one reader spec that `iris check` accepts. `rules.40.txt`, `rules.80.txt` and `rules.100.txt` hold
reviewed output at those widths. Tests compare exact text; they never update
these files.

| Rules | Coverage in the reader spec |
|---|---|
| R1–R3 | File comment, trailing comment interrupting a declaration, blank lines, and a comment between arms. Source-edge and CR cases also have direct assertions in `tests/format.rs`. |
| R4–R7 | Original numeric and string spellings, unary operators, declarations, reader prefixes, bounded and open ranges, decimal bounds, field and index suffixes. |
| R8–R10 | Settings, quoted format name, a line pattern with capture spacing, sections header, arm modifiers, labels, defaults, `after` arms and sparse key ranges. |
| R11–R14 | Width-dependent messages, options and string lists that stay on their line, precedence breaks, comprehensions and complex indices. Unicode scalar and exact-fit boundaries also have direct assertions. |
| R15–R19 | Statement commas, conditional readers, layouts tables, matrix options, vertical labels, a comprehension filter and a broken repetition count. |

The same-tree check retains recursive node boundaries and comment tokens.
A separate comparison protects complete strings, patterns and comments,
including whitespace leaves inside pattern captures. Every snapshot also
checks idempotence and syntax acceptance.
