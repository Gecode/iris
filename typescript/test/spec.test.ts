import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { IrisError, languageVersion, Spec } from "gecode-iris";

const ROW = "n: int\nrow: [n] int\n";
const OPENING = new URL(
  "../../conformance/cases/1.0/spec-examples/README--opening-jobshop/",
  import.meta.url,
);

test("parses a spec from text and from UTF-8 bytes", () => {
  const fromText = Spec.parse(ROW);
  const fromBytes = Spec.parse(new TextEncoder().encode(ROW), "row.iris");
  assert.deepEqual(fromText.read("2 1 2").get(["row"]), [1, 2]);
  assert.deepEqual(fromBytes.read("2 1 2").get(["row"]), [1, 2]);
});

test("defaults the origins to <string> and <input>", () => {
  assert.throws(
    () => Spec.parse("x: nope"),
    (error: unknown) => error instanceof IrisError && error.specSpan?.origin === "<string>",
  );
  assert.throws(
    () => Spec.parse(ROW).read("x"),
    (error: unknown) => error instanceof IrisError && error.inputSpan?.origin === "<input>",
  );
});

test("rejects spec bytes that are not UTF-8 with a language error", () => {
  assert.throws(
    () => Spec.parse(new Uint8Array([0x6e, 0xff])),
    (error: unknown) => error instanceof IrisError && error.code === "E-SPEC-UTF8",
  );
});

test("reads input text and bytes, many times from one spec", () => {
  const spec = Spec.parse(ROW);
  for (let n = 0; n < 50; n++) {
    const input = `${n} ${"7 ".repeat(n)}`;
    const data = n % 2 === 0 ? spec.read(input) : spec.read(new TextEncoder().encode(input));
    const row = data.get(["row"]);
    assert.ok(Array.isArray(row));
    assert.equal(row.length, n);
  }
});

test("toJSON matches the opening case", () => {
  const spec = Spec.parse(readFileSync(new URL("spec.iris", OPENING)), "spec.iris");
  const data = spec.read(readFileSync(new URL("input.bin", OPENING)), "input.bin");
  assert.equal(data.toJSON(), readFileSync(new URL("expected.json", OPENING), "utf8"));
});

test("an unknown parameter is a caller error, reported in caller order", () => {
  const spec = Spec.parse(ROW);
  const unknown = (params: Iterable<readonly [string, string]>): IrisError => {
    try {
      spec.read("1 1", "in.txt", { params });
    } catch (error) {
      assert.ok(error instanceof IrisError);
      return error;
    }
    throw new Error("read succeeded");
  };
  const zeta = unknown([
    ["zeta", "1"],
    ["alpha", "1"],
  ]);
  assert.equal(zeta.code, "E-CALL-PARAMETER");
  assert.match(zeta.message, /zeta/);
  assert.match(
    unknown(
      new Map([
        ["alpha", "1"],
        ["zeta", "1"],
      ]),
    ).message,
    /alpha/,
  );
  assert.throws(() => spec.read("1 1", "in.txt", { params: { m: "1" } }), /'m'/);
});

test("catalog is not supported yet", () => {
  assert.throws(
    () => Spec.parse(ROW).catalog("1 1"),
    (error: unknown) =>
      error instanceof DOMException &&
      error.name === "NotSupportedError" &&
      error.message.includes("v1-026"),
  );
});

test("throws TypeError after disposal, and disposal is idempotent", () => {
  const spec = Spec.parse(ROW);
  spec[Symbol.dispose]();
  spec[Symbol.dispose]();
  assert.throws(() => spec.read("1 1"), TypeError);
  assert.throws(() => spec.catalog("1 1"), TypeError);
});

test("rejects ill-formed strings and non-string params with TypeError", () => {
  const spec = Spec.parse(ROW);
  assert.throws(() => Spec.parse("n: int \ud800"), TypeError);
  assert.throws(() => Spec.parse(ROW, "\udc00"), TypeError);
  assert.throws(() => spec.read("1 \ud800"), TypeError);
  assert.throws(() => spec.read("1 1", "\ud800"), TypeError);
  assert.throws(() => spec.read("1 1", "in.txt", { params: { n: "\ud800" } }), TypeError);
  // JavaScript callers can pass any value.
  for (const params of [{ n: 1 }, [["n"]], "n=1"]) {
    // @ts-expect-error -- deliberately mistyped
    assert.throws(() => spec.read("1 1", "in.txt", { params }), TypeError);
  }
});

test("reports the supported language version", () => {
  assert.equal(languageVersion(), "1.0");
});
