const fs = require("node:fs");
const path = require("node:path");
const assert = require("node:assert/strict");
const Parser = require("tree-sitter");
const languages = require("..");
const root = path.resolve(__dirname, "..");
const queryNames = ["highlights", "locals", "folds", "indents", "tags", "injections"];
const queries = queryNames.map(
  (name) =>
    new Parser.Query(
      languages.iris,
      fs.readFileSync(path.join(root, "queries", `${name}.scm`), "utf8"),
    ),
);
const patternHighlights = new Parser.Query(
  languages.pattern,
  fs.readFileSync(path.join(root, "pattern/queries/highlights.scm"), "utf8"),
);
function parser(language = languages.iris) {
  return new Parser().setLanguage(language);
}
function position(source, index) {
  const lines = source.slice(0, index).split("\n");
  return { row: lines.length - 1, column: lines.at(-1).length };
}
function signature(node) {
  return [
    node.type,
    node.startIndex,
    node.endIndex,
    node.startPosition,
    node.endPosition,
    node.isError,
    node.isMissing,
    node.children.map(signature),
  ];
}
function captures(query, tree) {
  return query
    .captures(tree.rootNode)
    .map(({ name, node }) => [name, node.text, node.startIndex, node.endIndex]);
}
function queryResults(tree) {
  return queries.map((query) => captures(query, tree));
}
function injections(tree, source) {
  return queries
    .at(-1)
    .matches(tree.rootNode)
    .map((match) => {
      assert.equal(match.setProperties["injection.language"], "iris_pattern");
      const content = match.captures.find((c) => c.name === "injection.content").node;
      const injected = parser(languages.pattern).parse(source, null, {
        includedRanges: [
          {
            startIndex: content.startIndex,
            endIndex: content.endIndex,
            startPosition: content.startPosition,
            endPosition: content.endPosition,
          },
        ],
      });
      return { content, tree: injected, captures: captures(patternHighlights, injected) };
    });
}
function editAndCompare(source, start, removed, inserted, language = languages.iris) {
  const p = parser(language);
  let tree = p.parse(source);
  const edited = source.slice(0, start) + inserted + source.slice(start + removed);
  tree.edit({
    startIndex: start,
    oldEndIndex: start + removed,
    newEndIndex: start + inserted.length,
    startPosition: position(source, start),
    oldEndPosition: position(source, start + removed),
    newEndPosition: position(edited, start + inserted.length),
  });
  tree = p.parse(edited, tree);
  const fresh = p.parse(edited);
  assert.deepEqual(signature(tree.rootNode), signature(fresh.rootNode));
  if (language === languages.iris) {
    assert.deepEqual(queryResults(tree), queryResults(fresh));
    assert.deepEqual(
      injections(tree, edited).map((i) => [signature(i.tree.rootNode), i.captures]),
      injections(fresh, edited).map((i) => [signature(i.tree.rootNode), i.captures]),
    );
  } else assert.deepEqual(captures(patternHighlights, tree), captures(patternHighlights, fresh));
  return edited;
}
module.exports = {
  parser,
  queries,
  queryNames,
  captures,
  injections,
  editAndCompare,
  languages,
  root,
};
