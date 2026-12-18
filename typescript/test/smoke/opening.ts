// The case that every smoke test reads: the opening job shop reader of the
// Iris 1.0 Specification, with an empty job, nested records and an array.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const caseDirectory = new URL(
  "../../../conformance/cases/1.0/spec-examples/README--opening-jobshop/",
  import.meta.url,
);

export const specPath: string = fileURLToPath(new URL("spec.iris", caseDirectory));
export const inputPath: string = fileURLToPath(new URL("input.bin", caseDirectory));
/** The case's canonical JSON document, parsed for comparison. */
export const expected: unknown = JSON.parse(
  readFileSync(new URL("expected.json", caseDirectory), "utf8"),
);
