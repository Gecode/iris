import { readFileSync } from "node:fs";
import { IrisError, Spec } from "gecode-iris";

const specPath = "conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris";
const spec = Spec.parse(readFileSync(specPath), specPath);

for (const name of ["opening-jobshop-duplicate", "opening-jobshop-missing-duration"]) {
  const inputPath = `conformance/cases/1.0/read/${name}/input.bin`;
  try {
    spec.read(readFileSync(inputPath), inputPath);
  } catch (error) {
    if (!(error instanceof IrisError)) throw error;
    console.log(
      error.code,
      error.errorClass,
      error.path,
      error.inputSpan?.start,
      error.inputSpan?.end,
    );
    console.log(error.diagnostic);
  }
}
