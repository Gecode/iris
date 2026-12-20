A solver for the quadratic assignment problem (QAP) checks its results
against QAPLIB's solution files (`.sln`). Write a reader spec for them.
`{RUN_DIR}/work/hand12.sln` and `{RUN_DIR}/work/hand15.sln` are samples.

The format: the size n and the objective value of the solution, then the
permutation p(1), ..., p(n), which assigns each facility i the location p(i)
in 1 through n. The numbers are separated by spaces, line breaks or commas,
with or without spaces around a comma, and the permutation can wrap across
lines.

The contract: `iris read --json` must print exactly these fields and no others.

```text
{
  "n": int,
  "cost": int,                 the objective value
  "assignment": [int]          one per facility
}
```

`assignment[i]` is the 0-based location of facility i, that is p(i + 1) - 1.

The reader must make these checks:

- every location number is in 1 through n; a number outside that range fails
  at that number;
- no location is assigned twice; a repeat fails at its second occurrence.
