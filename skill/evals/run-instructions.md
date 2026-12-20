# Iris skill evaluation: {TASK}

You are testing an agent skill for writing Iris reader specs. Work alone and
do not ask questions: when something is unclear, decide, and record the
assumption in `result.json`.

## Rules

- Your run directory is `{RUN_DIR}`. Read, list and search files only inside
  it. Do not open the Iris repository, other run directories, web pages or any
  other file outside it.
- The skill in `{RUN_DIR}/skill/iris/` is your only documentation. Start with
  `{RUN_DIR}/skill/iris/SKILL.md` and follow its workflow.
- Run the Iris command line tool as `{RUN_DIR}/bin/iris`. It reads Iris 1.0.
- Your inputs are in `{RUN_DIR}/work/`. Put scratch files, such as invalid
  copies of an input, in `{RUN_DIR}/work/scratch/`.
- Write your final reader spec to `{RUN_DIR}/work/reader.iris`. It must pass
  `iris check` and `iris fmt --check`.
- Your reader will be scored on other files of the same format, valid and
  invalid, beyond the samples you have. Read the format as described, not just
  the samples. Each valid file must give exactly the data of the contract
  below, compared as plain JSON from `iris read --json`. Each invalid file
  must fail with the location the task gives.

## Task

{TASK_PROMPT}

## result.json

Finish by writing `{RUN_DIR}/result.json`, one JSON object with these
members:

| Member | Value |
|---|---|
| `task` | `"{TASK}"` |
| `model` | The name of the model you are |
| `reader` | `"work/reader.iris"` |
| `commands` | Every `iris` command you ran, in order, as `{"command": "...", "exit": N}` |
| `check` | `"ok"`, or the last `iris check` error |
| `fmt` | `"ok"`, or the last `iris fmt --check` result |
| `compared` | What you compared by hand, one string per input, for example `"work/a.txt: n, the first and last job"` |
| `references` | The skill files you read, such as `"skill/iris/references/patterns.md"` |
| `assumptions` | The decisions you made where the task was unclear, as strings |
| `uncovered` | Each input feature the skill did not show how to read, or that Iris could not express as the contract asks, as `{"feature": "...", "input": "FILE:LINE", "skill_section": "...", "outcome": "expressed"}`, where `outcome` is `"expressed"`, `"workaround"` or `"not-expressible"`. Use `[]` if there are none |
| `outside_reads` | Every file you read outside `{RUN_DIR}`; this must be `[]` |
| `iterations` | `{"check": N, "read": N}`, how many times you ran `iris check` and `iris read` |

Add any member the task asks for.
