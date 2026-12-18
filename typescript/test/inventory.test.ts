// Every archived file has an owner and a live replacement, and npm test, the
// type checks and the linter leave out exactly the archived files.
import assert from "node:assert/strict";
import { existsSync, globSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { activeTests, archivedFiles, readInventory } from "./archived.ts";

const root = fileURLToPath(new URL("../..", import.meta.url));
const packageDirectory = fileURLToPath(new URL("..", import.meta.url));
const inventory = readInventory();
const archived = archivedFiles();
const archivedSources = archived.filter((path) => /\.(ts|cjs)$/.test(path));

/** A JSON configuration file of the package, without its line comments. */
function config(path: string): Record<string, unknown> {
  const text = readFileSync(`${packageDirectory}/${path}`, "utf8");
  return JSON.parse(text.replaceAll(/^\s*\/\/.*$/gm, "").replaceAll(/,(\s*[}\]])/g, "$1"));
}

/** The package files that `patterns` select, relative to `directory`. */
function expand(patterns: unknown, directory = ""): string[] {
  assert.ok(Array.isArray(patterns));
  return patterns.flatMap((pattern: string) =>
    globSync(pattern, { cwd: `${packageDirectory}/${directory}` }).map((path) => directory + path),
  );
}

test("the inventory names the saved revision", () => {
  assert.equal(inventory.revision, "e32d9f308c9593116505843ef1f3cb432250cd56");
});

test("every archived file exists and has an owner and a live replacement", () => {
  for (const [path, family] of Object.entries(inventory.families)) {
    assert.ok(path.startsWith("typescript/"), path);
    assert.ok(existsSync(`${root}/${path}`), `stale archived family ${path}`);
    assert.match(family.task, /^v1-\d{3}$/, path);
    assert.ok(family.reason.trim() !== "", path);
    assert.ok(!(family.replacement in inventory.families), path);
    assert.ok(existsSync(`${root}/${family.replacement}`), path);
  }
});

test("npm test runs every test file but the archived ones", () => {
  const all = globSync("test/**/*.test.ts", { cwd: packageDirectory });
  const tests = activeTests();
  assert.ok(tests.includes("test/inventory.test.ts"));
  assert.deepEqual(
    tests,
    all.filter((path) => !archived.includes(path)),
  );
  assert.ok(all.length > tests.length);
});

test("the type checks and the linter leave out exactly the archived sources", () => {
  const excluded = [
    ...expand(config("tsconfig.json")["exclude"]),
    ...expand(config("examples/tsconfig.json")["exclude"], "examples/"),
  ];
  assert.deepEqual(excluded.toSorted(), archivedSources.toSorted());
  const ignored = expand(config(".oxlintrc.json")["ignorePatterns"]).filter(
    (path) => !/^(dist|wasm|test-build)(\/|$)/.test(path),
  );
  assert.deepEqual(ignored.toSorted(), archivedSources.toSorted());
});
