// The JSON of reads: the plain JSON value that JSON.stringify writes, the
// plain JSON text with exact integers, and the canonical document.
import assert from "node:assert/strict";
import { existsSync, globSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { IrisError, NarrowingError, Spec } from "gecode-iris";

const JOBSHOP = `n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
}
`;

test("JSON.stringify writes the plain JSON of a read once", () => {
  const data = Spec.parse(JOBSHOP).read("2\n2 0 4 1 3\n0\n");
  const plain = {
    n: 2,
    jobs: [
      {
        m: 2,
        steps: [
          { machine: 0, duration: 4 },
          { machine: 1, duration: 3 },
        ],
      },
      { m: 0, steps: [] },
    ],
  };
  assert.deepEqual(data.toJSON(), plain);
  assert.deepEqual(JSON.parse(JSON.stringify(data)), plain);
  assert.equal(JSON.stringify(data), data.toPlainJSON());
  assert.equal(JSON.stringify({ result: data }), `{"result":${data.toPlainJSON()}}`);
});

const MIXED = `f: choice { "p" => pos { v: int }, otherwise => neg { w: word } }
cost: matrix[0, 3] int
ratio: decimal places 1
zero: float
big: bigint
sections until eof { weights: "n" keyed 1..3 of 1.. }
`;
const mixed = Spec.parse(MIXED).read("q\n36.6 -0.0 18446744073709551616\nn 1 2\nn 3 3\n");

test("plain JSON writes tags first, matrices as rows, bigints as strings and absences as null", () => {
  const plain = {
    f: { $tag: "neg", w: "q" },
    cost: [],
    ratio: 366,
    zero: -0,
    big: "18446744073709551616",
    weights: [2, null, 3],
  };
  assert.deepEqual(mixed.toJSON(), plain);
  assert.deepEqual(Object.keys(mixed.toJSON()["f"] ?? {}), ["$tag", "w"]);
  assert.equal(
    mixed.toPlainJSON(),
    '{"f":{"$tag":"neg","w":"q"},"cost":[],"ratio":366,"zero":-0.0,' +
      '"big":"18446744073709551616","weights":[2,null,3]}',
  );
  assert.deepEqual(JSON.parse(mixed.toPlainJSON()), mixed.toJSON());
  // JSON.stringify writes negative zero as 0; the plain text keeps it.
  assert.match(JSON.stringify(mixed), /"zero":0,/);
  assert.match(mixed.toCanonicalJSON(), /"cost":\{"shape":\[0,3\],"rows":\[\]\}/);
});

test("an int beyond the safe integers stops JSON.stringify, and the plain text keeps it", () => {
  const wide = Spec.parse("a: int\nb: int\nc: [2] int").read(
    "9007199254740991 -9007199254740991 1 -9223372036854775808",
  );
  for (const write of [() => wide.toJSON(), () => JSON.stringify(wide)]) {
    assert.throws(write, {
      name: "NarrowingError",
      path: ["c", 1],
      value: -(2n ** 63n),
      target: "number",
    });
  }
  assert.equal(
    wide.toPlainJSON(),
    '{"a":9007199254740991,"b":-9007199254740991,"c":[1,-9223372036854775808]}',
  );
  const safe = Spec.parse("a: int\nb: int").read("9007199254740991 -9007199254740991");
  assert.deepEqual(JSON.parse(JSON.stringify(safe)), {
    a: Number.MAX_SAFE_INTEGER,
    b: -Number.MAX_SAFE_INTEGER,
  });
});

const KEYED = 'instances key name {\n  name: word\n  n: 0..\n  check n > 0 "n is zero"\n}\n';

test("instances, catalogs and errors write their structures once", () => {
  const every = Spec.parse("instances key name {\n  name: word\n  n: 0..\n}\n").readAll(
    "a 1\nb 2\n",
  );
  const instances = [
    { name: "a", n: 1 },
    { name: "b", n: 2 },
  ];
  assert.deepEqual(every.toJSON(), instances);
  assert.deepEqual(JSON.parse(JSON.stringify(every)), instances);
  assert.equal(every.toPlainJSON(), JSON.stringify(every));
  assert.equal(JSON.parse(every.toCanonicalJSON()).iris, "1.0");

  const catalog = Spec.parse(KEYED).catalog("a 1\nb 0\n", "in.txt");
  assert.deepEqual(JSON.parse(JSON.stringify(catalog)), JSON.parse(catalog.toCanonicalJSON()));
  assert.deepEqual(catalog.toJSON(), JSON.parse(catalog.toCanonicalJSON()));

  const rejection = catalog.at(1)?.rejection;
  assert.ok(rejection instanceof IrisError);
  const document = JSON.parse(JSON.stringify(rejection));
  assert.deepEqual(document, JSON.parse(rejection.toCanonicalJSON()));
  assert.equal(document.code, "E-CHECK-FAILED");
  assert.deepEqual(rejection.toJSON(), document);
});

test("a narrowing failure of instances names the instance first", () => {
  const every = Spec.parse("instances {\n  x: int\n}\n").readAll("1\n2\n9223372036854775807\n");
  for (const write of [() => every.toJSON(), () => JSON.stringify(every)]) {
    assert.throws(write, (error: unknown) => {
      assert.ok(error instanceof NarrowingError);
      assert.deepEqual(error.path, [2, "x"]);
      return true;
    });
  }
  assert.equal(every.toPlainJSON(), '[{"x":1},{"x":2},{"x":9223372036854775807}]');
});

test("a catalog writes an int key as an int is written, never rounded", () => {
  const spec = Spec.parse('instances key id {\n  id: int\n  check id < 5 "too big"\n}\n');
  const safe = spec.catalog("3\n9\n");
  assert.deepEqual(safe.toJSON(), {
    catalog: [
      { index: 0, key: { type: "int", value: 3 }, rejection: null },
      { index: 1, key: { type: "int", value: 9 }, rejection: safe.at(1)?.rejection?.toJSON() },
    ],
    iris: "1.0",
  });
  assert.equal(JSON.stringify(safe), JSON.stringify(JSON.parse(safe.toCanonicalJSON())));

  const wide = spec.catalog("3\n9007199254740993\n");
  assert.equal(wide.at(1)?.key?.value, 9007199254740993n);
  assert.match(wide.toCanonicalJSON(), /"value":9007199254740993\}/);
  for (const write of [() => wide.toJSON(), () => JSON.stringify(wide)]) {
    assert.throws(write, (error: unknown) => {
      assert.ok(error instanceof NarrowingError);
      assert.deepEqual(error.path, ["catalog", 1, "key", "value"]);
      assert.equal(error.value, 9007199254740993n);
      return true;
    });
  }
});

/**
 * Parses JSON text with integer tokens as `bigint` and other numbers as
 * `number`, so that no int rounds; `plainOf` turns float leaves back into
 * numbers.
 */
function parseExact(text: string): unknown {
  return JSON.parse(text, (_key, value: unknown, context?: { readonly source?: string }) =>
    typeof value === "number" && context?.source !== undefined && /^-?\d+$/.test(context.source)
      ? BigInt(context.source)
      : value,
  );
}

/**
 * The plain JSON of `value`, a canonical value of `schema` as `parseExact`
 * gives it: its matrices become their rows, and its floats numbers.
 */
function plainOf(schema: unknown, value: unknown): unknown {
  if (schema === "float" && typeof value === "bigint") {
    return Number(value);
  }
  if (value === null || typeof schema !== "object" || schema === null || "type" in schema) {
    return value;
  }
  if ("matrix" in schema) {
    return plainOf({ array: { array: schema.matrix } }, member(value, "rows"));
  }
  if ("array" in schema) {
    assert.ok(Array.isArray(value));
    return value.map((element: unknown) => plainOf(schema.array, element));
  }
  if ("optional" in schema) {
    return plainOf(schema.optional, value);
  }
  if ("variant" in schema) {
    const tag = member(value, "$tag");
    const arm = arms(schema.variant).find(([name]) => name === tag);
    assert.ok(arm !== undefined);
    return { $tag: tag, ...recordOf(arm[1], value) };
  }
  return recordOf(schema, value);
}

/** The plain JSON of the present fields of `value`, a canonical record of `schema`. */
function recordOf(schema: unknown, value: unknown): Record<string, unknown> {
  const fields = arms(member(schema, "record"));
  return Object.fromEntries(
    fields
      .filter(([name]) => member(value, name) !== undefined)
      .map(([name, field]) => [name, plainOf(field, member(value, name))]),
  );
}

/** The `[name, schema]` pairs of a record or variant schema. */
function arms(pairs: unknown): [string, unknown][] {
  assert.ok(Array.isArray(pairs));
  return pairs.map((pair: unknown) => {
    assert.ok(Array.isArray(pair) && typeof pair[0] === "string");
    return [pair[0], pair[1]];
  });
}

function member(value: unknown, name: string): unknown {
  return typeof value === "object" && value !== null ? Reflect.get(value, name) : undefined;
}

/** `value` with every `bigint` as a `number`. */
function numbersOf(value: unknown): unknown {
  if (typeof value === "bigint") {
    return Number(value);
  }
  if (Array.isArray(value)) {
    return value.map(numbersOf);
  }
  if (typeof value === "object" && value !== null) {
    return Object.fromEntries(Object.entries(value).map(([name, item]) => [name, numbersOf(item)]));
  }
  return value;
}

const SAFE = BigInt(Number.MAX_SAFE_INTEGER);

/** Whether `value` holds an int beyond `Number.MAX_SAFE_INTEGER` in magnitude. */
function holdsUnsafeInt(value: unknown): boolean {
  if (typeof value === "bigint") {
    return value > SAFE || value < -SAFE;
  }
  if (typeof value === "object" && value !== null) {
    return Object.values(value).some(holdsUnsafeInt);
  }
  return false;
}

const ROOT = new URL("../../", import.meta.url);

test("every plain read of the corpus writes the canonical data with matrices as rows", () => {
  const counts = { read: 0, unsafe: 0 };
  const cases = [
    ...globSync("conformance/cases/1.0/**/case.toml", { cwd: ROOT }),
    ...globSync("formats/**/case.toml", { cwd: ROOT }),
  ].toSorted();
  for (const path of cases) {
    const directory = new URL(path.replace(/case\.toml$/, ""), ROOT);
    const manifest = readFileSync(new URL("case.toml", directory), "utf8");
    if (
      !/^operation = "read"$/m.test(manifest) ||
      !existsSync(new URL("expected.json", directory))
    ) {
      continue;
    }
    if (
      /^(selector|libraries) =/m.test(manifest) ||
      existsSync(new URL("params.json", directory))
    ) {
      continue;
    }
    const inputName = existsSync(new URL("input.txt", directory)) ? "input.txt" : "input.bin";
    const data = Spec.parse(readFileSync(new URL("spec.iris", directory)), "spec.iris").read(
      readFileSync(new URL(inputName, directory)),
      inputName,
    );
    const expected = parseExact(readFileSync(new URL("expected.json", directory), "utf8"));
    const plain = plainOf(member(expected, "schema"), member(expected, "data"));
    assert.deepEqual(parseExact(data.toPlainJSON()), plain, path);
    if (holdsUnsafeInt(plain)) {
      counts.unsafe++;
      assert.throws(() => JSON.stringify(data), NarrowingError, path);
    } else {
      assert.deepEqual(data.toJSON(), numbersOf(plain), path);
      assert.deepEqual(
        JSON.parse(JSON.stringify(data)),
        JSON.parse(JSON.stringify(numbersOf(plain))),
        path,
      );
    }
    counts.read++;
  }
  // The corpus grows, so only an empty selection is a failure
  assert.ok(counts.read >= 250 && counts.unsafe >= 4, JSON.stringify(counts));
});
