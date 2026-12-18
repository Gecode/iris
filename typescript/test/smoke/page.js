// Reads the opening case at module scope in a browser page. The page's import
// map resolves gecode-iris to the entry point under test.
import { Spec } from "gecode-iris";
import opening from "./opening.json" with { type: "json" };

const spec = Spec.parse(opening.spec, "spec.iris");
document.body.dataset.result = spec.read(opening.input, "input.bin").toJSON();
