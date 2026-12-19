// The Iris extension: a thin client that starts `iris lsp` for Iris 1.0 reader specs.
import * as vscode from "vscode";

import { ServerNotices } from "./notice.ts";
import { IrisServer, type ServerStatus } from "./server.ts";
import { VersionProbe } from "./version.ts";

/**
 * What activate returns. The extension's tests read the server status through
 * it; it is not a public contract and can change in any release.
 */
export interface IrisTestExports {
  status(): ServerStatus;
  readonly onDidChangeStatus: vscode.Event<ServerStatus>;
}

let server: IrisServer | undefined;

export function activate(context: vscode.ExtensionContext): IrisTestExports {
  const output = vscode.window.createOutputChannel("Iris Language Server", { log: true });
  const current = new IrisServer(output, new ServerNotices(output), new VersionProbe());
  server = current;
  context.subscriptions.push(
    output,
    current,
    vscode.commands.registerCommand("iris.restartServer", () => current.restart()),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration("iris.server.path")) {
        void current.restart();
      }
    }),
  );
  void current.start();
  return {
    status: () => current.status(),
    onDidChangeStatus: current.onDidChangeStatus,
  };
}

/** Stops the server the way the restart command does: shutdown, then exit. */
export function deactivate(): Promise<void> | undefined {
  return server?.stop();
}
