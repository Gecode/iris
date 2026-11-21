# Taillard

[taillard.iris](taillard.iris) reads the flow shop and job shop files of
Taillard's scheduling benchmarks. A file holds several instances, one after
another; the reader spec reads one instance per pass of an `instances`
block, so a caller selects an instance by its ordinal and the catalog lists
them. The label line that starts an instance tells the two problems apart.

Data for a flow shop instance contains `n_jobs`, `n_machines`, `seed`,
`upper_bound`, `lower_bound`, `name` and `duration`, with one row per
machine and one column per job, as the file has it. Data for a job shop
instance contains `n_jobs`, `n_machines`, `time_seed`, `machine_seed`,
`upper_bound`, `lower_bound`, `name`, and `duration` and `machine` with one
row per job and one column per operation. The names follow the
[job shop](../jobshop/) reader spec, and as there machines are numbered
from 0: the file numbers them from 1, and `offset -1` shifts them. `name`
is the instance's seed (the time seed for a job shop instance), so the
catalog lists the seeds.

The benchmarks are described in É. Taillard, "Benchmarks for basic
scheduling problems", *European Journal of Operational Research* 64 (1993)
278–285, [doi:10.1016/0377-2217(93)90182-M](https://doi.org/10.1016/0377-2217(93)90182-M),
and the files were published on Taillard's
[scheduling instances page](http://mistic.heig-vd.ch/taillard/problemes.dir/ordonnancement.dir/ordonnancement.html).
That host refused or timed out every connection while this reader spec was
written, so its text, and any licence or terms it states, could not be
read. The layout below was taken from copies of the files in public
repositories:
[tai20_5.txt](https://github.com/shuhari/500lines-rewrite/blob/master/flow_shop/instances/tai20_5.txt)
and
[tai50_20_8.txt](https://github.com/N-Wouda/ALNS/blob/master/examples/data/tai50_20_8.txt)
for the flow shop,
[tai15_15.txt](https://github.com/Yunhui1998/Gymjsp/blob/main/gymjsp/jobshop/tai15_15.txt)
and
[taillard20_15.txt](https://github.com/dwave-examples/job-shop-scheduling/blob/main/input/taillard20_15.txt)
for the job shop. Those copies agree on this:

- A flow shop instance starts with the line `number of jobs, number of
  machines, initial seed, upper bound and lower bound :`, then a line of
  those five numbers, then `processing times :` and a matrix with one row
  per machine and one column per job.
- A job shop instance starts with `Nb of jobs, Nb of Machines, Time seed,
  Machine seed, Upper bound, Lower bound`, then a line of those six
  numbers, then `Times` and a matrix with one row per job, then `Machines`
  and a matrix of the same shape whose rows hold the machines 1 to the
  machine count in processing order.
- The next instance follows the last matrix row directly, without a blank
  line; tai20_5.txt and tai15_15.txt each hold ten instances.

The copies cannot settle whether the files end with a line feed, since
some lack one; the reader spec accepts either. They do not state a range
for processing times, so the reader spec accepts any non-negative
duration, as the job shop one does, and bounds only the total. Taillard's
open shop files have the layout of the job shop ones with other labels;
they are left out, because the copies seen do not settle how the open shop
machine matrix is meant and two problems are enough to show the
instance-level choice. The copies carry no licence from Taillard, so no
instance was copied: every case is written by hand in the layout above.
The reader spec was written for this repository; it does not come from
Gecode.

The reader spec checks that the lower bound does not exceed the upper
bound, that the total duration fits Gecode's integers, and, for a job shop
instance, that each job uses each machine once. Anything other than an
instance's label line where one is expected fails with
`E-SECTIONS-UNEXPECTED`.

- [flow-shop-second](cases/flow-shop-second/) has two flow shop instances
  with four jobs on two machines. Its `params.json` selects the second.
- [job-shop](cases/job-shop/) has one job shop instance with three jobs
  and machines, read without a selector.
- [job-shop-catalog](cases/job-shop-catalog/) catalogs three job shop
  instances. The second uses machine 2 twice in its first job and the third
  has its bounds reversed, so the catalog lists the seeds and two failure
  summaries.
- [repeated-machine](cases/repeated-machine/) selects that second instance.
  The reference reports `E-CHECK-FAILED` with record path `[0]`.
- [seed-selector](cases/seed-selector/) selects `5678`, the seed and name
  of the second instance of the flow shop file. A selector that is an
  integer is an ordinal, so the reference reports `E-INSTANCE-NOT-FOUND`.

These are hand-made samples under the repository's MIT license. Their
expected results come from the Rust implementation and agree with the pinned
Gecode reference, as the [library README](../README.md) describes.

## What Iris 0.1 makes awkward

The file's own label lines tell the problems apart, so unlike
[WCNF](../wcnf/) no parameter is needed. The rest is recorded in
[Iris 1.0 ideas](../../docs/1.0-ideas.md):

- The choice between the two problems is two `optional last` arms of a
  `sections` statement. Nothing states that exactly one arm is taken, the
  data has other names in each arm, and a check over the job shop records
  must sit inside that arm, since after the `sections` statement `job` is
  undefined in a flow shop instance
  ([sections alternatives](../../docs/1.0-ideas.md#give-sections-arms-multiplicities-defaults-and-alternatives)).
- The flow shop matrix has one row per machine, the job shop matrix one row
  per job. No layout reads a matrix by columns, so `duration` is indexed
  by machine first in one problem and by job first in the other
  ([general layouts](../../docs/1.0-ideas.md#replace-tsplib-layouts-and-byte-alphabets-with-general-constructs)).
- An instance has no name in the file. The seed identifies it, but it is
  an integer, and an integer selector is an ordinal, so the catalog lists
  `5678` and `--param instance=5678` reports that there is no instance
  `5678`. Without string concatenation a reader spec cannot build a name
  such as `seed-5678`, and the usual names, such as ta01, come from the
  instance's position across files
  ([ordinal and name selection](../../docs/1.0-ideas.md#separate-ordinal-and-name-selection)).

With those proposals, the reader spec could read like this sketch, which is
not Iris 0.1:

```text
instances key seed: array until eof of choice {
  flow_shop "number of jobs, number of machines, initial seed, upper bound and lower bound :" {
    line "{n_jobs:1..} {n_machines:1..} {seed:int} {upper_bound:int} {lower_bound:int}"
    line "processing times :"
    duration[n_jobs][n_machines]: 0.. layout by columns
  }
  job_shop "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound" {
    line "{n_jobs:1..} {n_machines:1..} {seed:int} {machine_seed:int} {upper_bound:int} {lower_bound:int}"
    line "Times"
    duration[n_jobs][n_machines]: 0..
    line "Machines"
    machine[n_jobs][n_machines]: 1..n_machines offset -1
    check all j in 0..<n_jobs: distinct(machine[j])
  }
}
check all i in instances: i.lower_bound <= i.upper_bound
```

The choice is then one obligation with a tag in the data, both problems
index `duration` by job, checks name the alternative they apply to, and an
instance is selected by its seed as a key, separately from its position.
