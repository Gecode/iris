import { readFileSync } from "node:fs";
import { p, range, spec, type SpecBuilder } from "gecode-iris/build";

/**
 * Reads a DIMACS CNF file: a "p cnf" line with the numbers of variables and
 * clauses, then the clauses, each a list of literals ended by 0 that may
 * cross lines.
 */
export function dimacsCnf(b: SpecBuilder) {
  b.comment("c");
  b.stop("%");
  const vars = b.capture("vars", range(0));
  const n = b.capture("n", range(0));
  b.line(p`p cnf ${vars} ${n}`);
  const clauses = b.field("clauses").each(n).untilNumber(0).read(range(vars.neg()).to(vars));
  return { vars, n, clauses };
}

if (import.meta.main) {
  const [cnf, { vars, clauses }] = spec(dimacsCnf);
  for (const example of ["three-variables", "clause-across-lines"]) {
    const path = `formats/dimacs-cnf/cases/${example}/input.txt`;
    const data = cnf.read(readFileSync(path), path);
    console.log(`${example}: ${data.get(vars)} variables`);
    for (const clause of data.get(clauses)) {
      console.log(`  ${clause.length === 0 ? "(empty)" : clause.join(" ")}`);
    }
  }
}
