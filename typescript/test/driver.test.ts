import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const driver = fileURLToPath(new URL("conformance-driver.ts", import.meta.url));

for (const version of ["0.1", "99.0"]) {
  for (const operation of ["parse", "read", "read_all", "catalog", "dzn"]) {
    test(`${operation} refuses ${version} with a document before opening sources`, () => {
      const args = [driver, operation, "missing-spec.iris"];
      if (operation !== "parse") args.push("missing-input.txt");
      const result = spawnSync(process.execPath, [...args, "--version", version]);
      assert.equal(result.status, 1, result.stderr.toString());
      assert.equal(result.stderr.toString(), "");
      const document = JSON.parse(result.stdout.toString());
      assert.equal(document.iris, "1.0");
      assert.equal(document.code, "E-CALL-VERSION");
      assert.equal(document.class, "caller");
    });
  }
}

test("parse accepts an explicit supported version with exact JSON", () => {
  const dir = mkdtempSync(join(tmpdir(), "iris-version-"));
  try {
    const spec = join(dir, "spec.iris");
    writeFileSync(spec, "x: int\n");
    const result = spawnSync(process.execPath, [driver, "parse", spec, "--version", "1.0"]);
    assert.equal(result.status, 0, result.stderr.toString());
    assert.equal(result.stdout.toString(), '{"iris":"1.0","parsed":true}\n');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

/** Runs the driver on a keyed spec of two instances, in a fresh directory. */
function keyed(...options: string[]): ReturnType<typeof spawnSync> & { stdout: Buffer } {
  const dir = mkdtempSync(join(tmpdir(), "iris-selector-"));
  try {
    const spec = join(dir, "spec.iris");
    const input = join(dir, "input.txt");
    writeFileSync(spec, "instances key name {\n  name: word\n  n: 0..\n}\n");
    writeFileSync(input, "a 1\nb 2\n");
    const [operation = "read", ...rest] = options;
    return spawnSync(process.execPath, [driver, operation, spec, input, ...rest]);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

for (const selector of ['{"index":1}', '{"key_string":"b"}']) {
  test(`read selects one instance with ${selector}`, () => {
    const result = keyed("read", "--selector", selector);
    assert.equal(result.status, 0, String(result.stderr));
    assert.deepEqual(JSON.parse(result.stdout.toString()).data, { name: "b", n: 2 });
  });
}

for (const selector of [
  "{}",
  '{"index":0,"key_int":1}',
  '{"index":-1}',
  '{"index":9223372036854775808}',
  '{"index":1.0}',
  '{"index":true}',
  '{"key_int":"1"}',
  '{"key_string":1}',
  '{"key":"a"}',
  "[0]",
]) {
  test(`a malformed selector ${selector} is misuse`, () => {
    const result = keyed("read", "--selector", selector);
    assert.equal(result.status, 2);
    assert.equal(result.stdout.length, 0);
  });
}

for (const operation of ["read_all", "catalog"]) {
  test(`${operation} takes no selector`, () => {
    const result = keyed(operation, "--selector", '{"index":0}');
    assert.equal(result.status, 2);
    assert.equal(result.stdout.length, 0);
  });
}

test("read_all and catalog print their documents, and catalog dzn is misuse", () => {
  const every = keyed("read_all");
  assert.equal(every.status, 0, String(every.stderr));
  assert.deepEqual(JSON.parse(every.stdout.toString()).data, [
    { name: "a", n: 1 },
    { name: "b", n: 2 },
  ]);
  const catalog = keyed("catalog");
  assert.equal(catalog.status, 0, String(catalog.stderr));
  assert.deepEqual(
    JSON.parse(catalog.stdout.toString()).catalog.map(
      (entry: { key: { value: string } }) => entry.key.value,
    ),
    ["a", "b"],
  );
  const dzn = keyed("catalog", "--format", "dzn");
  assert.equal(dzn.status, 2);
  assert.equal(dzn.stdout.length, 0);
  assert.match(
    dzn.stderr.toString(),
    /catalog data has no dzn form in Iris 1\.0 \(spec\/1\.0\/data\.md\)/u,
  );
});

test("dzn renders the selected instance and requires a selection", () => {
  const selected = keyed("dzn", "--selector", '{"index":1}');
  assert.equal(selected.status, 0, String(selected.stderr));
  assert.equal(selected.stdout.toString(), 'name = "b";\nn = 2;\n');
  const unselected = keyed("dzn");
  assert.equal(unselected.status, 1, String(unselected.stderr));
  assert.equal(JSON.parse(unselected.stdout.toString()).code, "E-CALL-SELECTION");
});

test("libraries are registered in the order given", () => {
  const dir = mkdtempSync(join(tmpdir(), "iris-library-"));
  try {
    const spec = join(dir, "spec.iris");
    const small = join(dir, "small.iris-library");
    const large = join(dir, "large.iris-library");
    writeFileSync(spec, "param limit: 1.. = Gecode.max_int\nn: 1..limit\n");
    writeFileSync(small, "library Gecode\nlet max_int = 2\n");
    writeFileSync(large, "library Large\nlet max_int = 3\n");
    const parse = (...libraries: string[]) =>
      spawnSync(process.execPath, [
        driver,
        "parse",
        spec,
        ...libraries.flatMap((path) => ["--library", path]),
      ]);
    assert.equal(parse(large, small).status, 0, String(parse(large, small).stderr));
    const missing = parse(large);
    assert.equal(missing.status, 1);
    assert.equal(JSON.parse(missing.stdout.toString()).code, "E-SOURCE-LIBRARY");
    const duplicate = parse(small, small);
    assert.equal(duplicate.status, 1);
    assert.equal(JSON.parse(duplicate.stdout.toString()).code, "E-SOURCE-LIBRARY");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a stop writes its document", () => {
  const dir = mkdtempSync(join(tmpdir(), "iris-stop-"));
  try {
    const spec = join(dir, "spec.iris");
    writeFileSync(spec, "n: int\n");
    const missing = spawnSync(process.execPath, [driver, "read", spec, join(dir, "missing.txt")]);
    assert.equal(missing.status, 3);
    const { iris, stop } = JSON.parse(missing.stdout.toString());
    assert.equal(iris, "1.0");
    assert.equal(stop.kind, "io");
    assert.match(stop.message, /missing\.txt/u);
    assert.equal(missing.stderr.toString(), `conformance-driver: ${stop.message}\n`);

    const nested = join(dir, "nested.iris");
    writeFileSync(nested, `x = ${"(".repeat(100_000)}1${")".repeat(100_000)}\n`);
    const stopped = spawnSync(process.execPath, [driver, "parse", nested]);
    assert.equal(stopped.status, 3);
    assert.equal(JSON.parse(stopped.stdout.toString()).stop.kind, "resource");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
