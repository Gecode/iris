// The phases that scripts/reader-benchmark.py measures, one per process:
//
//   node --expose-gc bench/reader.ts SPEC INPUT OPERATION PHASE MODE
//
// MODE is `print`, `once`, `count` or the number of samples. The program
// writes the document of the phase or one line of JSON, as those of the other
// languages do.
import { readFileSync } from "node:fs";
import {
  Catalog,
  Data,
  Instances,
  IrisError,
  Spec,
  type Handle,
  type SelectOptions,
} from "gecode-iris";

/** The least time of one sample, which repeats a short operation. */
const SAMPLE_NS = 20_000_000;
/** How long a phase runs before its samples, so that V8 has compiled it. */
const WARM_UP_NS = 1_000_000_000;

type Output = Data | Instances | Catalog;
type Work = () => unknown;

function read(spec: Spec, input: Uint8Array, operation: string): Output {
  const [name, index] = operation.split(":");
  switch (name) {
    case "dimacs":
    case "jobs":
      return spec.read(input, "input");
    case "select": {
      const options: SelectOptions = { selector: { index: Number(index) } };
      return spec.read(input, "input", options);
    }
    case "read_all":
      return spec.readAll(input, "input");
    case "catalog":
      return spec.catalog(input, "input");
    default:
      throw new Error(`unknown operation ${operation}`);
  }
}

const int2 = (...path: string[]): Handle<"int", 2, "required"> => ({
  path,
  valueType: "int",
  depth: 2,
  presence: "required",
});
const CLAUSES = int2("clauses");
const MACHINE = int2("jobs", "steps", "machine");
const DURATION = int2("jobs", "steps", "duration");

const encoder = new TextEncoder();

function bytes(text: unknown): number {
  if (typeof text !== "string") {
    throw new Error("not a string");
  }
  return encoder.encode(text).reduce((sum, byte) => sum + byte, 0);
}

/** The sum of a column of ints, whose typed array is a copy. */
function column(data: Data, ...names: string[]): number {
  const { values } = data.column(names);
  if (!(values instanceof BigInt64Array)) {
    throw new Error("not a column of ints");
  }
  let sum = 0;
  for (const value of values) {
    sum += Number(value);
  }
  return sum;
}

/** The sum of rows of numbers, which a handle copies. */
function rows(data: Data, handle: Handle<"int", 2, "required">): number {
  let sum = 0;
  for (const row of data.get(handle)) {
    for (const value of row) {
      sum += value;
    }
  }
  return sum;
}

/** The sum of every integer and byte of the result. */
function columns(output: unknown, typed: boolean): number {
  if (output instanceof Catalog) {
    return [...output].reduce((sum, entry) => sum + bytes(entry.key?.value), 0);
  }
  if (output instanceof Instances) {
    return [...output].reduce((sum, data) => sum + columns(data, typed), 0);
  }
  if (!(output instanceof Data)) {
    throw new Error("no result of a read");
  }
  if (output.has("clauses")) {
    const clauses = typed ? rows(output, CLAUSES) : column(output, "clauses");
    return Number(output.get(["vars"])) + clauses;
  }
  if (output.has("jobs")) {
    const steps = typed
      ? rows(output, MACHINE) + rows(output, DURATION)
      : column(output, "jobs", "steps", "machine") + column(output, "jobs", "steps", "duration");
    return column(output, "jobs", "count") + steps;
  }
  return bytes(output.get(["name"])) + column(output, "values");
}

/** The operation of `phase`, with all that it needs made before. */
function workOf(source: string, input: Uint8Array, operation: string, phase: string): Work {
  if (phase === "prepare") {
    return () => Spec.parse(source, "spec");
  }
  const spec = Spec.parse(source, "spec");
  if (phase === "read") {
    return () => read(spec, input, operation);
  }
  if (phase === "error") {
    return () => {
      try {
        read(spec, input, operation);
      } catch (error) {
        if (error instanceof IrisError) {
          return error.toCanonicalJSON();
        }
        throw error;
      }
      throw new Error("the input has no error");
    };
  }
  const output = read(spec, input, operation);
  switch (phase) {
    case "column":
      return () => columns(output, false);
    case "handles":
      return () => columns(output, true);
    case "json":
      return () => output.toCanonicalJSON();
    case "dzn":
      // The package renders dzn as it reads, and data has no dzn of its own.
      return () => spec.dzn(input, "input");
    default:
      throw new Error(`unknown phase ${phase}`);
  }
}

/** The bytes of the JavaScript heap and of array buffers, the memory of the module included. */
function held(): number {
  if (globalThis.gc === undefined) {
    throw new Error("count needs node --expose-gc");
  }
  globalThis.gc();
  globalThis.gc();
  const { heapUsed, external } = process.memoryUsage();
  return heapUsed + external;
}

/** The bytes that a result keeps. V8 reports neither allocations nor a peak. */
function count(work: Work): Record<string, number> {
  // Once before, so that memory kept for the process is not counted.
  work();
  const before = held();
  const kept = [work()];
  const retained = held() - before;
  kept.pop();
  return { retained_bytes: retained };
}

/** Times `samples` samples of one or more operations each. */
function measure(samples: number, work: Work): Record<string, unknown> {
  const begin = process.hrtime.bigint();
  let once = Number.POSITIVE_INFINITY;
  do {
    const start = process.hrtime.bigint();
    work();
    once = Math.min(once, Math.max(1, Number(process.hrtime.bigint() - start)));
  } while (Number(process.hrtime.bigint() - begin) < WARM_UP_NS);
  const iterations = Math.min(1000, Math.ceil(SAMPLE_NS / once));
  const wall: number[] = [];
  const cpu: number[] = [];
  for (let sample = 0; sample < samples; sample++) {
    const used = process.cpuUsage();
    const start = process.hrtime.bigint();
    for (let i = 0; i < iterations; i++) {
      work();
    }
    wall.push(Number(process.hrtime.bigint() - start) / iterations);
    const { user, system } = process.cpuUsage(used);
    cpu.push(((user + system) * 1000) / iterations);
  }
  return { iterations, wall_ns: wall, cpu_ns: cpu };
}

function main([spec, input, operation, phase, mode, ...rest]: string[]): void {
  if (
    spec === undefined ||
    input === undefined ||
    operation === undefined ||
    phase === undefined ||
    mode === undefined ||
    rest.length > 0
  ) {
    throw new Error("usage: SPEC INPUT OPERATION PHASE print|once|count|SAMPLES");
  }
  const source = readFileSync(spec, "utf8");
  const bytesOfInput = readFileSync(input);
  if (phase === "idle") {
    console.log(JSON.stringify({ phase }));
    return;
  }
  const work = workOf(source, bytesOfInput, operation, phase);
  if (mode === "print") {
    const result = work();
    const text =
      typeof result === "string" || typeof result === "number" ? result : columns(result, false);
    process.stdout.write(String(text));
  } else if (mode === "once") {
    work();
    console.log(JSON.stringify({ phase }));
  } else if (mode === "count") {
    console.log(JSON.stringify({ phase, allocations: count(work) }));
  } else {
    console.log(JSON.stringify({ phase, ...measure(Number(mode), work) }));
  }
}

main(process.argv.slice(2));
