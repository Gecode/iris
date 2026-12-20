A solver for the multidimensional knapsack problem reads OR-Library's
`mknap1` format, in which one file holds several test problems. Write a
reader spec for it. `{RUN_DIR}/work/mknap-hand.txt` is a sample.

The format is a sequence of integers separated by spaces and line breaks,
with lines wrapped at arbitrary points:

- the number of test problems K;
- then, for each problem: the number of variables n, the number of
  constraints m and the optimal solution value (0 if unknown); the n profits;
  for each constraint, the n coefficients; and the m capacities, the
  constraints' right-hand sides.

A file must hold exactly K problems.

Make each problem an instance, so that `iris read --index I` reads problem I,
counted from 0, and `iris read --all` reads all of them. The contract: for
one problem, `iris read --json --index I` must print exactly these fields and
no others, and `iris read --json --all` must print an array of such records.

```text
{
  "problems": int,             K
  "n": int,
  "m": int,
  "optimum": int,
  "profits": [int],            n values
  "weights": [[int]],          m rows of n coefficients
  "capacities": [int]          m values
}
```

The reader must make these checks:

- a problem's optimum is at most the sum of its profits; otherwise that
  problem is rejected at its optimum value, so that `--all` fails there;
- a file with fewer than K problems fails at the end of the file, where the
  next number is missing.
