const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");
const assert = require("node:assert/strict");
const { parser, queries, injections, editAndCompare, root } = require("./helpers.cjs");
// Reuse the independent checker's UTF-8/NUL policy, with reader and library
// classifications kept separate. E-LIBRARY-SYNTAX never rejects the reader.
const program = `
import json, runpy, tomllib
from pathlib import Path
from lark import Lark
repo = Path.cwd().parent
checker = runpy.run_path(str(repo / 'rust/iris-conformance/src/grammar/lark_check.py'))
grammar = repo / 'spec/1.0/grammar.lark'
reader = Lark.open(str(grammar), parser='lalr')
library = Lark.open(str(grammar), parser='lalr', start='library_file')
results = []
for manifest in sorted((repo / 'conformance/cases/1.0').rglob('case.toml')):
    metadata = tomllib.loads(manifest.read_text())
    source, = [p for p in (manifest.parent/'spec.iris', manifest.parent/'spec.bin') if p.exists()]
    libraries = [{'path': str(manifest.parent/p), 'accepted': checker['recognize'](library, str(manifest.parent/p)) is None} for p in metadata.get('libraries', [])]
    error_file = manifest.parent/'error.json'
    code = json.loads(error_file.read_text()).get('code') if error_file.exists() else None
    try:
        source.read_bytes().decode('utf-8')
        encoding = True
    except UnicodeError:
        encoding = False
    results.append({'path': str(source), 'accepted': checker['recognize'](reader, str(source)) is None, 'encoding': encoding, 'libraries': libraries, 'code': code})
print(json.dumps(results))
`;
const result = spawnSync("uv", ["run", "--with", "lark==1.3.1", "python", "-c", program], {
  cwd: root,
  encoding: "utf8",
  maxBuffer: 8 * 1024 * 1024,
});
assert.equal(result.status, 0, result.stderr);
const cases = JSON.parse(result.stdout);
let positive = 0,
  negative = 0,
  edited = 0,
  injected = 0;
const failures = [];
for (const item of cases) {
  item.accepted ? positive++ : negative++;
  const bytes = fs.readFileSync(item.path);
  if (!item.encoding) {
    assert.throws(() => new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes));
    continue; // Rust tests edit/reparse the original invalid bytes as well.
  }
  const source = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes);
  const tree = parser().parse(source);
  if (!tree.rootNode.hasError !== item.accepted)
    failures.push(
      `${path.relative(root, item.path)}: expected ${item.accepted ? "accept" : "reject"}\n${tree.rootNode}`,
    );
  for (const query of queries) query.captures(tree.rootNode);
  injected += injections(tree, source).length;
  const insertion = "# incremental\r\n";
  const changed = editAndCompare(source, 0, 0, insertion);
  editAndCompare(changed, 0, insertion.length, "");
  edited++;
}
const libraries = cases.flatMap((c) => c.libraries);
assert.equal(
  libraries.filter((l) => !l.accepted).length,
  cases.filter((c) => c.code === "E-LIBRARY-SYNTAX").length,
);
assert.equal(cases.filter((c) => c.code === "E-LIBRARY-SYNTAX" && !c.accepted).length, 0);
console.log(
  `Draft corpus: ${cases.length} readers, ${positive} grammar-positive, ${negative} grammar-negative; ${libraries.length} libraries (${libraries.filter((l) => !l.accepted).length} rejected independently); ${edited * 2} UTF-8 edits, ${injected} injections; all six query sets executed.`,
);
assert.equal(failures.length, 0, failures.join("\n\n"));
