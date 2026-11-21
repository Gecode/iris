# Lint candidates

This file collects evidence for lints: mistakes found in valid reader specs
that a tool could have flagged. Milestone M6b reviewed it and decided on no
linter for now, because it held no candidates (`PLAN.md` §8.13 and §12). Keep
adding entries: candidates that meet the rule reopen the decision. A candidate
counts only if the mistake was made in a real spec, such as a format library
spec, one of Gecode's examples, a skill eval attempt, or a user report; if the
Specification cannot make it an error; and if the check gives no false warnings
on the format library.

Each entry names the mistake, the spec where it happened, how a tool would
detect it, and any false warnings it would give. A mistake that comes from
confusing Iris 0.1 behavior may belong in [1.0 ideas](1.0-ideas.md) as
well.

## Candidates

The first candidate, `size` of a list column used as a per-row emptiness
test, was removed when [ADR 0016](adr/0016-size-lifts-like-count.md) made
`size` lift like `count`.

### An aggregate of a scalar field in a check

**Mistake.** The first draft of the
[psplib reader spec](../formats/psplib/psplib.iris) bounded the total
duration with `check sum(duration) <= gecode.int_max`, where `duration` is
a scalar field of a finished repeat. In a check the field lifts to one
record at a time
([§8.12](../spec/0.1/08-expressions-and-checks.md#812-record-names-and-field-access)),
so `sum` adds up one value and the check tests each duration alone. The
spec is valid and passes every case; it accepts a total above the bound. The
fix is `sum(d in duration: d)`, since a direct name after `in` is the whole
column. The mistake was found by reading the Specification, before any input
showed it.

**Detection.** In a check, flag `sum`, `min`, `max` or `distinct` whose
argument is a name that lifts and has depth 0 in each record: the aggregate
then sees one leaf. A name of depth 1 or more in each record, such as a
list column, is a per-record aggregate and is not flagged.

**False warnings.** None on the format library: the jobshop, nonogram,
psplib and sudoku checks aggregate a per-record array (`job.machine`,
`j.duration`, `row`, `col`, `job.successor`), a comprehension, or an array
outside any repeat (`cells`). The dimacs-col reader spec tests
`distinct(node)` in an `if` condition, where the column is whole, to avoid
this mistake, so it gives no warning either.

The same draft also wrote `check n_successors[n_jobs - 1] == 0`. The field
lifts there too, so the index applies to a scalar and the read fails with
`E-INDEX-SCALAR`. That mistake is not a candidate, because it is already an
error, but the error comes only when the check runs, and its message does
not say that the name stands for one record. A parse-time error for a bare
field outside its record, as
[explicit check quantifiers](1.0-ideas.md#make-check-quantifiers-explicit-and-rules-reusable)
proposes, would catch both. The spec now writes
`jobs[n_jobs - 1].n_successors`.

### A check that lifts over a repeat without a record name

**Mistake.** A draft of the
[cvrplib reader spec](../formats/cvrplib/cvrplib.iris) dropped `as nodes`
from the coordinate repeat, because no expression named `nodes`. The
coordinate bound `check x >= -1e9 && x <= 1e9 && ...` still lifts over
those records, and without a record name its failure says "check failed
for record 4 of 'x'", naming a field as if it were the record list. The
spec is valid and passes every case; only the message got worse. The spec
keeps `as nodes`, and the message says "record 4 of 'nodes'".

**Detection.** Flag a check whose fields lift over the records of a
repeat that has no `as` name, and suggest one. A record name that no
expression uses is then not dead code, so a lint for unused names must not
flag it.

**False warnings.** None on the format library: every check that lifts
does so over a named repeat (`jobs`, `rows`, `cols`, `nodes`, `demands`),
and the unnamed repeats, in dimacs-cnf, wcnf and tsplib's display data,
have no check that lifts over them.

### A record name that nothing uses

**Mistake.** A draft of the [wcnf reader spec](../formats/wcnf/wcnf.iris)
named both clause repeats, `repeat until eof as soft_or_hard` and `repeat
clauses as weighted`, copying the advice to name repeats. No expression
indexed either name and no check lifted over their fields, so the names
did nothing; the spec was valid and passed every case. The spec now has
no record names. A draft of the
[binpack reader spec](../formats/binpack/binpack.iris) did the same with
`repeat n_items as items`, whose only check sits inside the body and reads
the record's own `size`; the error of the
[oversized-item](../formats/binpack/cases/oversized-item/) case was the
same with and without the name, which was removed.

**Detection.** Flag an `as` or `each` name that no expression uses when no
check after the repeat names a field of it. The second condition keeps the
names that only improve a failure message, as
[a check over an unnamed repeat](#a-check-that-lifts-over-a-repeat-without-a-record-name)
asks for; a check inside the body sees one record and does not lift, so
the name changes nothing there.

**False warnings.** None on the format library: every record name is
used by an expression (psplib's `jobs` and `requests`, cvrplib's
`demands`, tsptw's and tsplib's `nodes`, nonogram's `rows` and `cols`) or names a
repeat whose fields a check names (cvrplib's `nodes`, and jobshop's
`steps` and `step`, whose `machine` its check `distinct(job.machine)`
reads, as taillard's check reads the `machine` of `jobs`).

### A check after a sections statement over records of one optional arm

**Mistake.** A draft of the
[taillard reader spec](../formats/taillard/taillard.iris) put
`check distinct(job.machine)` after its `sections` statement, beside the
checks that hold for both problems. Only the job shop arm, which is
`optional`, establishes `jobs` and `job`, so every flow shop instance
failed the check with `E-NAME-UNDEFINED` ("'job' is not defined yet").
`iris check` accepted the spec, and the job shop cases passed; the flow
shop cases showed it. The check now sits inside the job shop arm.

**Detection.** Flag a check outside a `sections` statement that names a
record name, or a field read only inside one `optional` arm of it, unless
the check's own condition, the condition of an enclosing `if`, or an
earlier check in the same block tests that name with `defined`. An earlier
check is a weak guard: in a catalog or a skipped instance a false check is
deferred and the next one still runs.

**False warnings.** None on the format library: cvrplib's and tsplib's
checks over the coordinates of an optional `NODE_COORD_SECTION` follow
`check defined(x)` in the same block, jobshop's `distinct(job.machine)`
follows a sections statement whose arm that reads the jobs is required,
and nonogram's arms that read `rows` and `cols` are required.
