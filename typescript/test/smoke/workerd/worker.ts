// Reads the opening case at module scope in workerd. Wrangler bundles the package
// with the workerd condition and imports the files as text modules. The
// `/checked` path answers with the checked conversions of checked.js, the
// `/nesting` path with the outcome of the depth test of nesting.js, and the
// `/build` path with a reader spec built through gecode-iris/build and the
// call site that its failed check names.
import * as iris from "gecode-iris";
import { int, IrisError, spec as buildSpec, type CallSite } from "gecode-iris/build";
import specText from "../../../../conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris";
import input from "../../../../conformance/cases/1.0/spec-examples/README--opening-jobshop/input.bin";
import nestingTable from "../../../../conformance/nesting.toml";
import { checkedConversions } from "../checked.js";
import { checkNesting } from "../nesting.js";

const data = iris.Spec.parse(specText, "spec.iris").read(input, "input.bin");
const json = data.toCanonicalJSON();
const checkedJson = JSON.stringify(checkedConversions(iris, data));

const [built, n] = buildSpec((b) => {
  const count = b.field("n").read(int());
  b.check(count.gt(0), "n is positive");
  return count;
});
let site: CallSite | null = null;
try {
  built.read("0");
} catch (error) {
  if (error instanceof IrisError) {
    site = error.callSite;
  }
}
const builtJson = JSON.stringify({ n: built.read("4").get(n), site });

export default {
  fetch(request: Request): Response {
    const path = new URL(request.url).pathname;
    return new Response(bodyOf(path), { headers: { "Content-Type": "application/json" } });
  },
};

function bodyOf(path: string): string {
  switch (path) {
    case "/build":
      return builtJson;
    case "/checked":
      return checkedJson;
    case "/nesting":
      return JSON.stringify(checkNesting(iris, nestingTable));
    default:
      return json;
  }
}
