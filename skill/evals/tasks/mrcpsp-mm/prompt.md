A solver for the multi-mode resource-constrained project scheduling problem
(MRCPSP) reads its instances from PSPLIB's multi-mode files (`.mm`, Kolisch
and Sprecher 1996). Write a reader spec for that format. `{RUN_DIR}/work/mm8.mm`
is a sample.

The format:

- Lines of asterisks separate the blocks.
- The first block gives the base data file name and the random generator's
  initial value. The next gives the number of projects (always 1), the number
  of jobs including the dummy source and sink, the horizon, and, under
  `RESOURCES`, the numbers of renewable (`R`), nonrenewable (`N`) and doubly
  constrained (`D`) resources. The padding around each colon varies.
- `PROJECT INFORMATION:` has a line of labels and one line of six numbers,
  which the model does not use.
- `PRECEDENCE RELATIONS:` has a line of labels, then one line per job: the
  job number, the number of modes, the number of successors and the
  successors' job numbers.
- `REQUESTS/DURATIONS:` has a line of labels with one column per resource
  (`R 1`, `R 2`, ..., then `N 1`, ..., then `D 1`, ...), a line of dashes,
  then one line per mode of each job, in job order. A job's first mode line
  starts with the job number; its other mode lines start directly with the mode
  number. After that, each mode line holds the mode number, the duration and
  one demand per resource: renewable, then nonrenewable, then doubly
  constrained.
- `RESOURCEAVAILABILITIES:` has a line of resource labels and a line with the
  capacity of each resource, in the same order.

The numbers of jobs, modes and resources vary between files.

The contract: `iris read --json` must print exactly these fields and no others.

```text
{
  "basedata": string,          the base data file name, such as "mm8hand.bas"
  "seed": int,                 the random generator's initial value
  "jobs": int,                 the number of jobs including source and sink
  "horizon": int,
  "renewable": int,
  "nonrenewable": int,
  "doubly": int,
  "precedence": [              one record per job, in job order
    {"mode_count": int, "successors": [int]}
  ],
  "requests": [                one record per job, in job order
    {"modes": [{"duration": int, "demand": [int]}]}
  ],
  "capacity": [int]            one per resource
}
```

`successors` holds 0-based job indices: the job number minus 1. `modes` has
one record per mode, in mode order, and `demand` one value per resource. Job
numbers, mode numbers, successor counts and the project information line are
read and validated but not exported.

The reader must make these checks:

- each precedence line's job number is its position, 1, 2, ...; a wrong job
  number fails at that number;
- each successor's job number is in 2 through `jobs`; a successor outside
  that range fails at that number;
- each job's mode lines are numbered 1, 2, ... up to its mode count; a wrong
  mode number fails at that number.
