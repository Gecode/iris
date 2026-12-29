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
/** The forms in which a reader spec nests, which every smoke test checks. */
export const nestingPath: string = fileURLToPath(
  new URL("../../../conformance/nesting.toml", import.meta.url),
);
/** The case's canonical JSON document, parsed for comparison. */
export const expected: unknown = JSON.parse(
  readFileSync(new URL("expected.json", caseDirectory), "utf8"),
);

/** What test/smoke/checked.js gives for the opening case. */
export const expectedConversions: unknown = {
  durations: [4, 3],
  offsets: [[0, 2, 2]],
  n: 2,
  wide: "9007199254740993",
  view: "bigint",
  misfit: { path: ["x"], target: "number", value: "9007199254740993" },
};
