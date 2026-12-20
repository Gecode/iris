A scheduling model reads machine assignment files with
`{RUN_DIR}/work/machines.iris`. That reader works, but its output does not
match the model's contract. Change it. `{RUN_DIR}/work/plant.txt` is a
sample input.

The format:

- a line `machines M`;
- a line `capacity` followed by the M machine capacities;
- a line `jobs N`;
- one line per job: the job number (1 through N, in order), the job's
  duration, the number of machines it may run on, and those machine numbers,
  which are 1-based.

The contract: `iris read --json` must print exactly these fields and no others.

```text
{
  "machines": int,
  "capacity": [int],
  "n": int,
  "jobs": [{"duration": int, "allowed": [int]}],
  "total_duration": int
}
```

`allowed` holds 0-based machine indices, the machine number minus 1.
`total_duration` is the sum of all job durations. The job numbers, the
per-job machine counts and the total capacity must not appear in the output.

The reader must make these checks:

- the job numbers are 1, 2, ..., N in order; a wrong job number fails at that
  number;
- every machine number is in 1 through M; another number fails at that
  number;
- the total duration is at most the total capacity, the sum of `capacity`;
  this check names no position of its own, so it fails where Iris reports a
  check on computed values.

Write the result to `{RUN_DIR}/work/reader.iris` and leave `machines.iris`
unchanged.
