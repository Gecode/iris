import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import {
  IrisError,
  languageVersion,
  Library,
  ResourceStop,
  Spec,
  type Selector,
} from "gecode-iris";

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

test("toCanonicalJSON matches the opening case", () => {
  const spec = Spec.parse(readFileSync(new URL("spec.iris", OPENING)), "spec.iris");
  const data = spec.read(readFileSync(new URL("input.bin", OPENING)), "input.bin");
  assert.equal(data.toCanonicalJSON(), readFileSync(new URL("expected.json", OPENING), "utf8"));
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

const KEYED = 'instances key name {\n  name: word\n  n: 0..\n  check n > 0 "n is zero"\n}\n';
const THREE = "a 1\nb 0\nc 2\n";

test("a selector picks one instance by index or key", () => {
  const spec = Spec.parse(KEYED);
  assert.deepEqual(spec.read(THREE, "in.txt", { selector: { index: 2 } }).toObject(), {
    name: "c",
    n: 2,
  });
  assert.deepEqual(spec.read(THREE, "in.txt", { selector: { index: 0n } }).get(["name"]), "a");
  assert.deepEqual(spec.read(THREE, "in.txt", { selector: { key: "c" } }).get(["n"]), 2);
  assert.throws(
    () => spec.read(THREE, "in.txt", { selector: { key: "b" } }),
    (error: unknown) =>
      error instanceof IrisError && error.code === "E-CHECK-FAILED" && error.instance === 1,
  );
  assert.throws(
    () => spec.read(THREE),
    (error: unknown) => error instanceof IrisError && error.code === "E-CALL-SELECTION",
  );
  assert.throws(
    () => spec.read(THREE, "in.txt", { selector: { key: 1 } }),
    (error: unknown) => error instanceof IrisError && error.code === "E-CALL-SELECTOR",
  );
});

// The instance-read example of the Specification's operations chapter.
const NAMED = `count: line 0..
instances count key name {
  name: line word
  value: line int
  check value >= 0 at value "negative score"
}
`;
const NAMED_INPUT = "2\n2\n7\nb\n-1\n";

test("a string key of digits selects by key, never by index", () => {
  const spec = Spec.parse(NAMED);
  assert.deepEqual(spec.read(NAMED_INPUT, "in.txt", { selector: { key: "2" } }).toObject(), {
    count: 2,
    name: "2",
    value: 7,
  });
  assert.throws(
    () => spec.read(NAMED_INPUT, "in.txt", { selector: { index: 1 } }),
    (error: unknown) =>
      error instanceof IrisError && error.code === "E-CHECK-FAILED" && error.instance === 1,
  );
  assert.throws(
    () => spec.read(NAMED_INPUT, "in.txt", { selector: { key: 2 } }),
    hasCode("E-CALL-SELECTOR"),
  );
  assert.deepEqual(
    [...spec.catalog(NAMED_INPUT)].map(({ key, rejection }) => [key, rejection?.code ?? null]),
    [
      [{ type: "string", value: "2" }, null],
      [{ type: "string", value: "b" }, "E-CHECK-FAILED"],
    ],
  );
});

test("an int key is typed: a number or bigint key and an index pick different instances", () => {
  const spec = Spec.parse("instances key id {\n  id: int\n  n: int\n}\n");
  const input = "2 10\n0 20\n1 30\n";
  const pick = (selector: Selector): unknown => spec.read(input, "in.txt", { selector }).get(["n"]);
  assert.equal(pick({ key: 2 }), 10);
  assert.equal(pick({ key: 2n }), 10);
  assert.equal(pick({ index: 2 }), 30);
  assert.throws(() => pick({ key: "2" }), hasCode("E-CALL-SELECTOR"));
});

test("a read validates the whole file before it selects", () => {
  const spec = Spec.parse("instances {\n  n: int\n  xs: [n] int\n}\n");
  assert.throws(
    () => spec.read("1 5\n3 1 2\n", "in.txt", { selector: { index: 0 } }),
    (error: unknown) =>
      error instanceof IrisError && error.code === "E-INPUT-MISSING" && error.instance === 1,
  );
});

test("a repeated key is ambiguous for a read but listed by index", () => {
  const spec = Spec.parse("instances key name {\n  name: word\n  n: int\n}\n");
  const input = "a 1\na 2\n";
  assert.throws(
    () => spec.read(input, "in.txt", { selector: { key: "a" } }),
    hasCode("E-CALL-SELECTION"),
  );
  assert.equal(spec.read(input, "in.txt", { selector: { index: 1 } }).get(["n"]), 2);
  assert.deepEqual(
    [...spec.catalog(input)].map(({ index, key }) => [index, key]),
    [
      [0, { type: "string", value: "a" }],
      [1, { type: "string", value: "a" }],
    ],
  );
});

test("readAll gives each instance as a read by its index does", () => {
  const spec = Spec.parse(NAMED);
  const input = "2\nx\n7\ny\n8\n";
  const every = spec.readAll(input, "in.txt");
  assert.equal(every.length, 2);
  for (const [index, data] of [...every].entries()) {
    const read = spec.read(input, "in.txt", { selector: { index } });
    assert.equal(data.toCanonicalJSON(), read.toCanonicalJSON());
  }
});

test("selectors are checked before they reach the reader", () => {
  const spec = Spec.parse(KEYED);
  // Plain JavaScript can pass any selector, so the call skips the types.
  const method: unknown = Reflect.get(spec, "read");
  assert.ok(typeof method === "function");
  const read = (selector: unknown): unknown =>
    Reflect.apply(method, spec, [THREE, "in.txt", { selector }]);
  for (const selector of [
    {},
    { index: 0, key: "a" },
    { index: "0" },
    { key: true },
    { index: 0.5 },
  ]) {
    assert.throws(() => read(selector), TypeError, JSON.stringify(selector));
  }
  for (const selector of [{ index: -1 }, { index: 2n ** 63n }, { key: -(2n ** 63n) - 1n }]) {
    assert.throws(() => read(selector), RangeError);
  }
  assert.throws(() => read({ key: "\ud800" }), TypeError);
});

test("readAll returns every instance and its document", () => {
  const every = Spec.parse("instances key name {\n  name: word\n  n: 0..\n}\n").readAll(THREE);
  assert.equal(every.length, 3);
  assert.deepEqual(
    [...every].map((data) => data.get(["name"])),
    ["a", "b", "c"],
  );
  assert.deepEqual(every.at(-1)?.toObject(), { name: "c", n: 2 });
  assert.equal(every.at(3), undefined);
  assert.deepEqual(JSON.parse(every.toCanonicalJSON()), {
    iris: "1.0",
    schema: {
      array: {
        record: [
          ["name", "string"],
          ["n", "int"],
        ],
      },
    },
    data: [
      { name: "a", n: 1 },
      { name: "b", n: 0 },
      { name: "c", n: 2 },
    ],
  });
  const none = Spec.parse("instances {\n  n: int\n}\n").readAll("");
  assert.equal(none.length, 0);
  assert.deepEqual(JSON.parse(none.toCanonicalJSON()).data, []);
  assert.throws(
    () => Spec.parse(KEYED).readAll(THREE),
    (error: unknown) => error instanceof IrisError && error.instance === 1,
  );
});

test("instances and catalog entries are at integer indices", () => {
  const spec = Spec.parse(KEYED);
  for (const list of [spec.readAll("a 1\n"), spec.catalog(THREE)]) {
    assert.notEqual(list.at(0), undefined);
    for (const index of [1.5, Number.NaN, Number.POSITIVE_INFINITY, 2 ** 53]) {
      assert.throws(() => list.at(index), { name: "TypeError", message: "an index is an integer" });
    }
    // @ts-expect-error A string is no index.
    assert.throws(() => list.at("1"), TypeError);
  }
});

test("a catalog lists keys and rejections", () => {
  const catalog = Spec.parse(KEYED).catalog(THREE, "in.txt");
  assert.equal(catalog.length, 3);
  assert.deepEqual(
    [...catalog].map(({ index, key }) => [index, key]),
    [
      [0, { type: "string", value: "a" }],
      [1, { type: "string", value: "b" }],
      [2, { type: "string", value: "c" }],
    ],
  );
  assert.equal(catalog.at(0)?.rejection, null);
  const rejection = catalog.at(1)?.rejection;
  assert.ok(rejection instanceof IrisError);
  assert.equal(rejection.code, "E-CHECK-FAILED");
  assert.equal(rejection.instance, 1);
  assert.deepEqual([rejection.inputSpan?.origin, rejection.inputSpan?.start], ["in.txt", 6]);
  // Built when first looked at, and once.
  assert.equal(catalog.at(1)?.rejection, rejection);
  assert.equal({ ...catalog.at(1) }.rejection, rejection);
  const document = JSON.parse(catalog.toCanonicalJSON());
  assert.deepEqual(document.catalog[1].rejection, JSON.parse(rejection.toCanonicalJSON()));
  const ints = Spec.parse("instances key id {\n  id: int\n}\n").catalog("9007199254740993\n");
  assert.deepEqual(ints.at(0)?.key, { type: "int", value: 9007199254740993n });
});

const GECODE = "param limit: 1.. = Gecode.max_int\nn: 1..limit\n";

/** Whether `error` is an `IrisError` with `code`. */
function hasCode(code: string): (error: unknown) => boolean {
  return (error: unknown) => error instanceof IrisError && error.code === code;
}

test("source is the text as given", () => {
  for (const text of ["", "# caf\u00e9\r\nn: int  # last"]) {
    assert.equal(Spec.parse(text).source, text);
    assert.equal(Spec.parse(new TextEncoder().encode(text)).source, text);
  }
});

test("libraries are registered in order before the spec, and fail first", () => {
  const small = Library.parse("library Gecode\nlet max_int = 2\n", "small.iris-library");
  const spec = Spec.parse(GECODE, "gecode.iris", { libraries: [small] });
  assert.deepEqual(spec.libraries, [small]);
  assert.equal(spec.read("2").get(["n"]), 2);
  assert.throws(() => spec.read("3"), hasCode("E-INPUT-BOUNDS"));
  const bytes = Library.parse(new TextEncoder().encode("library Gecode\nlet max_int = 3\n"), "b");
  assert.equal(
    Spec.parse(GECODE, "g", { libraries: [bytes] })
      .read("3")
      .get(["n"]),
    3,
  );
  assert.throws(
    () => Spec.parse(GECODE, "g", { libraries: [small, bytes] }),
    hasCode("E-SOURCE-LIBRARY"),
  );
  assert.throws(() => Spec.parse(GECODE), hasCode("E-SOURCE-LIBRARY"));
  assert.throws(
    () => Library.parse("library Gecode\nlet =\n", "broken"),
    (error: unknown) =>
      hasCode("E-LIBRARY-SYNTAX")(error) &&
      error instanceof IrisError &&
      error.specSpan?.origin === "broken",
  );
  assert.throws(
    // @ts-expect-error -- a library is a Library, not a [text, origin] pair.
    () => Spec.parse(GECODE, "g", { libraries: [["library Gecode\nlet max_int = 2\n", "g"]] }),
    TypeError,
  );
});

test("a failure under a library's bound keeps its spans, origins and path", () => {
  const small = Library.parse("library Gecode\nlet max_int = 2\n", "small.iris-library");
  const spec = Spec.parse(GECODE, "gecode.iris", { libraries: [small] });
  assert.throws(
    () => spec.read("3", "in.txt"),
    (error: unknown) => {
      assert.ok(error instanceof IrisError);
      assert.equal(error.code, "E-INPUT-BOUNDS");
      assert.deepEqual(error.path, ["n"]);
      assert.deepEqual(error.inputSpan, { origin: "in.txt", start: 0, end: 1, line: 1, column: 1 });
      assert.deepEqual(error.specSpan, {
        origin: "gecode.iris",
        start: 37,
        end: 45,
        line: 2,
        column: 4,
      });
      assert.equal(GECODE.slice(37, 45), "1..limit");
      return true;
    },
  );
});

test("dzn reads the selected instance and renders it, or throws its export error", () => {
  const spec = Spec.parse(KEYED);
  assert.equal(spec.dzn(THREE, "input", { selector: { key: "c" } }), 'name = "c";\nn = 2;\n');
  assert.throws(() => spec.dzn(THREE), hasCode("E-CALL-SELECTION"));
  const choice = Spec.parse('items: [0] choice { "a" => a { xs: [0] int } }');
  assert.throws(() => choice.dzn(""), hasCode("E-EXPORT-SCHEMA"));
});

test("throws TypeError after disposal, and disposal is idempotent", () => {
  const spec = Spec.parse(ROW);
  spec[Symbol.dispose]();
  spec[Symbol.dispose]();
  assert.throws(() => spec.read("1 1"), TypeError);
  assert.throws(() => spec.catalog("1 1"), TypeError);
  assert.throws(() => spec.readAll("1 1"), TypeError);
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

test("specs as deeply nested as the language allows read", () => {
  const depth = 256;
  const blocks = `${"r: {\n".repeat(depth)}x: int\n${"}\n".repeat(depth)}`;
  {
    const spec = Spec.parse(blocks);
    const path = [...Array.from({ length: depth }, () => "r"), "x"];
    assert.equal(spec.read("7").get(path), 7);
    spec[Symbol.dispose]();
  }
  const parentheses = `x: int\ncheck ${"(".repeat(255)}x${")".repeat(255)} > 0 "positive"\n`;
  const spec = Spec.parse(parentheses);
  assert.throws(() => spec.read("0"), IrisError);
  spec[Symbol.dispose]();
});

test("a spec nested deeper than the reader follows is a located stop", () => {
  const blocks = `${"r: {\n".repeat(257)}x: int\n${"}\n".repeat(257)}`;
  assert.throws(
    () => Spec.parse(blocks, "deep.iris"),
    (error) =>
      error instanceof ResourceStop &&
      error.reason === "nesting" &&
      error.message.startsWith("deep.iris:258:4:"),
  );
});
