// Smoke tests of the Node entry points. Each fixture runs in its own process,
// so it loads the module itself.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { expected, expectedConversions, inputPath, specPath } from "./smoke/opening.ts";

/**
 * Runs `test/smoke/<fixture>` on the opening case and returns its output,
 * one JSON document per line, parsed.
 */
function linesOf(fixture: string, nodeOptions: readonly string[] = []): unknown[] {
  const script = fileURLToPath(new URL(`smoke/${fixture}`, import.meta.url));
  const result = spawnSync(process.execPath, [...nodeOptions, script, specPath, inputPath], {
    encoding: "utf8",
  });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout
    .split("\n")
    .filter((line) => line !== "")
    .map((line): unknown => JSON.parse(line));
}

/** The canonical JSON document that a fixture prints alone. */
function readWith(fixture: string, nodeOptions: readonly string[] = []): unknown {
  const [document, ...rest] = linesOf(fixture, nodeOptions);
  assert.deepEqual(rest, []);
  return document;
}

test("the node entry parses at module scope and converts numbers checked from ESM", () => {
  assert.deepEqual(linesOf("esm.ts"), [expected, expectedConversions]);
});

test("the node entry parses at module scope and converts numbers checked with require()", () => {
  assert.deepEqual(linesOf("require.cjs"), [expected, expectedConversions]);
});

test("the inline entry parses at module scope", () => {
  assert.deepEqual(readWith("inline.ts"), expected);
});

test("the manual entry reads once initialize() has loaded the module", () => {
  assert.deepEqual(readWith("manual.ts"), expected);
});

test("initialize() resolves promised sources and may be retried after a failure", () => {
  assert.deepEqual(readWith("promised-source.ts"), expected);
});

test("a pending initialize() never replaces a module that an entry installed", () => {
  assert.deepEqual(readWith("initialize-race.ts", ["--expose-gc"]), expected);
});

for (const entry of ["gecode-iris", "gecode-iris/inline", "gecode-iris/manual"]) {
  test(`${entry} reports its language version`, () => {
    const initialize = entry.endsWith("/manual")
      ? `assert.throws(() => languageVersion(), /await initialize\\(\\) first/);
         await initialize(readFileSync(new URL("./wasm/iris_js_bg.wasm", import.meta.url)));`
      : "";
    const script = `import assert from "node:assert/strict";
      import { readFileSync } from "node:fs";
      import { languageVersion, initialize } from "${entry}";
      ${initialize}
      assert.equal(languageVersion(), "1.0");`;
    const result = spawnSync(process.execPath, ["--input-type=module", "-e", script], {
      encoding: "utf8",
    });
    assert.equal(result.status, 0, result.stderr);
  });
}
