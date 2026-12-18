// Reads the opening case at module scope in workerd. Wrangler bundles the package
// with the workerd condition and imports the files as text modules. The
// `/build` path answers with a reader spec built through gecode-iris/build
// and the call site that its failed check names.
import { Spec } from "gecode-iris";
import { int, IrisError, spec as buildSpec, type CallSite } from "gecode-iris/build";
import specText from "../../../../conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris";
import input from "../../../../conformance/cases/1.0/spec-examples/README--opening-jobshop/input.bin";

const spec = Spec.parse(specText, "spec.iris");
const json = spec.read(input, "input.bin").toJSON();

const built = buildSpec((b) => {
  const n = b.read("n", int);
  b.check(n.gt(0), "n is positive");
  return n;
});
let site: CallSite | null = null;
try {
  built.read("0");
} catch (error) {
  if (error instanceof IrisError) {
    site = error.callSite;
  }
}
const builtJson = JSON.stringify({ n: built.read("4"), site });

export default {
  fetch(request: Request): Response {
    const body = new URL(request.url).pathname === "/build" ? builtJson : json;
    return new Response(body, { headers: { "Content-Type": "application/json" } });
  },
};
