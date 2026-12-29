import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { IrisError, NarrowingError, ResourceStop, Spec } from "gecode-iris";

const CASES = new URL("../../conformance/cases/1.0/spec-examples/", import.meta.url);
const OPENING = new URL("README--opening-jobshop/", CASES);
const MACHINE = new URL("cases--opening-machine/", CASES);

function irisError(operation: () => unknown): IrisError {
  try {
    operation();
  } catch (error) {
    assert.ok(error instanceof IrisError, `expected IrisError, got ${String(error)}`);
    return error;
  }
  throw new Error("expected an IrisError");
}

const opening = Spec.parse(readFileSync(new URL("spec.iris", OPENING)), "spec.iris");

test("a spec error has a spec span and no input span", () => {
  const error = irisError(() => Spec.parse("n: int\nx: nope", "bad.iris"));
  assert.ok(error instanceof Error);
  assert.equal(error.name, "IrisError");
  assert.equal(error.code, "E-SOURCE-NAME");
  assert.equal(error.message, "unknown reader");
  assert.deepEqual(error.specSpan, { origin: "bad.iris", start: 10, end: 14, line: 2, column: 4 });
  assert.equal(error.inputSpan, null);
  assert.equal(error.path, null);
  assert.equal(error.instance, null);
  assert.deepEqual(error.context, []);
  assert.equal(error.callSite, null);
  assert.equal(error.diagnostic, "bad.iris:2:4: unknown reader");
  assert.equal(JSON.parse(error.toCanonicalJSON()).spec_span.origin, "bad.iris");
});

test("a read error has both spans, the value's path and the case's document", () => {
  const error = irisError(() =>
    opening.read(readFileSync(new URL("input.bin", MACHINE)), "input.bin"),
  );
  assert.equal(error.code, "E-INPUT-BOUNDS");
  assert.deepEqual(error.inputSpan, { origin: "input.bin", start: 8, end: 9, line: 2, column: 7 });
  assert.deepEqual(error.specSpan, {
    origin: "spec.iris",
    start: 61,
    end: 66,
    line: 5,
    column: 14,
  });
  assert.deepEqual(error.path, ["jobs", 0, "steps", 1, "machine"]);
  assert.ok(Object.isFrozen(error.path));
  assert.ok(Object.isFrozen(error.inputSpan));
  const expected = JSON.parse(readFileSync(new URL("error.json", MACHINE), "utf8"));
  const actual = JSON.parse(error.toCanonicalJSON());
  // The case leaves the message and the origins open, as the Specification does.
  assert.equal(actual.input_span.origin, "input.bin");
  assert.equal(actual.spec_span.origin, "spec.iris");
  actual.input_span.origin = null;
  actual.spec_span.origin = null;
  assert.deepEqual({ ...actual, message: "" }, expected);
  assert.equal(
    error.diagnostic,
    [
      "input.bin:2:7: integer outside the declared range",
      "     2 | 2 0 4 2 3",
      "       |       ^",
      "spec: spec.iris:5",
    ].join("\n"),
  );
});

test("a failed check names the value it rejects", () => {
  const error = irisError(() => opening.read("1\n2 0 4 0 3\n"));
  assert.equal(error.code, "E-CHECK-FAILED");
  assert.equal(error.message, "machine used twice");
  assert.deepEqual(error.path, ["jobs", 0, "steps", 1, "machine"]);
  assert.deepEqual(error.inputSpan, { origin: "<input>", start: 8, end: 9, line: 2, column: 7 });
  assert.equal(error.specSpan?.origin, "spec.iris");
  assert.equal(error.specSpan?.line, 8);
});

test("a missing token has an empty span where it should be", () => {
  const error = irisError(() => opening.read("1\n2 0 4\n"));
  assert.equal(error.code, "E-INPUT-MISSING");
  assert.equal(error.inputSpan?.start, error.inputSpan?.end);
  assert.deepEqual(error.path, ["jobs", 0, "steps", 1, "machine"]);
});

test("each error has the class of its code", () => {
  const cases: [() => unknown, string, string][] = [
    [() => Spec.parse("x: nope"), "E-SOURCE-NAME", "source"],
    [() => opening.read("1\n2 0 4\n"), "E-INPUT-MISSING", "input"],
    [() => opening.read("1\n2 0 4 0 3\n"), "E-CHECK-FAILED", "check"],
    [
      () => Spec.parse("n: int").read("1", "<input>", { selector: { key: "a" } }),
      "E-CALL-SELECTOR",
      "caller",
    ],
    [
      () => Spec.parse('xs: [0] choice { "a" => a { ys: [0] int } }').dzn(""),
      "E-EXPORT-SCHEMA",
      "export",
    ],
  ];
  for (const [operation, code, errorClass] of cases) {
    const error = irisError(operation);
    assert.deepEqual([error.code, error.errorClass], [code, errorClass]);
    assert.equal(JSON.parse(error.toCanonicalJSON()).class, errorClass);
  }
});

test("stops and narrowing failures are not language errors", () => {
  let stop: unknown;
  try {
    Spec.parse("n: int").read("1", "<input>", { maxWork: 0 });
  } catch (error) {
    stop = error;
  }
  assert.ok(stop instanceof ResourceStop && !(stop instanceof IrisError));
  assert.deepEqual([stop.name, stop.reason], ["ResourceStop", "work"]);
  let narrowing: unknown;
  try {
    Spec.parse("n: bigint")
      .read("1" + "0".repeat(30))
      .get(["n"]);
  } catch (error) {
    narrowing = error;
  }
  assert.ok(narrowing instanceof NarrowingError && narrowing instanceof RangeError);
  assert.ok(Object.isFrozen(narrowing.path));
});
