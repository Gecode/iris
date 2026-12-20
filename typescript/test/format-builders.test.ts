// The hand-written builders in examples/, one per format in formats/.
//
// The Rust conformance runner judges every case of a format through
// test/format-builder-driver.ts, which answers with the spec that the
// format's builder builds instead of the case's own: the same case loading,
// parameters, operation, and comparison of data or error. The runner comes
// from the Rust workspace through Cargo.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readdirSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { translateSpans } from "./format-builder-driver.ts";

const root = fileURLToPath(new URL("../..", import.meta.url));
const driver = fileURLToPath(new URL("format-builder-driver.ts", import.meta.url));
const builders = [
  "binpack",
  "cvrplib",
  "dimacs-cnf",
  "dimacs-col",
  "jobshop",
  "nonogram",
  "psplib",
  "qaplib",
  "sudoku",
  "taillard",
  "tsplib",
  "tsptw",
  "wcnf",
];

/** The names of the directories in `path`. */
function directories(path: string): string[] {
  return readdirSync(path, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .toSorted();
}

test("every format has a builder", () => {
  assert.deepEqual(directories(`${root}formats`), builders);
  const examples = readdirSync(`${root}typescript/examples`);
  assert.deepEqual(
    examples.filter((file) => /^build-.*\.ts$/.test(file)).toSorted(),
    builders.map((format) => `build-${format}.ts`),
  );
});

/** `word` in single quotes, which the runner's command line splits on. */
function quoted(word: string): string {
  return `'${word.replaceAll("'", "'\\''")}'`;
}

for (const format of builders) {
  test(`every ${format} case reads through its builder`, (t) => {
    const command = [process.execPath, driver, format].map(quoted).join(" ");
    const runner = ["run", "--quiet", "--locked", "-p", "gecode-iris-conformance", "--"];
    const result = spawnSync(
      "cargo",
      [...runner, "run", "--version", "1.0", "--driver", command, `${root}formats/${format}`],
      { cwd: `${root}rust`, encoding: "utf8" },
    );
    const report = result.stdout + result.stderr;
    const summary = /^Summary: total=(\d+) pass=(\d+) .*$/m.exec(result.stdout);
    assert.ok(summary !== null, `no summary in the report:\n${report}`);
    const [total, passed] = [Number(summary[1]), Number(summary[2])];
    assert.equal(total, directories(`${root}formats/${format}/cases`).length, report);
    assert.equal(passed, total, report);
    assert.doesNotMatch(summary[0], /skipped=/, report);
    assert.doesNotMatch(result.stdout, /^(SKIP|UNREPRESENTABLE)\b/m, report);
    assert.equal(result.status, 0, report);
    t.diagnostic(`${passed} of ${total} cases pass`);
  });
}

const BUILT = Buffer.from('check x > 0 "positive"\nx: int\n');
const READER = Buffer.from('x: int\ncheck x > 0 "positive"\n');

/** An error answer with a spec span from `start` to `end` and an input path. */
function answer(start: number, end: number, path = '["x"]'): string {
  const span = `{"column":1,"end":${end},"line":1,"origin":null,"start":${start}}`;
  return `{"code":"E-CHECK-FAILED","path":${path},"spec_span":${span},"value":18446744073709551615}`;
}

test("a spec span that selects the same token takes the reader spec's place", () => {
  const translated = translateSpans(
    { answer: answer(0, 5), source: BUILT },
    { answer: answer(7, 12), source: READER },
  );
  assert.deepEqual(translated, { answer: answer(7, 12), mismatch: null });
});

test("spec spans that select other tokens, or answers that differ elsewhere, stay", () => {
  const otherToken = translateSpans(
    { answer: answer(0, 5), source: BUILT },
    { answer: answer(0, 5), source: READER },
  );
  assert.equal(otherToken.answer, answer(0, 5));
  assert.match(otherToken.mismatch ?? "", /selects "check" in the built spec but "x: in"/);
  const otherPath = translateSpans(
    { answer: answer(0, 5, '["y"]'), source: BUILT },
    { answer: answer(7, 12), source: READER },
  );
  assert.deepEqual(otherPath, {
    answer: answer(0, 5, '["y"]'),
    mismatch: "the answers differ outside their spec spans",
  });
  const past = translateSpans(
    { answer: answer(0, 99), source: BUILT },
    { answer: answer(7, 99), source: READER },
  );
  assert.equal(past.mismatch, "spec span 0 lies outside its reader spec");
});
