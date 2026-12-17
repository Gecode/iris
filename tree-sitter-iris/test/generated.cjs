const fs = require("node:fs");
const path = require("node:path");
const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const root = path.resolve(__dirname, "..");
for (const directory of [root, path.join(root, "pattern")]) {
  const files = [
    "parser.c",
    "grammar.json",
    "node-types.json",
    "tree_sitter/parser.h",
    "tree_sitter/alloc.h",
    "tree_sitter/array.h",
  ].map((p) => path.join(directory, "src", p));
  const before = files.map((p) => fs.readFileSync(p));
  const result = spawnSync("tree-sitter", ["generate"], { cwd: directory, stdio: "inherit" });
  assert.equal(result.status, 0);
  files.forEach((p, i) =>
    assert.deepEqual(fs.readFileSync(p), before[i], `stale generated file: ${p}`),
  );
}
console.log("Both generated languages are fresh (component-scoped byte comparison).");
