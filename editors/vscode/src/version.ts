// Checks that an iris executable reads Iris 1.0 before the extension starts
// it as the server. This module is plain Node, so unit tests run it without
// VS Code.
import { execFile } from "node:child_process";
import { stat } from "node:fs/promises";

/** The language version the extension highlights, and that its server must read. */
export const IRIS_LANGUAGE = "1.0";

/** How long `iris --version` may take. */
const PROBE_TIMEOUT_MS = 5000;

/** What `iris --version` answered. */
export interface VersionAnswer {
  /** Whether the executable lists Iris 1.0. */
  readonly accepted: boolean;
  /** The answer for messages, such as `printed "iris 0.1.0 (languages: 0.1)"`. */
  readonly description: string;
}

/**
 * The language versions that `iris --version` lists, as in
 * `iris 0.2.0 (languages: 0.1, 1.0)`; empty without a list.
 */
export function listedLanguages(output: string): string[] {
  const list = /\(languages: ([^)\r\n]*)\)/.exec(output)?.[1];
  if (list === undefined) {
    return [];
  }
  return list
    .split(",")
    .map((version) => version.trim())
    .filter((version) => version !== "");
}

/** Judges the standard output of an `iris --version` that exited with status 0. */
export function judgeVersion(output: string): VersionAnswer {
  const line = output
    .split(/\r?\n|\r/)
    .map((text) => text.trim())
    .find((text) => text !== "");
  return {
    accepted: listedLanguages(output).includes(IRIS_LANGUAGE),
    description: line === undefined ? "printed nothing" : `printed "${line}"`,
  };
}

/**
 * Runs `iris --version`, without a shell and with a timeout, once for each
 * executable file, and remembers the answer until the file's modification
 * time or size changes or `forget` is called.
 */
export class VersionProbe {
  private readonly answers = new Map<string, Promise<VersionAnswer>>();

  constructor(private readonly timeoutMs: number = PROBE_TIMEOUT_MS) {}

  async check(executable: string): Promise<VersionAnswer> {
    const key = await fileKey(executable);
    if (key === undefined) {
      return this.probe(executable);
    }
    let answer = this.answers.get(key);
    if (answer === undefined) {
      answer = this.probe(executable);
      this.answers.set(key, answer);
    }
    return answer;
  }

  /** Probes every executable again, as after a restart or a settings change. */
  forget(): void {
    this.answers.clear();
  }

  private probe(executable: string): Promise<VersionAnswer> {
    return new Promise((resolve) => {
      execFile(
        executable,
        ["--version"],
        { encoding: "utf8", shell: false, timeout: this.timeoutMs, windowsHide: true },
        (error, stdout) => {
          if (error === null) {
            resolve(judgeVersion(stdout));
          } else if (error.killed) {
            const seconds = this.timeoutMs / 1000;
            resolve(refused(`did not answer within ${seconds} seconds`));
          } else if (error.signal) {
            resolve(refused(`was stopped by the signal ${error.signal}`));
          } else if (typeof error.code === "number") {
            resolve(refused(`exited with status ${error.code}`));
          } else {
            resolve(refused(`could not run (${error.code ?? error.message})`));
          }
        },
      );
    });
  }
}

function refused(description: string): VersionAnswer {
  return { accepted: false, description };
}

/** The path, modification time and size, or undefined when the file cannot be read. */
async function fileKey(executable: string): Promise<string | undefined> {
  try {
    const { mtimeMs, size } = await stat(executable);
    return JSON.stringify([executable, mtimeMs, size]);
  } catch {
    return undefined;
  }
}
