# Taillard

[taillard.iris](taillard.iris) is the reader of the
[Taillard](../../spec/1.0/formats.md#taillard) section of the
Specification. It reads the flow shop and job shop files of Taillard's
scheduling benchmarks. A file holds several instances, one after another,
each keyed by its seed, so a caller selects an instance by its index or by
its seed, and the catalog lists the seeds. The label line that starts an
instance chooses between the two problems.

Data for an instance is `shop`, a variant with the tag `flow` or `job`.
A flow shop instance has `jobs`, `machines`, `seed`, `upper`, `lower` and
`duration_by_machine`, with one row per machine and one column per job, as
the file has it. A job shop instance has `jobs`, `machines`, `seed` (the
time seed), `machine_seed`, `upper`, `lower`, and `duration_by_job` and
`order` with one row per job and one column per operation. The two matrix
names differ, so a host inspects the tag to get durations. As in the
[job shop](../jobshop/) reader, machines are numbered from 0: the file
numbers them from 1, and `subtract 1` shifts them.

The benchmarks are described in É. Taillard, "Benchmarks for basic
scheduling problems", *European Journal of Operational Research* 64 (1993)
278–285, [doi:10.1016/0377-2217(93)90182-M](https://doi.org/10.1016/0377-2217(93)90182-M),
and the files were published on Taillard's
[scheduling instances page](http://mistic.heig-vd.ch/taillard/problemes.dir/ordonnancement.dir/ordonnancement.html).
That host refused or timed out every connection while the first reader was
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
some lack one; the reader accepts either. They do not state a range
for processing times, so the reader accepts any non-negative duration, as
the job shop one does. Taillard's
open shop files have the layout of the job shop ones with other labels;
they are left out, because the copies seen do not settle how the open shop
machine matrix is meant and two problems are enough to show the
instance-level choice. The copies carry no licence from Taillard, so no
instance was copied: every case is written by hand in the layout above.
The reader was written for this repository; it does not come from
Gecode.

The reader checks that the lower bound does not exceed the upper bound and,
for a job shop instance, that each job uses each machine once. Every
matrix is `strict`, one row per line.

- [flow-shop-second](cases/flow-shop-second/) has two flow shop instances
  with four jobs on two machines. Its selector picks the second by index.
- [seed-selector](cases/seed-selector/) selects the same instance by its
  seed, the integer key `5678`.
- [job-shop](cases/job-shop/) has one job shop instance with three jobs
  and machines, read without a selector.
- [job-shop-catalog](cases/job-shop-catalog/) catalogs three job shop
  instances. The second uses machine 2 twice in its first job and the third
  has its bounds reversed, so the catalog lists the seeds and rejects the
  last two after a success.
- [repeated-machine](cases/repeated-machine/) selects that second instance.
  It fails with `E-CHECK-FAILED` at `shop.order[0][1]`, the repeated
  machine.

These are hand-made samples under the repository's MIT license, and their
expectations follow from the Specification, as the
[library README](../README.md) describes.

## From Iris 0.1

The Iris 0.1 reader named an instance by its seed but selected only by
ordinal, so a seed used as a selector was not found; it gave both problems
one set of field names and bounded the total duration by Gecode's
`int_max`. In Iris 1.0 the seed is an integer key, the problems are arms of
a choice with their own fields, and the reader states only the format's
bounds
([settings, patterns and choices](../../spec/1.0/appendix-a-from-0.1.md#settings-patterns-and-choices),
[parameters, libraries and complete files](../../spec/1.0/appendix-a-from-0.1.md#parameters-libraries-and-complete-files)).
The 0.1 reader and its cases are at the saved revision, as the
[library README](../README.md#the-iris-01-library) describes.
