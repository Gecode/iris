# WCNF

[wcnf.iris](wcnf.iris) is the reader of the
[WCNF](../../spec/1.0/formats.md#wcnf) section of the Specification. It
reads weighted MaxSAT instances (`.wcnf`) in both layouts of the MaxSAT
Evaluations, and the first token chooses the layout. Data is `formula`, a
variant. A file that starts with `p` is `legacy`: `vars`, `n`, `top` and
the `clauses` records with `weight`, `literals` and the computed flag
`hard`, which is true for a weight equal to `top`. Any other file is
`current`: the `clauses` records with `cost`, a variant that is `hard` or
`soft` with a `weight`, and `literals`. Weights and `top` are `bigint`
values; the literals of a clause end with `0`, which is not stored.

The format is described in the rules of each evaluation. The
[2021 rules](https://maxsat-evaluations.github.io/2021/rules.html) give
the variant with a parameters line `p wcnf nbvar nbclauses top`, where the
weight is "the first integer in the clause", "Hard clauses have weight
top and soft clauses have a weight smaller than top", and "top will always
be greater than the sum of the soft clause weights". The
[2022 rules](https://maxsat-evaluations.github.io/2022/rules.html), whose
text the [2023 rules](https://maxsat-evaluations.github.io/2023/rules.html)
repeat, drop the p line ("No more p-line") and say "Hard clauses are
declared by "h" instead of a weight". Both state that "Weights must be
greater than or equal to 1, and smaller than 2^63" and that "The sum of the
weights must be less than 2^64-1", and both mark the end of a clause with
`0`. Neither page states a comment syntax as a rule; their examples use
lines that start with `c`, and the reader skips those, as the
[DIMACS CNF](../dimacs-cnf/) one does. The pages say nothing about clauses
spanning lines, empty clauses or a p line without `top`; the reader reads
clauses across lines, as DIMACS CNF does, accepts an empty clause and
requires `top`. Neither page states a licence for the benchmark instances,
so none was copied. The reader was written for this repository; it does
not come from Gecode.

The reader uses token boundaries throughout, including the legacy prefix.
Every weight is at least 1 and below 2^63. In the legacy layout a weight
is at most `top`, literals are bounded by `vars`, the soft weights sum to
less than `top`, and all weights sum to less than 2^64 - 1; in the current
layout the soft weights do. The legacy rules bound every actual weight,
including a hard one, so a larger `top` can occur only without a hard
clause. No numeric sentinel stands for hard in the current data.

- [hard-and-soft](cases/hard-and-soft/) has two hard and three soft
  clauses in the current layout, with comment lines between them; the soft
  weights total 11.
- [p-line-top](cases/p-line-top/) has four clauses in the legacy layout,
  with `top` 10 and soft weights totalling 9.
- [top-beyond-64-bits](cases/top-beyond-64-bits/) has `top` 2^64 - 1 in
  the legacy layout and two soft weights of 2^63 - 1, which the rules
  allow, so it passes with a sum of 18446744073709551614. It has no hard
  clause, as a hard clause weighs `top`, more than the rules let a weight
  be.
- [weight-beyond-64-bits](cases/weight-beyond-64-bits/) gives a soft
  clause the weight 2^63 in the current layout, which the rules forbid. It
  fails with `E-INPUT-BOUNDS` at the weight token.
- [soft-weights-reach-top](cases/soft-weights-reach-top/) has soft
  weights 5 and 3 with `top` 8. It fails with `E-CHECK-FAILED` at the `8`.
- [unknown-variant](cases/unknown-variant/) passes the former parameter
  `variant`, which the reader does not declare. It fails with
  `E-CALL-PARAMETER`.

These are hand-made samples under the repository's MIT license, and their
expectations follow from the Specification, as the
[library README](../README.md) describes.

## From Iris 0.1

The Iris 0.1 reader chose the layout through the parameter `variant`, read
the current layout's weights as text and could not read a `top` beyond 64
bits. In Iris 1.0 the first token chooses the layout, hard clauses are a
variant arm, and weights and sums are exact
([settings, patterns and choices](../../spec/1.0/appendix-a-from-0.1.md#settings-patterns-and-choices),
[exact numbers](../../spec/1.0/appendix-a-from-0.1.md#exact-numbers-and-checked-arithmetic)).
The 0.1 reader and its cases are at the saved revision, as the
[library README](../README.md#the-iris-01-library) describes.
