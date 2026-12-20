import assert from "node:assert/strict";
import { once } from "node:events";
import { test } from "node:test";
import { Worker } from "node:worker_threads";
import { NarrowingError, Spec, type Path } from "gecode-iris";

const JOBSHOP = `n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
`;
const TWO_JOBS = "2\n2 0 4 1 3\n0\n";
const FIRST_STEPS = [
  { machine: 0, duration: 4 },
  { machine: 1, duration: 3 },
];
const JOBS = [
  { m: 2, steps: FIRST_STEPS },
  { m: 0, steps: [] },
];
const TWO_JOBS_OBJECT = { n: 2, jobs: JOBS };

const spec = Spec.parse(JOBSHOP, "jobshop.iris");
const data = spec.read(TWO_JOBS);

test("a path selects a field or a nested value", () => {
  assert.equal(data.get(["n"]), 2);
  assert.deepEqual(data.get(["jobs"]), JOBS);
  assert.equal(data.get(["jobs", 0, "steps", 1, "duration"]), 3);
  assert.deepEqual(data.get(["jobs", 0, "steps", 1]), { machine: 1, duration: 3 });
  assert.deepEqual(data.get(["jobs", 1, "steps"]), []);
  assert.deepEqual(data.get([]), TWO_JOBS_OBJECT);
});

test("negative indices count from the end", () => {
  assert.deepEqual(data.get(["jobs", -1]), { m: 0, steps: [] });
  assert.equal(data.get(["jobs", -2, "steps", -1, "machine"]), 1);
});

test("projection keeps one array per array and the empty job", () => {
  assert.deepEqual(data.project(["jobs", "steps", "duration"]), [[4, 3], []]);
  assert.deepEqual(data.project(["jobs", "m"]), [2, 0]);
  assert.deepEqual(data.project(["jobs", "steps"]), [FIRST_STEPS, []]);
  assert.deepEqual(data.project(["jobs"]), JOBS);
  assert.equal(data.project(["n"]), 2);
  assert.deepEqual(data.project([]), TWO_JOBS_OBJECT);
});

test("projection checks its path beneath empty arrays", () => {
  const empty = spec.read("1\n0\n");
  assert.deepEqual(empty.project(["jobs", "steps", "machine"]), [[]]);
  assert.throws(() => empty.project(["jobs", "steps", "machines"]), {
    name: "RangeError",
    message: "projection jobs.steps.machines: no such field",
  });
});

test("projection fails on a name off the schema", () => {
  for (const names of [
    ["jobs", "durations"],
    ["n", "m"],
  ]) {
    assert.throws(() => data.project(names), {
      name: "RangeError",
      message: `projection ${names.join(".")}: no such field`,
    });
  }
});

test("records copy into objects in field order", () => {
  const copy = data.toObject();
  assert.deepEqual(copy, TWO_JOBS_OBJECT);
  assert.deepEqual(Object.keys(copy), ["n", "jobs"]);
  const step = data.get(["jobs", 0, "steps", 0]);
  assert.ok(typeof step === "object" && step !== null && !Array.isArray(step));
  assert.deepEqual(Object.keys(step), ["machine", "duration"]);
});

test("scalars copy into number, boolean and string", () => {
  const scalars = Spec.parse("x: int\npositive = x > 0\nname: word").read("-5 hello");
  assert.deepEqual(scalars.toObject(), { x: -5, positive: false, name: "hello" });
  assert.equal(scalars.get(["positive"]), false);
});

test("a field named __proto__ is an own property of the copy", () => {
  const odd = Spec.parse("__proto__: int\n__x: word").read("1 a");
  const copy = odd.toObject();
  assert.ok(Object.hasOwn(copy, "__proto__"));
  assert.equal(Object.getPrototypeOf(copy), Object.prototype);
  assert.deepEqual(Object.entries(copy), [
    ["__proto__", 1],
    ["__x", "a"],
  ]);
  assert.equal(odd.get(["__proto__"]), 1);
  assert.equal(odd.toCanonicalJSON(), `${JSON.stringify(JSON.parse(odd.toCanonicalJSON()))}\n`);
});

test("has tests field names of the root record", () => {
  assert.equal(data.has("jobs"), true);
  assert.equal(data.has("steps"), false);
  assert.equal(data.has("toString"), false);
});

test("a copy is independent of the data", () => {
  const copy = data.get(["jobs"]);
  assert.ok(Array.isArray(copy));
  copy.length = 0;
  assert.deepEqual(data.project(["jobs", "m"]), [2, 0]);
});

test("a second read leaves retained values intact", () => {
  const first = spec.read(TWO_JOBS);
  const durations = first.project(["jobs", "steps", "duration"]);
  const step = first.get(["jobs", 0, "steps", 1]);
  const json = first.toCanonicalJSON();
  const second = spec.read("3\n1 0 7\n0\n1 0 9\n");
  assert.deepEqual(second.project(["jobs", "steps", "duration"]), [[7], [], [9]]);
  assert.deepEqual(durations, [[4, 3], []]);
  assert.deepEqual(step, { machine: 1, duration: 3 });
  assert.deepEqual(first.toObject(), TWO_JOBS_OBJECT);
  assert.deepEqual(first.project(["jobs", "steps", "duration"]), [[4, 3], []]);
  assert.equal(first.toCanonicalJSON(), json);
});

test("access errors are built-in errors naming the path", () => {
  const cases: [Path, string, string][] = [
    [["machines"], "RangeError", "machines: no such field"],
    [["jobs", 0, "x"], "RangeError", "jobs[0].x: no such field"],
    [["jobs", 2], "RangeError", "jobs[2]: index out of bounds"],
    [["jobs", -3], "RangeError", "jobs[-3]: index out of bounds"],
    [["n", 0], "TypeError", "n[0]: expected an array"],
    [["jobs", "m"], "TypeError", "jobs.m: expected a record"],
    [["jobs", 0.5], "TypeError", "jobs[0.5]: path steps are field names or integer indices"],
  ];
  for (const [path, name, message] of cases) {
    assert.throws(() => data.get(path), { name, message });
  }
});

const GRIDS = `n: 1..
grids: [n] {
  cells: matrix[2, 3] int
}
`;
const grids = Spec.parse(GRIDS).read("1\n1 2 3\n4 5 6\n");
const ROWS = [
  [1, 2, 3],
  [4, 5, 6],
];

test("int matrices copy into arrays of rows", () => {
  assert.deepEqual(grids.get(["grids", 0, "cells"]), ROWS);
  assert.deepEqual(grids.toObject(), { n: 1, grids: [{ cells: ROWS }] });
  assert.deepEqual(grids.project(["grids", "cells"]), [ROWS]);
  assert.equal(
    grids.toCanonicalJSON(),
    '{"iris":"1.0","schema":{"record":[["n","int"],["grids",{"array":{"record":[["cells",' +
      '{"matrix":"int"}]]}}]]},"data":{"n":1,"grids":[{"cells":{"shape":[2,3],' +
      '"rows":[[1,2,3],[4,5,6]]}}]}}\n',
  );
});

test("indices select rows and cells of a matrix", () => {
  assert.deepEqual(grids.get(["grids", 0, "cells", 1]), [4, 5, 6]);
  assert.equal(grids.get(["grids", 0, "cells", -1, 0]), 4);
  assert.equal(grids.get(["grids", 0, "cells", 0, -1]), 3);
  assert.deepEqual(grids.get(["grids", 0, "cells", 1], { bigint: true }), [4n, 5n, 6n]);
});

test("matrix access errors are built-in errors", () => {
  const cases: [Path, string, string][] = [
    [[2], "RangeError", "grids[0].cells[2]: index out of bounds"],
    [[0, 3], "RangeError", "grids[0].cells[0][3]: index out of bounds"],
    [["x"], "TypeError", "grids[0].cells.x: expected a record"],
    [[0, "x"], "TypeError", "grids[0].cells[0].x: expected a record"],
    [[0, 0, 0], "TypeError", "grids[0].cells[0][0][0]: expected an array"],
  ];
  for (const [steps, name, message] of cases) {
    assert.throws(() => grids.get(["grids", 0, "cells", ...steps]), { name, message });
  }
  assert.throws(() => grids.project(["grids", "cells", "x"]), RangeError);
});

test("integers outside the safe range need bigint", () => {
  const wide = Spec.parse("a: int\nb: int\nc: int").read(
    "9007199254740991 -9223372036854775808 9223372036854775807",
  );
  assert.equal(wide.get(["a"]), Number.MAX_SAFE_INTEGER);
  assert.throws(() => wide.get(["b"]), {
    name: "NarrowingError",
    message: "b: -9223372036854775808 does not fit number (-9007199254740991 to 9007199254740991)",
    path: ["b"],
    value: -(2n ** 63n),
    target: "number",
    min: -9007199254740991n,
    max: 9007199254740991n,
  });
  assert.throws(
    () => wide.toObject(),
    (error: unknown) => error instanceof NarrowingError,
  );
  assert.throws(() => wide.project([]), RangeError);
  assert.deepEqual(wide.toObject({ bigint: true }), {
    a: 9007199254740991n,
    b: -(2n ** 63n),
    c: 2n ** 63n - 1n,
  });
  assert.equal(wide.get(["c"], { bigint: true }), 2n ** 63n - 1n);
  assert.equal(wide.project(["b"], { bigint: true }), -(2n ** 63n));
  assert.match(wide.toCanonicalJSON(), /"data":\{"a":9007199254740991,"b":-9223372036854775808,/);
});

test("floats are numbers and decimals are ints in their stored units", () => {
  const read = Spec.parse("x: float\ny: float\ncost: matrix[1, 2] decimal places 1").read(
    "-0.0 1e21\n36.6 2\n",
  );
  assert.ok(Object.is(read.get(["x"]), -0));
  assert.deepEqual(read.toObject({ bigint: true }), { x: -0, y: 1e21, cost: [[366n, 20n]] });
  assert.equal(
    read.toCanonicalJSON(),
    '{"iris":"1.0","schema":{"record":[["x","float"],["y","float"],["cost",' +
      '{"matrix":{"type":"int","places":1}}]]},"data":{"x":-0.0,"y":1e+21,' +
      '"cost":{"shape":[1,2],"rows":[[366,20]]}}}\n',
  );
});

test("float matrices copy their cells as numbers", () => {
  const read = Spec.parse("m: matrix[2, 2] float").read("1.5 -0.0\n2 3e1\n");
  assert.ok(Object.is(read.get(["m", 0, 1]), -0));
  assert.deepEqual(read.get(["m", 1], { bigint: true }), [2, 30]);
  assert.deepEqual(read.toObject({ bigint: true }), {
    m: [
      [1.5, -0],
      [2, 30],
    ],
  });
  const handle = {
    path: ["m"],
    valueType: "floatMatrix",
    depth: 0,
    presence: "required",
  } as const;
  assert.deepEqual(read.get(handle)[1], [2, 30]);
  assert.throws(() => read.get({ ...handle, valueType: "intMatrix" }), TypeError);
  assert.throws(() => read.get({ ...handle, depth: 2 }), TypeError);
  assert.equal(
    read.toCanonicalJSON(),
    '{"iris":"1.0","schema":{"record":[["m",{"matrix":"float"}]]},"data":{"m":' +
      '{"shape":[2,2],"rows":[[1.5,-0.0],[2.0,30.0]]}}}\n',
  );
});

test("bigints are exact integers of any size and strings in JSON", () => {
  const read = Spec.parse("x: bigint\ny: bigint\nm: matrix[1, 2] bigint").read(
    "-0 7\n18446744073709551616 -3\n",
  );
  assert.equal(read.get(["y"]), 7);
  assert.throws(() => read.get(["m"]), RangeError);
  assert.deepEqual(read.toObject({ bigint: true }), { x: 0n, y: 7n, m: [[2n ** 64n, -3n]] });
  assert.equal(read.get(["m", 0, 0], { bigint: true }), 2n ** 64n);
  assert.equal(
    read.toCanonicalJSON(),
    '{"iris":"1.0","schema":{"record":[["x","bigint"],["y","bigint"],["m",{"matrix":"bigint"}]]},' +
      '"data":{"x":"0","y":"7","m":{"shape":[1,2],"rows":[["18446744073709551616","-3"]]}}}\n',
  );
});

const COSTS = 'costs: [] choice {\n  "h" => hard {}\n  otherwise => soft { weight: int }\n}';
const costs = Spec.parse(COSTS).read("4 h 5");

test("a variant copies into its arm's fields after the arm's tag", () => {
  const object = costs.toObject();
  assert.deepEqual(object, {
    costs: [{ $tag: "soft", weight: 4 }, { $tag: "hard" }, { $tag: "soft", weight: 5 }],
  });
  const first = costs.get(["costs", 0]);
  assert.ok(typeof first === "object" && first !== null && !Array.isArray(first));
  assert.deepEqual(Object.keys(first), ["$tag", "weight"]);
  assert.equal(
    costs.toCanonicalJSON(),
    '{"iris":"1.0","schema":{"record":[["costs",{"array":{"variant":[["hard",{"record":[]}],' +
      '["soft",{"record":[["weight","int"]]}]]}}]]},"data":{"costs":[{"$tag":"soft","weight":4},' +
      '{"$tag":"hard"},{"$tag":"soft","weight":5}]}}\n',
  );
});

test("a path selects the tag and the fields of the selected arm only", () => {
  assert.equal(costs.get(["costs", 1, "$tag"]), "hard");
  assert.equal(costs.get(["costs", 2, "weight"]), 5);
  assert.throws(() => costs.get(["costs", 1, "weight"]), {
    name: "RangeError",
    message: "costs[1].weight: the field belongs to an arm that is not selected",
  });
  assert.throws(() => costs.get(["costs", 1, "cost"]), {
    name: "RangeError",
    message: "costs[1].cost: no such field",
  });
  assert.throws(() => costs.get(["costs", "$tag"]), TypeError);
});

test("a projection crosses a variant only when it has one arm", () => {
  assert.throws(() => costs.project(["costs", "weight"]), {
    name: "RangeError",
    message: "projection costs.weight: a projection cannot pass through a variant of several arms",
  });
  const narrowed = Spec.parse(`${COSTS}\ncheck all(c in costs: c is soft) "hard"`).read("4 5");
  assert.deepEqual(narrowed.project(["costs", "weight"]), [4, 5]);
});

test("strings keep U+FEFF after the start and other characters", () => {
  const words = Spec.parse("a: word\nb: word").read("hé✓ \uFEFFx");
  assert.deepEqual(words.toObject(), { a: "hé✓", b: "\uFEFFx" });
});

const WEIGHTS = "n 4 2\nn 1 2\nn 2 3\n";
const sparse = Spec.parse('sections until eof { weights: "n" keyed 1..4 of 1.. }').read(WEIGHTS);
const defaulted = Spec.parse(
  'sections until eof { weights: "n" keyed 1..4 of 1.. default 1 }',
).read(WEIGHTS);

test("an absent slot is null and a default fills it", () => {
  assert.deepEqual(sparse.get(["weights"]), [2, 3, null, 2]);
  assert.equal(sparse.get(["weights", 2]), null);
  assert.equal(sparse.get(["weights", -1], { bigint: true }), 2n);
  assert.deepEqual(sparse.toObject(), { weights: [2, 3, null, 2] });
  assert.deepEqual(sparse.project(["weights"], { bigint: true }), [2n, 3n, null, 2n]);
  assert.equal(
    sparse.toCanonicalJSON(),
    '{"iris":"1.0","schema":{"record":[["weights",{"array":{"optional":"int"}}]]},' +
      '"data":{"weights":[2,3,null,2]}}\n',
  );
  assert.deepEqual(defaulted.get(["weights"]), [2, 3, 1, 2]);
  assert.equal(
    defaulted.toCanonicalJSON(),
    '{"iris":"1.0","schema":{"record":[["weights",{"array":"int"}]]},' +
      '"data":{"weights":[2,3,1,2]}}\n',
  );
});

const STATIONS = `stations: [3] {
  sections until "END" {
    optional elevation: "E" int
    optional samples: "S" { row: [] int }
  }
}
`;
const stations = Spec.parse(STATIONS).read("E 12\nS 1 2\nEND\nEND\nE 0\nS\nEND\n");

test("an absent field has no property and a path to it gives null", () => {
  const present = { elevation: 12, samples: { row: [1, 2] } };
  assert.deepEqual(stations.get(["stations"]), [
    present,
    {},
    { elevation: 0, samples: { row: [] } },
  ]);
  assert.deepEqual(stations.get(["stations", 0]), present);
  assert.deepEqual(stations.get(["stations", 0, "samples", "row"]), [1, 2]);
  assert.equal(stations.get(["stations", 1, "elevation"]), null);
  assert.deepEqual(stations.project(["stations", "elevation"]), [12, null, 0]);
  assert.deepEqual(JSON.parse(stations.toCanonicalJSON()).data, stations.toObject());
});

test("a path past an absent value throws RangeError", () => {
  assert.throws(() => stations.get(["stations", 1, "samples", "row"]), {
    name: "RangeError",
    message: "stations[1].samples: the value is absent",
  });
  assert.throws(() => sparse.get(["weights", 2, 0]), {
    name: "RangeError",
    message: "weights[2]: the value is absent",
  });
  assert.throws(() => stations.project(["stations", "samples", "row"]), RangeError);
});

test("a handle follows its path through records and arrays", () => {
  const durations = {
    path: ["jobs", "steps", "duration"],
    valueType: "int",
    depth: 2,
    presence: "required",
  } as const;
  assert.deepEqual(data.get(durations), [[4, 3], []]);
  assert.deepEqual(data.get(durations, { bigint: true }), [[4n, 3n], []]);
  assert.deepEqual(data.get({ ...durations, depth: null }), [[4, 3], []]);
  const jobs = { path: ["jobs"], valueType: "record", depth: 1, presence: "required" } as const;
  assert.deepEqual(data.get(jobs), JOBS);
  assert.throws(() => data.get({ ...durations, depth: 1 }), {
    name: "TypeError",
    message:
      "entry 'jobs.steps.duration' does not match its handle: the handle has depth 1, but the entry has depth 2",
  });
  assert.throws(() => data.get({ ...durations, path: ["jobs", "stops"] }), {
    name: "TypeError",
    message:
      "entry 'jobs.stops' does not match its handle: the data has no entry 'stops' on the handle's path",
  });
});

test("an optional field needs a handle that allows it to be absent", () => {
  const optional = Spec.parse('sections until eof { optional e: "E" int }');
  const maybe = { path: ["e"], valueType: "int", depth: 0, presence: "maybe" } as const;
  assert.equal(optional.read("E 4\n").get(maybe), 4);
  assert.equal(optional.read("").get(maybe), undefined);
  assert.throws(() => optional.read("").get({ ...maybe, presence: "required" }), {
    name: "TypeError",
    message:
      "entry 'e' does not match its handle: the handle requires the entry, but a read can leave it absent",
  });
  const elements = { path: ["weights"], valueType: "int", depth: 1, presence: "maybe" } as const;
  assert.deepEqual(sparse.get(elements), [2, 3, null, 2]);
  assert.deepEqual(sparse.get({ ...elements, valueType: "dyn", depth: null }), [2, 3, null, 2]);
  assert.throws(() => sparse.get({ ...elements, presence: "required" }), TypeError);
  const elevations = {
    path: ["stations", "elevation"],
    valueType: "int",
    depth: 1,
    presence: "maybe",
  } as const;
  assert.deepEqual(stations.get(elevations), [12, null, 0]);
  const rows = { path: ["stations", "samples", "row"], valueType: "int", depth: 2 } as const;
  assert.deepEqual(stations.get({ ...rows, presence: "maybe" }), [[1, 2], null, []]);
});

test("a handle reads the fields of the selected arm and finds the others absent", () => {
  const formula = Spec.parse('f: choice { "p" => pos { v: int }, otherwise => neg { w: word } }');
  const v = { path: ["f", "v"], valueType: "int", depth: 0, presence: "maybe" } as const;
  assert.equal(formula.read("p 3").get(v), 3);
  assert.equal(formula.read("q").get(v), undefined);
  const arm = { path: ["f"], valueType: "record", depth: 0, presence: "required" } as const;
  assert.deepEqual(formula.read("q").get(arm), { $tag: "neg", w: "q" });
  assert.throws(() => formula.read("p 3").get({ ...v, presence: "required" }), TypeError);
});

// The parser bounds how deep a schema can nest, and the copies recurse once per
// level. A Worker cannot start with the 64 KiB stack of the Python test, since
// Node's own start-up needs more than 0.25 MiB, so this one gets 0.5 MiB.
const SMALL_STACK_WORKER = `
const { parentPort, workerData } = require("node:worker_threads");
const { deep } = workerData;
function innermost(value, levels) {
  for (let level = 0; level < levels; level++) {
    if (!Array.isArray(value) || value.length !== 1) {
      throw new Error("expected a one-element array at level " + level);
    }
    value = value[0];
  }
  return value;
}
import(workerData.entry).then(({ Spec }) => {
  const data = Spec.parse("x: " + "[1] ".repeat(deep) + "int").read("7");
  parentPort.postMessage([
    innermost(data.get(["x"]), deep),
    innermost(data.get(["x"], { bigint: true }), deep),
    innermost(data.toObject().x, deep),
    innermost(data.project(["x"]), deep),
    innermost(data.toJSON().x, deep),
    JSON.parse(data.toCanonicalJSON()).data.x.flat(Infinity)[0],
  ]);
});
`;

test("deep arrays copy on a small stack", async () => {
  const worker = new Worker(SMALL_STACK_WORKER, {
    eval: true,
    workerData: { deep: 200, entry: import.meta.resolve("gecode-iris") },
    resourceLimits: { stackSizeMb: 0.5 },
  });
  const [message]: unknown[] = await once(worker, "message");
  await worker.terminate();
  assert.deepEqual(message, [7, 7n, 7, 7, 7, 7]);
});
