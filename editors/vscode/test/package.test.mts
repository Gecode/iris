// Checks the packed extension: its files, manifest and grammar, its
// installation into a scratch VS Code, and the host tests run against the
// installed copy. `npm run test:package` packs it first.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { after, before, describe, it } from "node:test";
import { fileURLToPath } from "node:url";

import {
  downloadAndUnzipVSCode,
  resolveCliPathFromVSCodeExecutablePath,
} from "@vscode/test-electron";

const root = fileURLToPath(new URL("..", import.meta.url));
const repository = path.join(root, "..", "..");
const vsix = path.join(root, "build", "gecode-iris-0.1.0.vsix");
const version = process.env["IRIS_VSCODE_VERSION"] || "1.151.1";

/** Everything the package carries, as `vsce ls` prints it. */
const PACKED = [
  "LICENSE",
  "README.md",
  "dist/THIRD-PARTY-NOTICES.txt",
  "dist/extension.js",
  "dist/images/file.svg",
  "dist/images/icon.png",
  "dist/syntaxes/iris.tmLanguage.json",
  "language-configuration.json",
  "package.json",
];

const MAX_BYTES = 1024 * 1024;

describe("the package", () => {
  let scratch: string;
  let unpacked: string;
  before(() => {
    assert.ok(existsSync(vsix), `${vsix} is missing; run npm run package`);
    scratch = mkdtempSync(path.join(tmpdir(), "iris-vscode-package-"));
    execFileSync("unzip", ["-q", vsix, "-d", path.join(scratch, "vsix")]);
    unpacked = path.join(scratch, "vsix", "extension");
  });
  after(() => rmSync(scratch, { recursive: true, force: true }));

  const packedFile = (name: string): Buffer => readFileSync(path.join(unpacked, name));

  it("lists exactly the expected files", () => {
    const vsce = path.join(root, "node_modules", "@vscode", "vsce", "vsce");
    const listed = execFileSync(process.execPath, [vsce, "ls", "--no-dependencies"], {
      cwd: root,
      encoding: "utf8",
    });
    assert.deepEqual(listed.split("\n").filter(Boolean).toSorted(), PACKED);
  });

  it("holds those files and no sources, tests, dependencies or source maps", () => {
    const entries = execFileSync("unzip", ["-Z1", vsix], { encoding: "utf8" })
      .split("\n")
      .filter(Boolean)
      .toSorted();
    // vsce renames the licence and the readme.
    const expected = PACKED.map((name) =>
      name === "LICENSE" ? "LICENSE.txt" : name === "README.md" ? "readme.md" : name,
    );
    assert.deepEqual(
      entries,
      [
        "[Content_Types].xml",
        "extension.vsixmanifest",
        ...expected.map((name) => `extension/${name}`),
      ].toSorted(),
    );
    for (const entry of entries) {
      assert.doesNotMatch(entry, /(^|\/)(src|test|node_modules)\/|\.map$/);
    }
    assert.ok(statSync(vsix).size < MAX_BYTES, `the package is ${statSync(vsix).size} bytes`);
  });

  it("names the extension gecode.iris 0.1.0", () => {
    const manifest = readFileSync(path.join(scratch, "vsix", "extension.vsixmanifest"), "utf8");
    assert.match(manifest, /<Identity [^>]*Id="iris" Version="0\.1\.0" Publisher="gecode"/);
    assert.match(manifest, /Microsoft\.VisualStudio\.Code\.Engine" Value="\^1\.107\.0"/);
  });

  it("contributes the language, grammar, settings and restart command", () => {
    const manifest: unknown = JSON.parse(packedFile("package.json").toString("utf8"));
    assert.deepEqual(pick(manifest, ["contributes", "languages", "0", "id"]), "iris");
    assert.deepEqual(pick(manifest, ["contributes", "languages", "0", "extensions"]), [".iris"]);
    assert.deepEqual(pick(manifest, ["contributes", "grammars"]), [
      {
        language: "iris",
        scopeName: "source.iris.1.0",
        path: "./dist/syntaxes/iris.tmLanguage.json",
      },
    ]);
    const settings = pick(manifest, ["contributes", "configuration", "properties"]);
    assert.ok(typeof settings === "object" && settings !== null);
    assert.deepEqual(Object.keys(settings).toSorted(), ["iris.server.path", "iris.trace.server"]);
    assert.equal(pick(manifest, ["contributes", "commands", "0", "command"]), "iris.restartServer");
    assert.equal(pick(manifest, ["main"]), "./dist/extension.js");
  });

  it("carries the shared 1.0 grammar byte for byte", () => {
    assert.ok(
      packedFile("dist/syntaxes/iris.tmLanguage.json").equals(
        repositoryFile("editors/textmate/iris-1.0.tmLanguage.json"),
      ),
      "the packed grammar differs from editors/textmate/iris-1.0.tmLanguage.json",
    );
  });

  it("carries the licence and icons", () => {
    assert.ok(packedFile("LICENSE.txt").equals(repositoryFile("LICENSE")));
    assert.ok(
      packedFile("dist/images/icon.png").equals(repositoryFile("brand/png/iris-mark-256.png")),
    );
    assert.ok(
      packedFile("dist/images/file.svg").equals(repositoryFile("brand/favicon/favicon.svg")),
    );
  });

  it("carries the licence of every package in the bundle, including those inlined", () => {
    const [heading, ...sections] = packedFile("dist/THIRD-PARTY-NOTICES.txt")
      .toString("utf8")
      .split(`\n\n${"-".repeat(72)}\n\n`);
    assert.match(heading ?? "", /bundles these npm packages/);
    const listed = sections.map((section) => {
      const [title = "", ...text] = section.split("\n\n");
      const match = /^(\S+) (\S+) \((.+)\)$/.exec(title);
      assert.ok(match !== null, `the notice heading "${title}" is malformed`);
      assert.match(text.join("\n\n"), /\S/, `the notice of ${title} has no licence text`);
      return { name: match[1] ?? "", version: match[2] ?? "", licence: match[3] ?? "" };
    });
    // A change here is a change in what extension.js contains: brace-expansion,
    // balanced-match and @isaacs/nonrecursive-glob-match are inlined in
    // minimatch's prebuilt file, so esbuild never reads them.
    assert.deepEqual(
      listed.map(({ name, licence }) => `${name} ${licence}`),
      [
        "@isaacs/nonrecursive-glob-match BlueOak-1.0.0",
        "balanced-match MIT",
        "brace-expansion MIT",
        "minimatch BlueOak-1.0.0",
        "semver ISC",
        "vscode-jsonrpc MIT",
        "vscode-languageclient MIT",
        "vscode-languageserver-protocol MIT",
        "vscode-languageserver-textdocument MIT",
        "vscode-languageserver-types MIT",
      ],
    );
    const minimatch = listed.find(({ name }) => name === "minimatch");
    assert.equal(
      minimatch?.version,
      installedVersion("vscode-languageclient/node_modules/minimatch"),
    );
    for (const entry of listed.filter((listedEntry) => listedEntry !== minimatch)) {
      const installed = installedVersion(entry.name);
      assert.equal(entry.version, installed, `the notice of ${entry.name} has another version`);
    }
  });

  it("installs into VS Code and passes the host tests there", { timeout: 600_000 }, async () => {
    const executable = process.env["IRIS_TEST_EXECUTABLE"] ?? "";
    assert.ok(path.isAbsolute(executable), "IRIS_TEST_EXECUTABLE must name the iris binary");
    const code = resolveCliPathFromVSCodeExecutablePath(
      await downloadAndUnzipVSCode({ version, cachePath: path.join(root, ".vscode-test") }),
    );
    const profile = [
      `--extensions-dir=${path.join(scratch, "extensions")}`,
      `--user-data-dir=${path.join(scratch, "user-data")}`,
    ];
    const cli = (...args: string[]): string => {
      const result = spawnSync(code, [...profile, ...args], {
        encoding: "utf8",
        shell: process.platform === "win32",
      });
      assert.equal(result.status, 0, `${args.join(" ")} failed: ${result.stderr}`);
      return result.stdout;
    };
    cli("--install-extension", vsix);
    assert.ok(
      cli("--list-extensions", "--show-versions").split("\n").includes("gecode.iris@0.1.0"),
    );

    const installed = path.join(scratch, "extensions", "gecode.iris-0.1.0");
    // VS Code may add its metadata to the installed package.json.
    const unchanged = PACKED.filter(
      (name) => !["LICENSE", "README.md", "package.json"].includes(name),
    );
    for (const name of unchanged) {
      assert.ok(
        readFileSync(path.join(installed, name)).equals(packedFile(name)),
        `the installed ${name} differs from the package`,
      );
    }
    const host = spawnSync(
      process.execPath,
      [path.join(root, "node_modules", "@vscode", "test-cli", "out", "bin.mjs")],
      {
        cwd: root,
        env: { ...process.env, IRIS_VSCODE_EXTENSION_PATH: installed },
        stdio: "inherit",
      },
    );
    assert.equal(host.status, 0, "the host tests failed against the installed extension");
  });
});

/** The version of the package installed at node_modules/LOCATION. */
function installedVersion(location: string): unknown {
  const manifest: unknown = JSON.parse(
    readFileSync(path.join(root, "node_modules", location, "package.json"), "utf8"),
  );
  return pick(manifest, ["version"]);
}

function repositoryFile(name: string): Buffer {
  return readFileSync(path.join(repository, name));
}

/** The value at KEYS in parsed JSON, or undefined. */
function pick(value: unknown, keys: readonly string[]): unknown {
  let current = value;
  for (const key of keys) {
    if (typeof current !== "object" || current === null) {
      return undefined;
    }
    current = Reflect.get(current, key);
  }
  return current;
}
