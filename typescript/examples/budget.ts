import { ResourceStop, Spec } from "gecode-iris";

const spec = Spec.parse("n: int\nrow: [n] int", "row.iris");
const input = "3 1 2 3";

// A work budget stops a read that would spend more; a stop is not an IrisError.
try {
  spec.read(input, "input.txt", { maxWork: 2 });
} catch (error) {
  if (!(error instanceof ResourceStop)) throw error;
  console.log(error.reason, error.message);
}
console.log(spec.read(input, "input.txt", { maxWork: 1_000 }).get(["row"]));

// A signal that is already aborted stops the read before it starts.
try {
  spec.read(input, "input.txt", { signal: AbortSignal.abort() });
} catch (error) {
  if (!(error instanceof ResourceStop)) throw error;
  console.log(error.reason, error.message);
}
