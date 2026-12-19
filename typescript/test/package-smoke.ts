// Packed-package smoke test: packs the package with npm pack, installs the
// tarball into an isolated consumer, type-checks an import of every entry
// point with strict settings and skipLibCheck off, imports each in Node, and
// builds a reader spec through gecode-iris/build.
// It catches declarations or files that the repository has but the tarball
// lacks.
//
//   npm run test:package
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";

const packageDirectory = fileURLToPath(new URL("..", import.meta.url));
const tsc = join(packageDirectory, "node_modules/typescript/bin/tsc");
const ENTRY_POINTS = [
  "gecode-iris",
  "gecode-iris/inline",
  "gecode-iris/manual",
  "gecode-iris/build",
  "gecode-iris/build/inline",
  "gecode-iris/build/manual",
];

const temporary = mkdtempSync(join(tmpdir(), "gecode-iris-package-"));
const consumer = join(temporary, "consumer");

before(() => {
  const packed: unknown = JSON.parse(
    run("npm", ["pack", "--json", "--pack-destination", temporary], packageDirectory),
  );
  const tarball = packedFilename(packed);
  mkdirSync(consumer);
  writeJson("package.json", { name: "consumer", private: true, type: "module" });
  writeJson("tsconfig.json", {
    compilerOptions: {
      strict: true,
      module: "nodenext",
      moduleResolution: "nodenext",
      target: "es2023",
      lib: ["es2023", "esnext.disposable", "dom"],
      types: [],
      noEmit: true,
      skipLibCheck: false,
    },
    include: ["*.ts"],
  });
  run(
    "npm",
    ["install", "--no-audit", "--no-fund", "--ignore-scripts", join(temporary, tarball)],
    consumer,
  );
});

after(() => rmSync(temporary, { recursive: true, force: true }));

test("every entry point type-checks in a strict consumer of the packed package", () => {
  const imports = ENTRY_POINTS.map(
    (entry, i) => `import { initialize as initialize${i}, Spec as Spec${i} } from "${entry}";`,
  );
  const uses = ENTRY_POINTS.map(
    (_, i) => `export const load${i}: Promise<void> = initialize${i}(new URL("file:///iris.wasm"));
export const parse${i}: (text: string) => Spec${i} = (text) => Spec${i}.parse(text);`,
  );
  for (const [i, entry] of ENTRY_POINTS.slice(0, 3).entries()) {
    imports.push(`import { languageVersion as version${i} } from "${entry}";`);
    uses.push(`export const language${i}: string = version${i}();`);
  }
  writeFileSync(join(consumer, "entries.ts"), [...imports, ...uses].join("\n") + "\n");
  run(process.execPath, [tsc, "-p", join(consumer, "tsconfig.json")], consumer);
});

for (const entry of ENTRY_POINTS) {
  test(`${entry} imports in Node from the packed package`, () => {
    run(process.execPath, ["--input-type=module", "-e", `await import("${entry}");`], consumer);
  });
}

test("the builder entry point builds and reads a reader spec in Node", () => {
  writeFileSync(
    join(consumer, "builder.ts"),
    `import { int, IrisError, spec, type CallSite } from "gecode-iris/build";

const [built, handle] = spec((b) => {
  const count = b.field("n").read(int());
  b.check(count.gt(0), "n is positive");
  return count;
});
const n: number = built.read("4").get(handle);
let site: CallSite | null = null;
try {
  built.read("0");
} catch (error) {
  if (error instanceof IrisError) {
    site = error.callSite;
  }
}
console.log(JSON.stringify({ n, site }));
`,
  );
  run(process.execPath, [tsc, "-p", join(consumer, "tsconfig.json")], consumer);
  const result: unknown = JSON.parse(run(process.execPath, ["builder.ts"], consumer));
  assert.equal(Reflect.get(Object(result), "n"), 4);
  const site: unknown = Reflect.get(Object(result), "site");
  assert.ok(String(Reflect.get(Object(site), "file")).endsWith("/builder.ts"));
  assert.equal(Reflect.get(Object(site), "line"), 5);
});

test("a consumer of the packed package reads nested jobs and reports both errors", () => {
  writeFileSync(
    join(consumer, "jobs.ts"),
    `import { IrisError, Spec, type Path, type Value } from "gecode-iris";

const spec = Spec.parse(
  "n: 1..\\njobs: [n] line {\\n  m: 0..\\n  steps: [m] {\\n    machine: 0..<m\\n" +
    "    duration: 0..\\n  }\\n  check distinct(steps.machine) \\"machine used twice\\"\\n}\\n",
  "jobshop.iris",
);
const data = spec.read("2\\n2 0 4 1 3\\n0\\n", "jobs.txt");
const durations: Value = data.project(["jobs", "steps", "duration"]);
const errors: [string, Path | null, number | undefined][] = [];
for (const input of ["1\\n2 0 4 0 3\\n", "1\\n1 0\\n"]) {
  try {
    spec.read(input, "jobs.txt");
  } catch (error) {
    if (!(error instanceof IrisError)) throw error;
    errors.push([error.code, error.path, error.inputSpan?.column]);
  }
}
console.log(JSON.stringify({ empty: data.get(["jobs", 1]), durations, errors }));
`,
  );
  run(process.execPath, [tsc, "-p", join(consumer, "tsconfig.json")], consumer);
  assert.deepEqual(JSON.parse(run(process.execPath, ["jobs.ts"], consumer)), {
    empty: { m: 0, steps: [] },
    durations: [[4, 3], []],
    errors: [
      ["E-CHECK-FAILED", ["jobs", 0, "steps", 1, "machine"], 7],
      ["E-INPUT-MISSING", ["jobs", 0, "steps", 0, "duration"], 4],
    ],
  });
});

test("a consumer of the packed package converts numbers checked and uses libraries and limits", () => {
  writeFileSync(
    join(consumer, "checked.ts"),
    `import {
  ArrayView,
  Library,
  NarrowingError,
  ResourceStop,
  Spec,
  narrow,
  type RecordView,
} from "gecode-iris";

const gecode = Library.fromConstants("Gecode", { max_int: { type: "int", value: 300n } });
const spec = Spec.parse(
  "n: 1..Gecode.max_int\\njobs: [n] line {\\n  m: 0..\\n  steps: [m] { machine: 0..<m, duration: 0.. }\\n}\\n",
  "jobshop.iris",
  { libraries: [gecode] },
);
const data = spec.read("2\\n2 0 4 1 300\\n0\\n", "jobs.txt", { maxWork: 1_000_000n });
const jobs = data.root.jobs;
if (!(jobs instanceof ArrayView)) throw new TypeError("jobs is an array");
const first = jobs.at(0) as RecordView;
const column = data.column(["jobs", "steps", "duration"]);
const durations: Int16Array = column.toTypedArray("int16");
let misfit: readonly (string | number)[] = [];
try {
  column.toTypedArray("int8");
} catch (error) {
  if (!(error instanceof NarrowingError)) throw error;
  misfit = error.path;
}
let stop = "";
try {
  spec.read("1\\n0\\n", "jobs.txt", { maxWork: 1 });
} catch (error) {
  if (!(error instanceof ResourceStop)) throw error;
  stop = error.reason;
}
const m: number = narrow(first, "m", "uint8");
console.log(
  JSON.stringify({
    durations: Array.from(durations),
    offsets: column.offsets.map((bounds) => Array.from(bounds)),
    m,
    view: typeof first.m,
    misfit,
    stop,
    library: gecode.declaration,
  }),
);
`,
  );
  run(process.execPath, [tsc, "-p", join(consumer, "tsconfig.json")], consumer);
  assert.deepEqual(JSON.parse(run(process.execPath, ["checked.ts"], consumer)), {
    durations: [4, 300],
    offsets: [[0, 2, 2]],
    m: 2,
    view: "bigint",
    misfit: ["jobs", 0, "steps", 1, "duration"],
    stop: "work",
    library: "library Gecode\nlet max_int = 300\n",
  });
});

function packedFilename(packed: unknown): string {
  const filename: unknown = Array.isArray(packed)
    ? Reflect.get(Object(packed[0]), "filename")
    : undefined;
  if (typeof filename !== "string") {
    throw new Error("npm pack --json did not report a filename");
  }
  return filename;
}

function writeJson(name: string, value: unknown): void {
  writeFileSync(join(consumer, name), `${JSON.stringify(value, null, 2)}\n`);
}

function run(command: string, args: readonly string[], cwd: string): string {
  const result = spawnSync(command, args, { cwd, encoding: "utf8" });
  assert.equal(
    result.status,
    0,
    `${command} ${args.join(" ")} failed:\n${result.error?.message ?? ""}${result.stdout}${result.stderr}`,
  );
  return result.stdout;
}

for (const entry of ENTRY_POINTS.slice(0, 3)) {
  test(`${entry} reports its language version from the packed package`, () => {
    const script = `import assert from "node:assert/strict";
      import { readFileSync } from "node:fs";
      import { initialize, languageVersion } from "${entry}";
      ${entry.endsWith("/manual") ? `await initialize(readFileSync(new URL("./node_modules/gecode-iris/wasm/iris_js_bg.wasm", import.meta.url)));` : ""}
      assert.equal(languageVersion(), "1.0");`;
    run(process.execPath, ["--input-type=module", "-e", script], consumer);
  });
}
