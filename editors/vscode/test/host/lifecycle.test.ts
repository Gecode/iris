import assert from "node:assert/strict";
import { mkdtempSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import * as vscode from "vscode";

import type { IrisTestExports } from "../../src/extension.ts";
import type { ServerStatus } from "../../src/server.ts";
import {
  openSpec,
  replaceText,
  serverRunning,
  setServerPath,
  testExecutable,
  untilDiagnostics,
  untilStatus,
} from "./support.ts";

/** Waits for PREVIOUS to have exited and a different server to run. */
async function replaced(api: IrisTestExports, previous: ServerStatus): Promise<ServerStatus> {
  const status = await untilStatus(
    api,
    ({ state, pid, exits }) =>
      state === "running" &&
      pid !== undefined &&
      pid !== previous.pid &&
      exits.some((exit) => exit.pid === previous.pid),
    `the server that replaces process ${previous.pid}`,
  );
  const exit = status.exits.find(({ pid }) => pid === previous.pid);
  assert.deepEqual(
    exit,
    { pid: previous.pid, code: 0, signal: null },
    "the old server did not shut down",
  );
  return status;
}

describe("lifecycle", () => {
  let api: IrisTestExports;
  before(async () => {
    api = await serverRunning();
  });

  it("restarts with shutdown and exit, and the new server publishes diagnostics", async () => {
    const document = await openSpec("lifecycle.iris");
    const original = document.getText();
    const before = api.status();
    await vscode.commands.executeCommand("iris.restartServer");
    await replaced(api, before);

    await replaceText(document, original.replace("duration: 0..", "duration: 0..limit"));
    await untilDiagnostics(
      document.uri,
      (diagnostics) => diagnostics.some(({ range }) => range.start.line === 5),
      "a diagnostic from the new server",
    );
    await replaceText(document, original);
    await untilDiagnostics(
      document.uri,
      (diagnostics) => diagnostics.length === 0,
      "no diagnostics",
    );
  });

  it("restarts when iris.server.path changes", async () => {
    const executable = testExecutable();
    const directory = mkdtempSync(path.join(tmpdir(), "iris-vscode-link-"));
    const link = path.join(directory, "iris");
    symlinkSync(executable, link);
    try {
      const before = api.status();
      await setServerPath(link);
      const after = await replaced(api, before);
      assert.equal(after.executable, link);
    } finally {
      await setServerPath(executable);
      rmSync(directory, { recursive: true, force: true });
    }
    await serverRunning();
  });
});
