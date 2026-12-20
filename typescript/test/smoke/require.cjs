// Loads gecode-iris with require() and reads SPEC and INPUT at module scope,
// printing the canonical JSON and then, on a line of its own, the checked
// conversions of checked.js, an ES module that takes the required package.
const { readFileSync } = require("node:fs");
const iris = require("gecode-iris");

const [specPath, inputPath] = process.argv.slice(2);
if (specPath === undefined || inputPath === undefined) {
  throw new Error("usage: require.cjs SPEC INPUT");
}
const spec = iris.Spec.parse(readFileSync(specPath), specPath);
const data = spec.read(readFileSync(inputPath), inputPath);
process.stdout.write(data.toCanonicalJSON());
void import("./checked.js").then(({ checkedConversions }) => {
  process.stdout.write(`${JSON.stringify(checkedConversions(iris, data))}\n`);
});
