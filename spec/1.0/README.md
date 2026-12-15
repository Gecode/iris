# Iris 1.0 · Design draft

**Proposed for review.** This is a working draft of the Iris Language
Specification. The [decisions](../../docs/adr/0022-readers-and-data.md)
are still open. The released tools read [Iris 0.1](../0.1/README.md).
No version line is required in a reader spec.

A reader consumes text and produces one value. A block yields a record,
brackets build arrays, and `line` sets an input boundary. A check sees
the same names and shapes as the host. This is the model to test.

## A line in the right place

| Reader | Input | Result |
|---|---|---|
| `[3] int` | `4 8\n15` | `[4,8,15]` |
| `[0..] int` | `3 4 8 15` | `[4,8,15]` |
| `line [3] int` | `4 8 15` | `[4,8,15]` |
| `[3] line int` | `4\n8\n15` | `[4,8,15]` |
| `[] line [] int` | `4 8\n\n15` | `[[4,8],[],[15]]` |
| `[3] [until 0] int` | `4 8 0 0 15 0` | `[[4,8],[],[15]]` |

Read from the outside in. Each bracketed repetition contributes one array
level. Move `line` to change the boundary. The data keeps its shape.

## Read the result straight from the reader spec

Each job occupies one line. It starts with the number of machines,
followed by a machine and duration for each step.

```iris
n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
```

For `2\n2 0 4 1 3\n0\n` the result is

```json
{
  "n": 2,
  "jobs": [
    {"m": 2, "steps": [{"machine": 0, "duration": 4}, {"machine": 1, "duration": 3}]},
    {"m": 0, "steps": []}
  ]
}
```

The brackets say how many. The range says which values. In the first
job, two distinct machines in `0..<2` must be 0 and 1 in some order.
In the second, `[0]` reads nothing. The empty range `0..<0` is never
asked to accept a machine.

A host can ask for `jobs[0].steps[1].duration` and get 3, or ask for
`jobs.steps.duration` and get `[[4,3],[]]`. The same paths work in
checks. The counts are ordinary fields too. `jobs.m` gives `[2,0]`.

## When the count belongs to the array

Compare `[] int` and `[0..] int` on `2 5 7`. The first gives
`[2,5,7]`. The second reads 2 as the count and gives `[5,7]`.

In the job example the machine bound uses m. We can name that count
just for the steps, keeping only the steps in each job.

```iris
n: 1..
jobs: [n] line {
  steps: [m: 0..] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
```

The same input now gives `{"steps":[]}` for the second job.
`size(jobs[1].steps)` is zero. When the elements need no reference
to their count, omit the name too, as in `successors: [0..<jobs] 2..jobs`.

## Four questions to ask of any reader

| Question | Answer |
|---|---|
| Where am I reading? | At the first unread input. Tokens can cross line boundaries between values. `line` confines its reader to one line. |
| What value do I get? | `int` reads an integer. A block yields a record. `[n]` yields an array. A wrapper such as `line` preserves its reader's result. |
| Where does it go? | A `name: reader` statement adds a field here. `_` discards it immediately. |
| When does a check run? | Once, when reached. Inside the block above it runs once per job. Outside it runs once for the file. |

A simpler file with one ID per line needs no block around an ID.

```iris
containers: [] line int
check size(containers) >= 3 "need three IDs"
```

For `5\n7\n5\n9\n` the data is `{"containers":[5,7,5,9]}`. A name
has one meaning even in a check. `distinct(containers)` is false.

## Review paths

- **Write a reader spec.** Start with [the thirteen formats](formats.md).
  Compare DIMACS clauses, a job with several steps, and the two dialects
  of WCNF. Try predicting the result before reading the explanations.
- **Implement the language.** Read [values and expressions](values.md),
  [input and control](reading.md), [operations and errors](operations.md)
  and [host access and encodings](data.md). The [grammar](grammar.lark)
  covers the outer syntax. The prose adds static and input rules.
- **Challenge the choices.** See the [readability trials and measurements](evidence.md),
  the [candidate cases](cases.md), the [triage and migration notes](../../docs/1.0-triage.md)
  and [resource limits](../../docs/adr/0021-resource-limits.md).

## Decisions with the largest consequences

1. **Should the record be real in every API?** I recommend that the name
   of a repeat be a field and its elements be the values the author wrote.
   This changes every view generator. Grouping only typed handles leaves
   the dynamic host and JSON with a different vocabulary.
2. **How strict should a line be?** I recommend that a blank physical
   line count. Skipping it silently changes the number of rows. Most
   numeric formats need no line handling at all.
3. **Which costs belong in the core?** I recommend explicit numeric
   readers, tagged alternatives and named blocks. Keep arbitrary search,
   recursion and general-purpose transformation out. Review whether
   keyed rows and packed matrices justify two specialised readers.
4. **Which output is the contract?** I recommend ordinary records for the
   host and JSON data, with a separate schema for conformance. dzn is a
   projection with its own failures. It must never change shape because
   all rows happened to be the same length.

Run `uv run spec/1.0/check.py` from the root to parse the fenced Iris
examples and decode the JSON examples. This checks syntax only. The
draft precedes a maintainer decision, the versioned runner, the error
registry and the case ledger of [ADR 0020](../../docs/adr/0020-conformance-cases-and-error-codes-across-versions.md).
The examples do not claim conformance or a working 1.0 implementation.
