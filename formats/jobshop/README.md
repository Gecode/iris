# Job shop

[jobshop.iris](jobshop.iris) is the reader of the
[job shop](../../spec/1.0/formats.md#job-shop) section of the
Specification. Each instance is a counts line, then one line per job with a
`(machine, duration)` pair per step. Machine numbers start at 0. Free text,
`#` comments, `+++` separators and blank lines are skipped, and an optional
`instance NAME` line before the counts names the instance. Each job must
use every machine once. Data for an instance contains `name` when present,
`n_jobs`, `n_machines` and the `jobs` records, each with its `steps`
records of `machine` and `duration`. Instances are keyed by name, and an
instance without one is still selectable by its zero-based index.

The format sources are the
[OR-Library job shop documentation](https://people.brunel.ac.uk/~mastjjb/jeb/orlib/jobshopinfo.html)
and the format description at the start of
[jobshop1.txt](https://people.brunel.ac.uk/~mastjjb/jeb/orlib/files/jobshop1.txt),
also used by [JSPLIB](https://github.com/tamy0612/JSPLIB). The reader
started as the reader spec of
[Gecode's job-shop.cpp](https://github.com/Gecode/gecode/blob/599f977b7855dba2a1a5f67db1892722372067d3/examples/job-shop.cpp#L94).

- [or-library](cases/or-library/) has three jobs and three machines,
  a description, separators, and `instance handmade-or`. Its selector
  picks that instance by its key.
- [jsplib](cases/jsplib/) has a different 3×3 instance with comment
  headers and no instance name.
- [duplicate-machine](cases/duplicate-machine/) uses machine 0 twice
  in the first job of the instance `handmade-invalid`. It fails with
  `E-CHECK-FAILED` at `jobs[0].steps[1].machine`, the second 0.

A file may hold several instances; these samples each contain one. These
are hand-made samples under the repository's MIT license, and their
expectations follow from the Specification. See the
[library README](../README.md) for case layout and Gecode notices.

## From Iris 0.1

The Iris 0.1 reader bounded the totals by Gecode's `int_max`, selected an
instance through a string parameter and reported a repeated machine for the
whole job. In Iris 1.0 the reader states only the format's bounds, the name is
the instance key, and the check blames the repeated machine
([parameters, libraries and complete files](../../spec/1.0/appendix-a-from-0.1.md#parameters-libraries-and-complete-files),
[checks](../../spec/1.0/appendix-a-from-0.1.md#checks-use-ordinary-values-and-explicit-quantifiers)).
The 0.1 reader and its cases are at the saved revision, as the
[library README](../README.md#the-iris-01-library) describes.
