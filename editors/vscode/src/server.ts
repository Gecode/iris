// Owns the window's Iris language client and the `iris lsp` process it talks to.
import { spawn, type ChildProcess } from "node:child_process";

import * as vscode from "vscode";
import { LanguageClient, State, type LanguageClientOptions } from "vscode-languageclient/node";

import { checkExecutable, resolveServer } from "./lookup.ts";
import type { ServerNotices } from "./notice.ts";
import type { VersionProbe } from "./version.ts";

/**
 * `missing` means no usable executable was found, and `unsupported` that the
 * one found does not read Iris 1.0.
 */
export type ServerState = "stopped" | "starting" | "running" | "missing" | "unsupported" | "failed";

/** How one server process ended. */
export interface ServerExit {
  readonly pid: number;
  readonly code: number | null;
  readonly signal: NodeJS.Signals | null;
}

export interface ServerStatus {
  readonly state: ServerState;
  /** The executable of the current or last start. */
  readonly executable: string | undefined;
  /** The running process, if any. */
  readonly pid: number | undefined;
  /** Every process this window started that has ended, oldest first. */
  readonly exits: readonly ServerExit[];
  /** How many missing-server warnings this window has shown. */
  readonly missingNotices: number;
  /** How many warnings about an executable without Iris 1.0 this window has shown. */
  readonly unsupportedNotices: number;
}

/** How long a stop waits for the client's shutdown and exit, and then for the process. */
const STOP_TIMEOUT_MS = 2000;

/**
 * Starts, stops and restarts the server one operation at a time. A stop sends
 * shutdown and exit, waits for the process to end, and terminates it only if
 * it outlives the timeout.
 */
export class IrisServer implements vscode.Disposable {
  private queue: Promise<void> = Promise.resolve();
  private client: LanguageClient | undefined;
  private process: ChildProcess | undefined;
  private stopping = false;
  private state: ServerState = "stopped";
  private executable: string | undefined;
  private readonly exits: ServerExit[] = [];
  private readonly changes = new vscode.EventEmitter<ServerStatus>();

  readonly onDidChangeStatus: vscode.Event<ServerStatus> = this.changes.event;

  constructor(
    private readonly output: vscode.LogOutputChannel,
    private readonly notices: ServerNotices,
    private readonly versions: VersionProbe,
  ) {}

  status(): ServerStatus {
    return {
      state: this.state,
      executable: this.executable,
      pid: this.process?.pid,
      exits: [...this.exits],
      missingNotices: this.notices.missingCount,
      unsupportedNotices: this.notices.unsupportedCount,
    };
  }

  start(): Promise<void> {
    return this.enqueue(() => this.startNow());
  }

  stop(): Promise<void> {
    return this.enqueue(() => this.stopNow());
  }

  /** Restarts with the current setting and PATH, and asks each executable its version again. */
  restart(): Promise<void> {
    return this.enqueue(async () => {
      this.versions.forget();
      await this.stopNow();
      await this.startNow();
    });
  }

  dispose(): void {
    this.changes.dispose();
  }

  private enqueue(operation: () => Promise<void>): Promise<void> {
    const next = this.queue.then(operation, operation);
    this.queue = next.catch(() => undefined);
    return next;
  }

  private async startNow(): Promise<void> {
    const configured = vscode.workspace.getConfiguration("iris").get<string>("server.path") ?? "";
    const resolution = resolveServer({
      configured,
      env: process.env,
      platform: process.platform,
      checkExecutable,
    });
    if (resolution.kind === "missing") {
      this.executable = undefined;
      this.reportMissing(resolution.reason);
      return;
    }
    this.executable = resolution.path;
    const answer = await this.versions.check(resolution.path);
    if (!answer.accepted) {
      this.notices.showUnsupported(resolution.path, answer.description);
      this.setState("unsupported");
      return;
    }
    this.notices.reset();
    this.output.info(`Starting ${resolution.path} lsp (from ${describeSource(resolution.source)})`);
    this.setState("starting");
    const client = new LanguageClient(
      "iris",
      "Iris Language Server",
      () => this.spawnServer(resolution.path),
      this.clientOptions(),
    );
    client.onDidChangeState(({ newState }) => {
      if (this.client !== client) {
        return;
      }
      if (newState === State.Running) {
        this.setState("running");
      } else if (newState === State.Starting) {
        this.setState("starting");
      } else if (!this.stopping) {
        this.setState("failed");
      }
    });
    this.client = client;
    try {
      await client.start();
    } catch (error) {
      this.client = undefined;
      const code = error instanceof Error && "code" in error ? error.code : undefined;
      if (code === "ENOENT" || code === "EACCES") {
        this.reportMissing(`${resolution.path} could not be started (${code})`);
      } else {
        this.output.error(`The Iris language server did not start: ${String(error)}`);
        this.setState("failed");
      }
    }
  }

  private async stopNow(): Promise<void> {
    const client = this.client;
    const child = this.process;
    this.client = undefined;
    if (client !== undefined) {
      this.stopping = true;
      try {
        // Sends shutdown and then exit; dispose also removes the client's features.
        await client.dispose(STOP_TIMEOUT_MS);
      } catch (error) {
        this.output.warn(`The Iris language server did not stop cleanly: ${String(error)}`);
      } finally {
        this.stopping = false;
      }
    }
    if (child !== undefined && !(await exited(child, STOP_TIMEOUT_MS))) {
      this.output.warn(`Terminating the Iris language server, process ${child.pid}`);
      child.kill();
      await exited(child, STOP_TIMEOUT_MS);
    }
    if (this.process === child) {
      this.process = undefined;
    }
    if (client !== undefined || child !== undefined) {
      this.setState("stopped");
    }
  }

  /** Starts `iris lsp` directly, without a shell, and resolves once it runs. */
  private spawnServer(executable: string): Promise<ChildProcess> {
    const folder = vscode.workspace.workspaceFolders?.find(({ uri }) => uri.scheme === "file");
    return new Promise((resolve, reject) => {
      const child = spawn(executable, ["lsp"], {
        cwd: folder?.uri.fsPath,
        shell: false,
        stdio: "pipe",
        windowsHide: true,
      });
      child.once("error", reject);
      child.once("spawn", () => {
        child.off("error", reject);
        child.on("error", (error) => this.output.error(`Iris language server: ${error.message}`));
        const pid = child.pid ?? -1;
        child.once("exit", (code, signal) => {
          this.exits.push({ pid, code, signal });
          if (this.process === child) {
            this.process = undefined;
          }
          this.changes.fire(this.status());
        });
        this.process = child;
        resolve(child);
      });
    });
  }

  private clientOptions(): LanguageClientOptions {
    return {
      documentSelector: [
        { language: "iris", scheme: "file" },
        { language: "iris", scheme: "untitled" },
      ],
      outputChannel: this.output,
    };
  }

  private reportMissing(reason: string): void {
    this.notices.showMissing(reason);
    this.setState("missing");
  }

  private setState(state: ServerState): void {
    this.state = state;
    this.changes.fire(this.status());
  }
}

function describeSource(source: "setting" | "path"): string {
  return source === "setting" ? "iris.server.path" : "PATH";
}

/** Whether the process has ended, waiting at most `timeout` milliseconds. */
function exited(child: ChildProcess, timeout: number): Promise<boolean> {
  if (child.exitCode !== null || child.signalCode !== null) {
    return Promise.resolve(true);
  }
  return new Promise((resolve) => {
    const timer = setTimeout(() => {
      child.off("exit", onExit);
      resolve(false);
    }, timeout);
    const onExit = (): void => {
      clearTimeout(timer);
      resolve(true);
    };
    child.once("exit", onExit);
  });
}
