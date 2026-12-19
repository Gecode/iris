// Shared steps of the extension host tests, which run against a real iris binary.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, writeFileSync } from "node:fs";
import path from "node:path";

import * as vscode from "vscode";

import type { IrisTestExports } from "../../src/extension.ts";
import { checkExecutable } from "../../src/lookup.ts";
import type { ServerStatus } from "../../src/server.ts";

export const EXTENSION_ID = "gecode.iris";

/** The bound of every wait; Mocha's own timeout is longer. */
const WAIT_MS = 30_000;

/** The 1.0 reader spec the tests open, copied into the workspace at run time. */
const FIXTURE = "conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris";

export function testExecutable(): string {
  const value = process.env["IRIS_TEST_EXECUTABLE"] ?? "";
  const build = "cargo build --locked -p gecode-iris-cli --bin iris";
  assert.ok(
    path.isAbsolute(value) && checkExecutable(value) === undefined,
    `IRIS_TEST_EXECUTABLE must name an absolute, executable iris binary (got "${value}"); ` +
      `build one with \`${build}\` in rust/`,
  );
  return value;
}

export function workspaceDirectory(): string {
  const folder = vscode.workspace.workspaceFolders?.[0];
  assert.ok(folder !== undefined, "the tests need a workspace folder");
  return folder.uri.fsPath;
}

/** Copies the fixture into the workspace as NAME, or writes TEXT there, and opens it. */
export async function openSpec(name: string, text?: string): Promise<vscode.TextDocument> {
  const file = path.join(workspaceDirectory(), name);
  if (text === undefined) {
    copyFileSync(path.join(repository(), FIXTURE), file);
  } else {
    writeFileSync(file, text);
  }
  const document = await vscode.workspace.openTextDocument(vscode.Uri.file(file));
  await vscode.window.showTextDocument(document);
  return document;
}

export async function irisExports(): Promise<IrisTestExports> {
  const extension = vscode.extensions.getExtension<IrisTestExports>(EXTENSION_ID);
  assert.ok(extension !== undefined, `${EXTENSION_ID} is not installed`);
  return extension.activate();
}

export async function setServerPath(value: string): Promise<void> {
  await vscode.workspace
    .getConfiguration("iris")
    .update("server.path", value, vscode.ConfigurationTarget.Global);
}

/**
 * Configures the test executable before anything activates the extension,
 * and waits until a server from it runs.
 */
export async function serverRunning(): Promise<IrisTestExports> {
  const executable = testExecutable();
  if (vscode.workspace.getConfiguration("iris").get("server.path") !== executable) {
    await setServerPath(executable);
  }
  const api = await irisExports();
  if (!["running", "starting"].includes(api.status().state)) {
    await vscode.commands.executeCommand("iris.restartServer");
  }
  await untilStatus(
    api,
    (status) => status.state === "running" && status.executable === executable,
    `a running server from ${executable}`,
  );
  return api;
}

export function untilStatus(
  api: IrisTestExports,
  accept: (status: ServerStatus) => boolean,
  description: string,
): Promise<ServerStatus> {
  return until(
    () => {
      const status = api.status();
      return accept(status) ? status : undefined;
    },
    [api.onDidChangeStatus],
    () => `${description}; the status is ${JSON.stringify(api.status())}`,
  );
}

export function untilDiagnostics(
  uri: vscode.Uri,
  accept: (diagnostics: readonly vscode.Diagnostic[]) => boolean,
  description: string,
): Promise<readonly vscode.Diagnostic[]> {
  return until(
    () => {
      const diagnostics = vscode.languages.getDiagnostics(uri);
      return accept(diagnostics) ? diagnostics : undefined;
    },
    [vscode.languages.onDidChangeDiagnostics],
    () =>
      `${description}; the diagnostics are ${JSON.stringify(vscode.languages.getDiagnostics(uri))}`,
  );
}

/**
 * Waits for activation, which VS Code starts when it opens an Iris document.
 * The API has no activation event, so this polls.
 */
export async function untilActive(extension: vscode.Extension<unknown>): Promise<void> {
  const poll = new vscode.EventEmitter<void>();
  const interval = setInterval(() => poll.fire(), 50);
  try {
    await until(
      () => (extension.isActive ? true : undefined),
      [poll.event],
      () => `the activation of ${extension.id}`,
    );
  } finally {
    clearInterval(interval);
    poll.dispose();
  }
}

/**
 * Resolves with the first value PROBE returns, checking now and after each
 * event, and fails after a bounded time.
 */
export function until<T>(
  probe: () => T | undefined,
  events: readonly vscode.Event<unknown>[],
  describe: () => string,
): Promise<T> {
  return new Promise((resolve, reject) => {
    const subscriptions: vscode.Disposable[] = [];
    const finish = (settle: () => void): void => {
      clearTimeout(timer);
      for (const subscription of subscriptions) {
        subscription.dispose();
      }
      settle();
    };
    const check = (): void => {
      const value = probe();
      if (value !== undefined) {
        finish(() => resolve(value));
      }
    };
    const timer = setTimeout(
      () => finish(() => reject(new Error(`timed out waiting for ${describe()}`))),
      WAIT_MS,
    );
    for (const event of events) {
      subscriptions.push(event(check));
    }
    check();
  });
}

/** Replaces the whole document's text and leaves it unsaved. */
export async function replaceText(document: vscode.TextDocument, text: string): Promise<void> {
  const edit = new vscode.WorkspaceEdit();
  const whole = new vscode.Range(
    document.positionAt(0),
    document.positionAt(document.getText().length),
  );
  edit.replace(document.uri, whole, text);
  assert.ok(await vscode.workspace.applyEdit(edit), "the edit was not applied");
}

export async function applyEdits(
  document: vscode.TextDocument,
  edits: readonly vscode.TextEdit[],
): Promise<void> {
  const edit = new vscode.WorkspaceEdit();
  edit.set(document.uri, [...edits]);
  assert.ok(await vscode.workspace.applyEdit(edit), "the edits were not applied");
}

/** A round trip that proves the server holds the document's current version. */
export async function documentSymbols(document: vscode.TextDocument): Promise<unknown[]> {
  return (
    (await vscode.commands.executeCommand<unknown[] | undefined>(
      "vscode.executeDocumentSymbolProvider",
      document.uri,
    )) ?? []
  );
}

/** What `iris fmt` prints for TEXT at FILE, the CLI's form of the server's formatting. */
export function formatWithCli(text: string, file: string): string {
  const result = spawnSync(testExecutable(), ["fmt", "-", "--stdin-filepath", file], {
    input: text,
    encoding: "utf8",
  });
  assert.equal(result.status, 0, `iris fmt failed: ${result.stderr}`);
  return result.stdout;
}

export interface SyntaxToken {
  /** The token's text. */
  readonly c: string;
  /** Its scopes, separated by spaces. */
  readonly t: string;
}

/** The TextMate tokens of a document, through VS Code's internal test command. */
export async function syntaxTokens(document: vscode.TextDocument): Promise<readonly SyntaxToken[]> {
  const tokens = await vscode.commands.executeCommand<SyntaxToken[] | undefined>(
    "_workbench.captureSyntaxTokens",
    document.uri,
  );
  assert.ok(tokens !== undefined && tokens.length > 0, "VS Code returned no syntax tokens");
  return tokens;
}

function repository(): string {
  const value = process.env["IRIS_REPOSITORY"];
  assert.ok(value !== undefined && value !== "", "IRIS_REPOSITORY must name the repository root");
  return value;
}
