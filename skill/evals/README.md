# Skill evaluations

These evaluations test whether the agent skill in [`../iris`](../iris/SKILL.md)
lets a coding agent write, change and debug Iris 1.0 reader specs for formats
it has not seen, on the first attempt. They follow the style of Anthropic's
skill-creator evals: [`evals.json`](evals.json) lists each task with its
prompt, its files and the expectations a grader checks, and every expectation
is checked by [`score.py`](score.py) rather than by judgement.

## Tasks

Every input is hand-made in the layout its format publishes; no benchmark
instance is copied. Each task directory under `tasks/` holds:

| Path | Purpose |
|---|---|
| `prompt.md` | The task as the agent sees it, with the exact field contract |
| `inputs/` | Sample inputs the agent gets |
| `given/` | Reader specs the agent starts from (debugging and export tasks) |
| `hidden/` | Valid and invalid inputs used only for scoring |
| `expected/` | The data of each valid input and the error position of each invalid one |
| `derive.py` | Derives `expected/` from the format's published description, without Iris |
| `reference.iris` | A reader that meets the contract; only the self-test uses it |

| # | Task | Kind | What it tests |
|---|---|---|---|
| 1 | `mrcpsp-mm` | author | Multi-mode PSPLIB: fixed header lines, a mode count that sizes another table, 0-based successors, numbered modes |
| 2 | `patterson-rcp` | author | Patterson: counts in front of arrays that wrap lines, kept out of the result |
| 3 | `solomon-vrptw` | author | Solomon VRPTW: header blocks, blank lines, records to the end of the file, a check at a chosen value |
| 4 | `orlib-scp` | author | OR-Library set covering: ragged 0-based lists across lines, repeated columns, a computed total |
| 5 | `qaplib-sln` | author | QAPLIB solutions: a 0-based permutation, with commas in some files |
| 6 | `orlib-mknap` | author | OR-Library multidimensional knapsack: one problem per instance, `--index` and `--all` |
| 7 | `wcnf-maxsat` | author | WCNF in both MaxSAT Evaluation layouts, with weights beyond 64 bits |
| 8 | `dimacs-col-zero-based` | author | DIMACS graphs with 0-based edges, unlike the format library's reader |
| 9 | `debug-failed-input` | debug | Diagnose a reader's two failures: on a valid file, whose job lines of varying length it reads as one token stream, so the error appears a line late, and on an invalid file; then fix the reader |
| 10 | `local-export` | export | Change what a working reader exports, keeping the checks |

## Running the evaluations

From the repository root, build the CLI (`cargo build --locked -p
gecode-iris-cli --bin iris` in `rust/`), then:

```sh
python3 -I skill/evals/score.py prepare --iris "$PWD/rust/target/debug/iris" --out "$RUNS"
```

`RUNS` must be outside the repository. Each task gets `RUNS/TASK/` with a
copy of the skill in `skill/iris/`, the sample inputs and given specs in
`work/`, `bin/iris` linked to the CLI, and `PROMPT.md`. Nothing hidden is
copied. Start one fresh agent per task, in its run directory, with
`PROMPT.md` as its only instruction. When every run has finished:

```sh
python3 -I skill/evals/score.py score --iris "$PWD/rust/target/debug/iris" --report report.json "$RUNS"/*
```

The report records the date, the repository revision, the CLI's version,
a digest of the skill, every criterion of every task, the uncovered cases
the agents reported and, when each task was scored once, whether the pass
bar is met. Put it in `results/` with the table below.

## Scoring

A task passes when every criterion holds:

- `reader`, `check`, `fmt`: `work/reader.iris` exists and passes `iris check`
  and `iris fmt --check`.
- `read:FILE`: `iris read --json` on each valid file, sample and hidden, prints
  exactly the expected JSON: no missing or extra field at any level, and
  integers, floats, strings and booleans kept apart.
- `negative:FILE`: each invalid file fails with exit status 1, a code from
  the accepted set and the expected line and column. The accepted set lists
  both codes when the contract allows a range or a check (`E-INPUT-BOUNDS`
  or `E-CHECK-FAILED`) at the same token. Every check that a prompt requires
  has an invalid file, and the prompt states where it fails.
- `result`: `result.json` has every member the run instructions ask for.
- `independence`: `outside_reads` is empty.
- `diagnostics` (task 9): each diagnosis gives the code, position, path and
  spec line that `iris read` reports with the given reader, the right
  verdict, and for a spec fault a cause line from `expected/diagnosis.json`.

The pass bar is at least 8 of the 10 tasks on their first run, with tasks 9
and 10 both passing. Runs are not repeated to improve a score.

Independence rules: an agent sees only its run directory, the skill copy is
its only documentation, and it works without asking questions. The prompts
say so, and `result.json` records what the agent read.

## Checking the harness

```sh
python3 -I skill/evals/score.py derive --check
python3 -I skill/evals/score.py self-test --iris rust/target/debug/iris
python3 -I skill/evals/score.py check-examples --iris rust/target/debug/iris
```

`derive --check` compares `expected/` with what each `derive.py` derives
(`--write` rewrites it). `self-test` scores each `reference.iris`, which must
pass, and mutants of it, which must fail on the intended criterion: an extra
exported field fails a read, an unformatted copy fails only `fmt`, and for
task 9 a wrong diagnosis fails `diagnostics`. Each entry of a task's
`self_test.checks` in `evals.json` removes one required check from the
reference, and the mutant must fail that check's invalid files. Every
`check` statement of the reference must be removed by an entry, and every
invalid file must belong to one, unless `self_test.inherent` says why no
reader of the format accepts it (a file that ends inside a problem).
`check-examples` runs every example of the skill. The
[skill workflow](../../.github/workflows/skill.yml) runs `derive --check`,
`check-examples` and the Ruff and ty checks of the scripts when the skill,
`formats/`, the error registry or the CLI changes.

## Results

| Date | Revision | Model | Passed | Failed tasks | Report |
|---|---|---|---|---|---|
| 2026-12-20 | 66c7a19 with this skill uncommitted | claude-sonnet-5-5 | 10 of 10, first run | none | [2026-12-20-66c7a19.json](results/2026-12-20-66c7a19.json) |
| 2026-12-20 | c6152f5 | claude-sonnet-5-5 | 10 of 10: tasks 1, 2, 3, 4, 7 and 9 rerun in fresh contexts, the other four first-run readers scored again | none | [2026-12-20-c6152f5.json](results/2026-12-20-c6152f5.json) |

The table is filled in from the report of each evaluation run. In the
first run each agent was told only to read its `PROMPT.md` and follow it,
working alone without questions, web access or subagents. After the first
run, task 9 was replaced, because the skill's pattern for blank-line blocks
spelled out the fix of its planted bug, and the prompts of tasks 1, 2, 3, 4
and 7 gained the failure positions of checks that had no invalid file.
The second row scores fresh runs of those six tasks with the new prompts,
together with the first run's readers for tasks 5, 6, 8 and 10, whose
prompts did not change, against the stricter invalid files. Scored that
way, the first run's reader for task 2 fails the new last-activity file.

## Limits of the task set

The tasks are near the ceiling of what they can measure: most reference
readers are 5 to 12 lines, and several formats (tasks 2, 4, 5 and 6) are a
single stream of integers. Harder kinds of task are left for future work:
sections that may come in any order, keyed rows, and layouts that are
ambiguous until a later token decides them.

## Uncovered cases

Input features that Iris 1.0 cannot express as a contract asks, found while
building the tasks and reported by the runs:

| Feature | Task | Outcome |
|---|---|---|
| A count that a later reader names must be a field (`nodes` and `edge_count`, `n`) | 8, 10 | Workaround: the contract exports it |
| An open repetition has no index, so consecutive customer numbers cannot be checked | 3 | Workaround: the contract exports `id` |
| Plain JSON writes a big integer like a string and a matrix like an array of arrays | 7 | Expressed: the contract states the JSON spelling |
| A job number written only on a job's first mode line | 1 | Workaround, reported by the run |
| An open repetition `[]` has no index, so the depot's position cannot be named | 3 | Workaround, reported by the run |

The format library's WCNF reader, `formats/wcnf/wcnf.iris`, is not laid out
as `iris fmt` lays it out, so an agent that copies it for task 7 must format
the copy. This is a repository issue for the owner of `formats/`, not an
input feature; `check-examples` skips `iris fmt --check` for the thirteen
format readers that `references/formats.md` quotes byte for byte.
