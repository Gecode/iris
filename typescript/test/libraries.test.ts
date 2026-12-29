// Libraries: typed tables, portable declarations and their errors.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { test } from "node:test";
import { IrisError, Library, Spec, type LibraryValue } from "gecode-iris";

const EXAMPLES = new URL("../../conformance/cases/1.0/spec-examples/", import.meta.url);
const ALL_SCALARS = new URL("cases--library-all-scalars/", EXAMPLES);
const PORTABLE = new URL("cases--portable-library/", EXAMPLES);
const LIMITS: Record<string, LibraryValue> = {
  total: { type: "bigint", value: 2n ** 64n - 1n },
  scale: { type: "float", value: 1.5 },
  label: { type: "string", value: "ok" },
  enabled: { type: "bool", value: true },
};

/** The portable library of a case, with its path as the origin. */
function portable(dir: URL): Library {
  const path = new URL("library-0.iris-library", dir);
  return Library.parse(readFileSync(path), fileURLToPath(path));
}

/** Whether `error` is an `IrisError` with `code`. */
function hasCode(code: string): (error: unknown) => boolean {
  return (error: unknown) => error instanceof IrisError && error.code === code;
}

test("typed and portable libraries read alike", () => {
  const cases: [URL, Library][] = [
    [ALL_SCALARS, Library.fromConstants("Limits", LIMITS)],
    [PORTABLE, Library.fromConstants("Gecode", [["max_int", { type: "int", value: 2n }]])],
  ];
  for (const [dir, typed] of cases) {
    const spec = readFileSync(new URL("spec.iris", dir));
    const input = readFileSync(new URL("input.bin", dir));
    const fromText = Spec.parse(spec, "spec.iris", { libraries: [portable(dir)] }).read(input);
    const fromTable = Spec.parse(spec, "spec.iris", { libraries: [typed] }).read(input);
    assert.equal(fromTable.toCanonicalJSON(), fromText.toCanonicalJSON());
    assert.deepEqual(typed.constants, portable(dir).constants);
  }
});

test("a library keeps its types and order", () => {
  const library = Library.fromConstants("Limits", LIMITS);
  assert.deepEqual([library.namespace, library.origin], ["Limits", "<library Limits>"]);
  assert.deepEqual(Object.fromEntries(library.constants), LIMITS);
  assert.deepEqual([...library.constants.keys()], Object.keys(LIMITS));
  assert.equal(Object.prototype.toString.call(library), "[object Library]");
  const spec = Spec.parse("x = Limits.total\nb = Limits.enabled", "s", { libraries: [library] });
  assert.deepEqual(spec.schema.fields, [
    ["x", { kind: "bigint" }],
    ["b", { kind: "bool" }],
  ]);
  const data = spec.read("");
  assert.deepEqual([data.root.x, data.root.b], [2n ** 64n - 1n, true]);
  assert.deepEqual(spec.libraries, [library]);
});

test("a declaration round-trips", () => {
  const library = Library.fromConstants("Limits", LIMITS);
  assert.equal(
    library.declaration,
    "library Limits\nlet total = 18446744073709551615n\nlet scale = 1.5\n" +
      'let label = "ok"\nlet enabled = true\n',
  );
  const again = Library.parse(library.declaration, library.origin);
  assert.ok(again.equals(library));
  assert.deepEqual(again.constants, library.constants);
  assert.ok(!Library.parse(library.declaration, "other").equals(library));
  assert.equal(Library.parse("library A\n").origin, "<library>");
});

test("a small bigint stays a bigint and ints keep 64 bits", () => {
  const library = Library.fromConstants("Sizes", {
    small: { type: "bigint", value: 1n },
    two: { type: "int", value: 2n },
    low: { type: "int", value: -(2n ** 63n) },
    zero: { type: "float", value: -0 },
  });
  assert.deepEqual(library.constants.get("small"), { type: "bigint", value: 1n });
  assert.deepEqual(library.constants.get("low"), { type: "int", value: -(2n ** 63n) });
  assert.ok(Object.is(library.constants.get("zero")?.value, -0));
  const spec = Spec.parse("a = Sizes.small\nb = Sizes.two", "s", { libraries: [library] });
  assert.deepEqual(spec.schema.fields, [
    ["a", { kind: "bigint" }],
    ["b", { kind: "int", places: null }],
  ]);
});

test("a bigint of any size round-trips", () => {
  const value = -(7n ** 40000n) + 1n;
  const library = Library.fromConstants("Big", { huge: { type: "bigint", value } });
  assert.equal(library.declaration, `library Big\nlet huge = ${value}n\n`);
  assert.ok(Library.parse(library.declaration, library.origin).equals(library));
  const data = Spec.parse("x = Big.huge", "s", { libraries: [library] }).read("");
  assert.equal(data.root.x, value);
  assert.ok(data.toCanonicalJSON().includes(`"x":"${value}"`));
});

test("libraries and their constants are immutable", () => {
  const library = Library.fromConstants("Limits", LIMITS);
  assert.ok(Object.isFrozen(library));
  assert.ok(Object.isFrozen(library.constants.get("total")));
  // The type is a ReadonlyMap, but JavaScript callers reach its Map methods.
  const { constants } = library;
  for (const [method, args] of [
    ["set", ["x", 1]],
    ["delete", ["total"]],
    ["clear", []],
  ] as const) {
    assert.throws(() => Reflect.apply(Reflect.get(constants, method), constants, args), TypeError);
  }
  assert.equal(library.constants.size, 4);
  // @ts-expect-error -- libraries come from parse and fromConstants.
  assert.throws(() => new Library(), TypeError);
});

test("constants of other types or ranges are rejected", () => {
  const cases: [unknown, typeof TypeError | typeof RangeError, RegExp][] = [
    [{ type: "int", value: 2n ** 63n }, RangeError, /bigint/],
    [{ type: "int", value: -(2n ** 63n) - 1n }, RangeError, /bigint/],
    [{ type: "int", value: 2 }, TypeError, /bigint/],
    [{ type: "float", value: 1n }, TypeError, /number/],
    [{ type: "string", value: "\uD800" }, TypeError, /well-formed/],
    [{ type: "bool", value: 1 }, TypeError, /boolean/],
    [{ type: "decimal", value: 1n }, TypeError, /type/],
    [5, TypeError, /type/],
    [null, TypeError, /type/],
  ];
  for (const [value, error, message] of cases) {
    assert.throws(
      // @ts-expect-error -- each value breaks the type of library constants.
      () => Library.fromConstants("Bad", { x: value }),
      (thrown: unknown) => {
        assert.ok(thrown instanceof error, String(thrown));
        assert.match(thrown.message, message);
        return true;
      },
    );
  }
  // @ts-expect-error -- a namespace is a string.
  assert.throws(() => Library.fromConstants(1, {}), TypeError);
  // @ts-expect-error -- constants are pairs.
  assert.throws(() => Library.fromConstants("Bad", [["x"]]), TypeError);
});

test("library text, names and origins must be well-formed Unicode", () => {
  const value: LibraryValue = { type: "int", value: 3n };
  const cases: [() => unknown, RegExp][] = [
    [
      () => Library.fromConstants("K\ud800", { x: value }),
      /^a library namespace is not well-formed/,
    ],
    [
      () => Library.fromConstants("K", [["x\ud800", value]]),
      /^a library constant name is not well-formed/,
    ],
    [() => Library.fromConstants("K", { ["x\udc00"]: value }), /^a library constant name is not/],
    [() => Library.parse("library K\nlet x = 3\n", "k\ud800.iris"), /^a library origin is not/],
    [() => Library.parse('library K\nlet s = "\ud800"\n'), /^library text is not well-formed/],
  ];
  for (const [call, message] of cases) {
    assert.throws(call, (thrown: unknown) => {
      assert.ok(thrown instanceof TypeError, String(thrown));
      assert.match(thrown.message, message);
      return true;
    });
  }
  // @ts-expect-error -- an origin is a string.
  assert.throws(() => Library.parse("library K\n", 1), TypeError);
});

test("invalid tables and declarations are language errors", () => {
  const cases: [string, Record<string, LibraryValue>, string][] = [
    ["Bad", { x: { type: "float", value: Number.POSITIVE_INFINITY } }, "E-LIBRARY-CONSTANT"],
    ["Bad", { x: { type: "float", value: Number.NaN } }, "E-LIBRARY-CONSTANT"],
    ["Bad", { "1x": { type: "int", value: 1n } }, "E-LIBRARY-CONSTANT"],
    ["a b", {}, "E-SOURCE-LIBRARY"],
  ];
  for (const [namespace, constants, code] of cases) {
    assert.throws(() => Library.fromConstants(namespace, constants), hasCode(code));
  }
  assert.throws(
    () => Library.parse("library A\nlet x = 1 + 1\n", "a.iris"),
    (error: unknown) =>
      hasCode("E-LIBRARY-SYNTAX")(error) &&
      error instanceof IrisError &&
      error.specSpan?.origin === "a.iris",
  );
  // @ts-expect-error -- text is a string or bytes.
  assert.throws(() => Library.parse(5), TypeError);
});

/** The typed table `Shop` with the int constant `n`. */
function shop(n: bigint): Library {
  return Library.fromConstants("Shop", { n: { type: "int", value: n } });
}

test("preparation rejects duplicate and reserved namespaces and unknown members", () => {
  assert.throws(
    () => Spec.parse("n = 1", "s", { libraries: [shop(1n), shop(2n)] }),
    hasCode("E-SOURCE-LIBRARY"),
  );
  assert.throws(
    () =>
      Spec.parse("n = 1", "s", {
        libraries: [Library.fromConstants("iris", { n: { type: "int", value: 1n } })],
      }),
    hasCode("E-SOURCE-LIBRARY"),
  );
  assert.throws(
    () => Spec.parse("n = Shop.m", "s", { libraries: [shop(1n)] }),
    (error: unknown) => error instanceof IrisError && error.errorClass === "source",
  );
});

test("a spec reads repeatedly with its libraries", () => {
  const spec = Spec.parse(readFileSync(new URL("spec.iris", PORTABLE)), "spec.iris", {
    libraries: [Library.fromConstants("Gecode", { max_int: { type: "int", value: 2n } })],
  });
  for (let round = 0; round < 3; round++) {
    assert.deepEqual(spec.read("2 5 7").get(["values"]), [5, 7]);
  }
});
