// Views: lazy, read-only access that shares the data of a read.
import assert from "node:assert/strict";
import { test } from "node:test";
import { inspect } from "node:util";
import {
  ArrayView,
  type Data,
  fields,
  MatrixView,
  narrow,
  RecordView,
  schemaJSON,
  schemaOf,
  Spec,
  tag,
  toPlain,
} from "gecode-iris";

const JOBSHOP = `n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
}
`;
const spec = Spec.parse(JOBSHOP);
const data = spec.read("2\n2 0 4 1 3\n0\n");

/** The array view at `field` of `record`. */
function arrayOf(record: RecordView, field: string): ArrayView {
  const value = record[field];
  assert.ok(value instanceof ArrayView);
  return value;
}

/** The record view `value`. */
function recordOf(value: unknown): RecordView {
  assert.ok(value instanceof RecordView);
  return value;
}

test("a record view has its fields as properties, with ints as bigint", () => {
  const root = data.root;
  assert.equal(data.root, root);
  assert.equal(root.n, 2n);
  const jobs = arrayOf(root, "jobs");
  assert.equal(jobs.length, 2);
  const first = recordOf(jobs.at(0));
  assert.equal(first.m, 2n);
  const step = recordOf(arrayOf(first, "steps").at(-1));
  assert.deepEqual([step.machine, step.duration], [1n, 3n]);
  assert.deepEqual(fields(step), ["machine", "duration"]);
  assert.deepEqual(Object.keys(Object.getPrototypeOf(step)), ["machine", "duration"]);
  assert.equal("machine" in step, true);
  assert.equal("x" in step, false);
  assert.equal(step.x, undefined);
  assert.equal(tag(step), null);
});

test("arrays index from either end, iterate and copy", () => {
  const jobs = arrayOf(data.root, "jobs");
  assert.equal(jobs.at(2), undefined);
  assert.equal(jobs.at(-3), undefined);
  assert.equal(recordOf(jobs.at(-1)).m, 0n);
  assert.deepEqual(
    [...jobs].map((job) => recordOf(job).m),
    [2n, 0n],
  );
  assert.deepEqual(jobs.toArray(), data.get(["jobs"]));
  assert.deepEqual(jobs.toArray({ bigint: true }), data.get(["jobs"], { bigint: true }));
  assert.throws(() => jobs.at(0.5), TypeError);
});

test("views are read-only", () => {
  const root = data.root;
  assert.equal(Reflect.set(root, "n", 3n), false);
  assert.equal(Reflect.set(arrayOf(root, "jobs"), "length", 0), false);
  assert.equal(root.n, 2n);
  // @ts-expect-error -- fields are read-only.
  assert.throws(() => (root.n = 3n), TypeError);
  // @ts-expect-error -- views come from a read.
  assert.throws(() => new RecordView(), TypeError);
});

test("absent optional fields are undefined and absent elements null", () => {
  const stations = Spec.parse(
    'stations: [2] {\n  sections until "END" {\n    optional e: "E" int\n    optional f: "F" float\n  }\n}\n',
  ).read("E 4\nEND\nF 1.5\nEND\n");
  const [first, second] = [...arrayOf(stations.root, "stations")].map(recordOf);
  assert.ok(first !== undefined && second !== undefined);
  assert.deepEqual([first.e, first.f, second.e, second.f], [4n, undefined, undefined, 1.5]);
  assert.deepEqual(fields(first), ["e", "f"]);
  assert.equal("e" in first, true);
  assert.deepEqual(toPlain(first), { e: 4 });
});

const COSTS = 'costs: [] choice {\n  "h" => hard {}\n  otherwise => soft { weight: int }\n}';

test("a variant's selected arm is a record view with its tag", () => {
  const read = Spec.parse(COSTS).read("h 5 h");
  const costs = [...arrayOf(read.root, "costs")].map(recordOf);
  assert.deepEqual(costs.map(tag), ["hard", "soft", "hard"]);
  const soft = costs[1];
  assert.ok(soft !== undefined);
  assert.deepEqual([soft.$tag, soft.weight], ["soft", 5n]);
  assert.deepEqual(fields(soft), ["weight"]);
  assert.equal("weight" in soft, true);
  assert.equal("weight" in (costs[0] ?? soft), false);
  assert.deepEqual(toPlain(soft), { $tag: "soft", weight: 5 });
  assert.equal(
    schemaJSON(schemaOf(soft)),
    '{"variant":[["hard",{"record":[]}],["soft",{"record":[["weight","int"]]}]]}',
  );
});

test("matrix views give shape, rows and cells", () => {
  const read = Spec.parse("m: matrix[2, 3] int\nf: matrix[1, 2] float\ne: matrix[0, 2] int").read(
    "1 2 3\n4 5 6\n1.5 -0.0\n",
  );
  const m = read.root.m;
  assert.ok(m instanceof MatrixView);
  assert.deepEqual([m.shape, m.strides, m.length], [[2, 3], [3, 1], 2]);
  assert.deepEqual(m.at(-1), [4n, 5n, 6n]);
  assert.equal(m.at(2), undefined);
  assert.equal(m.cell(1, -1), 6n);
  assert.throws(() => m.cell(2, 0), { name: "RangeError", message: "m[2]: index out of bounds" });
  assert.throws(() => m.cell(0, 3), {
    name: "RangeError",
    message: "m[0][3]: index out of bounds",
  });
  assert.deepEqual(
    [...m],
    [
      [1n, 2n, 3n],
      [4n, 5n, 6n],
    ],
  );
  assert.deepEqual(m.toArray(), [
    [1, 2, 3],
    [4, 5, 6],
  ]);
  const f = read.root.f;
  assert.ok(f instanceof MatrixView);
  assert.ok(Object.is(f.cell(0, 1), -0));
  const e = read.root.e;
  assert.ok(e instanceof MatrixView);
  assert.deepEqual([e.shape, e.length, [...e]], [[0, 2], 0, []]);
});

/** A matrix of `rows` rows of three cells `cell(column)`, read as `type`, and its read. */
function tallMatrix(
  type: string,
  rows: number,
  cell: (column: number) => string,
): { read: Data; m: MatrixView } {
  const row = [0, 1, 2].map(cell).join(" ");
  const read = Spec.parse(`m: matrix[${rows}, 3] ${type}`).read(
    `${Array.from({ length: rows }, () => row).join("\n")}\n`,
  );
  const m = read.root["m"];
  assert.ok(m instanceof MatrixView);
  return { read, m };
}

/** The fastest of three runs of `accesses` row, cell, path and narrowing accesses, in ms. */
function accessTime({ read, m }: { read: Data; m: MatrixView }, narrowed: boolean): number {
  const rows = m.length;
  const times: number[] = [];
  for (let run = 0; run < 3; run++) {
    const started = performance.now();
    for (let index = 0; index < 2000; index++) {
      const r = (index * 7919) % rows;
      const c = index % 3;
      const cell = m.cell(r, c);
      assert.equal(m.at(r)?.[c], cell);
      assert.equal(read.get(["m", r, c], { bigint: true }), cell);
      if (narrowed) {
        assert.equal(narrow(m, [r, c], "int32"), Number(cell));
      }
    }
    times.push(performance.now() - started);
  }
  return Math.min(...times);
}

test("one row or cell of a tall matrix costs about as much as of a short one", () => {
  // Each access once built every row of its matrix, so a cell loop over a
  // large matrix took minutes; with three columns, the rows should not count.
  const wide = "1".repeat(30);
  for (const [type, cell, narrowed] of [
    ["int", String, true],
    ["bigint", () => wide, false],
  ] as const) {
    const short = tallMatrix(type, 4, cell);
    const tall = tallMatrix(type, 20_000, cell);
    assert.equal(tall.m.cell(-1, 2), BigInt(cell(2)));
    const shortTime = accessTime(short, narrowed);
    const tallTime = accessTime(tall, narrowed);
    assert.ok(
      tallTime < 10 * (shortTime + 1) + 500,
      `${type}: ${tallTime} ms for 20000 rows, ${shortTime} ms for 4`,
    );
  }
});

test("schemas describe the read, the spec and each view", () => {
  assert.deepEqual(data.schema, spec.schema);
  assert.equal(
    schemaJSON(spec.schema),
    '{"record":[["n","int"],["jobs",{"array":{"record":[["m","int"],["steps",' +
      '{"array":{"record":[["machine","int"],["duration","int"]]}}]]}}]]}',
  );
  assert.equal(spec.keySchema, null);
  assert.deepEqual(schemaOf(arrayOf(data.root, "jobs")), spec.schema.fields[1]?.[1]);
  const keyed = Spec.parse("instances key name {\n  name: word\n  n: int\n}\n");
  assert.deepEqual(keyed.keySchema, { kind: "string" });
  const decimal = Spec.parse("x: decimal places 2");
  assert.deepEqual(decimal.schema.fields, [["x", { kind: "int", places: 2 }]]);
  assert.equal(decimal.read("1.25").root.x, 125n);
});

test("schemas cannot be changed", () => {
  const read = spec.read("2\n2 0 4 1 3\n0\n");
  const document = read.toCanonicalJSON();
  const variant = Spec.parse(COSTS).read("h 5 h");
  for (const schema of [read.schema, spec.schema, variant.schema]) {
    const nodes: object[] = [];
    const visit = (node: unknown): void => {
      if (typeof node === "object" && node !== null) {
        nodes.push(node);
        Object.values(node).forEach(visit);
      }
    };
    visit(schema);
    assert.ok(nodes.length > 4);
    assert.ok(nodes.every((node) => Object.isFrozen(node)));
  }
  const named = read.schema.fields;
  assert.throws(() => Reflect.apply(Array.prototype.pop, named, []), TypeError);
  assert.equal(Reflect.set(named[0] ?? [], 0, "zzz"), false);
  assert.equal(Reflect.set(read.schema, "kind", "array"), false);
  assert.equal(read.toCanonicalJSON(), document);
  assert.equal(read.root["n"], 2n);
});

test("toPlain copies like the accessors", () => {
  assert.deepEqual(toPlain(data.root), data.toObject());
  assert.deepEqual(toPlain(data.root, { bigint: true }), data.toObject({ bigint: true }));
  const wide = Spec.parse("xs: [1] { v: int }").read("9223372036854775807");
  assert.throws(() => toPlain(wide.root), { name: "NarrowingError", path: ["xs", 0, "v"] });
  assert.throws(() => toPlain(recordOf(arrayOf(wide.root, "xs").at(0))), {
    name: "NarrowingError",
    path: ["xs", 0, "v"],
  });
  assert.throws(() => toPlain(Object.create(RecordView.prototype)), TypeError);
});

test("views stay valid after later reads and the spec's disposal", () => {
  const local = Spec.parse(JOBSHOP);
  const jobs = arrayOf(local.read("1\n1 0 7\n").root, "jobs");
  local.read("2\n0\n0\n");
  local[Symbol.dispose]();
  assert.equal(recordOf(arrayOf(recordOf(jobs.at(0)), "steps").at(0)).duration, 7n);
});

test("a field named like a member of Object is a field", () => {
  const odd = Spec.parse("__proto__: int\nconstructor: word\nhasOwnProperty: int").read("1 a 2");
  const root = odd.root;
  assert.deepEqual([root["__proto__"], root["constructor"], root["hasOwnProperty"]], [1n, "a", 2n]);
  assert.ok(root instanceof RecordView);
  assert.deepEqual(fields(root), ["__proto__", "constructor", "hasOwnProperty"]);
});

test("inspect shows the values of a view", () => {
  assert.equal(
    inspect(data.root, { breakLength: Infinity }),
    "RecordView { n: 2n, jobs: [ RecordView { m: 2n, steps: [Array] }, RecordView { m: 0n, steps: [] } ] }",
  );
  const costs = Spec.parse(COSTS).read("h 5").root.costs;
  assert.equal(
    inspect(costs, { breakLength: Infinity }),
    "[ RecordView { '$tag': 'hard' }, RecordView { '$tag': 'soft', weight: 5n } ]",
  );
  const m = Spec.parse("m: matrix[1, 2] int").read("1 2").root.m;
  assert.equal(inspect(m), "[ [ 1n, 2n ] ]");
  for (const prototype of [
    RecordView.prototype,
    ArrayView.prototype,
    MatrixView.prototype,
    Object.getPrototypeOf(data.root),
  ]) {
    assert.equal(typeof inspect(prototype), "string");
  }
  assert.equal(JSON.stringify(data.root), "{}");
});

test("deep views are lazy", () => {
  // The parser bounds how deep a schema can nest.
  const depth = 200;
  const nested = `x: ${"[1] ".repeat(depth)}int`;
  let view: unknown = Spec.parse(nested).read("7").root.x;
  for (let level = 0; level < depth; level++) {
    assert.ok(view instanceof ArrayView);
    view = view.at(0);
  }
  assert.equal(view, 7n);
});
