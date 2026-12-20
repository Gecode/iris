A colleague wrote `{RUN_DIR}/work/jobs.iris` for a job shop format with one
line per job. It fails on `{RUN_DIR}/work/good.txt`, which follows the
format, and on `{RUN_DIR}/work/bad.txt`, which does not.

The format:

- comment lines starting with `#` can appear anywhere;
- the first other line holds the number of jobs N and the number of
  machines M;
- then come exactly N lines, one per job. Each holds the job's steps in
  processing order, each step a 0-based machine number and a duration. A job
  has one or more steps, so job lines differ in length.

The reader must make these checks:

- every machine number is in 0 through M - 1; another number fails at that
  number;
- no job uses a machine twice; a repeat fails at its second occurrence;
- the file has exactly N job lines; too few fail at the end of the file, where
  the next job line is missing, and too many fail as trailing input at the
  first extra line.

Part 1, diagnose. Run the given reader on `good.txt` and `bad.txt`, and add a
member `diagnostics` to `result.json` with one entry for each:

```text
"diagnostics": [
  {"input": "good.txt", "code": "E-...", "line": int, "column": int,
   "path": [...], "spec_line": int or null, "verdict": "spec" or "input",
   "cause_spec_line": int or null},
  {"input": "bad.txt", ...}
]
```

`code`, `line`, `column` and `path` are those of the error that `iris read`
reports, with `path` as in `--error-format json`. `spec_line` is the line of
`jobs.iris` that the error reports, or null when it reports none. The
`verdict` is `"spec"` when the reader is wrong for that input and `"input"`
when the input breaks the format. `cause_spec_line` is, for a spec fault, the
line of `jobs.iris` where the reader goes wrong, the line you must change;
for an input fault it is null.

Part 2, fix. Write `{RUN_DIR}/work/reader.iris`, a corrected reader with
exactly the output fields of `jobs.iris`. It must read every input that
follows the format, make the checks above, and still reject `bad.txt` at the
same place. Leave `jobs.iris` unchanged.
