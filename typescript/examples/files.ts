import { readFileSync } from "node:fs";
import { IrisError, Spec } from "gecode-iris";

const dir = "conformance/cases/1.0/spec-examples/cases--taillard-catalog-spans";
const spec = Spec.parse(readFileSync(`${dir}/spec.iris`), "taillard.iris");
const input = readFileSync(`${dir}/input.bin`);

// A catalog lists every instance with its key and first failed check.
for (const { index, key, rejection } of spec.catalog(input, "taillard.txt")) {
  console.log(index, key?.value, rejection?.message ?? "accepted");
}

// A selector reads one instance, by key or by index.
const byKey = spec.read(input, "taillard.txt", { selector: { key: 1111 } });
console.log(byKey.get(["shop", "$tag"]), byKey.get(["shop", "duration_by_job"]));
const byIndex = spec.read(input, "taillard.txt", { selector: { index: 0 } });
console.log(byIndex.get(["shop", "seed"]));

// readAll reads every instance, and stops at the first that fails.
try {
  spec.readAll(input, "taillard.txt");
} catch (error) {
  if (!(error instanceof IrisError)) throw error;
  console.log(error.code, error.instance, error.message);
}
