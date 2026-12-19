// Bulk access: columns, typed arrays and checked narrowing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { ArrayView, MatrixView, NarrowingError, narrow, RecordView, Spec } from "gecode-iris";

const EXAMPLES = new URL("../../conformance/cases/1.0/spec-examples/", import.meta.url);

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
/** Three jobs, the second without steps. */
const ragged = spec.read("3\n2 0 4 1 300\n0\n1 0 70000\n");
const square = spec.read("2\n2 0 4 1 3\n2 1 2 0 5\n");

/** The array view at `field` of `record`. */
function arrayOf(record: RecordView, field: string): ArrayView {
  const value = record[field];
  assert.ok(value instanceof ArrayView);
  return value;
}

/** The matrix view at `field` of `record`. */
function matrixOf(record: RecordView, field: string): MatrixView {
  const value = record[field];
  assert.ok(value instanceof MatrixView);
  return value;
}

/** The record view at `field` of `record`. */
function recordOf(record: RecordView, field: string): RecordView {
  const value = record[field];
  assert.ok(value instanceof RecordView);
  return value;
}

/** The NarrowingError that `convert` throws. */
function narrowingOf(convert: () => unknown): NarrowingError {
  let thrown: unknown;
  try {
    convert();
  } catch (error) {
    thrown = error;
  }
  assert.ok(thrown instanceof NarrowingError, `expected a NarrowingError, got ${String(thrown)}`);
  return thrown;
}

/** The record view `value`. */
function recordView(value: unknown): RecordView {
  assert.ok(value instanceof RecordView);
  return value;
}

test("a ragged column has offsets and no shape", () => {
  const column = ragged.column(["jobs", "steps", "duration"]);
  assert.deepEqual(column.names, ["jobs", "steps", "duration"]);
  assert.deepEqual([column.kind, column.places, column.rank, column.length], ["int", null, 2, 3]);
  assert.deepEqual(column.offsets, [Uint32Array.of(0, 2, 2, 3)]);
  assert.deepEqual([column.shape, column.strides, column.mask], [null, null, null]);
  assert.deepEqual(column.values, BigInt64Array.of(4n, 300n, 70000n));
  assert.deepEqual(column.toArray(), ragged.project(["jobs", "steps", "duration"]));
  assert.deepEqual(column.toArray({ bigint: true }), [[4n, 300n], [], [70000n]]);
});

test("a rectangular column has a shape and strides", () => {
  const column = square.column(["jobs", "steps", "machine"]);
  assert.deepEqual(
    [column.shape, column.strides],
    [
      [2, 2],
      [2, 1],
    ],
  );
  assert.deepEqual(column.offsets, [Uint32Array.of(0, 2, 4)]);
  assert.deepEqual(column.values, BigInt64Array.of(0n, 1n, 1n, 0n));
  const outer = square.column(["jobs", "m"]);
  assert.deepEqual([outer.rank, outer.offsets, outer.shape, outer.strides], [1, [], [2], [1]]);
});

test("an array gathers a column of its elements", () => {
  const jobs = arrayOf(ragged.root, "jobs");
  assert.deepEqual(jobs.column(["m"]).values, BigInt64Array.of(2n, 0n, 1n));
  const first = recordView(jobs.at(0));
  assert.deepEqual(arrayOf(first, "steps").column(["duration"]).toArray(), [4, 300]);
  const plain = Spec.parse("xs: [3] int").read("1 2 3");
  assert.deepEqual(arrayOf(plain.root, "xs").column().toArray(), [1, 2, 3]);
});

test("a column must reach scalars beneath an array", () => {
  const cases: [string[], string, RegExp][] = [
    [["jobs", "steps"], "TypeError", /ends at a record/],
    [["n"], "TypeError", /passes no array/],
    [["jobs", "x"], "RangeError", /no such field 'x'/],
    [[], "TypeError", /ends at a record/],
  ];
  for (const [names, name, message] of cases) {
    assert.throws(() => ragged.column(names), { name, message });
  }
  // @ts-expect-error -- the names are an array.
  assert.throws(() => ragged.column("jobs"), TypeError);
});

test("optional and matrix layers have no column", () => {
  const data = Spec.parse("grids: [1] { cells: matrix[1, 2] int }").read("1 2");
  assert.throws(() => data.column(["grids", "cells"]), { name: "TypeError", message: /project/ });
  const arms = Spec.parse(
    'xs: [2] choice {\n  "a" => a { v: int }\n  otherwise => b { w: int }\n}',
  ).read("a 1 2");
  assert.throws(() => arms.column(["xs", "v"]), {
    name: "RangeError",
    message: /several arms/,
  });
});

const STATIONS =
  'stations: [3] {\n  sections until "END" {\n    optional e: "E" int\n    optional f: "F" float\n  }\n}\n';
const stations = Spec.parse(STATIONS).read("E 4\nF 1.5\nEND\nEND\nE 6\nEND\n");

test("absent leaves are masked and need a fill", () => {
  const column = stations.column(["stations", "e"]);
  assert.deepEqual(column.mask, Uint8Array.of(1, 0, 1));
  assert.deepEqual(column.values, BigInt64Array.of(4n, 0n, 6n));
  assert.deepEqual(column.toArray(), [4, null, 6]);
  assert.throws(() => column.toTypedArray(), {
    name: "RangeError",
    message: "stations[1].e: the value is absent; pass fill to replace absent values",
  });
  assert.deepEqual(column.toTypedArray("int8", { fill: -1 }), Int8Array.of(4, -1, 6));
  assert.deepEqual(column.toTypedArray(undefined, { fill: -1n }), BigInt64Array.of(4n, -1n, 6n));
  assert.throws(() => column.toTypedArray("uint8", { fill: -1 }), {
    name: "RangeError",
    message: "fill -1 does not fit uint8",
  });
  const floats = stations.column(["stations", "f"]).toTypedArray(undefined, { fill: Number.NaN });
  assert.equal(floats[0], 1.5);
  assert.ok(Number.isNaN(floats[1]) && Number.isNaN(floats[2]));
});

test("each leaf kind has its array", () => {
  const data = Spec.parse(
    "items: [3] {\n  name: word\n  x: float\n  ok = x > 0.0\n  big: bigint\n}\n",
  ).read("a 1.5 5 bb -1 6 ccc 2 7");
  assert.deepEqual(data.column(["items", "name"]).values, ["a", "bb", "ccc"]);
  assert.deepEqual(data.column(["items", "x"]).toTypedArray(), Float64Array.of(1.5, -1, 2));
  assert.deepEqual(data.column(["items", "ok"]).values, Uint8Array.of(1, 0, 1));
  assert.deepEqual(data.column(["items", "ok"]).toArray(), [true, false, true]);
  const big = data.column(["items", "big"]);
  assert.equal(big.kind, "bigint");
  assert.deepEqual(big.values, [5n, 6n, 7n]);
  assert.deepEqual(big.toTypedArray(), BigInt64Array.of(5n, 6n, 7n));
  assert.deepEqual(big.toTypedArray("uint8"), Uint8Array.of(5, 6, 7));
  assert.deepEqual(big.toTypedArray("number"), Float64Array.of(5, 6, 7));
  assert.throws(() => data.column(["items", "x"]).toTypedArray("int64"), {
    name: "TypeError",
    message: /ints and bigints only/,
  });
  assert.throws(() => data.column(["items", "name"]).toTypedArray(), TypeError);
  // @ts-expect-error -- float32 is no narrowing target.
  assert.throws(() => big.toTypedArray("float32"), { name: "TypeError", message: /float32/ });
});

test("narrowing stops at the first misfit", () => {
  const column = ragged.column(["jobs", "steps", "duration"]);
  assert.deepEqual(column.toTypedArray("int32"), Int32Array.of(4, 300, 70000));
  const cases: [Parameters<typeof column.toTypedArray>[0], (string | number)[], bigint][] = [
    ["int8", ["jobs", 0, "steps", 1, "duration"], 300n],
    ["int16", ["jobs", 2, "steps", 0, "duration"], 70000n],
    ["uint8", ["jobs", 0, "steps", 1, "duration"], 300n],
  ];
  for (const [target, path, value] of cases) {
    const error = narrowingOf(() => column.toTypedArray(target));
    assert.deepEqual([error.path, error.value, error.target], [path, value, target]);
    assert.ok(error instanceof RangeError);
  }
  assert.deepEqual([narrowingOf(() => column.toTypedArray("int8")).min], [-128n]);
});

test("narrow checks one int", () => {
  const jobs = arrayOf(ragged.root, "jobs");
  const third = recordView(jobs.at(2));
  assert.equal(narrow(ragged.root, ["jobs", 0, "steps", 1, "duration"], "int16"), 300);
  assert.equal(narrow(third, ["steps", 0, "duration"], "int32"), 70000);
  assert.equal(narrow(third, ["steps", 0, "duration"], "int64"), 70000n);
  assert.equal(narrow(ragged.root, "n", "number"), 3);
  const error = narrowingOf(() => narrow(arrayOf(third, "steps"), [0, "duration"], "int16"));
  assert.deepEqual(error.path, ["jobs", 2, "steps", 0, "duration"]);
  assert.equal(
    error.message,
    "jobs[2].steps[0].duration: 70000 does not fit int16 (-32768 to 32767)",
  );
  assert.throws(() => narrow(ragged.root, "jobs", "int8"), {
    name: "TypeError",
    message: /ints and bigints only/,
  });
  // @ts-expect-error -- float32 is no narrowing target.
  assert.throws(() => narrow(ragged.root, "n", "float32"), {
    name: "TypeError",
    message: /float32/,
  });
});

test("WCNF weights narrow to int64 but top does not", () => {
  const dir = new URL("formats--format-wcnf/", EXAMPLES);
  const data = Spec.parse(readFileSync(new URL("spec.iris", dir))).read(
    readFileSync(new URL("input.bin", dir)),
  );
  const formula = recordOf(data.root, "formula");
  const weights = arrayOf(formula, "clauses").column(["weight"]);
  assert.equal(weights.kind, "bigint");
  assert.deepEqual(weights.values, [2n ** 63n - 1n, 2n ** 63n - 1n]);
  assert.deepEqual(weights.toTypedArray("int64"), BigInt64Array.of(2n ** 63n - 1n, 2n ** 63n - 1n));
  assert.equal(narrow(data.root, ["formula", "clauses", 0, "weight"], "int64"), 2n ** 63n - 1n);
  const error = narrowingOf(() => narrow(data.root, ["formula", "top"], "int64"));
  assert.deepEqual([error.path, error.value], [["formula", "top"], 2n ** 64n - 1n]);
  assert.equal(narrow(formula, "top", "uint64"), 2n ** 64n - 1n);
});

const MATRICES = `m: matrix[2, 3] int
f: matrix[2, 2] float
rows: matrix[0, 3] int
columns: matrix[3, 0] float
b: matrix[1, 2] bigint
`;
const matrices = Spec.parse(MATRICES).read("1 2 3\n4 5 6\n1.5 2 3 4\n5 18446744073709551615\n");

test("matrices give typed arrays with their shape, empty dimensions included", () => {
  const m = matrixOf(matrices.root, "m");
  assert.deepEqual(
    [m.shape, m.strides],
    [
      [2, 3],
      [3, 1],
    ],
  );
  assert.deepEqual(m.toTypedArray(), BigInt64Array.of(1n, 2n, 3n, 4n, 5n, 6n));
  assert.deepEqual(m.toTypedArray("int8"), Int8Array.of(1, 2, 3, 4, 5, 6));
  assert.deepEqual(m.toArray(), [
    [1, 2, 3],
    [4, 5, 6],
  ]);
  const f = matrixOf(matrices.root, "f");
  assert.deepEqual(f.toTypedArray(), Float64Array.of(1.5, 2, 3, 4));
  const rows = matrixOf(matrices.root, "rows");
  assert.deepEqual([rows.shape, rows.length, rows.toTypedArray().length], [[0, 3], 0, 0]);
  const columns = matrixOf(matrices.root, "columns");
  assert.deepEqual([columns.shape, columns.length, [...columns]], [[3, 0], 3, [[], [], []]]);
  const b = matrixOf(matrices.root, "b");
  assert.deepEqual(b.toTypedArray("uint64"), BigUint64Array.of(5n, 2n ** 64n - 1n));
});

test("matrix narrowing names the cell", () => {
  const b = matrixOf(matrices.root, "b");
  const error = narrowingOf(() => b.toTypedArray("int64"));
  assert.deepEqual(error.path, ["b", 0, 1]);
  assert.deepEqual(narrowingOf(() => b.toTypedArray()).path, ["b", 0, 1]);
  assert.deepEqual(narrowingOf(() => b.toArray()).path, ["b", 0, 1]);
});

const LONG = "9".repeat(5000);
const LONG_VALUE = 10n ** 5000n - 1n;
const SHOWN = "99999999999999999999…99999999999999999999 (5000 digits)";
const long = Spec.parse("xs: [2] bigint\nm: matrix[1, 2] bigint\n").read(`1 -${LONG}\n2 ${LONG}\n`);

test("a long misfit is abbreviated in the message and exact in the error", () => {
  let error = narrowingOf(() => narrow(long.root, ["xs", 1], "int64"));
  assert.deepEqual([error.path, error.value], [["xs", 1], -LONG_VALUE]);
  assert.ok(error.message.startsWith(`xs[1]: -${SHOWN} does not fit int64 (`));
  error = narrowingOf(() => narrow(long.root, ["m", 0, 1], "uint8"));
  assert.equal(error.message, `m[0][1]: ${SHOWN} does not fit uint8 (0 to 255)`);
  error = narrowingOf(() => long.column(["xs"]).toTypedArray("int64"));
  assert.deepEqual([error.path, error.value], [["xs", 1], -LONG_VALUE]);
  error = narrowingOf(() => long.get(["xs"]));
  assert.equal(
    error.message,
    `xs[1]: -${SHOWN} does not fit number (-9007199254740991 to 9007199254740991)`,
  );
});

test("copies name the path of the first misfit", () => {
  const wide = Spec.parse("jobs: [2] { d: [2] int }").read("1 2 3 9223372036854775807");
  for (const copy of [
    () => wide.toObject(),
    () => wide.get(["jobs"]),
    () => wide.project(["jobs", "d"]),
    () => wide.column(["jobs", "d"]).toArray(),
  ]) {
    assert.deepEqual(narrowingOf(copy).path, ["jobs", 1, "d", 1]);
  }
  assert.deepEqual(narrowingOf(() => wide.get(["jobs", 1, "d"])).path, ["jobs", 1, "d", 1]);
});

test("a column outlives its data and owns its arrays", () => {
  const column = Spec.parse("xs: [2] int").read("1 2").column(["xs"]);
  const values = column.values;
  assert.ok(values instanceof BigInt64Array);
  values[0] = 9n;
  assert.deepEqual(column.values, BigInt64Array.of(9n, 2n));
  assert.deepEqual(Spec.parse("xs: [2] int").read("1 2").column(["xs"]).toArray(), [1, 2]);
});
