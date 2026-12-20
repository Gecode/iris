A MaxSAT solver reads weighted CNF (WCNF) files in both layouts of the
MaxSAT Evaluations. Write a reader spec for it. `{RUN_DIR}/work/current.wcnf`
is a sample.

- The current layout (2022 onwards) has no `p` line. A hard clause starts
  with `h`; a soft clause starts with its weight.
- The legacy layout (until 2021) starts with a line `p wcnf VARS CLAUSES TOP`.
  Each clause starts with its weight, and a clause whose weight is TOP is hard.
- Lines starting with `c` are comments. A clause is a list of nonzero
  literals ended by 0 and can cross lines.
- Every weight is at least 1 and below 2^63, but TOP and the sum of the
  weights can exceed the range of signed 64-bit integers.

The contract is the output of the WCNF reader of the Iris format library.
`iris read --json` must print exactly this shape and no other fields:

```text
{"formula": {"$tag": "current", "clauses": [
   {"cost": {"$tag": "hard"}, "literals": [int]},
   {"cost": {"$tag": "soft", "weight": "DIGITS"}, "literals": [int]}]}}

{"formula": {"$tag": "legacy", "vars": int, "n": int, "top": "DIGITS",
   "clauses": [{"weight": "DIGITS", "literals": [int], "hard": bool}]}}
```

Weights and TOP are big integers, which plain JSON writes as strings of
decimal digits. In the legacy layout `n` is the number of clauses and `hard`
tells whether the clause weighs TOP.

The reader must make the format library reader's checks:

- every weight is at least 1 and below 2^63; another weight fails at that
  weight;
- in the legacy layout every literal is a variable number between -VARS and
  VARS, not 0; another literal fails at that literal;
- in the legacy layout no weight exceeds TOP; a larger weight fails at that
  weight;
- in the legacy layout the soft weights sum to less than TOP; a sum that
  reaches TOP fails at TOP;
- the weights sum to less than 2^64 - 1, counting the soft clauses in the
  current layout and every clause in the legacy layout; this check names no
  position of its own, so a larger sum fails where Iris reports a check on
  computed values.
