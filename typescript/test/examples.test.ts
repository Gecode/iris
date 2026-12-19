// The examples of the site's TypeScript guide, type-checked and run against the
// built package. The site renders each file in examples/ with its recorded
// output, so these tests keep the guide true. Examples run from the repository
// root, since they read files under conformance/. A `.sh` file holds an iris
// command, whose recorded output the site's checks compare with the CLI. The
// examples that conformance/gaps/typescript-tests.json archives keep their
// recordings for the saved revision and are not run.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { archivedFiles } from "./archived.ts";

const root = fileURLToPath(new URL("../..", import.meta.url));
const directory = fileURLToPath(new URL("../examples/", import.meta.url));

/** Examples that need another runtime, or that another example runs. */
const notRun = new Map([
  ["browser.ts", "a page loads it"],
  ["worker.ts", "workerd calls its fetch handler"],
  ["deadline-worker.ts", "deadline.ts runs it in a worker"],
]);

const archived = new Set(
  archivedFiles()
    .filter((path) => path.startsWith("examples/"))
    .map((path) => path.slice("examples/".length)),
);
const files = readdirSync(directory);
const sources = files.filter((file) => /\.(ts|cjs)$/.test(file)).toSorted();
const runnable = sources.filter((source) => !notRun.has(source) && !archived.has(source));
const commands = files.filter((file) => file.endsWith(".sh") && !archived.has(file));

function recording(source: string): string {
  return source.replace(/\.\w+$/, ".out");
}

test("exactly the runnable examples and the commands have a recorded output", () => {
  assert.deepEqual(
    files.filter((file) => file.endsWith(".out")).toSorted(),
    [...runnable, ...commands, ...archived].map(recording).toSorted(),
  );
  for (const source of notRun.keys()) {
    assert.ok(sources.includes(source), `examples/${source} is missing`);
  }
});

// The CLI's tests keep its recording of the same command current, so the
// guide's view cannot fall behind `iris gen --lang typescript`.
test("the view command's recording is the CLI's recording of the opening job shop", () => {
  const spec = "conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris";
  assert.equal(readFileSync(`${directory}view.sh`, "utf8"), `iris gen --lang typescript ${spec}\n`);
  assert.equal(
    readFileSync(`${directory}view.out`, "utf8"),
    readFileSync(`${root}rust/iris-cli/tests/fixtures/jobshop-view.ts`, "utf8"),
  );
});

test("every example type-checks against the built package", () => {
  const tsc = fileURLToPath(new URL("../node_modules/typescript/bin/tsc", import.meta.url));
  const result = spawnSync(process.execPath, [tsc, "-p", `${directory}tsconfig.json`], {
    encoding: "utf8",
  });
  assert.equal(result.status, 0, result.stdout + result.stderr);
});

for (const source of runnable) {
  test(`examples/${source} prints its recorded output`, () => {
    const result = spawnSync(process.execPath, [`${directory}${source}`], {
      cwd: root,
      encoding: "utf8",
    });
    assert.deepEqual({ status: result.status, stderr: result.stderr }, { status: 0, stderr: "" });
    assert.equal(result.stdout, readFileSync(`${directory}${recording(source)}`, "utf8"));
  });
}
