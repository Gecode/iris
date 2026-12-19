// The Iris 1.0 suite and the format library through test/conformance-driver.ts
// and the Rust runner, which comes from the Rust workspace through Cargo.
//
// The binding adds no reader behavior, so it fails exactly the cases that
// conformance/gaps/rust.json leaves unfinished in the Rust reader, for the
// same reasons. Every other case must pass. This development accounting is
// not a conformance pass.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { relative } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../..", import.meta.url));
const driver = fileURLToPath(new URL("conformance-driver.ts", import.meta.url));
const OPENING = [
  "conformance/cases/1.0/spec-examples/README--opening-jobshop",
  "conformance/cases/1.0/read/opening-jobshop-duplicate",
  "conformance/cases/1.0/read/opening-jobshop-missing-duration",
];
/** The runner's report line for a driver that refuses a request. */
const MISUSE = "driver misuse (exit 2)";

function field(object: unknown, name: string): unknown {
  return Reflect.get(Object(object), name);
}

/** The driver, language and the kind of each unfinished case of rust.json. */
function readGaps(): { driver: unknown; language: unknown; kinds: Map<string, unknown> } {
  const gaps: unknown = JSON.parse(
    readFileSync(new URL("../../conformance/gaps/rust.json", import.meta.url), "utf8"),
  );
  const cases: [string, unknown][] = Object.entries(Object(field(gaps, "cases")));
  return {
    driver: field(gaps, "driver"),
    language: field(gaps, "language"),
    kinds: new Map(cases.map(([path, gap]) => [path, field(gap, "kind")])),
  };
}

/** `word` in single quotes, which the runner's command line splits on. */
function quoted(word: string): string {
  return `'${word.replaceAll("'", "'\\''")}'`;
}

/** Each case's status and the detail lines of its report, keyed by its path from the root. */
function runSuite(): Map<string, { status: string; details: string[] }> {
  const command = [process.execPath, driver].map(quoted).join(" ");
  const runner = ["run", "--quiet", "--locked", "-p", "gecode-iris-conformance", "--"];
  const result = spawnSync(
    "cargo",
    [
      ...runner,
      "run",
      "--version",
      "1.0",
      "--driver",
      command,
      `${root}conformance/cases/1.0`,
      `${root}formats`,
    ],
    { cwd: `${root}rust`, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
  );
  assert.match(result.stdout, /^Summary: /m, result.stdout + result.stderr);
  const cases = new Map<string, { status: string; details: string[] }>();
  let current: string[] = [];
  for (const line of result.stdout.split("\n")) {
    const match = /^(PASS|FAIL|XFAIL|XPASS|UNREPRESENTABLE|SKIP) (.*)$/.exec(line);
    if (match?.[1] !== undefined && match[2] !== undefined) {
      current = [];
      cases.set(relative(root, match[2]).split("\\").join("/"), {
        status: match[1],
        details: current,
      });
    } else if (line.startsWith("  ")) {
      current.push(line.trim());
    }
  }
  return cases;
}

test("the binding fails only the unfinished Rust cases", () => {
  const gaps = readGaps();
  assert.deepEqual([gaps.driver, gaps.language], ["rust", "1.0"]);
  const cases = runSuite();
  for (const { status } of cases.values()) {
    assert.ok(status === "PASS" || status === "FAIL", status);
  }
  for (const path of OPENING) {
    assert.equal(cases.get(path)?.status, "PASS", cases.get(path)?.details.join("\n"));
  }
  assert.ok(
    [...cases.keys()].some((path) => path.startsWith("formats/")),
    "no format case ran",
  );
  const failed = [...cases].filter(([, { status }]) => status === "FAIL");
  const unlisted = failed.filter(([path]) => !gaps.kinds.has(path));
  assert.deepEqual(unlisted, [], "unlisted failures");
  const failedPaths = new Set(failed.map(([path]) => path));
  const stale = [...gaps.kinds.keys()].filter((path) => !failedPaths.has(path));
  assert.deepEqual(stale, [], "stale gaps");
  // A refused request is always a transport gap. The converse does not hold:
  // the Rust driver refuses dzn before it parses the reader spec, while this
  // driver parses first and can report an unfinished language feature.
  for (const [path, { details }] of failed) {
    if (details.some((detail) => detail.includes(MISUSE))) {
      assert.equal(gaps.kinds.get(path), "transport", `${path}\n${details.join("\n")}`);
    }
  }
});
