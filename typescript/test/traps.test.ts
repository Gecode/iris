// Instance replacement after a trap, and after a replacement that fails. The
// tests force traps through the test build (see fault-injection.ts).
import assert from "node:assert/strict";
import { test, type TestContext } from "node:test";
import type * as Iris from "gecode-iris";
import { activeMemory, glue, iris, MEMORY_THRESHOLD } from "./fault-injection.ts";

const { IrisError, IrisInternalError, Spec } = iris;
const ROW = "n: int\nrow: [n] int\n";
const PAGE_BYTES = 64 * 1024;
const freshBytes = activeMemory().buffer.byteLength;

test("a trap throws IrisInternalError, and a spec parsed before it still reads", () => {
  const spec = Spec.parse(new TextEncoder().encode(ROW), "row.iris");
  const before = activeMemory();
  glue.armTrap();
  assert.throws(
    () => spec.read("2 1 2"),
    (error: unknown) =>
      error instanceof IrisInternalError &&
      !(error instanceof IrisError) &&
      error.name === "IrisInternalError" &&
      error.cause instanceof WebAssembly.RuntimeError,
  );
  assert.notEqual(activeMemory(), before);
  assert.deepEqual(spec.read("2 1 2").get(["row"]), [1, 2]);
  assert.throws(
    () => spec.read("x", "bad.txt"),
    (error: unknown) => error instanceof IrisError && error.specSpan?.origin === "row.iris",
  );
  spec[Symbol.dispose]();
});

test("an exhausted engine stack is a trap, which replaces the instance", () => {
  const spec = Spec.parse(ROW, "row.iris");
  const before = activeMemory();
  glue.armStackOverflow();
  assert.throws(
    () => spec.read("2 1 2"),
    (error: unknown) =>
      error instanceof IrisInternalError &&
      !(error instanceof IrisError) &&
      error.cause instanceof RangeError,
  );
  assert.notEqual(activeMemory(), before);
  assert.deepEqual(spec.read("2 1 2").get(["row"]), [1, 2]);
  glue.armStackOverflow();
  assert.throws(() => Spec.parse(ROW), IrisInternalError);
  assert.deepEqual(Spec.parse(ROW).read("1 5").get(["row"]), [5]);
});

test("a spec parsed from a Buffer parses its own copy again after a trap", () => {
  const text = Buffer.from(ROW);
  const spec = Spec.parse(text);
  text.fill("!");
  glue.armTrap();
  assert.throws(() => spec.read("1 1"), IrisInternalError);
  assert.deepEqual(spec.read("1 3").get(["row"]), [3]);
});

test("a stale spec disposes without freeing into the new instance", (context) => {
  const free = context.mock.method(glue.SpecHandle.prototype, "free");
  const stale = Spec.parse(ROW);
  glue.armTrap();
  assert.throws(() => stale.read("1 1"), IrisInternalError);
  stale[Symbol.dispose]();
  assert.equal(free.mock.callCount(), 0);
  assert.throws(() => stale.read("1 1"), TypeError);
  const current = Spec.parse(ROW);
  assert.deepEqual(current.read("1 4").get(["row"]), [4]);
  current[Symbol.dispose]();
  assert.equal(free.mock.callCount(), 1);
});

test("data read before a trap keeps its values, which never touch the module again", () => {
  const spec = Spec.parse(ROW);
  const data = spec.read("2 1 2");
  const json = data.toCanonicalJSON();
  const before = activeMemory();
  glue.armTrap();
  assert.throws(() => spec.read("1 1"), IrisInternalError);
  assert.notEqual(activeMemory(), before);
  assert.deepEqual(data.get(["row"]), [1, 2]);
  assert.equal(data.toCanonicalJSON(), json);
  assert.deepEqual(spec.read("2 3 4").get(["row"]), [3, 4]);
});

test("a trap while parsing leaves the module usable", () => {
  const spec = Spec.parse(ROW);
  glue.armTrap();
  assert.throws(() => Spec.parse(ROW), IrisInternalError);
  assert.deepEqual(spec.read("1 2").get(["row"]), [2]);
  assert.deepEqual(Spec.parse(ROW).read("1 3").get(["row"]), [3]);
});

for (const [operation, run] of [
  ["parsing", () => Spec.parse(ROW)],
  ["disposing", (spec: Iris.Spec) => spec[Symbol.dispose]()],
] as const) {
  test(`${operation} past the memory threshold leaves a fresh instance`, () => {
    const spec = Spec.parse(ROW);
    growPastThreshold();
    run(spec);
    assert.equal(activeMemory().buffer.byteLength, freshBytes);
  });
}

test("a failed replacement after a read keeps the read's result", (context) => {
  const spec = Spec.parse(ROW);
  growPastThreshold();
  const instantiation = failInstantiation(context);
  assert.deepEqual(spec.read("1 5").get(["row"]), [5]);
  instantiation.mock.restore();
  assertRecovered(spec);
});

test("a failed replacement after a read keeps the read's IrisError", (context) => {
  const spec = Spec.parse(ROW);
  growPastThreshold();
  const instantiation = failInstantiation(context);
  assert.throws(() => spec.read("x"), IrisError);
  instantiation.mock.restore();
  assertRecovered(spec);
});

test("a failed replacement after a trap keeps the IrisInternalError", (context) => {
  const spec = Spec.parse(ROW);
  growPastThreshold();
  const instantiation = failInstantiation(context);
  glue.armTrap();
  assert.throws(
    () => spec.read("1 1"),
    (error: unknown) =>
      error instanceof IrisInternalError && error.cause instanceof WebAssembly.RuntimeError,
  );
  instantiation.mock.restore();
  assertRecovered(spec);
});

test("a pending replacement is retried before the next call, which reports its failure", (context) => {
  const spec = Spec.parse(ROW);
  glue.armTrap();
  const instantiation = failInstantiation(context);
  assert.throws(() => spec.read("1 1"), IrisInternalError);
  assert.throws(() => spec.read("1 1"), /no instance for the test/);
  assert.throws(() => Spec.parse(ROW), /no instance for the test/);
  instantiation.mock.restore();
  assertRecovered(spec);
});

/** Checks that the next call replaces the instance and that `spec` reads in it. */
function assertRecovered(spec: Iris.Spec): void {
  assert.deepEqual(spec.read("1 6").get(["row"]), [6]);
  assert.equal(activeMemory().buffer.byteLength, freshBytes);
}

/** Grows the live instance's memory past the threshold without a read. */
function growPastThreshold(): void {
  const memory = activeMemory();
  memory.grow(Math.floor((MEMORY_THRESHOLD - memory.buffer.byteLength) / PAGE_BYTES) + 1);
  assert.ok(memory.buffer.byteLength > MEMORY_THRESHOLD);
}

/** Makes every instantiation throw until the test ends or the mock is restored. */
function failInstantiation(context: TestContext) {
  return context.mock.method(WebAssembly, "Instance", () => {
    throw new Error("no instance for the test");
  });
}
