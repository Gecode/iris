const { test } = require("node:test");
const assert = require("node:assert/strict");
const {
  parser,
  queries,
  queryNames,
  captures,
  injections,
  editAndCompare,
  languages,
} = require("./helpers.cjs");
const fixtures = require("./fixtures.cjs");
for (const [name, source] of fixtures)
  test(name, () => {
    const tree = parser().parse(source);
    assert.equal(tree.rootNode.hasError, false, tree.rootNode.toString());
  });
test("queries describe declarations, scopes, paths, binders and variant tags", () => {
  const source =
    'type T = int\nparam n: int\nrows: [n as i] { value: T }\nlet total = sum(r in rows: r.value)\nx: choice { "a" => tag {} }\n';
  const tree = parser().parse(source);
  assert(!tree.rootNode.hasError);
  const found = Object.fromEntries(queries.map((q, i) => [queryNames[i], captures(q, tree)]));
  for (const [query, capture, text] of [
    ["highlights", "type.definition", "T"],
    ["highlights", "function.call", "sum"],
    ["highlights", "constructor", "tag"],
    ["highlights", "property", "value"],
    ["locals", "local.definition", "r"],
    ["locals", "local.definition", "i"],
    ["locals", "local.reference", "rows"],
    ["tags", "name", "total"],
    ["folds", "fold", "{ value: T }"],
    ["indents", "indent.end", "}"],
  ]) {
    assert(
      found[query].some((c) => c[0] === capture && c[1] === text),
      `${query} ${capture} ${text}`,
    );
  }
  assert.equal(found.locals.filter((c) => c[0] === "local.scope").length, 5);
  const name = found.tags.find((c) => c[0] === "name" && c[1] === "total");
  assert.equal(name[2], source.indexOf("total"));
  assert.equal(name[3], name[2] + 5);
});
test("pattern injections decode source escapes and preserve navigation ranges", () => {
  const source = String.raw`format "ordinary {ignored:int}"
expect "ordinary {ignored:int}"
x = "ordinary {ignored:int}"
t: choice { "{lo:0..}-{hi:0..}" => interval {} }
sections until "END \u{7b}total:int\u{7d}" { count: "ordinary {ignored:int}" int }
line "é {{braces}} {n:0..} \u{7b}\u{78}:int\u{7d} {s:one of \"a\" | \"b\"}"
x: choice { line "{q:decimal places 2 > 0}" => tag {} }
`;
  const tree = parser().parse(source);
  assert(!tree.rootNode.hasError, tree.rootNode.toString());
  const injected = injections(tree, source);
  assert.equal(injected.length, 4);
  for (const result of injected)
    assert(!result.tree.rootNode.hasError, result.tree.rootNode.toString());
  const names = injected.flatMap((i) => i.captures).filter((c) => c[0] === "variable.definition");
  assert.deepEqual(
    names.map((c) => c[1]),
    ["lo", "hi", "total", "n", String.raw`\u{78}`, "s", "q"],
  );
  for (const [, text, start, end] of names) assert.equal(source.slice(start, end), text);
  assert(names.every((c) => c[2] >= injected[0].content.startIndex));
});
test("malformed patterns stay accepted by the outer grammar", () => {
  for (const source of [
    'line "{x}"\n',
    'line "{x:bogus(}"\n',
    'line "{x:int}{y:int}"\n',
    't: choice { "{x}" => token {} }\n',
    'sections until "END {x}" {}\n',
  ]) {
    const tree = parser().parse(source);
    assert(!tree.rootNode.hasError);
    assert.equal(injections(tree, source).length, 1);
  }
});
test("incremental edits inside captures, Unicode, CRLF, delimiters and open ranges", () => {
  for (const [source, old, inserted] of [
    ['line "é {n:0..}"\r\nx: int\r\n', "n:", "count:"],
    ['t: choice { "{lo:0..}-{hi:0..}" => interval {} }\n', "lo:", "lower:"],
    ['sections until "END \\u{7b}n:int\\u{7d}" {}\n', "n:", "total:"],
    ['line "é {n:0..}"\r\n', "é", "😀"],
    ["a: int\r\nb: int\r\n", "\r\n", ", "],
    ["x: { n: 0.., m: int }\n", "}", ""],
    ["x: [n +\n1] int\ny: [\nn] int\n", "] int\ny", " int\ny"],
    ["x = (n\n+ 1)\ny = (n\n+ 1)\n", "(", ""],
    ["x: matrix[1, 1] 0.. strict\n", " strict", "10 strict"],
    ['line "{n:int}"\nx: int\n', '"\nx:', "\nx:"],
  ]) {
    const at = source.indexOf(old);
    const changed = editAndCompare(source, at, old.length, inserted);
    editAndCompare(changed, at, inserted.length, old);
  }
  editAndCompare(String.raw`{n:0..} \u{7b}x:int\u{7d}`, 1, 1, "count", languages.pattern);
});
test("a break stands only where the grammar permits it", () => {
  for (const source of [
    "x\n: int\n",
    "x: [2]\nint\n",
    "let k = 1\n+ 2\n",
    "let k = -\n1\n",
    'x: one of "a"\n| "b"\n',
    'x: one of\n"a"\n',
    "x: 0..\nn + 1\n",
    "check x\nat x \"m\"\n",
    'let s = (\n"a\nb")\n',
    "let k = (1\r+ 2)\n",
    "x: int # a\vb\n",
    "x: int # a\fb\n",
    "x: int\n# a\vb\n",
    "x: [2 # a\fb\n] int\n",
  ]) {
    const tree = parser().parse(source);
    assert(tree.rootNode.hasError, `${JSON.stringify(source)}: ${tree.rootNode}`);
  }
});
test("recovery retains a following declaration", () => {
  for (const source of [
    'line "broken\nx: int\n',
    "a: [2] int)\nx: int\n",
    "a: int b: int\nx: int\n",
    "a: [2 int\nb: int\nx: int\n",
    "a: [2\nb: int\nx: int\n",
  ]) {
    const tree = parser().parse(source);
    assert(tree.rootNode.hasError);
    assert(
      tree.rootNode
        .descendantsOfType("read_declaration")
        .some((n) => n.childForFieldName("name")?.text === "x"),
      tree.rootNode.toString(),
    );
  }
});

test("pattern layouts and nested source-string escapes", () => {
  for (const source of [
    String.raw`{p:layouts { \"F\" => full, \"L\" => lower diagonal by rows, \"U\" => upper by columns }}`,
    String.raw`{s:one of \"a\\\"b\" | \"c\" as indices from 1}`,
    String.raw`\u{00007b}x:1..subtract 1\u{7d}`,
  ]) {
    const tree = parser(languages.pattern).parse(source);
    assert(!tree.rootNode.hasError, tree.rootNode.toString());
  }
});
