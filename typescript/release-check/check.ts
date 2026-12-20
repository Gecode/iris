// The release check of the TypeScript package as a caller sees it: packs the
// built package, installs the tarball into a strict consumer, writes fresh
// views of specs/ with `iris gen --lang typescript`, and type-checks, lints
// and runs the hand-written client.ts against them. See README.md.
//
//   npm run build && npm run test:release
//
// IRIS_EXECUTABLE names an `iris` executable; without it the check runs the
// CLI of this checkout through Cargo. It fails, rather than skips, when a tool or
// the build is missing.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const packageDirectory = fileURLToPath(new URL("..", import.meta.url));
const checkDirectory = fileURLToPath(new URL(".", import.meta.url));
const rustDirectory = fileURLToPath(new URL("../../rust", import.meta.url));
const tsc = join(packageDirectory, "node_modules/typescript/bin/tsc");
const oxlint = join(packageDirectory, "node_modules/oxlint/bin/oxlint");

/** The reader specs of the client, and the library declaration each needs. */
const VIEWS = [
  { name: "jobshop", library: "gecode.iris-library" },
  { name: "qaplib", library: null },
  { name: "wcnf", library: null },
] as const;

/** The only import a view may have: the `Handle` type of the main entry point. */
const VIEW_IMPORT = 'import type { Handle as $Handle } from "gecode-iris";';

assert.ok(
  existsSync(join(packageDirectory, "dist/index.d.ts")),
  "dist/ is missing: run `npm run build` first",
);
const temporary = mkdtempSync(join(tmpdir(), "gecode-iris-release-"));
try {
  const consumer = installConsumer(temporary);
  const specs = join(consumer, "specs");
  cpSync(join(checkDirectory, "specs"), specs, { recursive: true });
  for (const { name, library } of VIEWS) {
    const libraryOptions = library === null ? [] : ["--library", join(specs, library)];
    const view = iris([
      "gen",
      "--lang",
      "typescript",
      ...libraryOptions,
      join(specs, `${name}.iris`),
    ]);
    const imports = view.split("\n").filter((line) => line.startsWith("import "));
    assert.deepEqual(imports, [VIEW_IMPORT], `${name}.ts imports only the Handle type`);
    writeFileSync(join(consumer, `${name}.ts`), view);
  }
  cpSync(join(checkDirectory, "client.ts"), join(consumer, "client.ts"));
  run(process.execPath, [tsc, "-p", "tsconfig.json"], consumer);
  run(
    process.execPath,
    [
      oxlint,
      "--type-aware",
      "--deny-warnings",
      "-c",
      join(packageDirectory, ".oxlintrc.json"),
      "client.ts",
    ],
    consumer,
  );
  process.stdout.write(run(process.execPath, ["client.ts", specs], consumer));
} finally {
  rmSync(temporary, { recursive: true, force: true });
}

/**
 * Packs the package and installs the tarball into a new consumer project in
 * `directory`, with the strictest compiler options of the package and the
 * package's Node types; returns the consumer's directory.
 */
function installConsumer(directory: string): string {
  const packed: unknown = JSON.parse(
    run("npm", ["pack", "--json", "--pack-destination", directory], packageDirectory),
  );
  const tarball: unknown = Array.isArray(packed)
    ? Reflect.get(Object(packed[0]), "filename")
    : null;
  assert.ok(typeof tarball === "string", "npm pack names its tarball");
  const consumer = join(directory, "consumer");
  mkdirSync(consumer);
  writeJson(join(consumer, "package.json"), { name: "consumer", private: true, type: "module" });
  writeJson(join(consumer, "tsconfig.json"), {
    compilerOptions: {
      strict: true,
      noUncheckedIndexedAccess: true,
      exactOptionalPropertyTypes: true,
      allowImportingTsExtensions: true,
      module: "nodenext",
      moduleResolution: "nodenext",
      target: "es2023",
      lib: ["es2023", "esnext.disposable", "dom"],
      types: ["node"],
      typeRoots: [join(packageDirectory, "node_modules/@types")],
      noEmit: true,
      skipLibCheck: false,
    },
    include: ["*.ts"],
  });
  run(
    "npm",
    ["install", "--no-audit", "--no-fund", "--ignore-scripts", join(directory, tarball)],
    consumer,
  );
  return consumer;
}

/** Runs the `iris` CLI with `args` and returns what it prints. */
function iris(args: readonly string[]): string {
  const executable = process.env["IRIS_EXECUTABLE"];
  if (executable !== undefined && executable !== "") {
    return run(executable, args, packageDirectory);
  }
  return run(
    "cargo",
    ["run", "--locked", "-q", "-p", "gecode-iris-cli", "--bin", "iris", "--", ...args],
    rustDirectory,
  );
}

/** Runs a command in `cwd`, failing with its output unless it succeeds; returns its stdout. */
function run(command: string, args: readonly string[], cwd: string): string {
  const result = spawnSync(command, args, { cwd, encoding: "utf8" });
  assert.equal(
    result.status,
    0,
    `${command} ${args.join(" ")} failed:\n${result.error?.message ?? ""}${result.stdout}${result.stderr}`,
  );
  return result.stdout;
}

function writeJson(path: string, value: unknown): void {
  writeFileSync(path, `${JSON.stringify(value, null, 2)}\n`);
}
