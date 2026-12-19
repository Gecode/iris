# DIMACS CNF

[dimacs-cnf.iris](dimacs-cnf.iris) is the reader of the
[DIMACS CNF](../../spec/1.0/formats.md#dimacs-cnf) section of the
Specification. It reads a `p cnf` header and the declared number of
zero-terminated clauses. It skips `c` comments and stops at `%` for
SATLIB-style tails. Data contains `vars`, `n` and the ragged `clauses`
array; terminating zeros are consumed without being stored. A clause may
cross lines and may be empty, and every literal is bounded by `vars`.

The format source is DIMACS, [Satisfiability: Suggested Format, §2.1](https://www.cs.ubc.ca/~babic/doc/dimacs_cnf.pdf).
The reader started as the reader spec of
[Gecode's sat.cpp](https://github.com/Gecode/gecode/blob/599f977b7855dba2a1a5f67db1892722372067d3/examples/sat.cpp#L56).

- [three-variables](cases/three-variables/) has three variables and three
  clauses of different lengths.
- [clause-across-lines](cases/clause-across-lines/) reads
  `p cnf 3 3\n1 -3\n2 0 0 3 0` as `[[1,-3,2],[],[3]]`: the first clause
  crosses a line and the second ends immediately.
- [literal-out-of-range](cases/literal-out-of-range/) declares three
  variables but uses literal `4`. It fails with `E-INPUT-BOUNDS` at input
  line 2, column 3, as `clauses[0][1]`.

These are hand-made samples under the repository's MIT license, and their
expectations follow from the Specification. See the
[library README](../README.md) for case layout and Gecode notices.

## From Iris 0.1

The Iris 0.1 reader bounded `vars` by Gecode's `int_max`, named the clause
count `clauses` and the clause array `clause`. The 1.0 reader states only
the format's bounds, as every reader of the library does; a solver with
smaller limits adds them from its own library
([parameters, libraries and complete files](../../spec/1.0/appendix-a-from-0.1.md#parameters-libraries-and-complete-files)).
The 0.1 reader and its cases are at the saved revision, as the
[library README](../README.md#the-iris-01-library) describes.
