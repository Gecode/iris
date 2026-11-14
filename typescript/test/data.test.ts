import assert from "node:assert/strict";
import { once } from "node:events";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { Worker } from "node:worker_threads";
import { Data, Spec } from "gecode-iris";
import { SpecHandle } from "../wasm/iris_js.js";

const SPEC = `
n: int  safe[2]: int  unsafe[2]: int  bounds[2]: int
f[2]: float  s[2]: word
repeat 2 { k: int  x[k]: int }
e[2][0]: int
`;
const INPUT = `
3
9007199254740991 -9007199254740991
9007199254740992 -9007199254740992
-9223372036854775808 9223372036854775807
0.5 1e300
hé ✓
2 1 2
0
`;
const data = Spec.parse(SPEC).read(INPUT);
const MIN_I64 = -(2n ** 63n);
const MAX_I64 = 2n ** 63n - 1n;

test("lists entries in definition order with value type and depth", () => {
  assert.deepEqual(
    data.entries.map(({ name, valueType, depth }) => `${name}:${valueType}:${depth}`),
    [
      "n:int:0",
      "safe:int:1",
      "unsafe:int:1",
      "bounds:int:1",
      "f:float:1",
      "s:string:1",
      "k:int:1",
      "x:int:2",
      "e:int:2",
    ],
  );
  assert.ok(Object.isFrozen(data.entries));
  assert.ok(Object.isFrozen(data.entries[0]));
  assert.deepEqual(data.entry("x"), { name: "x", valueType: "int", depth: 2 });
  assert.equal(data.entry("missing"), undefined);
  assert.equal(data.has("x"), true);
  assert.equal(data.has("missing"), false);
});

test("reads scalars and rows", () => {
  assert.equal(data.int("n"), 3);
  assert.equal(data.bigInt("n"), 3n);
  assert.equal(data.float("f", [1]), 1e300);
  assert.equal(data.string("s", [0]), "hé");
  assert.equal(data.int("x", [0, 1]), 2);
  assert.deepEqual(data.floats("f"), [0.5, 1e300]);
  assert.deepEqual(data.strings("s"), ["hé", "✓"]);
  assert.deepEqual(data.ints("x", [0]), [1, 2]);
  assert.deepEqual(data.ints("x", [1]), []);
});

test("reports sizes of arrays and ragged rows", () => {
  assert.equal(data.size("x"), 2);
  assert.equal(data.size("x", [0]), 2);
  assert.equal(data.size("x", [1]), 0);
  assert.equal(data.size("e", [1]), 0);
});

test("copies values, including ragged and empty arrays", () => {
  assert.deepEqual(data.value("x"), [[1, 2], []]);
  assert.deepEqual(data.value("e"), [[], []]);
  assert.deepEqual(data.value("x", [0]), [1, 2]);
  assert.equal(data.value("n"), 3);
  const row = data.ints("x", [0]);
  row[0] = 99;
  assert.deepEqual(data.ints("x", [0]), [1, 2]);
  const object = Spec.parse("n: int  a[n]: float  w: word").read("2 0.5 -1 hi").toObject();
  assert.deepEqual(object, { n: 2, a: [0.5, -1], w: "hi" });
  assert.deepEqual(Object.keys(object), ["n", "a", "w"]);
});

test("keeps a leading U+FEFF in strings", () => {
  const scalar = Spec.parse("w: word").read("\uFEFFhello");
  assert.equal(scalar.string("w"), "\uFEFFhello");
  assert.equal(scalar.value("w"), "\uFEFFhello");
  assert.deepEqual(scalar.toObject(), { w: "\uFEFFhello" });
  const row = Spec.parse("s[2]: word").read("\uFEFFa \uFEFFb");
  assert.deepEqual(row.strings("s"), ["\uFEFFa", "\uFEFFb"]);
  assert.deepEqual(row.value("s"), ["\uFEFFa", "\uFEFFb"]);
});

test("copies values deeper than the call stack", () => {
  const depth = 16384;
  const deep = Spec.parse(`a${"[1]".repeat(depth)}: int`).read("7");
  for (const value of [deep.value("a"), deep.value("a", [], { bigint: true }), deep.toObject().a]) {
    let level = 0;
    let current = value;
    while (Array.isArray(current)) {
      assert.equal(current.length, 1);
      current = current[0];
      level++;
    }
    assert.equal(level, depth);
    assert.ok(current === 7 || current === 7n);
  }
  assert.equal(
    deep
      .value(
        "a",
        Array.from({ length: depth - 1 }, () => 0),
      )
      .toString(),
    "7",
  );
});

// The language bounds neither the number of array dimensions (Specification
// §5.12) nor their cost when none is zero (§10.2), so the reader accepts an
// array of any depth. A Worker cannot start with the 64 KiB stack of the
// Python test, since Node's own start-up needs more than 0.25 MiB, so this one
// gets 0.5 MiB and first checks that a plain recursion as deep as the array
// overflows it.
const SMALL_STACK_WORKER = `
const { parentPort, workerData } = require("node:worker_threads");
const { deep } = workerData;
function recurse(levels) {
  return levels === 0 ? 0 : 1 + recurse(levels - 1);
}
let recursionOverflows = false;
try {
  recurse(deep);
} catch (error) {
  recursionOverflows = error instanceof RangeError;
}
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
  const nested = "[1]".repeat(deep);
  const data = Spec.parse("x" + nested + ":int  repeat 2 { k:int  ragged[k]" + nested + ":int }")
    .read("7  1 8  2 9 10");
  const ragged = data.value("ragged");
  parentPort.postMessage({
    recursionOverflows,
    leaves: [
      innermost(data.value("x"), deep),
      innermost(data.value("x", [], { bigint: true }), deep),
      innermost(data.toObject().x, deep),
      ...ragged.flat().map((row) => innermost(row, deep)),
    ],
  });
});
`;

test("copies values of any depth on a small stack", async () => {
  const worker = new Worker(SMALL_STACK_WORKER, {
    eval: true,
    workerData: { deep: 10_000, entry: import.meta.resolve("gecode-iris") },
    resourceLimits: { stackSizeMb: 0.5 },
  });
  const [message]: unknown[] = await once(worker, "message");
  await worker.terminate();
  assert.deepEqual(message, { recursionOverflows: true, leaves: [7, 7n, 7, 8, 9, 10] });
});

test("returns number only within the safe integer range", () => {
  assert.deepEqual(data.ints("safe"), [Number.MAX_SAFE_INTEGER, Number.MIN_SAFE_INTEGER]);
  assert.equal(data.int("safe", [0]), Number.MAX_SAFE_INTEGER);
  assert.throws(() => data.int("unsafe", [0]), RangeError);
  assert.throws(() => data.int("unsafe", [1]), RangeError);
  assert.throws(() => data.ints("unsafe"), RangeError);
  assert.throws(() => data.value("unsafe"), RangeError);
  assert.throws(() => data.toObject(), RangeError);
});

test("returns exact bigint values at the 64-bit bounds", () => {
  assert.equal(data.bigInt("bounds", [0]), MIN_I64);
  assert.equal(data.bigInt("bounds", [1]), MAX_I64);
  const row = data.bigInts("bounds");
  assert.ok(row instanceof BigInt64Array);
  assert.deepEqual([...row], [MIN_I64, MAX_I64]);
  row[0] = 0n;
  assert.equal(data.bigInt("bounds", [0]), MIN_I64);
  assert.deepEqual(data.value("bounds", [], { bigint: true }), [MIN_I64, MAX_I64]);
  assert.deepEqual(data.value("unsafe", undefined, { bigint: true }), [2n ** 53n, -(2n ** 53n)]);
  assert.deepEqual(data.value("f", [], { bigint: true }), [0.5, 1e300]);
  assert.equal(data.toObject({ bigint: true })["n"], 3n);
});

test("throws RangeError for unknown entries and indices out of bounds", () => {
  assert.throws(() => data.int("missing"), {
    name: "RangeError",
    message: "unknown entry 'missing'",
  });
  assert.throws(() => data.ints("x", [2]), {
    name: "RangeError",
    message: "entry 'x' at path [2]: path index out of bounds",
  });
  assert.throws(() => data.int("x", [1, 0]), RangeError);
  assert.throws(() => data.value("x", [-1]), RangeError);
});

test("throws TypeError for the wrong value type or depth", () => {
  assert.throws(() => data.int("x"), {
    name: "TypeError",
    message: "entry 'x': expected a scalar",
  });
  assert.throws(() => data.ints("n"), {
    name: "TypeError",
    message: "entry 'n': expected an array",
  });
  assert.throws(() => data.ints("x"), TypeError);
  assert.throws(() => data.float("n"), {
    name: "TypeError",
    message: "entry 'n': expected float leaves",
  });
  assert.throws(() => data.strings("f"), TypeError);
  assert.throws(() => data.size("n"), TypeError);
  assert.throws(() => data.value("x", [0.5]), TypeError);
  assert.throws(() => data.int("n", [0]), TypeError);
});

test("renders the canonical JSON and dzn bytes", () => {
  const format = new URL("../../formats/sudoku/cases/four-by-four/", import.meta.url);
  const sudoku = Spec.parse(readFileSync(new URL("spec.iris", format)), "spec.iris").read(
    readFileSync(new URL("input.txt", format)),
    "input.txt",
  );
  assert.equal(sudoku.toJSON(), readFileSync(new URL("expected.json", format), "utf8"));
  const ragged = new URL("../../conformance/cases/0.1/dzn/output-1/", import.meta.url);
  const dzn = Spec.parse(readFileSync(new URL("spec.iris", ragged))).read(
    readFileSync(new URL("input.txt", ragged)),
  );
  assert.equal(dzn.toDzn(), readFileSync(new URL("expected.dzn", ragged), "utf8"));
  assert.match(data.toJSON(), /"value":\[-9223372036854775808,9223372036854775807\]/);
});

/**
 * Data whose one entry has `name`, which no read can give: the transfer bytes
 * of a read of `abc`, with the name's three bytes replaced. Data's constructor
 * from transfer bytes is internal and absent from the declarations.
 */
function renamed(name: string): Data {
  const encoder = new TextEncoder();
  const bytes = SpecHandle.parse(encoder.encode("abc: int"), "<string>").read(
    encoder.encode("1"),
    "<input>",
    [],
  );
  const at = bytes.findIndex((_, i) => String.fromCharCode(...bytes.subarray(i, i + 3)) === "abc");
  bytes.set(encoder.encode(name), at);
  assert.ok(hasFromTransfer(Data));
  return Data.fromTransfer(bytes);
}

function hasFromTransfer(value: unknown): value is { fromTransfer(buffer: Uint8Array): Data } {
  return typeof value === "function" && typeof Reflect.get(value, "fromTransfer") === "function";
}

test("quotes a name dzn can quote and throws for one it cannot", () => {
  assert.equal(renamed("a b").toDzn(), "'a b' = 1;\n");
  assert.throws(() => renamed("a'b").toDzn(), {
    message:
      'entry name "a\'b" has no dzn form: a quoted name must be nonempty and contain no ' +
      "apostrophe, line feed, carriage return, or NUL",
  });
});
