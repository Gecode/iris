// Resource limits: work budgets and cancellation at entry.
import assert from "node:assert/strict";
import { test } from "node:test";
import { IrisError, ResourceStop, Spec, type ReadOptions } from "gecode-iris";

const RECORDS = "n: int\nxs: [n] { a: int, b: int }";
const INPUT = `200${Array.from({ length: 200 }, (_, value) => ` ${value} ${value}`).join("")}`;
const SHOPS = 'instances 3 {\n  n: line int\n  check n > 0 "empty"\n}\n';
const SHOP_INPUT = "1\n0\n2\n";

/** Each operation that takes limits, on an input it can read. */
function operations(): Record<string, (options: ReadOptions) => unknown> {
  const records = Spec.parse(RECORDS);
  const shops = Spec.parse(SHOPS);
  return {
    read: (options) => records.read(INPUT, "<input>", options),
    dzn: (options) => records.dzn(INPUT, "<input>", options),
    readAll: (options) => shops.readAll("1\n2\n3\n", "<input>", options),
    catalog: (options) => shops.catalog(SHOP_INPUT, "<input>", options),
  };
}

/** The ResourceStop that `run` throws. */
function stopOf(run: () => unknown): ResourceStop {
  let thrown: unknown;
  try {
    run();
  } catch (error) {
    thrown = error;
  }
  assert.ok(thrown instanceof ResourceStop, `expected a ResourceStop, got ${String(thrown)}`);
  return thrown;
}

test("a work budget stops each operation", () => {
  for (const [name, run] of Object.entries(operations())) {
    assert.notEqual(run({}), undefined, name);
    const stop = stopOf(() => run({ maxWork: 1 }));
    assert.equal(stop.reason, "work", name);
    assert.equal(stop.name, "ResourceStop");
    assert.ok(!(stop instanceof IrisError));
    assert.notEqual(run({ maxWork: 2n ** 64n - 1n }), undefined, name);
  }
});

test("an aborted signal stops each operation before it starts", () => {
  const controller = new AbortController();
  controller.abort();
  for (const [name, run] of Object.entries(operations())) {
    assert.notEqual(run({ signal: new AbortController().signal }), undefined, name);
    const stop = stopOf(() => run({ signal: controller.signal }));
    assert.equal(stop.reason, "cancelled", name);
  }
  assert.equal(
    stopOf(() => operations().read?.({ signal: AbortSignal.abort() })).reason,
    "cancelled",
  );
  // @ts-expect-error -- a signal is an AbortSignal.
  assert.throws(() => Spec.parse(RECORDS).read(INPUT, "<input>", { signal: {} }), TypeError);
});

/** The smallest budget with which `run` completes. */
function leastWork(run: (budget: number) => unknown): number {
  let [low, high] = [0, 1];
  for (;;) {
    try {
      run(high);
      break;
    } catch (error) {
      assert.ok(error instanceof ResourceStop);
      [low, high] = [high, high * 2];
    }
  }
  while (low + 1 < high) {
    const middle = Math.floor((low + high) / 2);
    try {
      run(middle);
      high = middle;
    } catch (error) {
      assert.ok(error instanceof ResourceStop);
      low = middle;
    }
  }
  return high;
}

test("rendering dzn spends more than the read alone", () => {
  const spec = Spec.parse(RECORDS);
  const read = leastWork((maxWork) => spec.read(INPUT, "<input>", { maxWork }));
  const dzn = leastWork((maxWork) => spec.dzn(INPUT, "<input>", { maxWork }));
  assert.ok(dzn > read, `${dzn} > ${read}`);
  assert.equal(spec.dzn(INPUT, "<input>", { maxWork: dzn }), spec.dzn(INPUT));
});

test("a budget also counts discarded instances", () => {
  const spec = Spec.parse(SHOPS);
  const catalog = spec.catalog(SHOP_INPUT);
  assert.deepEqual(
    [...catalog].map((entry) => entry.rejection !== null),
    [false, true, false],
  );
  const budget = leastWork((maxWork) => spec.catalog(SHOP_INPUT, "<input>", { maxWork }));
  assert.equal(
    stopOf(() => spec.catalog(SHOP_INPUT, "<input>", { maxWork: budget - 1 })).reason,
    "work",
  );
  assert.equal(
    spec.catalog(SHOP_INPUT, "<input>", { maxWork: budget }).toCanonicalJSON(),
    catalog.toCanonicalJSON(),
  );
});

test("a budget is a nonnegative integer within 64 bits", () => {
  const spec = Spec.parse(RECORDS);
  const cases: [unknown, typeof TypeError | typeof RangeError][] = [
    [-1, RangeError],
    [-1n, RangeError],
    [2n ** 64n, RangeError],
    [1.5, TypeError],
    [2 ** 64, TypeError],
    ["10", TypeError],
    [true, TypeError],
  ];
  for (const [maxWork, error] of cases) {
    // @ts-expect-error -- each budget breaks the type or the range.
    assert.throws(() => spec.read(INPUT, "<input>", { maxWork }), error, String(maxWork));
  }
  assert.equal(stopOf(() => spec.read(INPUT, "<input>", { maxWork: 0 })).reason, "work");
});
