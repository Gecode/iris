// Imports gecode-iris from ESM and reads SPEC and INPUT at module scope,
// printing the canonical JSON and then, on a line of its own, the checked
// conversions of checked.js.
import { readFileSync } from "node:fs";
import * as iris from "gecode-iris";
import { checkedConversions } from "./checked.js";

const [specPath, inputPath] = process.argv.slice(2);
if (specPath === undefined || inputPath === undefined) {
  throw new Error("usage: esm.ts SPEC INPUT");
}
const spec = iris.Spec.parse(readFileSync(specPath), specPath);
const data = spec.read(readFileSync(inputPath), inputPath);
process.stdout.write(data.toCanonicalJSON());
process.stdout.write(`${JSON.stringify(checkedConversions(iris, data))}\n`);
