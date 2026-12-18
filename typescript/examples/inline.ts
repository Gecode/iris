import { Spec } from "gecode-iris/inline";

const spec = Spec.parse("n: int\nrow: [n] int\n", "example.iris");
console.log(spec.read("3 10 20 30", "input.txt").get(["row"]));
