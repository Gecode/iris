// Finds the iris executable that serves the language server. This module is
// plain Node, so unit tests run it without VS Code.
import { accessSync, constants, statSync } from "node:fs";
import path from "node:path";

/** Where a found executable came from. */
export type ServerSource = "setting" | "path";

export type ServerResolution =
  | { readonly kind: "found"; readonly path: string; readonly source: ServerSource }
  | { readonly kind: "missing"; readonly reason: string };

/** Why a file cannot be started as the server. */
export type FileProblem = "missing" | "not-a-file" | "not-executable";

const PROBLEMS: Readonly<Record<FileProblem, string>> = {
  missing: "does not exist",
  "not-a-file": "is not a regular file",
  "not-executable": "is not executable",
};

export interface LookupInput {
  /** The iris.server.path setting; empty means search PATH. */
  readonly configured: string;
  readonly env: Readonly<Record<string, string | undefined>>;
  readonly platform: NodeJS.Platform;
  readonly checkExecutable: (file: string) => FileProblem | undefined;
}

/**
 * A non-empty setting takes precedence and is never replaced by a PATH entry,
 * so a mistyped path is reported rather than silently ignored. Only absolute
 * PATH entries are searched, so a relative entry such as `.` cannot start an
 * iris from the workspace.
 */
export function resolveServer(input: LookupInput): ServerResolution {
  const paths = input.platform === "win32" ? path.win32 : path.posix;
  const configured = input.configured.trim();
  if (configured !== "") {
    if (!paths.isAbsolute(configured)) {
      return missing(`iris.server.path "${configured}" is not an absolute path`);
    }
    const problem = input.checkExecutable(configured);
    return problem === undefined
      ? { kind: "found", path: configured, source: "setting" }
      : missing(`iris.server.path "${configured}" ${PROBLEMS[problem]}`);
  }
  const name = executableName(input.platform);
  for (const directory of searchPath(input.env, input.platform)) {
    if (!paths.isAbsolute(directory)) {
      continue;
    }
    const candidate = paths.join(directory, name);
    if (input.checkExecutable(candidate) === undefined) {
      return { kind: "found", path: candidate, source: "path" };
    }
  }
  return missing(`no executable named ${name} is in an absolute PATH entry`);
}

/**
 * The file name searched on PATH. Windows has only `iris.exe`: the extension
 * starts the server without a shell, and Node starts `.bat` and `.cmd` files
 * only through one.
 */
export function executableName(platform: NodeJS.Platform): string {
  return platform === "win32" ? "iris.exe" : "iris";
}

/** Checks a file on disk, following links. Windows has no execute bit. */
export function checkExecutable(
  file: string,
  platform: NodeJS.Platform = process.platform,
): FileProblem | undefined {
  let isFile: boolean;
  try {
    isFile = statSync(file).isFile();
  } catch {
    return "missing";
  }
  if (!isFile) {
    return "not-a-file";
  }
  if (platform !== "win32") {
    try {
      accessSync(file, constants.X_OK);
    } catch {
      return "not-executable";
    }
  }
  return undefined;
}

function searchPath(
  env: Readonly<Record<string, string | undefined>>,
  platform: NodeJS.Platform,
): string[] {
  if (platform !== "win32") {
    return (env["PATH"] ?? "").split(":");
  }
  // Windows environment names ignore case, and entries may be quoted.
  const key = Object.keys(env).find((name) => name.toUpperCase() === "PATH");
  const value = key === undefined ? "" : (env[key] ?? "");
  return value.split(";").map((entry) => entry.replace(/^"(.*)"$/, "$1"));
}

function missing(reason: string): ServerResolution {
  return { kind: "missing", reason };
}
