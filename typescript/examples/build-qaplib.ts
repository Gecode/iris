import { readFileSync } from "node:fs";
import { atLeast, int, spec } from "gecode-iris/build";

/**
 * Reads a QAPLIB instance: the size n, then the n x n matrices A and B. QAPLIB
 * says only that one is the flow matrix and the other the distance matrix.
 */
export function qaplib() {
  return spec("qaplib", (b) => {
    // Numbers are separated by any white space, so a matrix row may span lines.
    const n = b.read("n", atLeast(1));
    const a = b.read("a", int.dims(n, n));
    const matrixB = b.read("b", int.dims(n, n));
    return { n, a, b: matrixB };
  });
}

if (import.meta.main) {
  const data = qaplib().read(readFileSync("formats/qaplib/cases/wrapped-rows/input.txt"));
  console.log(`size ${data.n}`);
  for (const [name, matrix] of [
    ["A", data.a],
    ["B", data.b],
  ] as const) {
    console.log(`${name}:`);
    for (const row of matrix) {
      console.log(`  ${row.join(" ")}`);
    }
  }
}
