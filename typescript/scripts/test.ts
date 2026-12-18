// Runs the active test files with node:test: every test/**/*.test.ts except
// the files that conformance/gaps/typescript-tests.json archives.
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { activeTests } from "../test/archived.ts";

const packageDirectory = fileURLToPath(new URL("..", import.meta.url));
const result = spawnSync(process.execPath, ["--expose-gc", "--test", ...activeTests()], {
  cwd: packageDirectory,
  stdio: "inherit",
});
process.exitCode = result.status ?? 1;
