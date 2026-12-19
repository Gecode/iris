// Builds the extension into dist/ and the tests into build/test/.
//
// dist/ holds what the package carries: the bundled client, a byte-for-byte
// copy of the shared 1.0 TextMate grammar, the brand icons, and the licence
// notices of the bundled npm packages.
import { copyFileSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { build, type BuildOptions, type Metafile } from "esbuild";

const root = fileURLToPath(new URL("..", import.meta.url));
const repository = path.join(root, "..", "..");
const dist = path.join(root, "dist");
const testBuild = path.join(root, "build", "test");

/** The Node of the extension host in the oldest supported VS Code. */
const target = "node22";

rmSync(dist, { recursive: true, force: true });
rmSync(testBuild, { recursive: true, force: true });

copy(
  path.join(repository, "editors", "textmate", "iris-1.0.tmLanguage.json"),
  path.join(dist, "syntaxes", "iris.tmLanguage.json"),
);
copy(
  path.join(repository, "brand", "png", "iris-mark-256.png"),
  path.join(dist, "images", "icon.png"),
);
copy(
  path.join(repository, "brand", "favicon", "favicon.svg"),
  path.join(dist, "images", "file.svg"),
);

const common: BuildOptions = {
  bundle: true,
  platform: "node",
  format: "cjs",
  target,
  external: ["vscode"],
  logLevel: "warning",
  absWorkingDir: root,
};

const extension = await build({
  ...common,
  entryPoints: [path.join(root, "src", "extension.ts")],
  outfile: path.join(dist, "extension.js"),
  // Identifiers stay, so stack traces in the output channel remain readable.
  minifySyntax: true,
  minifyWhitespace: true,
  metafile: true,
});
writeFileSync(path.join(dist, "THIRD-PARTY-NOTICES.txt"), notices(extension.metafile));

await build({
  ...common,
  entryPoints: [
    ...tests(path.join(root, "test", "unit")),
    ...tests(path.join(root, "test", "host")),
  ],
  outdir: testBuild,
  outbase: path.join(root, "test"),
});

function copy(source: string, destination: string): void {
  mkdirSync(path.dirname(destination), { recursive: true });
  copyFileSync(source, destination);
}

function tests(directory: string): string[] {
  return readdirSync(directory)
    .filter((name) => name.endsWith(".test.ts"))
    .map((name) => path.join(directory, name));
}

/**
 * The licence of every npm package that the bundle includes. The metafile
 * names the packages esbuild read; some of those ship prebuilt files that
 * inline their own dependencies, such as minimatch, so the notices cover the
 * production dependency closure of each one in package-lock.json.
 */
function notices(metafile: Metafile): string {
  const lock = lockPackages();
  const bundled = new Set<string>();
  for (const input of Object.keys(metafile.inputs)) {
    // The innermost node_modules directory is the package, also for nested ones.
    const match = /^(.*node_modules\/(?:@[^/]+\/)?[^/]+)\//.exec(input);
    if (match?.[1] !== undefined) {
      bundled.add(match[1]);
    }
  }
  // Iterating a set also visits what the loop adds, so this walks the closure.
  for (const location of bundled) {
    for (const dependency of lockEntry(lock, location).dependencies) {
      bundled.add(resolveDependency(lock, location, dependency));
    }
  }
  const sections = [...bundled]
    .map((location) => ({ location, name: packageName(location) }))
    .toSorted((left, right) => left.name.localeCompare(right.name))
    .map(({ location, name }) => {
      const entry = lockEntry(lock, location);
      if (entry.license === undefined) {
        throw new Error(`package-lock.json gives no licence for ${location}`);
      }
      const text = licenceText(path.join(root, location), name);
      return `${name} ${entry.version} (${entry.license})\n\n${text}`;
    });
  return [
    "The Iris extension for VS Code bundles these npm packages in extension.js.",
    ...sections,
  ].join(`\n\n${"-".repeat(72)}\n\n`);
}

interface LockEntry {
  readonly version: string;
  readonly license?: string;
  /** The names of its dependencies and optional dependencies. */
  readonly dependencies: readonly string[];
}

/** The `packages` of package-lock.json, by location such as `node_modules/semver`. */
function lockPackages(): ReadonlyMap<string, LockEntry> {
  const lock: unknown = JSON.parse(readFileSync(path.join(root, "package-lock.json"), "utf8"));
  const packages: unknown =
    typeof lock === "object" && lock !== null ? Reflect.get(lock, "packages") : undefined;
  if (typeof packages !== "object" || packages === null) {
    throw new Error("package-lock.json has no packages");
  }
  return new Map(Object.entries(packages).map(([location, entry]) => [location, toEntry(entry)]));
}

function toEntry(value: unknown): LockEntry {
  const read = (key: string): unknown =>
    typeof value === "object" && value !== null ? Reflect.get(value, key) : undefined;
  const names = (key: string): string[] => {
    const field = read(key);
    return typeof field === "object" && field !== null ? Object.keys(field) : [];
  };
  const version = read("version");
  const license = read("license");
  return {
    version: typeof version === "string" ? version : "",
    ...(typeof license === "string" ? { license } : {}),
    dependencies: [...names("dependencies"), ...names("optionalDependencies")],
  };
}

function lockEntry(lock: ReadonlyMap<string, LockEntry>, location: string): LockEntry {
  const entry = lock.get(location);
  if (entry === undefined) {
    throw new Error(`the bundled package ${location} is not in package-lock.json`);
  }
  return entry;
}

/** Where Node finds DEPENDENCY from the package at LOCATION: the nearest node_modules. */
function resolveDependency(
  lock: ReadonlyMap<string, LockEntry>,
  location: string,
  dependency: string,
): string {
  let base = location;
  for (;;) {
    const candidate = `${base}/node_modules/${dependency}`;
    if (lock.has(candidate)) {
      return candidate;
    }
    const outer = base.lastIndexOf("/node_modules/");
    if (outer < 0) {
      break;
    }
    base = base.slice(0, outer);
  }
  const top = `node_modules/${dependency}`;
  if (!lock.has(top)) {
    throw new Error(`package-lock.json has no ${dependency}, a dependency of ${location}`);
  }
  return top;
}

function packageName(location: string): string {
  return location.slice(location.lastIndexOf("node_modules/") + "node_modules/".length);
}

function licenceText(directory: string, name: string): string {
  const file = readdirSync(directory).find((entry) => /^licen[cs]e(\.(md|txt))?$/i.test(entry));
  if (file === undefined) {
    throw new Error(`the bundled package ${name} has no licence file`);
  }
  return readFileSync(path.join(directory, file), "utf8").trim();
}
