import { readFileSync } from "node:fs";
import { atLeast, gecode, over, p, range, spec, sum, word } from "gecode-iris/build";

/**
 * Reads a weighted CNF file for MaxSAT: one row of literals per clause, and
 * whether each clause is hard. The parameter `variant` selects the file
 * format of the MaxSAT Evaluations.
 */
export function wcnf() {
  return spec("wcnf", (b) => {
    b.comment("c");
    // The MaxSAT Evaluations use two variants: since 2022 a hard clause starts
    // with "h" and there is no p line; until 2021 a "p wcnf" line gives top,
    // the weight of a hard clause.
    const variant = b.param("variant", "2022");
    // Both arms define these; an exhaustive if/else does not make them required.
    const clause = b.forward("clause", "int", { depth: 2, optional: true });
    const hard = b.forward("hard", "int", { depth: 1, optional: true });
    const [, weighted] = b
      .if(variant.eq("2022"), (t) =>
        t.repeatUntilEof((c) => {
          // "h" or a soft clause's weight, which 0.1 cannot check
          const weightText = c.read("weight_text", word);
          c.list(clause, range(gecode.intMax.neg(), gecode.intMax).until(0));
          c.let(hard, weightText.eq("h"));
        }),
      )
      .else((e) => {
        e.check(variant.eq("2021"), "variant must be 2022 or 2021");
        const vars = e.capture("vars", range(0, gecode.intMax));
        const clauses = e.capture("clauses", atLeast(0));
        const top = e.capture("top", atLeast(1));
        e.line(p`p wcnf ${vars} ${clauses} ${top}`);
        const lines = e.repeat(clauses, (c) => {
          const weight = c.read("weight", range(1, top));
          c.list(clause, range(vars.neg(), vars).until(0));
          c.let(hard, weight.eq(top));
          return { weight };
        });
        e.check(
          sum(over(lines.weight, "w"), (w) => w.lt(top).times(w)).lt(top),
          "top must exceed the sum of the soft weights",
        );
        return lines;
      });
    return { clause, hard, weight: weighted.weight };
  });
}

if (import.meta.main) {
  const problem = wcnf();
  for (const [example, variant] of [
    ["hard-and-soft", "2022"],
    ["p-line-top", "2021"],
  ] as const) {
    const input = readFileSync(`formats/wcnf/cases/${example}/input.txt`);
    const data = problem.read(input, { variant });
    console.log(`variant ${variant}:`);
    for (const [index, clause] of (data.clause ?? []).entries()) {
      console.log(`  ${data.hard?.[index] === 1 ? "hard" : "soft"} ${clause.join(" ")}`);
    }
    if (data.weight !== undefined) {
      console.log(`  weights ${data.weight.join(" ")}`);
    }
  }
}
