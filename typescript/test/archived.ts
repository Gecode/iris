// The files of this package that still use the Iris 0.1 API. Each family in
// conformance/gaps/typescript-tests.json names the task that ports it; until
// then npm test, the type check and the linter leave it out, and the saved
// revision runs it unchanged. test/inventory.test.ts checks the inventory.
import { globSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const packageDirectory = fileURLToPath(new URL("..", import.meta.url));
const inventory = new URL("../../conformance/gaps/typescript-tests.json", import.meta.url);

/** An archived file and the task that ports it to 1.0. */
export interface Family {
  readonly task: string;
  readonly reason: string;
  readonly replacement: string;
}

/** The saved revision and the archived families, keyed by repository path. */
export interface Inventory {
  readonly revision: string;
  readonly families: Readonly<Record<string, Family>>;
}

export function readInventory(): Inventory {
  const parsed: unknown = JSON.parse(readFileSync(inventory, "utf8"));
  const families: unknown = Reflect.get(Object(parsed), "families");
  return {
    revision: text(parsed, "revision"),
    families: Object.fromEntries(
      Object.entries(Object(families)).map(([path, family]: [string, unknown]) => [
        path,
        {
          task: text(family, "task"),
          reason: text(family, "reason"),
          replacement: text(family, "replacement"),
        },
      ]),
    ),
  };
}

/** The string member `name` of a JSON object of the inventory. */
function text(object: unknown, name: string): string {
  const value: unknown = Reflect.get(Object(object), name);
  if (typeof value !== "string") {
    throw new TypeError(`typescript-tests.json: ${name} is not a string`);
  }
  return value;
}

/** The archived files, as paths from the package directory. */
export function archivedFiles(): string[] {
  return Object.keys(readInventory().families)
    .filter((path) => path.startsWith("typescript/"))
    .map((path) => path.slice("typescript/".length));
}

/** The test files that npm test runs: every `test/**\/*.test.ts` but the archived. */
export function activeTests(): string[] {
  const archived = new Set(archivedFiles());
  return globSync("test/**/*.test.ts", { cwd: packageDirectory })
    .map((path) => path.split("\\").join("/"))
    .filter((path) => !archived.has(path))
    .toSorted();
}
