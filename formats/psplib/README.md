# PSPLIB

[psplib.iris](psplib.iris) reads the single-mode instance files (`.sm`) of
the resource-constrained project scheduling problem (RCPSP) in PSPLIB. It
reads the header block, the project information, one precedence row per job
with its successor list, one duration and request row per job, and the
resource availabilities. Data contains the counts and project values, the
ragged `successor` array with `n_successors`, `duration`, the
two-dimensional `request` array and `capacity`, one column per resource.

The format source is the
[PSPLIB library](https://www.om-db.wi.tum.de/psplib/library.php) of
Kolisch and Sprecher, described in their paper in the European Journal of
Operational Research 96 (1996), pp. 205–216. The single-mode sets j30, j60,
j90 and j120 are on the
[single-mode data page](https://www.om-db.wi.tum.de/psplib/getdata.php?mode=sm).
The site describes the solution formats but not the instance file, and
states no licence for the instances, so none was copied; the reader follows
the layout of the distributed `.sm` files. The reader spec was written for
this repository; it does not come from Gecode.

The reader follows the file's fixed order: each part has a title line and
ends with a line of asterisks. Jobs are numbered from 1, with job 1 the
supersource and the last job the supersink, so `n_jobs` counts both and
`#jobs` in the project information counts neither. Each job has one mode.
A job's successors are job numbers from 2 to `n_jobs`, and the supersink has
none. The request and availability tables have one column per resource, in
the order renewable, nonrenewable, doubly constrained, so their width is the
sum of the three counts in the header. The checks reject a `#jobs` that
disagrees with the job count, a successor listed twice, successors of the
supersink, dummy jobs with a duration, and a total duration above
`gecode.int_max`.

- [four-jobs](cases/four-jobs/) has four jobs between the dummy jobs and
  two renewable resources.
- [nonrenewable](cases/nonrenewable/) has three jobs, a release date, and
  a renewable and a nonrenewable resource, so its tables have two columns.
- [unknown-successor](cases/unknown-successor/) lists job 7 as a successor
  in a file of six jobs. The reference reports `E-EXPECTED-VALUE` at the 7.
- [missing-successor](cases/missing-successor/) gives job 3 two successors
  but lists one. The successor array reads the next row's job number, and
  the reference reports `E-INDEX-MISMATCH` one row later, at that row's
  mode.
- [wrong-job-count](cases/wrong-job-count/) states five jobs in the
  project information for a file of six jobs. The reference reports
  `E-CHECK-FAILED` with an empty record path.

These are hand-made samples under the repository's MIT license. Their
expected results come from the Rust implementation and agree with the pinned
Gecode reference, as the [library README](../README.md) describes.

## What Iris 0.1 makes awkward

The keyword lines of the header block read well as `line` patterns: pattern
blanks absorb the padding before each colon, and `jobs (incl.
supersource/sink ):` is literal text. The rest is recorded in
[Iris 1.0 ideas](../../docs/1.0-ideas.md):

- A line of asterisks can only be matched as `"*..."`, any line that starts
  with an asterisk, and the dashed rule as `"-..."`, which would also match
  `- renewable : 2 R`
  ([rule lines](../../docs/1.0-ideas.md#match-rule-lines-made-of-one-repeated-character)).
- The column headers `R 1  R 2` have one pair per resource, so the reader
  spec matches them with `...` or as any line and cannot check them
  ([header rows](../../docs/1.0-ideas.md#check-column-header-rows-whose-width-comes-from-the-data)).
- A successor list is counted by the field before it but is not confined to
  its line, so a wrong count is reported on a later row; `list ... until
  eol` cannot read it, because the supersink's list is empty
  ([counted rows](../../docs/1.0-ideas.md#confine-a-counted-row-to-its-line)).
- The parts come in a fixed order, so they are flat `line` statements, and
  a diagnostic names `repeat [3 of 6]` rather than the part or the record
  list `jobs`
  ([fixed-order parts](../../docs/1.0-ideas.md#name-fixed-order-parts-of-a-file-in-diagnostics)).
- A check that picks one record goes through a record list, as in
  `jobs[n_jobs - 1].n_successors`, and a total goes through a
  comprehension, `sum(d in duration: d)`
  ([explicit quantifiers](../../docs/1.0-ideas.md#make-check-quantifiers-explicit-and-rules-reusable)).

With those proposals, the precedence part could read like this sketch,
which is not Iris 0.1:

```text
rule = line of "*"
part "PRECEDENCE RELATIONS:" until rule {
  line "jobnr. #modes #successors successors"
  jobs: array n_jobs of line {
    index 1
    _: 1..1
    n_successors: 0..n_jobs - 1
    successor: array n_successors of 2..n_jobs
  }
}
check all job in jobs: distinct(job.successor) "a job lists a successor twice"
check jobs[n_jobs - 1].n_successors == 0 "the supersink must have no successors"
part "REQUESTS/DURATIONS:" until rule {
  line "jobnr. mode duration" (" R {$r}" for r in 1..n_resources)
  line of "-"
  ...
}
```

Each row is one line, so a wrong successor count fails on its own row, and
the header row is checked against the resource count.
