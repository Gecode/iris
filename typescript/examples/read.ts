import { Spec } from "gecode-iris";

const spec = Spec.parse(
  `n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
`,
  "jobshop.iris",
);
const data = spec.read("2\n2 0 4 1 3\n0\n", "jobs.txt");

console.log(data.get(["n"]));
console.log(data.get(["jobs", 0, "steps", 1, "duration"]));
console.log(data.get(["jobs", -1]));
console.log(data.project(["jobs", "steps", "duration"]));
