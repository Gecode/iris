// Reads the opening case at module scope in a browser page. The page's import
// map resolves gecode-iris to the entry point under test. The checked
// conversions of checked.js and the outcome of the depth test of nesting.js
// are set before the result that the test awaits.
import * as iris from "gecode-iris";
import { checkedConversions } from "./checked.js";
import { checkNesting } from "./nesting.js";
import opening from "./opening.json" with { type: "json" };

const data = iris.Spec.parse(opening.spec, "spec.iris").read(opening.input, "input.bin");
document.body.dataset.checked = JSON.stringify(checkedConversions(iris, data));
const table = await (await fetch(new URL("./nesting.toml", import.meta.url))).text();
document.body.dataset.nesting = JSON.stringify(checkNesting(iris, table));
document.body.dataset.result = data.toCanonicalJSON();
