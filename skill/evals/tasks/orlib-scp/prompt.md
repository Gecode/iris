A set covering solver reads the OR-Library set covering files (Beasley's
format, as in `scp41.txt`). Write a reader spec for it.
`{RUN_DIR}/work/scp-hand1.txt` is a sample.

The format is a sequence of integers separated by spaces and line breaks,
with lines wrapped at arbitrary points:

- the number of rows m and the number of columns n;
- the cost of each column, j = 1, ..., n;
- for each row i = 1, ..., m: the number of columns that cover row i,
  followed by those columns' numbers, which are 1-based.

The contract: `iris read --json` must print exactly these fields and no others.

```text
{
  "rows": int,
  "columns": int,
  "costs": [int],              one per column
  "cover": [[int]],            one list per row: the covering columns
  "total_cost": int            the sum of all column costs
}
```

`cover` holds 0-based column indices, the column number minus 1, in file
order. The per-row counts are not exported.

The reader must make these checks:

- every cost is positive; a cost of 0 or less fails at that cost;
- every row lists at least one column; a row whose count is 0 fails at that
  count;
- every column number is in 1 through n; a number outside that range fails
  at that number;
- no row lists a column twice; a repeat fails at its second occurrence.
