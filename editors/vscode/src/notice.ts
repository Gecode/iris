// The warnings shown when the extension cannot start a usable iris.
import * as vscode from "vscode";

import { executableName } from "./lookup.ts";
import { IRIS_LANGUAGE } from "./version.ts";

const OPEN_SETTINGS = "Open Settings";
const SHOW_OUTPUT = "Show Output";

/** One kind of warning, shown once per window until a server starts. */
class Warning {
  private shown = false;
  count = 0;

  /** Whether to show it now; counts each showing. */
  claim(): boolean {
    if (this.shown) {
      return false;
    }
    this.shown = true;
    this.count += 1;
    return true;
  }

  reset(): void {
    this.shown = false;
  }
}

/**
 * Warns when no executable is found and when the one found does not read Iris
 * 1.0. Each warning appears once per window until a server starts, so repeated
 * restarts and typing a path in the settings editor do not stack warnings.
 * Every failure is also written, with the build instructions, to the output
 * channel.
 */
export class ServerNotices {
  private readonly missing = new Warning();
  private readonly unsupported = new Warning();

  constructor(private readonly output: vscode.LogOutputChannel) {}

  /** How many missing-server warnings this window has shown. */
  get missingCount(): number {
    return this.missing.count;
  }

  /** How many warnings about an executable without Iris 1.0 this window has shown. */
  get unsupportedCount(): number {
    return this.unsupported.count;
  }

  /** No usable executable was found, for REASON. */
  showMissing(reason: string): void {
    const summary = `The Iris language server is not running: ${reason}.`;
    this.output.warn([summary, ...instructions()].join("\n"));
    if (this.missing.claim()) {
      this.warn(
        `${summary} Set iris.server.path to an iris executable, or put iris on PATH, ` +
          "then run Iris: Restart Language Server. The output has build instructions.",
      );
    }
  }

  /** EXECUTABLE does not list Iris 1.0; ANSWER says what its `--version` did. */
  showUnsupported(executable: string, answer: string): void {
    const summary =
      `The iris executable ${executable} does not read Iris ${IRIS_LANGUAGE}: ` +
      `iris --version ${answer}.`;
    this.output.warn(
      [
        summary,
        `The extension starts only an iris whose --version lists ${IRIS_LANGUAGE}, as in`,
        `"iris 0.1.0 (languages: ${IRIS_LANGUAGE})".`,
        ...instructions(),
      ].join("\n"),
    );
    if (this.unsupported.claim()) {
      this.warn(
        `${summary} Build an iris that reads Iris ${IRIS_LANGUAGE}, set iris.server.path to it ` +
          "or put it on PATH, then run Iris: Restart Language Server. " +
          "The output has build instructions.",
      );
    }
  }

  /** A server started: the next failure warns again. */
  reset(): void {
    this.missing.reset();
    this.unsupported.reset();
  }

  private warn(message: string): void {
    void vscode.window.showWarningMessage(message, OPEN_SETTINGS, SHOW_OUTPUT).then((choice) => {
      if (choice === OPEN_SETTINGS) {
        void vscode.commands.executeCommand("workbench.action.openSettings", "iris.server.path");
      } else if (choice === SHOW_OUTPUT) {
        this.output.show();
      }
    });
  }
}

function instructions(): string[] {
  const binary = executableName(process.platform);
  return [
    "To build iris, run this in rust/ of the Iris repository (https://github.com/Gecode/iris):",
    "    cargo build --locked -p gecode-iris-cli --bin iris",
    `It writes rust/target/debug/${binary}. Set iris.server.path to its absolute path,`,
    `or leave the setting empty and put ${binary} in a directory on PATH.`,
    "Then run Iris: Restart Language Server. Highlighting works without the server.",
  ];
}
