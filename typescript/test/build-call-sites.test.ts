// Failures name the host statement that caused them, through nested
// callbacks and `trackCaller` helpers, at build and at read time. A port of
// rust/iris-build/tests/call_sites.rs.
import assert from "node:assert/strict";
import { test } from "node:test";
import { IrisError, Spec, type CallSite } from "gecode-iris";
import {
  BuildError,
  distinct,
  int,
  lit,
  range,
  SpecBuilder,
  trackCaller,
  type Field,
  type HandleDepth,
  type Presence,
  type Scope,
} from "gecode-iris/build";
import { parseFrame } from "../dist/build/site.js";

const FILE = import.meta.url;

/** The line of the code that calls this. */
function here(): number {
  const frame = new Error().stack?.split("\n")[2] ?? "";
  const line = parseFrame(frame)?.line;
  assert.ok(line !== undefined, frame);
  return line;
}

function assertLine(site: CallSite | null, line: number): void {
  assert.ok(site !== null, "the failure has a call site");
  assert.deepEqual([site.file, site.line], [FILE, line]);
}

/** What reading `input` throws, which must be an `IrisError`. */
function readError(spec: Spec, input: string): IrisError {
  let caught: unknown = null;
  try {
    spec.read(input, "input.txt");
  } catch (error) {
    caught = error;
  }
  assert.ok(
    caught instanceof IrisError,
    caught instanceof Error ? caught.message : "the read succeeds",
  );
  return caught;
}

/** What `b.build()` throws, which must be a `BuildError`. */
function buildError(b: SpecBuilder): BuildError {
  let caught: unknown = null;
  try {
    b.build();
  } catch (error) {
    caught = error;
  }
  assert.ok(
    caught instanceof BuildError,
    caught instanceof Error ? caught.message : "build() succeeds",
  );
  return caught;
}

test("a failed check names the check in its nested block", () => {
  const b = new SpecBuilder();
  const n = b.field("n").read(range(1));
  let line = 0;
  b.field("jobs")
    .each(n)
    .line()
    .block((job) => {
      const m = job.field("m").read(range(0));
      const [, machine] = job
        .field("steps")
        .each(m)
        .block((step) => {
          const used = step.field("machine").read(range(0).below(m));
          step.field("duration").read(range(0));
          return used;
        });
      line = here() + 1;
      job.check(distinct(machine), "machine used twice");
    });
  const error = readError(b.build(), "1\n2 0 4 0 3\n");
  assert.equal(error.code, "E-CHECK-FAILED");
  assertLine(error.callSite, line);
});

test("a missing input names the field that read", () => {
  const b = new SpecBuilder();
  const n = b.field("n").read(int());
  const line = here() + 1;
  b.field("xs").each(n).read(int());
  const error = readError(b.build(), "3 1 2");
  assert.equal(error.code, "E-INPUT-MISSING");
  assertLine(error.callSite, line);
});

const positive = trackCaller(
  (scope: Scope<HandleDepth, Presence>, name: string): Field<"int", HandleDepth, Presence> =>
    scope.field(name).read(range(1)),
);

const twoPositive = trackCaller((scope: Scope<HandleDepth, Presence>): void => {
  positive(scope, "a");
  positive(scope, "b");
});

function untracked(scope: Scope<HandleDepth, Presence>): number {
  const line = here() + 1;
  scope.field("x").read(range(1));
  return line;
}

test("a trackCaller helper passes on its caller", () => {
  const b = new SpecBuilder();
  const line = here() + 1;
  positive(b, "x");
  assertLine(readError(b.build(), "0").callSite, line);
});

test("tracked helpers that call each other record the outermost caller", () => {
  const b = new SpecBuilder();
  const line = here() + 1;
  twoPositive(b);
  assertLine(readError(b.build(), "1 0").callSite, line);
});

test("a helper without trackCaller records its own line", () => {
  const b = new SpecBuilder();
  const line = untracked(b);
  assertLine(readError(b.build(), "0").callSite, line);
});

test("a language error names the statement that used the name", () => {
  const b = new SpecBuilder();
  const x = b.field("x").read(int());
  const line = here() + 1;
  b.compute("y", x.dynamic().gt(lit("a").dynamic()));
  const error = buildError(b);
  assert.equal(error.kind, "language");
  assertLine(error.callSite, line);
  assertLine(error.error?.callSite ?? null, line);
});

test("call sites follow statements after text of several bytes per character", () => {
  const b = new SpecBuilder();
  b.check(lit(true), "naïve ünïcode, 日本語 and 🙂");
  const line = here() + 1;
  b.field("x").read(range(1));
  assertLine(readError(b.build(), "0").callSite, line);
});

test("the message shows the call site with its column", () => {
  const b = new SpecBuilder();
  const line = here() + 1;
  b.field("x").read(range(1));
  const error = readError(b.build(), "0");
  assert.ok(error.callSite !== null);
  assert.equal(error.callSite.column, 5);
  assert.ok(error.diagnostic.endsWith(`\ncall site: ${FILE}:${line}:5`), error.diagnostic);
});

test("a spec parsed from text has no call sites", () => {
  const error = readError(Spec.parse("x: 1..", "spec.iris"), "0");
  assert.equal(error.callSite, null);
});
