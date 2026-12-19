# PSPLIB

[psplib.iris](psplib.iris) is the reader of the
[PSPLIB](../../spec/1.0/formats.md#psplib) section of the Specification.
It reads the single-mode instance files (`.sm`) of the
resource-constrained project scheduling problem (RCPSP) in PSPLIB: the
header block, the project information, one precedence row per job with its
successor list, one duration and request row per job, and the resource
availabilities. Data contains `basedata`, `seed`, `jobs`, `horizon`, the
resource counts `renewable`, `nonrenewable` and `doubly`, the project
values `actual`, `release`, `due`, `cost` and `mpm`, the `precedence`
records with `id` and `successors`, the `requests` records with `id`,
`duration` and `demand`, and `capacity`, one entry per resource.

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
supersource and the last job the supersink, so `jobs` counts both and
`#jobs` in the project information, `actual`, counts neither. Each job has
one mode. A job's successors are job numbers from 2 to `jobs`, on the job's
line, and the supersink has none. The request and availability tables have
one column per resource, in the order renewable, nonrenewable, doubly
constrained, and their headings must name the resources `R 1`, `R 2`, and
so on in that order. The checks reject a project of fewer than three jobs,
an `actual` that disagrees with the job count, rows out of order, a
successor listed twice, successors of the supersink and dummy jobs with a
duration.

- [four-jobs](cases/four-jobs/) has four jobs between the dummy jobs and
  two renewable resources, so six records in each table.
- [nonrenewable](cases/nonrenewable/) has three jobs, a release date, and
  a renewable and a nonrenewable resource, so its tables have two columns.
- [unknown-successor](cases/unknown-successor/) lists job 7 as a successor
  in a file of six jobs. It fails with `E-INPUT-BOUNDS` at the 7.
- [missing-successor](cases/missing-successor/) gives job 3 two successors
  but lists one. It fails with `E-INPUT-MISSING` at the end of line 21, as
  `precedence[2].successors[1]`, and leaves the next job's number
  untouched.
- [wrong-job-count](cases/wrong-job-count/) states five jobs in the
  project information for a file of six jobs. It fails with
  `E-CHECK-FAILED` at the `5`, before the precedence table.

These are hand-made samples under the repository's MIT license, and their
expectations follow from the Specification, as the
[library README](../README.md) describes.

## From Iris 0.1

The Iris 0.1 reader read a successor list past the end of its line, so a
missing successor took the next job's number and failed a row later,
stored the tables as columns, and bounded the total duration by Gecode's
`int_max`. In Iris 1.0 each row is confined to its line, rows are records,
and the reader states only the format's bounds
([physical lines](../../spec/1.0/appendix-a-from-0.1.md#physical-lines-are-explicit-boundaries),
[records](../../spec/1.0/appendix-a-from-0.1.md#records-replace-implicit-columns)).
The 0.1 reader and its cases are at the saved revision, as the
[library README](../README.md#the-iris-01-library) describes.
