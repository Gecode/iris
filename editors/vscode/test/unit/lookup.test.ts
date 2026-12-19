import assert from "node:assert/strict";
import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { after, describe, it } from "node:test";

import {
  checkExecutable,
  resolveServer,
  type FileProblem,
  type LookupInput,
} from "../../src/lookup.ts";

/** A file system of usable executables; every other path is missing. */
function files(
  usable: readonly string[],
  problems: Readonly<Record<string, FileProblem>> = {},
): LookupInput["checkExecutable"] {
  return (file) => problems[file] ?? (usable.includes(file) ? undefined : "missing");
}

describe("resolveServer", () => {
  it("prefers the setting over PATH", () => {
    const result = resolveServer({
      configured: "/opt/iris/bin/iris",
      env: { PATH: "/usr/bin" },
      platform: "linux",
      checkExecutable: files(["/opt/iris/bin/iris", "/usr/bin/iris"]),
    });
    assert.deepEqual(result, { kind: "found", path: "/opt/iris/bin/iris", source: "setting" });
  });

  it("trims the setting", () => {
    const result = resolveServer({
      configured: "  /opt/iris bin/iris \n",
      env: {},
      platform: "darwin",
      checkExecutable: files(["/opt/iris bin/iris"]),
    });
    assert.deepEqual(result, { kind: "found", path: "/opt/iris bin/iris", source: "setting" });
  });

  for (const [problem, wording] of [
    ["missing", "does not exist"],
    ["not-a-file", "is not a regular file"],
    ["not-executable", "is not executable"],
  ] as const) {
    it(`reports a configured path that ${wording}, without falling back to PATH`, () => {
      const result = resolveServer({
        configured: "/opt/iris/bin/iris",
        env: { PATH: "/usr/bin" },
        platform: "linux",
        checkExecutable: files(["/usr/bin/iris"], { "/opt/iris/bin/iris": problem }),
      });
      assert.deepEqual(result, {
        kind: "missing",
        reason: `iris.server.path "/opt/iris/bin/iris" ${wording}`,
      });
    });
  }

  it("reports a relative configured path without looking at it", () => {
    const checked: string[] = [];
    const result = resolveServer({
      configured: "bin/iris",
      env: { PATH: "/usr/bin" },
      platform: "linux",
      checkExecutable: (file) => {
        checked.push(file);
        return undefined;
      },
    });
    assert.deepEqual(result, {
      kind: "missing",
      reason: 'iris.server.path "bin/iris" is not an absolute path',
    });
    assert.deepEqual(checked, []);
  });

  it("searches PATH in order", () => {
    const result = resolveServer({
      configured: "",
      env: { PATH: "/first:/second:/third" },
      platform: "linux",
      checkExecutable: files(["/second/iris", "/third/iris"]),
    });
    assert.deepEqual(result, { kind: "found", path: "/second/iris", source: "path" });
  });

  it("skips relative and empty PATH entries", () => {
    const checked: string[] = [];
    const result = resolveServer({
      configured: "",
      env: { PATH: ".:bin::./tools:/usr/local/bin" },
      platform: "darwin",
      checkExecutable: (file) => {
        checked.push(file);
        return "missing";
      },
    });
    assert.deepEqual(checked, ["/usr/local/bin/iris"]);
    assert.deepEqual(result, {
      kind: "missing",
      reason: "no executable named iris is in an absolute PATH entry",
    });
  });

  it("reports an unset PATH", () => {
    const result = resolveServer({
      configured: "",
      env: {},
      platform: "linux",
      checkExecutable: files([]),
    });
    assert.equal(result.kind, "missing");
  });

  it("searches for iris.exe on Windows, in any spelling of Path and in quoted entries", () => {
    const checked: string[] = [];
    const result = resolveServer({
      configured: "",
      env: { Path: 'tools;"C:\\Program Files\\Iris";D:\\bin', PATHEXT: ".COM;.EXE;.BAT;.CMD" },
      platform: "win32",
      checkExecutable: (file) => {
        checked.push(file);
        return file === "D:\\bin\\iris.exe" ? undefined : "missing";
      },
    });
    assert.deepEqual(checked, ["C:\\Program Files\\Iris\\iris.exe", "D:\\bin\\iris.exe"]);
    assert.deepEqual(result, { kind: "found", path: "D:\\bin\\iris.exe", source: "path" });
  });

  it("accepts absolute Windows settings and rejects relative ones", () => {
    const input = { env: {}, platform: "win32" as const, checkExecutable: files(["C:\\iris.exe"]) };
    assert.deepEqual(resolveServer({ ...input, configured: "C:\\iris.exe" }), {
      kind: "found",
      path: "C:\\iris.exe",
      source: "setting",
    });
    assert.equal(resolveServer({ ...input, configured: "iris.exe" }).kind, "missing");
  });
});

describe("checkExecutable", { skip: process.platform === "win32" }, () => {
  const directory = mkdtempSync(path.join(tmpdir(), "iris-lookup-"));
  after(() => rmSync(directory, { recursive: true, force: true }));

  it("accepts an executable file", () => {
    const file = path.join(directory, "iris");
    writeFileSync(file, "");
    chmodSync(file, 0o755);
    assert.equal(checkExecutable(file), undefined);
  });

  it("rejects a file without the execute bit", () => {
    const file = path.join(directory, "plain");
    writeFileSync(file, "");
    chmodSync(file, 0o644);
    assert.equal(checkExecutable(file), "not-executable");
  });

  it("rejects a directory", () => {
    const sub = path.join(directory, "folder");
    mkdirSync(sub);
    assert.equal(checkExecutable(sub), "not-a-file");
  });

  it("rejects a missing file", () => {
    assert.equal(checkExecutable(path.join(directory, "absent")), "missing");
  });
});
