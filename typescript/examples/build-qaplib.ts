import { readFileSync } from "node:fs";
import { int, matrix, range, spec, type SpecBuilder } from "gecode-iris/build";

/**
 * Reads a QAPLIB instance: the size n, then the flow and distance matrices,
 * each n by n, whose rows may wrap across lines.
 */
export function qaplib(b: SpecBuilder) {
  const n = b.field("n").read(range(1));
  const a = b.field("a").read(matrix(n, n, int()).wrapped());
  const bMatrix = b.field("b").read(matrix(n, n, int()).wrapped());
  return { n, a, b: bMatrix };
}

if (import.meta.main) {
  const [qap, handles] = spec(qaplib);
  const path = "formats/qaplib/cases/wrapped-rows/input.txt";
  const data = qap.read(readFileSync(path), path);
  console.log(`size ${data.get(handles.n)}`);
  for (const name of ["a", "b"] as const) {
    console.log(`${name.toUpperCase()}:`);
    for (const row of data.get(handles[name])) {
      console.log(`  ${row.join(" ")}`);
    }
  }
}
