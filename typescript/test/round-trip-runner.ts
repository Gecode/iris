// Runs the builder programs of the TypeScript round trip, which
// rust/gecode-iris/tests/builder_round_trip_typescript.rs generates:
//
//   node test/round-trip-runner.ts SOURCES OUT
//
// Each program is a module SOURCES/NAME.ts whose `builder()` returns a
// `SpecBuilder` and the object of its handles. The runner builds it, with the
// libraries that SOURCES/NAME.libraries lists one path to a line if that file
// exists, which runs the builder's checks and checks each handle that a
// statement returned against the schema. Where SOURCES/view_NAME.ts, the
// spec's view, exists, each handle of the program must name the field that
// the view's handle of its name names, with its value type, depth and
// presence, and the two must have the same names. The runner writes the
// source that the builder prints to OUT/NAME.iris, or why it built none to
// OUT/NAME.error.
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { Library } from "gecode-iris";
import { SpecBuilder } from "gecode-iris/build";

interface Program {
  builder(): unknown;
}

function isProgram(module: unknown): module is Program {
  return (
    typeof module === "object" &&
    module !== null &&
    "builder" in module &&
    typeof module.builder === "function"
  );
}

/** What a handle names: its path, value type, depth and presence. */
function described(handle: unknown): string {
  if (typeof handle !== "object" || handle === null) {
    return String(handle);
  }
  const parts: Record<string, unknown> = {};
  for (const key of ["path", "valueType", "depth", "presence"]) {
    parts[key] = key in handle ? Reflect.get(handle, key) : undefined;
  }
  return JSON.stringify(parts);
}

/** Each entry of an object as its name and what its handle names. */
function describedEntries(value: unknown): string[] {
  if (typeof value !== "object" || value === null) {
    throw new Error("the handles are not an object");
  }
  return Object.entries(value).map(([name, handle]) => `${name} ${described(handle)}`);
}

/** Why the handles of the program differ from those of its view, if they do. */
async function viewDifference(path: string, handles: unknown): Promise<string | undefined> {
  if (!existsSync(path)) {
    return undefined;
  }
  const view: unknown = await import(pathToFileURL(path).href);
  const ours = describedEntries(handles);
  const theirs = describedEntries(view);
  const missing = theirs.filter((entry) => !ours.includes(entry));
  const extra = ours.filter((entry) => !theirs.includes(entry));
  if (missing.length === 0 && extra.length === 0) {
    return undefined;
  }
  return `the handles differ from the view's: the builder has ${JSON.stringify(extra)}, the view ${JSON.stringify(missing)}`;
}

/** The source that the program `name` prints, once its builder builds. */
async function source(sources: string, name: string): Promise<string> {
  const program: unknown = await import(pathToFileURL(join(sources, `${name}.ts`)).href);
  if (!isProgram(program)) {
    throw new Error(`${name} does not export a function builder`);
  }
  const built = program.builder();
  if (!Array.isArray(built) || built.length !== 2) {
    throw new Error(`${name}: builder() returns no pair`);
  }
  const [builder, handles]: unknown[] = built;
  if (!(builder instanceof SpecBuilder)) {
    throw new Error(`${name}: builder() returns no SpecBuilder`);
  }
  const list = join(sources, `${name}.libraries`);
  const libraries = existsSync(list)
    ? readFileSync(list, "utf8")
        .split("\n")
        .filter((line) => line !== "")
        .map((path) => Library.parse(readFileSync(path), path))
    : [];
  builder.build({ libraries });
  const difference = await viewDifference(join(sources, `view_${name}.ts`), handles);
  if (difference !== undefined) {
    throw new Error(difference);
  }
  return builder.source();
}

/** Write what the program `name` prints, or why it printed nothing. */
async function run(sources: string, out: string, name: string): Promise<void> {
  try {
    writeFileSync(join(out, `${name}.iris`), await source(sources, name));
  } catch (error) {
    writeFileSync(join(out, `${name}.error`), String(error));
  }
}

async function main(args: readonly string[]): Promise<void> {
  const [sources, out] = args;
  if (sources === undefined || out === undefined || args.length !== 2) {
    process.stderr.write("usage: node test/round-trip-runner.ts SOURCES OUT\n");
    process.exitCode = 2;
    return;
  }
  mkdirSync(out, { recursive: true });
  const names = readdirSync(sources)
    .filter((file) => file.endsWith(".ts") && !file.startsWith("view_"))
    .map((file) => file.slice(0, -".ts".length))
    .toSorted();
  await Promise.all(names.map((name) => run(sources, out, name)));
}

await main(process.argv.slice(2));
