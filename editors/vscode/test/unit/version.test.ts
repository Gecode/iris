import assert from "node:assert/strict";
import { chmodSync, mkdtempSync, readFileSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { after, describe, it } from "node:test";

import { judgeVersion, listedLanguages, VersionProbe } from "../../src/version.ts";

describe("listedLanguages", () => {
  it("reads the list of iris --version", () => {
    assert.deepEqual(listedLanguages("iris 0.1.0 (languages: 1.0)\n"), ["1.0"]);
    assert.deepEqual(listedLanguages("iris 0.2.0 (languages: 0.1, 1.0)"), ["0.1", "1.0"]);
    assert.deepEqual(listedLanguages("iris 0.1.0 (languages: 0.1)"), ["0.1"]);
  });

  it("is empty without a list", () => {
    assert.deepEqual(listedLanguages("iris 0.1.0"), []);
    assert.deepEqual(listedLanguages(""), []);
    assert.deepEqual(listedLanguages("iris 0.1.0 (languages: )"), []);
    assert.deepEqual(listedLanguages("iris 0.1.0 (languages: 1.0\n)"), []);
  });
});

describe("judgeVersion", () => {
  it("accepts a list with exactly 1.0", () => {
    assert.deepEqual(judgeVersion("iris 0.1.0 (languages: 1.0)\n"), {
      accepted: true,
      description: 'printed "iris 0.1.0 (languages: 1.0)"',
    });
    assert.equal(judgeVersion("iris 0.2.0 (languages: 0.1, 1.0)").accepted, true);
  });

  it("refuses other versions, versions that only start with 1.0, and output without a list", () => {
    assert.deepEqual(judgeVersion("iris 0.1.0 (languages: 0.1)\n"), {
      accepted: false,
      description: 'printed "iris 0.1.0 (languages: 0.1)"',
    });
    assert.equal(judgeVersion("iris 1.1.0 (languages: 1.0.1)").accepted, false);
    assert.equal(judgeVersion("iris 1.1.0 (languages: 11.0)").accepted, false);
    assert.equal(judgeVersion("iris 1.0.0").accepted, false);
    assert.deepEqual(judgeVersion("\n  \n"), { accepted: false, description: "printed nothing" });
  });
});

describe("VersionProbe", { skip: process.platform === "win32" }, () => {
  const directory = mkdtempSync(path.join(tmpdir(), "iris-version-"));
  after(() => rmSync(directory, { recursive: true, force: true }));

  /** A stub iris that logs each run to LOG and then runs BODY. */
  function stub(name: string, body: string): { file: string; runs: () => number } {
    const file = path.join(directory, name);
    const log = `${file}.log`;
    writeFileSync(file, `#!/bin/sh\necho "$@" >> '${log}'\n${body}\n`);
    chmodSync(file, 0o755);
    return {
      file,
      runs: () => {
        try {
          return readFileSync(log, "utf8").split("\n").filter(Boolean).length;
        } catch {
          return 0;
        }
      },
    };
  }

  it("accepts an executable that lists 1.0 and passes only --version", async () => {
    const iris = stub("current", 'echo "iris 0.1.0 (languages: 1.0)"');
    assert.deepEqual(await new VersionProbe().check(iris.file), {
      accepted: true,
      description: 'printed "iris 0.1.0 (languages: 1.0)"',
    });
    assert.equal(readFileSync(`${iris.file}.log`, "utf8"), "--version\n");
  });

  it("refuses an executable that lists only 0.1", async () => {
    const iris = stub("released", 'echo "iris 0.1.0 (languages: 0.1)"');
    assert.deepEqual(await new VersionProbe().check(iris.file), {
      accepted: false,
      description: 'printed "iris 0.1.0 (languages: 0.1)"',
    });
  });

  it("refuses a nonzero exit even when the list has 1.0", async () => {
    const iris = stub("failing", 'echo "iris 0.1.0 (languages: 1.0)"\nexit 3');
    assert.deepEqual(await new VersionProbe().check(iris.file), {
      accepted: false,
      description: "exited with status 3",
    });
  });

  it("refuses an executable that does not answer in time", async () => {
    const iris = stub("slow", "exec sleep 5");
    assert.deepEqual(await new VersionProbe(200).check(iris.file), {
      accepted: false,
      description: "did not answer within 0.2 seconds",
    });
  });

  it("refuses a file that cannot run", async () => {
    const answer = await new VersionProbe().check(path.join(directory, "absent"));
    assert.deepEqual(answer, { accepted: false, description: "could not run (ENOENT)" });
  });

  it("asks each file once until it changes or the answers are forgotten", async () => {
    const iris = stub("cached", 'echo "iris 0.1.0 (languages: 1.0)"');
    const probe = new VersionProbe();
    await probe.check(iris.file);
    await probe.check(iris.file);
    assert.equal(iris.runs(), 1);

    const later = new Date(Date.now() + 60_000);
    utimesSync(iris.file, later, later);
    await probe.check(iris.file);
    assert.equal(iris.runs(), 2);

    probe.forget();
    await probe.check(iris.file);
    assert.equal(iris.runs(), 3);
  });
});
