import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const driver = fileURLToPath(new URL("conformance-driver.ts", import.meta.url));

for (const version of ["1.0", "99.0"]) {
  for (const operation of ["parse", "read", "catalog", "dzn"]) {
    test(`${operation} rejects ${version} before opening sources`, () => {
      const args = [driver, operation, "missing-spec.iris"];
      if (operation !== "parse") args.push("missing-input.txt");
      const result = spawnSync(process.execPath, [...args, "--version", version]);
      assert.equal(result.status, 2);
      assert.equal(result.stdout.toString(), "");
      assert.equal(
        result.stderr.toString(),
        `conformance-driver: unsupported language version ${version}; supported: 0.1\n`,
      );
    });
  }
}

test("parse accepts an explicit supported version with exact JSON", () => {
  const dir = mkdtempSync(join(tmpdir(), "iris-version-"));
  try {
    const spec = join(dir, "spec.iris");
    writeFileSync(spec, "x:int");
    const result = spawnSync(process.execPath, [driver, "parse", spec, "--version", "0.1"]);
    assert.equal(result.status, 0, result.stderr.toString());
    assert.equal(result.stdout.toString(), '{"iris":"0.1","parsed":true}\n');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
