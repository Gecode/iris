import { readFileSync } from "node:fs";
import { Spec } from "gecode-iris";

const dir = "conformance/cases/1.0/spec-examples/formats--format-cnf";
const spec = Spec.parse(readFileSync(`${dir}/spec.iris`), "cnf.iris");
const input = readFileSync(`${dir}/input.bin`);

process.stdout.write(spec.dzn(input, "input.cnf"));
process.stdout.write(spec.read(input, "input.cnf").toCanonicalJSON());
