// A hand-written client of the published gecode-iris package and of the
// views that `iris gen --lang typescript` writes for the reader specs in
// specs/. check.ts copies it beside fresh views in a strict consumer of the
// packed package, type-checks and lints it there, and runs it with the
// directory of the specs:
//
//   node client.ts SPECS_DIR
//
// Every expected name, handle type, data type and presence below is spelled
// out by hand. Update them with each intentional change until publication.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
  IrisError,
  Library,
  MatrixView,
  NarrowingError,
  Spec,
  type BigIntRecordValue,
  type BigIntViewOf,
  type Handle,
  type RecordValue,
  type ViewOf,
} from "gecode-iris";
import * as jobshop from "./jobshop.ts";
import * as qaplib from "./qaplib.ts";
import * as wcnf from "./wcnf.ts";

// Compile-time pins: each line fails to type-check when a type changes.
/** Whether `A` and `B` are assignable to each other. */
type Equal<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
type Pin<T extends true> = T;

export type JobShopPins = [
  Pin<Equal<typeof jobshop.n, Handle<"int", 0, "required">>>,
  Pin<Equal<typeof jobshop.jobs, Handle<"record", 1, "required">>>,
  Pin<Equal<typeof jobshop.jobs_m, Handle<"int", 1, "required">>>,
  Pin<Equal<typeof jobshop.jobs_steps, Handle<"record", 2, "required">>>,
  Pin<Equal<typeof jobshop.jobs_steps_machine, Handle<"int", 2, "required">>>,
  Pin<Equal<typeof jobshop.jobs_steps_duration, Handle<"int", 2, "required">>>,
  Pin<Equal<ViewOf<typeof jobshop.n>, number>>,
  Pin<Equal<ViewOf<typeof jobshop.jobs>, RecordValue[]>>,
  Pin<Equal<ViewOf<typeof jobshop.jobs_m>, number[]>>,
  Pin<Equal<ViewOf<typeof jobshop.jobs_steps>, RecordValue[][]>>,
  Pin<Equal<ViewOf<typeof jobshop.jobs_steps_machine>, number[][]>>,
  Pin<Equal<ViewOf<typeof jobshop.jobs_steps_duration>, number[][]>>,
  Pin<Equal<BigIntViewOf<typeof jobshop.n>, bigint>>,
  Pin<Equal<BigIntViewOf<typeof jobshop.jobs>, BigIntRecordValue[]>>,
  Pin<Equal<BigIntViewOf<typeof jobshop.jobs_steps_duration>, bigint[][]>>,
];

export type QaplibPins = [
  Pin<Equal<typeof qaplib.n, Handle<"int", 0, "required">>>,
  Pin<Equal<typeof qaplib.a, Handle<"intMatrix", 0, "required">>>,
  Pin<Equal<typeof qaplib.b, Handle<"intMatrix", 0, "required">>>,
  Pin<Equal<ViewOf<typeof qaplib.a>, number[][]>>,
  Pin<Equal<BigIntViewOf<typeof qaplib.b>, bigint[][]>>,
];

export type WcnfPins = [
  Pin<Equal<typeof wcnf.formula, Handle<"record", 0, "required">>>,
  Pin<Equal<typeof wcnf.formula_vars, Handle<"int", 0, "maybe">>>,
  Pin<Equal<typeof wcnf.formula_n, Handle<"int", 0, "maybe">>>,
  Pin<Equal<typeof wcnf.formula_top, Handle<"bigint", 0, "maybe">>>,
  Pin<Equal<typeof wcnf.formula_clauses, Handle<"record", 1, "required">>>,
  Pin<Equal<typeof wcnf.formula_clauses_weight, Handle<"bigint", 1, "maybe">>>,
  Pin<Equal<typeof wcnf.formula_clauses_literals, Handle<"int", 2, "required">>>,
  Pin<Equal<typeof wcnf.formula_clauses_hard, Handle<"bool", 1, "maybe">>>,
  Pin<Equal<typeof wcnf.formula_clauses_cost, Handle<"record", 1, "maybe">>>,
  Pin<Equal<typeof wcnf.formula_clauses_cost_weight, Handle<"bigint", 1, "maybe">>>,
  Pin<Equal<ViewOf<typeof wcnf.formula>, RecordValue>>,
  Pin<Equal<ViewOf<typeof wcnf.formula_vars>, number | undefined>>,
  Pin<Equal<ViewOf<typeof wcnf.formula_top>, number | undefined>>,
  Pin<Equal<BigIntViewOf<typeof wcnf.formula_top>, bigint | undefined>>,
  Pin<Equal<ViewOf<typeof wcnf.formula_clauses>, RecordValue[]>>,
  Pin<Equal<BigIntViewOf<typeof wcnf.formula_clauses>, BigIntRecordValue[]>>,
  Pin<Equal<ViewOf<typeof wcnf.formula_clauses_literals>, number[][]>>,
  Pin<Equal<BigIntViewOf<typeof wcnf.formula_clauses_cost_weight>, (bigint | null)[] | undefined>>,
  Pin<Equal<BigIntRecordValue["$tag"], string | undefined>>,
];

const specs = process.argv[2];
assert.ok(specs !== undefined, "usage: node client.ts SPECS_DIR");
const specText = (name: string): string => readFileSync(join(specs, name), "utf8");

/** Checks a view's exported names and, for each, its handle at run time. */
function checkView(view: object, expected: Record<string, Handle>): void {
  assert.deepEqual(Object.keys(view), Object.keys(expected).toSorted());
  for (const [name, handle] of Object.entries(expected)) {
    assert.deepEqual(Reflect.get(view, name), handle, name);
  }
}

checkView(jobshop, {
  n: { path: ["n"], valueType: "int", depth: 0, presence: "required" },
  jobs: { path: ["jobs"], valueType: "record", depth: 1, presence: "required" },
  jobs_m: { path: ["jobs", "m"], valueType: "int", depth: 1, presence: "required" },
  jobs_steps: { path: ["jobs", "steps"], valueType: "record", depth: 2, presence: "required" },
  jobs_steps_machine: {
    path: ["jobs", "steps", "machine"],
    valueType: "int",
    depth: 2,
    presence: "required",
  },
  jobs_steps_duration: {
    path: ["jobs", "steps", "duration"],
    valueType: "int",
    depth: 2,
    presence: "required",
  },
});
checkView(qaplib, {
  n: { path: ["n"], valueType: "int", depth: 0, presence: "required" },
  a: { path: ["a"], valueType: "intMatrix", depth: 0, presence: "required" },
  b: { path: ["b"], valueType: "intMatrix", depth: 0, presence: "required" },
});
checkView(wcnf, {
  formula: { path: ["formula"], valueType: "record", depth: 0, presence: "required" },
  formula_vars: { path: ["formula", "vars"], valueType: "int", depth: 0, presence: "maybe" },
  formula_n: { path: ["formula", "n"], valueType: "int", depth: 0, presence: "maybe" },
  formula_top: { path: ["formula", "top"], valueType: "bigint", depth: 0, presence: "maybe" },
  formula_clauses: {
    path: ["formula", "clauses"],
    valueType: "record",
    depth: 1,
    presence: "required",
  },
  formula_clauses_weight: {
    path: ["formula", "clauses", "weight"],
    valueType: "bigint",
    depth: 1,
    presence: "maybe",
  },
  formula_clauses_literals: {
    path: ["formula", "clauses", "literals"],
    valueType: "int",
    depth: 2,
    presence: "required",
  },
  formula_clauses_hard: {
    path: ["formula", "clauses", "hard"],
    valueType: "bool",
    depth: 1,
    presence: "maybe",
  },
  formula_clauses_cost: {
    path: ["formula", "clauses", "cost"],
    valueType: "record",
    depth: 1,
    presence: "maybe",
  },
  formula_clauses_cost_weight: {
    path: ["formula", "clauses", "cost", "weight"],
    valueType: "bigint",
    depth: 1,
    presence: "maybe",
  },
});

// The opening job shop, bounded by Gecode's integer limits, through a parsed
// declaration and through typed constants.
const declared = Library.parse(specText("gecode.iris-library"), "gecode.iris-library");
const typed = Library.fromConstants("Gecode", {
  max_int: { type: "int", value: 2147483646n },
  min_int: { type: "int", value: -2147483646n },
});
assert.deepEqual([...declared.constants], [...typed.constants]);
const JOBS = "2\n2 0 4 1 3\n0\n";

for (const library of [declared, typed]) {
  const spec = Spec.parse(specText("jobshop.iris"), "jobshop.iris", { libraries: [library] });
  const data = spec.read(JOBS, "jobs.txt");

  const n: number = data.get(jobshop.n);
  const durations: number[][] = data.get(jobshop.jobs_steps_duration);
  const exact: bigint[][] = data.get(jobshop.jobs_steps_duration, { bigint: true });
  const jobs: RecordValue[] = data.get(jobshop.jobs);
  assert.equal(n, 2);
  assert.deepEqual(durations, [[4, 3], []]);
  assert.deepEqual(durations, data.project(["jobs", "steps", "duration"]));
  assert.deepEqual(exact, [[4n, 3n], []]);
  assert.deepEqual(data.get(jobshop.jobs_m), [2, 0]);
  assert.deepEqual(data.get(jobshop.jobs_steps_machine), [[0, 1], []]);
  assert.deepEqual(jobs[1], { m: 0, steps: [] });
  assert.deepEqual(jobs, data.get(["jobs"]));
  assert.deepEqual(data.get(jobshop.jobs_steps), data.project(["jobs", "steps"]));
  assert.equal(data.root["n"], 2n);

  // JSON.stringify writes the plain JSON once, as the canonical document's data.
  assert.deepEqual(JSON.parse(JSON.stringify(data)), JSON.parse(data.toCanonicalJSON()).data);
  assert.equal(JSON.stringify(data), data.toPlainJSON());

  // Results outlive later reads and the spec.
  const other = spec.read("1\n1 0 9\n", "other.txt");
  spec[Symbol.dispose]();
  assert.deepEqual(data.get(jobshop.jobs_steps_duration), [[4, 3], []]);
  assert.deepEqual(other.get(jobshop.jobs_steps_duration), [[9]]);
}

const shop = Spec.parse(specText("jobshop.iris"), "jobshop.iris", { libraries: [declared] });

// Bulk narrowing names the first value that does not fit.
const wide = shop.read("1\n2 0 300 1 200\n", "wide.txt");
assert.deepEqual(
  wide.column(["jobs", "steps", "duration"]).toTypedArray("int16"),
  Int16Array.of(300, 200),
);
assert.throws(
  () => wide.column(["jobs", "steps", "duration"]).toTypedArray("int8"),
  (error: unknown) => {
    assert.ok(error instanceof NarrowingError);
    assert.deepEqual(error.path, ["jobs", 0, "steps", 0, "duration"]);
    assert.equal(error.value, 300n);
    return true;
  },
);

/** The `IrisError` that `read` throws. */
function failure(read: () => unknown): IrisError {
  try {
    read();
  } catch (error) {
    assert.ok(error instanceof IrisError);
    return error;
  }
  throw new Error("the read succeeded");
}

// A failed check and a library's bound keep their spans, origins and paths.
const repeated = failure(() => shop.read("1\n2 0 4 0 3\n", "jobs.txt"));
assert.equal(repeated.code, "E-CHECK-FAILED");
assert.deepEqual(repeated.path, ["jobs", 0, "steps", 1, "machine"]);
assert.deepEqual([repeated.inputSpan?.origin, repeated.inputSpan?.line], ["jobs.txt", 2]);
assert.equal(repeated.specSpan?.origin, "jobshop.iris");
const bound = failure(() => shop.read("2147483647\n", "jobs.txt"));
assert.equal(bound.code, "E-INPUT-BOUNDS");
assert.deepEqual(bound.path, ["n"]);
assert.deepEqual(bound.inputSpan, { origin: "jobs.txt", start: 0, end: 10, line: 1, column: 1 });
assert.equal(bound.specSpan?.origin, "jobshop.iris");
const { start, end } = bound.specSpan ?? { start: 0, end: 0 };
assert.equal(specText("jobshop.iris").slice(start, end), "1..Gecode.max_int");
assert.equal(JSON.parse(JSON.stringify(bound)).code, "E-INPUT-BOUNDS");

// QAPLIB: a matrix keeps its shape, and the typed and dynamic reads agree.
const qap = Spec.parse(specText("qaplib.iris"), "qaplib.iris").read(
  "3\n0 1 2\n1 0 3\n2 3 0\n\n0 5 2\n5 0 3\n2 3 0\n",
  "tiny.dat",
);
const flows: number[][] = qap.get(qaplib.a);
assert.deepEqual(flows, [
  [0, 1, 2],
  [1, 0, 3],
  [2, 3, 0],
]);
assert.deepEqual(flows, qap.get(["a"]));
assert.deepEqual(qap.get(qaplib.b, { bigint: true })[0], [0n, 5n, 2n]);
const distances = qap.root["b"];
assert.ok(distances instanceof MatrixView);
assert.deepEqual(distances.shape, [3, 3]);
assert.deepEqual(distances.strides, [3, 1]);
assert.deepEqual(distances.toTypedArray("int32"), Int32Array.of(0, 5, 2, 5, 0, 3, 2, 3, 0));
assert.deepEqual(JSON.parse(qap.toPlainJSON()).a, flows);

// WCNF: a top beyond 64 bits is exact as a bigint and does not fit number.
const maxsat = Spec.parse(specText("wcnf.iris"), "wcnf.iris");
const legacy = maxsat.read(
  "p wcnf 2 2 18446744073709551615\n9223372036854775807 -1 0\n9223372036854775807 -2 0\n",
  "legacy.wcnf",
);
const top: bigint | undefined = legacy.get(wcnf.formula_top, { bigint: true });
assert.equal(top, 2n ** 64n - 1n);
assert.throws(() => legacy.get(wcnf.formula_top), NarrowingError);
assert.equal(legacy.get(wcnf.formula_n), 2);
assert.equal(legacy.get(wcnf.formula, { bigint: true }).$tag, "legacy");
assert.match(legacy.toPlainJSON(), /"top":"18446744073709551615"/);
assert.deepEqual(legacy.get(wcnf.formula_clauses, { bigint: true }), [
  { weight: 2n ** 63n - 1n, literals: [-1n], hard: false },
  { weight: 2n ** 63n - 1n, literals: [-2n], hard: false },
]);

// Handles read through both arms, and a field that only the other arm has is
// null at each clause.
const heavy = 2n ** 63n - 1n;
assert.deepEqual(legacy.get(wcnf.formula_clauses_weight, { bigint: true }), [heavy, heavy]);
assert.deepEqual(legacy.get(wcnf.formula_clauses_literals), [[-1], [-2]]);
assert.deepEqual(legacy.get(wcnf.formula_clauses_hard), [false, false]);
assert.deepEqual(legacy.get(wcnf.formula_clauses_cost_weight), [null, null]);

// The current form has no legacy fields.
const current = maxsat.read("h 1 2 -3 0\n5 -1 0\n", "current.wcnf");
assert.equal(current.get(wcnf.formula_top), undefined);
assert.equal(current.get(wcnf.formula, { bigint: true }).$tag, "current");
assert.deepEqual(current.get(wcnf.formula_clauses_literals), [[1, 2, -3], [-1]]);
assert.deepEqual(current.get(wcnf.formula_clauses_cost_weight), [null, 5]);
assert.equal(current.get(["formula", "clauses", 0, "cost", "$tag"]), "hard");
assert.equal(current.get(["formula", "clauses", 1, "cost", "weight"], { bigint: true }), 5n);
assert.deepEqual(JSON.parse(JSON.stringify(current)).formula.clauses[1], {
  cost: { $tag: "soft", weight: "5" },
  literals: [-1],
});

// Selection by index and by typed key.
const keyed = Spec.parse("instances key id {\n  id: int\n  n: int\n}\n", "keyed.iris");
const shelves = "2 10\n0 20\n1 30\n";
assert.equal(keyed.read(shelves, "shelves.txt", { selector: { key: 2n } }).get(["n"]), 10);
assert.equal(keyed.read(shelves, "shelves.txt", { selector: { index: 2 } }).get(["n"]), 30);
assert.equal(
  failure(() => keyed.read(shelves, "shelves.txt", { selector: { key: "2" } })).code,
  "E-CALL-SELECTOR",
);
assert.deepEqual(
  keyed
    .readAll(shelves)
    .toJSON()
    .map((record) => record["id"]),
  [2, 0, 1],
);

console.log("release client: views of 3 reader specs, 14 handles, every read as expected");
