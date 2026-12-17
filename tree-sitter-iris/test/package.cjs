const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");
const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const root = path.resolve(__dirname, "..");
const consumer = fs.mkdtempSync(path.join(os.tmpdir(), "iris-tree-consumer-"));
function run(command, args, cwd = root) {
  const result = spawnSync(command, args, { cwd, encoding: "utf8" });
  assert.equal(result.status, 0, `${command}: ${result.stdout}\n${result.stderr}`);
  return result.stdout;
}
try {
  const packed = JSON.parse(run("npm", ["pack", "--json", "--pack-destination", consumer]));
  fs.writeFileSync(
    path.join(consumer, "package.json"),
    JSON.stringify({
      private: true,
      allowScripts: { "tree-sitter": true, "tree-sitter-iris": true },
    }),
  );
  run("npm", ["install", path.join(consumer, packed[0].filename), "tree-sitter@0.25.0"], consumer);
  fs.writeFileSync(
    path.join(consumer, "check.cjs"),
    `
    const assert = require('node:assert/strict');
    const fs = require('node:fs');
    const path = require('node:path');
    const Parser = require('tree-sitter');
    const {iris, pattern} = require('tree-sitter-iris');
    for (const [language, source] of [[iris, 'n: int\\n'], [pattern, 'p {n:0..}']]) {
      const tree = new Parser().setLanguage(language).parse(source);
      assert(!tree.rootNode.hasError, tree.rootNode.toString());
    }
    const root = path.dirname(require.resolve('tree-sitter-iris/package.json'));
    for (const file of ['highlights', 'locals', 'folds', 'indents', 'tags', 'injections'])
      new Parser.Query(iris, fs.readFileSync(path.join(root, 'queries', file + '.scm'), 'utf8'));
    new Parser.Query(pattern, fs.readFileSync(path.join(root, 'pattern/queries/highlights.scm'), 'utf8'));
  `,
  );
  run(process.execPath, ["check.cjs"], consumer);
  console.log("Packed npm consumer loaded both languages and all query assets.");
} finally {
  fs.rmSync(consumer, { recursive: true, force: true });
}
