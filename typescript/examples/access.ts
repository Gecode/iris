import { readFileSync } from "node:fs";
import { ArrayView, Spec } from "gecode-iris";

const opening = "conformance/cases/1.0/spec-examples/README--opening-jobshop";
const spec = Spec.parse(readFileSync(`${opening}/spec.iris`), "spec.iris");
const first = spec.read(readFileSync(`${opening}/input.bin`), "input.bin");
const durations = first.project(["jobs", "steps", "duration"]);

// Values are copies, so a later read leaves them and the first data intact.
const second = spec.read("1\n1 0 9\n");
console.log(JSON.stringify(second.toObject()));
console.log(JSON.stringify(durations), first.get(["jobs", 0, "steps", -1]));
console.log(first.has("jobs"), first.has("machines"));
process.stdout.write(first.toCanonicalJSON());

// The root view shares the data and gives ints as bigint; a column gathers
// the leaves of a field across arrays.
const jobs = first.root.jobs;
if (jobs instanceof ArrayView) console.log(first.root.n, jobs.length, [...jobs].length);
const column = first.column(["jobs", "steps", "duration"]);
console.log(column.toTypedArray("int32"), column.offsets);
