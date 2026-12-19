import assert from "node:assert/strict";
import { mkdtempSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import * as vscode from "vscode";

import type { IrisTestExports } from "../../src/extension.ts";
import {
  openSpec,
  serverRunning,
  setServerPath,
  syntaxTokens,
  testExecutable,
  untilStatus,
  workspaceDirectory,
} from "./support.ts";

describe("missing server", () => {
  let api: IrisTestExports;
  before(async () => {
    api = await serverRunning();
  });
  after(async () => {
    await serverRunning();
  });

  it("warns once about an unusable setting and keeps highlighting", async () => {
    const before = api.status();
    const absent = path.join(workspaceDirectory(), "no-such-directory", "iris");
    await setServerPath(absent);
    const missing = await untilStatus(api, ({ state }) => state === "missing", "a missing server");
    assert.equal(missing.missingNotices, before.missingNotices + 1);
    assert.equal(missing.pid, undefined);
    assert.deepEqual(
      missing.exits.find(({ pid }) => pid === before.pid),
      { pid: before.pid, code: 0, signal: null },
      "the previous server did not shut down",
    );

    const document = await openSpec("missing.iris");
    const tokens = await syntaxTokens(document);
    assert.ok(tokens.some(({ t }) => /\bkeyword\.control\.iris\b/.test(t)));

    // Neither reopening the file nor restarting repeats the warning.
    await vscode.commands.executeCommand("workbench.action.closeActiveEditor");
    await openSpec("missing.iris");
    await vscode.commands.executeCommand("iris.restartServer");
    const after = api.status();
    assert.equal(after.state, "missing");
    assert.equal(after.missingNotices, missing.missingNotices);

    await setServerPath(testExecutable());
    await serverRunning();
  });

  it("finds iris on PATH when the setting is empty", async () => {
    const directory = mkdtempSync(path.join(tmpdir(), "iris-vscode-path-"));
    const link = path.join(directory, "iris");
    symlinkSync(testExecutable(), link);
    const original = process.env["PATH"];
    process.env["PATH"] = `relative-entry${path.delimiter}${directory}`;
    try {
      await setServerPath("");
      const found = await untilStatus(
        api,
        ({ state, executable }) => state === "running" && executable === link,
        `a server from ${link}`,
      );
      assert.ok(found.pid !== undefined);
    } finally {
      process.env["PATH"] = original;
      await setServerPath(testExecutable());
      rmSync(directory, { recursive: true, force: true });
    }
  });
});
