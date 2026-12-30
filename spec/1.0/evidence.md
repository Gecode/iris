# What changed after trying the design

The first trials used earlier spellings. They tested whether readers
could infer that a marked count was hidden. They did not establish
a need to hide it. The current draft keeps named counts in the data
and infers the numeric reader from the range bounds. The trials below
record the spellings actually shown.

## Reading without a manual

On 2026-12-15 I gave each set of examples to one fresh session each of
GPT-5.6 Luna and GPT-6 Luna. Each saw only the short exercise, reader
specs and inputs. No files, tools, language guide, prior answer or
conversation history. I asked for the caller's data in plain JSON, the
failure on a changed input and any guesses. These were ten separate
sessions, two models per round, with no human participants.
They are probes for misleading notation, not a usability score. The
prompts changed between rounds, including a final cue about an object.

### What survived the first reading

```text
local count: int >= 1
jobs: repeat count line {
  steps: repeat 2 {
    machine: int in 0..<2
    duration: int >= 0
  }
  check distinct(steps.machine) "machine used twice"
}
```

With `2\n0 4 1 3\n1 7 0 2\n`, both reconstructed two jobs with
two nested steps each. Both rejected a break after `0 4`. Both
**included count**. On the DIMACS example with the header
`p cnf 3 3` and body `1 -3\n2 0 0 3 0`, both predicted
`[[1,-3,2],[],[3]]`. One flagged uncertainty about line wrapping.
Both omitted the sentinels. The order of repetition and `line` was useful.
The later exercise tested a more compact spelling.

### What failed, and the next attempt

| Round | Change or question | Observed interpretations |
|---|---|---|
| 1 | `colors: line (symbols "roygbv")` on `obbvb` | One array of letters, one string with an array as an alternative. Neither predicted integers. |
| 2 | Change only `local` to `private` in the job example. Spell out `chars "roygbv" as indices from 0`. | Both omitted the helper and returned `[1,4,4,5,4]`. |
| 2 | Anonymous arms such as `"Count: {n:int}"` and `"Points" { points: ... }` | Both invented a `sections` array around the fields. Both misread the reordered input question. |
| 3 | Put `map:` before sections, add `requires n` and supply the actual reordered text | One used `Count` and `Points` as keys. The other doubted whether forward dependencies were allowed. Neither gave the proposed wrapper reliably. |
| 3 | Read `1 2\n\n3\n` with three line lists | One returned an empty middle row. One was unsure whether blanks count. Teach this boundary explicitly. |
| 4 | Give each arm a field, keep `map: sections` | Both got the inner names and dependency right. Both dropped `map`. On a single field of IDs one returned the bare array. |
| 5 | Remove the wrapper, request a plain JSON object, give both good and bad inputs | Both got the sections and counted rows exactly right and located the short row. One chose a nested variant object and one a flat tag named `type`. Neither guessed the wire convention. |

The choice of `"$tag"` is intentional. It preserves direct field access
and leaves `kind` available for input metadata. Show an example at the
point where a reader meets a choice. Do not rely on the tag spelling
being discoverable.

## Editing with the model in mind

For the second exercise, fresh readers got this introduction.

> Iris describes how to read text instances for a solver. A reader consumes
> input once and returns a value. Tokens flow across lines unless a line
> boundary is explicit. Braces give a record with local fields. Repetition
> gives an array of whatever the inner reader produces. A private binding
> is available locally but absent from the returned record.
>
> Checks run once where written. Expressions only inspect values. x[i] is
> zero-based, and projecting a field through arrays preserves their nesting.
> The caller sees those same names and shapes. Labelled sections are
> processed as encountered, in one pass. No general backtracking.

GPT-5.6 Luna, GPT-6 Luna and GPT-6.3 Astra saw the job example with
`repeat n line` and `[n] line`. The two smaller models saw the forms
in opposite order. The task was to **change** two steps per job to
a private count on each job line. All three chose brackets, made the
change, predicted `[[4,3],[]]` for the duration projection and told
`line [n] int` from `[n] line int`. The bracket is useful because
each pair corresponds to one level in the result. Keep one spelling.

All three found the dependency in `keyed n` visible. One thought an
additional `requires n` could mean waiting for a later header. Remove
that repeated information. Infer the dependency and name both headers
on failure.

Two further Luna sessions got no worked edits. Both read `[] line [] int`
with an empty middle row and understood the blank-delimited picture.
One incorrectly split a zero-terminated clause at a newline. Neither
could reproduce the complete binding syntax from the introduction.
They differed on whether `[2,3]` implied a flat buffer. Keep the
word `matrix` for the distinct rectangular contract. Show a wrapped
clause and one worked example before asking someone to author a reader.

### Reading the count inside brackets

Two fresh Luna sessions got the model above with examples of `0..`,
`[n]` and `[]` in place of the earlier visibility rule. Both understood
a trial syntax that named the count inside the brackets and saw that
omitting the name left `0..<m` without a bound. We dropped that syntax
to keep one way to name a count, an ordinary field.
On `xs: [0..] int` with `2 5 7`, one predicted `[5,7]` and the other
`[2,5,7]`. Teach `[0..]` alongside `[]` on the same input so the
extra count token is visible.

### A repeatable exercise

In a fresh context ask “What data would a caller get as plain JSON?
Which input fails first, and where? State any guesses.” Give only the
[sections example](reading.md#sections) with these two inputs, then the
counted rows and [moves](reading.md#alternatives). Retain line breaks.

```text
Count: 2          Points
Points            3 4
3 4               5 6
5 6               Count: 2
END               END
```

```iris example
id: exercise-rows
operation: read
--- spec
n: 1..
rows: [n] line {
  count: 0..
  ids: [count] 1..n
}
--- input
2
2 1 2
0
--- expected data
{"iris":"1.0","schema":{"record":[["n","int"],["rows",{"array":{"record":[["count","int"],["ids",{"array":"int"}]]}}]]},"data":{"n":2,"rows":[{"count":2,"ids":[1,2]},{"count":0,"ids":[]}]}}
```

Give `3\n2 1 3\n0\n1 2\n` and `3\n2 1\n0\n1 2\n`.
Look separately at the root object, names, cardinality, returned counts,
first bad location and uncertainty. For a human trial, also ask the
reader to change the format to allow wrapped rows and then to change
the IDs to zero-based indices. Predicting an example tests only half
the task.

## What other designs contributed

- [Fisher, Mandelbaum and Walker on data description languages](https://www.cs.princeton.edu/~dpw/papers/700popl06.pdf)
  give a useful test of composition. Can the meaning of a record be
  explained by what each part consumes and returns? Here `[n]`
  accepts a reader of any value type and only adds an array level.
- [Kaitai Struct, repetitions and switching](https://doc.kaitai.io/user_guide.html)
  shows the importance of when the stop condition runs. Its condition
  can inspect the element just parsed. Iris checks the delimiter before
  storing an element, which makes the empty clause unexceptional.
- [Winnow's cut](https://docs.rs/winnow/latest/winnow/combinator/fn.cut_err.html)
  separates failure to select an alternative from failure inside it.
  The Iris author gets this distinction automatically at a label.
- [Apache Arrow's physical layouts](https://arrow.apache.org/docs/format/Columnar.html)
  show how list offsets and child arrays represent nested values. That
  is a useful implementation option without requiring Arrow or its
  interchange format. [MiniZinc](data.md#dzn) is a separate export test.

## Storage experiment

[Source](experiments/layout.rs), run locally with rustc 1.99.1 on aarch64-apple-darwin.
From the root run

```sh
mkdir -p target
rustc -O -C target-cpu=native spec/1.0/experiments/layout.rs -o target/layout
target/layout
```

The two representations store identical signed
64-bit machine and duration pairs. A warm-up checks every pair. Each
of 16 samples visits 4,194,304 steps, alternating layout order. Medians
below are nanoseconds per step. The larger data set uses 64 MiB per
layout before allocator overhead.

| Steps | Operation | Compact rows | Two columns |
|---:|---|---:|---:|
| 131,072 | Generate and fill preallocated storage | 2.441 | 2.809 |
| 131,072 | Sum machine × duration | 0.410 | 0.410 |
| 131,072 | Sum duration | 0.244 | 0.121 |
| 4,194,304 | Generate and fill preallocated storage | 2.459 | 2.829 |
| 4,194,304 | Sum machine × duration | 0.426 | 0.424 |
| 4,194,304 | Sum duration | 0.319 | 0.159 |

Filling favoured rows. Reading both fields was close. Reading only
durations favoured columns. A second run showed the same directions.
This measures generated data and optimized loops on one machine.
It excludes allocation, text parsing, interpreter dispatch, source
locations, ragged offsets and binding costs. It cannot establish the
speed of a future Iris reader.

## Dispatch on a real input

Is one indirect call per token expensive enough to justify specialised
list instructions? The [second experiment](experiments/dispatch.rs)
uses the same 100,000,054-byte DIMACS input as the
[Rust benchmark](../../rust/README.md#performance). It reads the body
into values and offsets and compares every element and offset before
timing. The input has 4,724,402 clauses and 14,173,206 literals.

```sh
mkdir -p target
python3 -I rust/benches/generate-dimacs.py target/design.cnf
rustc -O -C target-cpu=native spec/1.0/experiments/dispatch.rs -o target/dispatch
target/dispatch target/design.cnf
```

All modes split the same ASCII tokens, parse signed 64-bit integers,
consume zeros and check literal bounds. One calls the conversion
directly. The others use a function pointer for the whole clause or
for each integer. All reuse allocated buffers. Rotate the first mode
each round. Median of 12 rounds, same toolchain as above.

| Call site | First run | Repeat run |
|---|---:|---:|
| Direct | 247.6 ms | 248.1 ms |
| Indirect per clause | 261.9 ms | 261.6 ms |
| Indirect per token | 253.2 ms | 253.4 ms |

The per-token call cost about 2% here. Moving the call out to the
clause made this loop slower. Function boundaries also change what
the compiler can inline, so the timings do not isolate instruction
latency. Start with a simple interpreter and a shared integer scanner.
A new list instruction needs evidence from the whole reader.

This is a best-case dispatch experiment with a predictable target and
valid input. It excludes file I/O, UTF-8 validation, the header, general
comment handling, parsing the reader spec, source tracking, error
reporting and rendering. Its time cannot be compared directly with
the end-to-end CLI benchmark.

## What an interpreter needs

The [0.1 reader baseline](../../docs/0.1-reader-baseline.md) records actual
reader measurements at doubling sizes, separately from the storage and
dispatch experiments above. It includes reproducible inputs, phase boundaries,
failure locations, measurement limits and the old reader's source revision.
[The measurements of the 1.0 readers](../../docs/1.0-reader-performance.md)
compare the finished readers with Iris 0.1.

Prepare an immutable plan once. Resolve paths to field slots, attach
scalar conversions and bounds, compile patterns into literal and capture
runs and group labels by their first word. A block needs slots for the
live bindings and an output destination. Use a stack of cursors with
an end offset for `line`. No substring copy is required. A matrix
reader can fill its destination directly. For a counted run of scalars
the conversion loop can live inside one instruction.

For `clauses: [n] [until 0] -vars..vars`, cache the
invariant bounds when the first token needs them, append accepted
integers to one buffer, start offsets at zero and append the current
length for each sentinel. On `1 -3 2 0 0 3 0`, values are
`[1,-3,2,3]` and offsets `[0,3,3,4]`. Four int64 values and four
64-bit offsets occupy 64 bytes of payload. No row objects, sentinel
storage or second pass. Do not hoist a failing bound out of an empty
repeat.

For jobs, use one contiguous region of steps plus dimensions when every
job has the same number of steps. For ragged jobs share one offsets
vector across the step fields. A step view needs only the backing store
and position. A count equal to a row length can share its representation
with that length. Keep token offsets for a later indexed demand
check, but discard each job's
distinctness table as soon as the job is finished. A single request for
a column should never cause the entire input to be transposed.

A first keyed row with ID one billion must not allocate one billion
slots. Append rows in wire order and keep a sparse key index until
enough rows arrive to justify dense storage. Check a duplicate before
converting its payload. Access by key can use a permutation without
copying every row. Sparse weights with a default need only the logical
length, the default and the supplied entries. `size(weights)` needs no
scan. Traversing the logical array or printing it can still visit a
billion positions.

Compute check facts once while preparing the reader spec. A rejected
instance needs only a flag and the first diagnostic to skip subsequent
checks. For `sum(flatten(stations.elevation))` walk the presence bits
and add in order. A check on that traversal can keep the current station
index without allocating a second array of source positions. An arbitrary
later subscript into the same result may need an index or a second walk.
Keep token locations reachable for as long as a check can select them.

For a fixed reader spec, scanner work should grow with bytes visited
plus reader invocations and produced cells. Count empty rows, mirrored
cells and discarded iterations. Expression costs are additional.
`size` on an array and a single indexed step should take constant time.
A distinctness check needs a set or a bounded bitmap and should visit
each machine once. A nested check comparing each node with every other
one is quadratic. Hash collisions, string lengths, decimal conversion,
bigint addition, formatting and retained witnesses all cost real work.
[Host limits](../../docs/adr/0021-resource-limits.md) cover them.

Before choosing a storage default, time **parse once, read many** and
**one cold read** separately. Reuse the repository DIMACS workload,
job shop, wrapped QAPLIB and a long catalog. Double input sizes and
record bytes per second, peak live bytes, allocations and first-error
latency. Compare the same checks, output and typed host loop against
0.1 and a direct scanner. Include truncated rows, billions of claimed
empty rows, a late duplicate and long numeric tokens. Measure rendering
and Python or WebAssembly transfer separately. A regression in a
dominant format warrants looking at its loop before adding a language
feature for speed.
