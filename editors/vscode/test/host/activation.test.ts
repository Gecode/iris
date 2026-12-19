import assert from "node:assert/strict";

import * as vscode from "vscode";

import type { IrisTestExports } from "../../src/extension.ts";
import {
  EXTENSION_ID,
  openSpec,
  setServerPath,
  syntaxTokens,
  testExecutable,
  untilActive,
  untilStatus,
} from "./support.ts";

describe("activation", () => {
  it("opens .iris files as Iris, highlights them and starts the server", async () => {
    const extension = vscode.extensions.getExtension<IrisTestExports>(EXTENSION_ID);
    assert.ok(extension !== undefined, `${EXTENSION_ID} is not installed`);
    assert.equal(extension.isActive, false, "the extension is active before any Iris file opens");

    // Configure the server before the first Iris file activates the extension.
    const executable = testExecutable();
    await setServerPath(executable);
    const document = await openSpec("activation.iris");
    assert.equal(document.languageId, "iris");
    await untilActive(extension);
    const status = await untilStatus(
      extension.exports,
      ({ state }) => state === "running",
      "a running server",
    );
    assert.equal(status.executable, executable);
    assert.ok(status.pid !== undefined && status.pid > 0);
    assert.equal(status.missingNotices, 0);
    assert.equal(status.unsupportedNotices, 0);
    assert.deepEqual(status.exits, []);

    const tokens = await syntaxTokens(document);
    for (const token of tokens) {
      assert.ok(token.t.startsWith("source.iris.1.0"), `${token.c} has the scopes ${token.t}`);
    }
    const scopes = (text: string): string | undefined => tokens.find(({ c }) => c === text)?.t;
    assert.match(scopes("line") ?? "", /\bkeyword\.control\.iris\b/);
    assert.match(scopes("check") ?? "", /\bkeyword\.control\.iris\b/);
    assert.match(scopes("machine used twice") ?? "", /\bstring\.quoted\.double\.iris\b/);
  });
});
