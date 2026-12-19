// Runs the host tests in a downloaded VS Code against a real iris binary.
//
// IRIS_TEST_EXECUTABLE names the binary, IRIS_VSCODE_VERSION the VS Code
// release (by default the pinned stable one) and IRIS_VSCODE_EXTENSION_PATH
// the extension directory (by default this one; the package test passes the
// installed .vsix). Each run gets a fresh workspace, user data and extensions
// directory under the temporary directory, so settings never carry over from
// an earlier run.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync, writeSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { defineConfig } from "@vscode/test-cli";

const directory = fileURLToPath(new URL(".", import.meta.url));
const scratch = mkdtempSync(path.join(tmpdir(), "iris-vscode-"));
const workspace = path.join(scratch, "workspace");
const userData = path.join(scratch, "user-data");
const extensions = path.join(scratch, "extensions");
// A failed run keeps the directory, whose user-data/logs hold VS Code's logs.
process.on("exit", (code) => {
  if (code === 0) {
    rmSync(scratch, { recursive: true, force: true });
  } else {
    // Synchronous, because the process is exiting.
    writeSync(2, `The logs of this run are in ${path.join(userData, "logs")}\n`);
  }
});
for (const created of [workspace, path.join(userData, "User"), extensions]) {
  mkdirSync(created, { recursive: true });
}
// Quiets the chat and agent features of recent releases, which log at length
// and play no part in the tests.
writeFileSync(
  path.join(userData, "User", "settings.json"),
  JSON.stringify({ "chat.disableAIFeatures": true, "workbench.startupEditor": "none" }),
);

export default defineConfig({
  label: "host",
  // Activation runs first, before any other test opens an Iris file.
  files: ["build/test/host/activation.test.js", "build/test/host/*.test.js"],
  version: process.env.IRIS_VSCODE_VERSION || "1.151.1",
  extensionDevelopmentPath: process.env.IRIS_VSCODE_EXTENSION_PATH || directory,
  workspaceFolder: workspace,
  launchArgs: [
    "--disable-extensions",
    `--user-data-dir=${userData}`,
    `--extensions-dir=${extensions}`,
  ],
  env: {
    IRIS_TEST_EXECUTABLE: process.env.IRIS_TEST_EXECUTABLE ?? "",
    IRIS_REPOSITORY: path.join(directory, "..", ".."),
  },
  mocha: {
    ui: "bdd",
    timeout: 60_000,
  },
});
