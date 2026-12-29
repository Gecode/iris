# Using a reader spec from a program

Load this when the task is to use a spec from a host program rather than
to write the spec. The APIs below are those of the Iris 1.0 libraries in
the Iris repository, copied from their tested examples; do not guess
others. The released 0.1.0 packages and Gecode 6.5.0 read Iris 0.1 and
have a different API (see the version guidance in `SKILL.md`). No Gecode
7 API is described here.

## Any language: the `iris` CLI

`iris read SPEC FILE --json` prints the record as plain JSON on one line:

```iris
n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
}
```

```input
2
2 0 4 1 3
0
```

```data
{"jobs": [{"m": 2, "steps": [{"duration": 4, "machine": 0}, {"duration": 3, "machine": 1}]}, {"m": 0, "steps": []}], "n": 2}
```

- Keys are sorted; records are objects and arrays are arrays. A matrix is
  an array of rows. An absent optional field is omitted, an absent array
  element is `null`.
- A variant is an object with `"$tag"` naming its arm.
- Ints are JSON integers, floats always have a fraction or exponent
  (`2.0`), and big integers are strings of digits (`"5000000000"`): parse
  them with a big integer type.
- `--all --json` prints an array of instance records. `--dzn` prints
  MiniZinc data (records become parallel arrays; a schema without a dzn
  form fails with `E-EXPORT-SCHEMA`).
- `iris list SPEC FILE --json` prints the catalog document:
  `{"catalog": [{"index": 0, "key": {"type": "string", "value": "a"},
  "rejection": null}, ...], "iris": "1.0"}`.
- Exit status 0 is success, 1 an Iris error (on standard error, one JSON
  document with `--error-format json`), a resource stop or an unreadable
  file, 2 a usage error.

## Rust

The `gecode-iris` crate (`rust/gecode-iris` in the Iris repository), from
its crate documentation:

```rust
use gecode_iris::{Params, Spec};
let spec = Spec::parse(b"n: int\nrows: [n] int", "reader.iris")?;
let first = spec.read(b"2 4 7", "input", &Params::new())?;
let rows = first.record().root().field("rows")?;
let second = spec.read(b"0", "other", &Params::new())?;
assert_eq!(rows.index(1)?.as_int()?, 7);
assert_eq!(second.record().root().field("rows")?.len()?, 0);
```

The `iris!` macro checks a spec at compile time and gives typed handles,
with the names `iris gen --lang rust SPEC` prints:

```rust
use gecode_iris::{Params, iris};

let jobs = iris!(r#"
    n: 1..          # the number of jobs
    jobs: [n] line {
      m: 0..
      steps: [m] { machine: 0..<m, duration: 0.. }
    }
"#);
let data = jobs.spec.read(b"2\n2 0 4 1 3\n0", "input.txt", &Params::new())?;
let n: i64 = data.get(jobs.n);
let durations = data.get(jobs.jobs_steps_duration);
assert_eq!(n, 2);
assert_eq!(durations.row(0).iter().collect::<Vec<i64>>(), [4, 3]);
```

## Python

The `gecode_iris` package (`python/` in the Iris repository), from
`python/examples/read.py` and `files.py`:

```python
import gecode_iris as iris

spec = iris.Spec.parse(
    """n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
""",
    origin="jobshop.iris",
)
data = spec.read(b"2\n2 0 4 1 3\n0\n", origin="jobs.txt")

print(data.n)                                       # 2
print(data.jobs[0].steps[1].duration)               # 3
print(data["jobs", 0, "steps", 1, "duration"])      # 3
print(iris.to_python(data.jobs[-1]))                # {'m': 0, 'steps': []}
print(data.project("jobs", "steps", "duration"))    # [[4, 3], []]
```

- `iris.Spec.load(path)` reads a spec file; `spec.read(path_or_bytes,
  params=None, *, origin=None, index=None, key=None, max_work=None)` reads
  one instance; `spec.read_all(...)` and `spec.catalog(...)` read all
  instances or list them.
- `data.to_dict()` gives plain Python values; `data.to_json()` gives the
  canonical document (`{"iris": "1.0", "schema": ..., "data": ...}`).
- Errors raise `iris.Error` with `code`, `error_class`, `path`,
  `input_span` and `instance`; `str(error)` is the CLI's diagnostic.
  `iris.ResourceStop` is a separate exception.

## TypeScript

The `gecode-iris` npm package (`typescript/` in the Iris repository),
from `typescript/examples/read.ts` and `files.ts`:

```ts
import { IrisError, Spec } from "gecode-iris";

const spec = Spec.parse(
  `n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
`,
  "jobshop.iris",
);
const data = spec.read("2\n2 0 4 1 3\n0\n", "jobs.txt");

console.log(data.get(["n"]));                          // 2
console.log(data.get(["jobs", 0, "steps", 1, "duration"])); // 3
console.log(data.project(["jobs", "steps", "duration"]));   // [ [ 4, 3 ], [] ]
```

- `spec.read(input, origin, { params, selector: { key } | { index },
  maxWork, signal })`, `spec.readAll(input, origin, options)`,
  `spec.catalog(input, origin, options)` and `spec.dzn(...)`.
- Errors throw `IrisError` with `code`, `errorClass`, `path`, `inputSpan`
  and `diagnostic`.
- `JSON.stringify(data)` writes the record as plain JSON, through
  `data.toJSON()`, which gives the plain value with big integers as
  strings and throws `NarrowingError` for an int beyond 2^53 - 1 in
  magnitude. `data.toPlainJSON()` gives the same JSON as text with every
  int exact, and `data.toCanonicalJSON()` the canonical document with the
  schema.
- `get`, `project`, `toObject`, `toArray` and `toPlain` give ints and big
  integers as `number`, and throw `NarrowingError` for a value beyond
  `Number.MAX_SAFE_INTEGER` (2^53 - 1) in magnitude rather than round it.
  Pass `{ bigint: true }` for exact `bigint` values, which a WCNF weight
  needs. Views (`data.root`) always give `bigint`.

## C++

The `iris` C++23 library (`cpp/` in the Iris repository; `#include
<iris/iris.hpp>`, link `iris::iris` through CMake), from
`cpp/tests/consumer/main.cpp`:

```cpp
const iris::Spec spec = iris::Spec::parse(R"(n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
)", "jobshop.iris");
const auto data = spec.try_read_text("2\n2 0 4 1 3\n0\n", "jobs.txt");
if (!data) {
  std::cerr << data.error().what() << '\n';
  return EXIT_FAILURE;
}
std::int64_t total = 0;
for (const iris::Value job : (*data)["jobs"])
  for (const iris::Value step : job["steps"])
    total += step["duration"].integer();
const iris::IntRows machines = data->project("jobs.steps.machine").int_rows();
```

- `spec.read_text(text, origin)` throws; `try_read_text` returns an
  expected-like result with `error()` (`code()`, `path()`,
  `input_span()`).
- `spec.read_text(text, iris::Selector::key("ft02"), origin)` and
  `iris::Selector::index(0)` select an instance; `read_all_text` and
  `catalog_text` read all or list them; `iris::Params{{"jobs", "3"}}`
  supplies parameters; `data.dzn()` gives MiniZinc data.
- `data["a"].int_matrix()` reads a matrix; `iris::Library("Gecode")
  .constant("max_int", 100)` registers a library passed to `Spec::parse`.

## Java and Kotlin

The Java library (`java/` in the Iris repository, module
`dev.gecode.iris`), from `java/iris-consumer`'s `JobShop.java`:

```java
public static final Spec SPEC = Spec.parse(READER, "jobshop.iris");

Data data = SPEC.read(input, "instance");
for (Value job : data.root().getArray("jobs")) {
  for (Value step : ((Value.RecordValue) job).getArray("steps")) {
    var fields = (Value.RecordValue) step;
    long machine = fields.getLong("machine");
    long duration = fields.getLong("duration");
  }
}
```

A failure throws `dev.gecode.iris.IrisException`, whose `error()` has the
code, class, path and spans. The Kotlin module adds operators, as in its
`JobShopTest`: `data["jobs"][0]["steps"][1]["duration"].asLong()` and
`data["jobs"].project("steps", "duration")`.

`spec.read(input, Selector.key("a"))` selects an instance, `readAll` and
`catalog` return them all, and `data.toDzn()` gives dzn. Parameters go into
the options of a read, `spec.read(path, ReadOptions.of().withParams(
Params.of("k", "3")))`, and libraries into
`Spec.parse(READER, "jobshop.iris", List.of(library))`, where
`Library.of("Gecode").with("max_int", 2147483646)` or `Library.parse(text)`
makes one.
