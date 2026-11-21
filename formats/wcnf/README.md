# WCNF

[wcnf.iris](wcnf.iris) reads weighted MaxSAT instances (`.wcnf`) in either
variant of the MaxSAT Evaluations, chosen by the parameter `variant`. Data
contains the zero-terminated `clause` array and a `hard` flag per clause;
the 2021 variant adds `vars`, `clauses`, `top` and the integer `weight` of
each clause, and the 2022 variant adds `weight_text`, the first token of
each clause as text.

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
lines that start with `c`, and the reader spec skips those, as the
[DIMACS CNF](../dimacs-cnf/) one does. The pages say nothing about clauses
spanning lines, empty clauses or a p line without `top`; the reader spec
reads clauses across lines, as DIMACS CNF does, accepts an empty clause
and requires `top`. Neither page states a licence for the benchmark
instances, so none was copied. The reader spec was written for this
repository; it does not come from Gecode, and it keeps the names `vars`,
`clauses` and `clause` of the dimacs-cnf reader spec.

`variant` defaults to `2022`: the file is a sequence of clauses up to the
end of the input, each starting with `h` or a weight. With `2021`, the file
starts with the p line, `top` is at least 1, every weight is in `1..top`,
a weight equal to `top` marks a hard clause, and a check requires the soft
weights to sum to less than `top`. Literals are bounded by `vars` in 2021
and by `gecode.int_max` in 2022, which has no variable count. Any other
`variant` fails a check.

- [hard-and-soft](cases/hard-and-soft/) has two hard and three soft
  clauses in the 2022 variant, with comment lines between them.
- [p-line-top](cases/p-line-top/) has four clauses in the 2021 variant,
  with `top` 10.
- [weight-beyond-64-bits](cases/weight-beyond-64-bits/) gives a soft
  clause the weight 2^63 in the 2022 variant, which the rules forbid. The
  reference keeps it as the text `9223372036854775808`.
- [top-beyond-64-bits](cases/top-beyond-64-bits/) has `top` 2^64 - 1 in
  the 2021 variant and two soft weights of 2^63 - 1, which the rules
  allow. It has no hard clause, as a hard clause weighs `top`, more than
  the rules let a weight be. The reference reports `E-LINE-MATCH` for the
  p line.
- [soft-weights-reach-top](cases/soft-weights-reach-top/) has soft
  weights 5 and 3 with `top` 8. The reference reports `E-CHECK-FAILED`.
- [unknown-variant](cases/unknown-variant/) sets `variant` to `2020`. The
  reference reports `E-CHECK-FAILED`.

These are hand-made samples under the repository's MIT license. Their
expected results come from the Rust implementation and agree with the pinned
Gecode reference, as the [library README](../README.md) describes.

## What Iris 0.1 makes awkward

The 2021 variant reads like the dimacs-cnf reader spec with a weight in
front of each clause. The rest is recorded in
[Iris 1.0 ideas](../../docs/1.0-ideas.md):

- The variants differ in whether a `p wcnf` line comes first, but a reader
  spec cannot test a line without consuming it, so the caller must name the
  variant. A wrong guess fails at the p line or at the first clause, and
  the data has other names in each variant
  ([variants told apart by an optional line](../../docs/1.0-ideas.md#tell-format-variants-apart-by-an-optional-first-line)).
- The first token of a 2022 clause is `h` or a weight. Only `word` reads
  both, so the weight is kept as text and no check can require it to be a
  positive integer, or reject `0` or `x`
  ([variant types](../../docs/1.0-ideas.md#add-variant-types-for-values-with-several-forms)).
- `top` may be 2^64 - 1, beyond a 64-bit integer. The p line then fails
  with `E-LINE-MATCH`, which names the pattern and not the number that is
  too large, and soft weights whose sum exceeds 2^63 - 1 make the check on
  `top` fail with `E-INTEGER-OVERFLOW` instead of its message. Nor can
  the reader spec check the rules' bound of 2^64 - 1 on the sum of the
  weights, which read literally counts each hard clause's weight `top` in
  2021: `top` 2^63 - 1 with three hard clauses is accepted
  ([big integers](../../docs/1.0-ideas.md#support-big-integers-as-a-separate-type)).
- The sum of the soft weights is written
  `sum(w in weight: (w < top) * w)`, multiplying by a comparison, because
  a comprehension has no filter
  ([check quantifiers](../../docs/1.0-ideas.md#make-check-quantifiers-explicit-and-rules-reusable)).

With those proposals, the reader spec could read like this sketch, which is
not Iris 0.1:

```text
optional line "p wcnf {vars:0..} {clauses:0..} {top:bigint 1..}"
type weight = bigint 1..<2^63
clause: array until eof of record {
  cost: if defined(top) { weight } else { variant { hard "h" | soft weight } }
  literals: list int until 0
}
check defined(top) => size(clause) == clauses
check defined(top) => all c in clause: c.cost <= top
check defined(top) => sum(c in clause where c.cost < top: c.cost) < top
```

The variant is then found from the file, a 2022 weight is a checked
number, and `top` and the sum of the soft weights are read and compared
without overflow.
