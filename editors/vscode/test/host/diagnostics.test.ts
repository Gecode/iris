import assert from "node:assert/strict";

import * as vscode from "vscode";

import {
  documentSymbols,
  openSpec,
  replaceText,
  serverRunning,
  untilDiagnostics,
} from "./support.ts";

describe("diagnostics", () => {
  before(serverRunning);

  it("appear on an edit and clear when it is undone", async () => {
    const document = await openSpec("diagnostics.iris");
    const original = document.getText();
    assert.ok((await documentSymbols(document)).length > 0, "the server has no outline");
    assert.deepEqual(vscode.languages.getDiagnostics(document.uri), []);

    await replaceText(document, original.replace("machine: 0..<m", "machine: 0..<k"));
    const [diagnostic] = await untilDiagnostics(
      document.uri,
      (diagnostics) => diagnostics.length > 0,
      "a diagnostic for the unknown name",
    );
    assert.ok(diagnostic !== undefined);
    assert.equal(diagnostic.severity, vscode.DiagnosticSeverity.Error);
    assert.equal(diagnostic.range.start.line, 4);
    assert.equal(document.getText(diagnostic.range), "k");
    const code = diagnostic.code;
    assert.ok(typeof code === "object", `the code ${JSON.stringify(code)} has no link`);
    assert.equal(code.value, "E-SOURCE-NAME");
    assert.equal(
      code.target.toString(true),
      "https://iris.gecode.dev/specification/1.0/errors/#e-source-name",
    );

    await replaceText(document, original);
    await untilDiagnostics(
      document.uri,
      (diagnostics) => diagnostics.length === 0,
      "no diagnostics",
    );
  });
});
