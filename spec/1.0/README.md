# Iris 1.0 · Design draft

**Proposed for review.** This is a working draft of the Iris Language
Specification. It incorporates the [data model](../../docs/adr/0022-readers-and-data.md)
and [reading decisions](../../docs/adr/0023-format-decisions.md). The released
tools read [Iris 0.1](../0.1/README.md). No version line is required
in a reader spec.

A reader consumes text and produces one value. A block yields a record,
brackets build arrays, and `line` sets an input boundary. A check sees
the same names and shapes as the host.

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
checks. `sum(flatten(jobs.steps.duration))` gives 7.
The counts are ordinary fields too. `jobs.m` gives `[2,0]`.

## When the count belongs to the array

Compare `[] int` and `[0..] int` on `2 5 7`. The first gives
`[2,5,7]`. The second reads 2 as the count and gives `[5,7]`.

In `successors: [0..<jobs] 2..jobs` the first range checks the count
and the second checks each successor. The count needs no name.
In the job example, `machine: 0..<m` uses the count too, so we read
it once as `m: 0..` and reuse it in both `[m]` and `0..<m`.

## Four questions to ask of any reader

| Question | Answer |
|---|---|
| Where am I reading? | At the first unread input. Tokens can cross line boundaries between values. `line` confines its reader to one line. |
| What value do I get? | `int` reads an integer. A block yields a record. `[n]` yields an array. A wrapper such as `line` preserves its reader's result. |
| Where does it go? | A `name: reader` statement adds a field here. `_` discards it immediately. |
| When does a check run? | Once when reached, unless an earlier check already rejected this instance. Here it runs once per job. |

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

## Reading a large file

A solver can traverse a job's steps, select a column, or read just
the first matching instance through the [iterator](operations.md#stopping-early).
Only successful exhaustion verifies the entire file. Ordinary selection
always checks the tail. A malformed last row invalidates a read of the
first instance. A false check on the last instance rejects just that one.

Implementations can share the steps' offsets across columns and keep
sparse weights sparse. The host sees the same arrays either way.
[Host limits](../../docs/adr/0021-resource-limits.md) cover expensive
traversals and exports as well as reading.

## Checking the draft

Run `uv run spec/1.0/check.py` from the root to parse the fenced Iris
examples and decode the JSON examples. This checks syntax only. The
versioned runner, error registry and case ledger follow [ADR 0020](../../docs/adr/0020-conformance-cases-and-error-codes-across-versions.md).
The examples do not claim conformance or a working 1.0 implementation.
