import assert from "node:assert/strict";
import { chmodSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

import * as vscode from "vscode";

import type { IrisTestExports } from "../../src/extension.ts";
import {
  serverRunning,
  setServerPath,
  testExecutable,
  untilStatus,
  workspaceDirectory,
} from "./support.ts";

// The stub is a shell script, which Windows cannot run without a shell.
const describeOnUnix = process.platform === "win32" ? describe.skip : describe;

describeOnUnix("unsupported server", () => {
  let api: IrisTestExports;
  before(async () => {
    api = await serverRunning();
  });
  after(async () => {
    await setServerPath(testExecutable());
    await serverRunning();
  });

  it("refuses an iris that reads only Iris 0.1, and warns once", async () => {
    // A stand-in for the released 0.1.0, which logs how it is run.
    const stub = path.join(workspaceDirectory(), "iris-0.1");
    const log = `${stub}.log`;
    writeFileSync(stub, `#!/bin/sh\necho "$@" >> '${log}'\necho "iris 0.1.0 (languages: 0.1)"\n`);
    chmodSync(stub, 0o755);

    const before = api.status();
    await setServerPath(stub);
    const refused = await untilStatus(
      api,
      ({ state, executable }) => state === "unsupported" && executable === stub,
      `the refusal of ${stub}`,
    );
    assert.equal(refused.pid, undefined);
    assert.equal(refused.unsupportedNotices, before.unsupportedNotices + 1);
    assert.equal(refused.missingNotices, before.missingNotices);
    assert.deepEqual(
      refused.exits.find(({ pid }) => pid === before.pid),
      { pid: before.pid, code: 0, signal: null },
      "the previous server did not shut down",
    );
    assert.equal(readFileSync(log, "utf8"), "--version\n", "the stub was started as a server");

    // A restart asks again, and does not repeat the warning.
    await vscode.commands.executeCommand("iris.restartServer");
    const again = api.status();
    assert.equal(again.state, "unsupported");
    assert.equal(again.unsupportedNotices, refused.unsupportedNotices);
    assert.equal(readFileSync(log, "utf8"), "--version\n--version\n");
  });
});
