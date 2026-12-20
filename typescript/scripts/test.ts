// Runs every test/**/*.test.ts with node:test.
import { spawnSync } from "node:child_process";
import { globSync } from "node:fs";
import { fileURLToPath } from "node:url";

const packageDirectory = fileURLToPath(new URL("..", import.meta.url));
const tests = globSync("test/**/*.test.ts", { cwd: packageDirectory })
  .map((path) => path.split("\\").join("/"))
  .toSorted();
const result = spawnSync(process.execPath, ["--expose-gc", "--test", ...tests], {
  cwd: packageDirectory,
  stdio: "inherit",
});
process.exitCode = result.status ?? 1;
