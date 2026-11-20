% Job shop scheduling: the data comes from the jobshop reader spec,
% through `iris read jobshop.iris INPUT --dzn`.
include "globals.mzn";

% Data

int: n_jobs;
int: n_machines;
set of int: Job = 1..n_jobs;
set of int: Step = 1..n_machines;
set of int: Machine = 0..n_machines - 1;
% Step s of job j runs on machine[j, s] for duration[j, s] time units.
array[Job, Step] of int: machine;
array[Job, Step] of int: duration;

% Validation

constraint assert(
  forall(j in Job, s in Step)(machine[j, s] in Machine),
  "every machine must be in 0..n_machines - 1"
);
constraint assert(
  forall(j in Job, s in Step)(duration[j, s] >= 0),
  "every duration must be nonnegative"
);

% Decision variables

% No schedule needs longer than running every step one after another.
int: horizon = sum(duration);
array[Job, Step] of var 0..horizon: start;
var 0..horizon: makespan;

% Constraints

% A job runs its steps in order, and ends before the makespan.
constraint :: "Steps run in order"
  forall(j in Job, s in Step where s < n_machines)(
    start[j, s] + duration[j, s] <= start[j, s + 1]
  );
constraint :: "Jobs end by the makespan"
  forall(j in Job)(
    start[j, n_machines] + duration[j, n_machines] <= makespan
  );

% A machine runs one step at a time.
constraint :: "Machines run one step at a time"
  forall(m in Machine)(
    disjunctive(
      [start[j, s] | j in Job, s in Step where machine[j, s] = m],
      [duration[j, s] | j in Job, s in Step where machine[j, s] = m]
    )
  );

% Objective

solve minimize makespan;

% Output

output ["makespan = \(makespan)\n"];
