import assert from "node:assert/strict";

import * as vscode from "vscode";

import { applyEdits, formatWithCli, openSpec, serverRunning } from "./support.ts";

const OPTIONS: vscode.FormattingOptions = { tabSize: 2, insertSpaces: true };

const MISFORMATTED = `n:   1..
jobs: [n]   line {
      m: 0..
  steps:[m]{machine: 0..<m
 duration: 0..}
  check distinct(steps.machine) "machine used twice"
}
`;

async function formatDocument(document: vscode.TextDocument): Promise<vscode.TextEdit[]> {
  return (
    (await vscode.commands.executeCommand<vscode.TextEdit[] | undefined>(
      "vscode.executeFormatDocumentProvider",
      document.uri,
      OPTIONS,
    )) ?? []
  );
}

describe("formatting", () => {
  before(serverRunning);

  it("formats a document as iris fmt does, and then has nothing to change", async () => {
    const document = await openSpec("format-document.iris", MISFORMATTED);
    const expected = formatWithCli(MISFORMATTED, document.uri.fsPath);
    assert.notEqual(expected, MISFORMATTED);

    const edits = await formatDocument(document);
    assert.ok(edits.length > 0, "the server returned no formatting edits");
    await applyEdits(document, edits);
    assert.equal(document.getText(), expected);
    assert.deepEqual(await formatDocument(document), []);
  });

  it("formats only the statement in a range", async () => {
    const document = await openSpec("format-range.iris", MISFORMATTED);
    const first = document.lineAt(0).range;
    const edits =
      (await vscode.commands.executeCommand<vscode.TextEdit[] | undefined>(
        "vscode.executeFormatRangeProvider",
        document.uri,
        first,
        OPTIONS,
      )) ?? [];
    assert.ok(edits.length > 0, "the server returned no range formatting edits");
    for (const edit of edits) {
      assert.ok(
        first.contains(edit.range),
        `the edit at ${JSON.stringify(edit.range)} leaves line 1`,
      );
    }
    await applyEdits(document, edits);
    const [head, ...rest] = MISFORMATTED.split("\n");
    assert.notEqual(head, "n: 1..");
    assert.equal(document.getText(), ["n: 1..", ...rest].join("\n"));
  });
});
