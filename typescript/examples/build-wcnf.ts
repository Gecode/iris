import { readFileSync } from "node:fs";
import {
  bigintRange,
  int,
  over,
  p,
  range,
  spec,
  sum,
  ty,
  type SpecBuilder,
} from "gecode-iris/build";

// The weights of all clauses together must stay below 2^64 - 1.
const TOTAL_LIMIT = 18446744073709551615n;

/**
 * Reads a weighted CNF file for MaxSAT in either variant of the MaxSAT
 * Evaluations. The legacy variant, until 2021, has a "p wcnf" line whose top
 * is the weight of a hard clause. The current one, since 2022, marks a hard
 * clause with "h" and gives each soft clause its weight. Weights are exact
 * integers beyond 64 bits.
 */
export function wcnf(b: SpecBuilder) {
  b.comment("c");
  const weightType = b.defineType("Weight", (r) =>
    r.read(bigintRange(1n).below(9223372036854775808n)),
  );
  const [formula, handles] = b.field("formula").choice((variant) => {
    const legacy = variant.token("legacy", (s) => {
      s.pattern(p`p`);
      s.expect("wcnf");
      const vars = s.field("vars").read(range(0));
      const n = s.field("n").read(range(0));
      const top = s.field("top").read(bigintRange(1n));
      const [clauses, clause] = s
        .field("clauses")
        .each(n)
        .block((k) => {
          const weight = k.field("weight").read(ty(weightType));
          const literals = k.field("literals").untilNumber(0).read(range(vars.neg()).to(vars));
          const hard = k.compute("hard", weight.eq(top));
          k.check(weight.le(top), "weight above top");
          return { weight, literals, hard };
        });
      const soft = over(clauses)
        .named("c")
        .filter((c) => c.get(clause.hard).not());
      s.check(soft.sum((c) => c.get(clause.weight)).lt(top), "soft weights reach top");
      s.check(sum(clause.weight).lt(TOTAL_LIMIT), "total weight too large");
      return { vars, n, top, ...clause };
    });
    const current = variant.otherwise("current", (s) => {
      const [clauses, clause] = s
        .field("clauses")
        .open()
        .block((k) => {
          const [cost, weight] = k.field("cost").choice((kind) => {
            kind.token("hard", (h) => h.pattern(p`h`));
            return kind.otherwise("soft", (w) => w.field("weight").read(ty(weightType)));
          });
          const literals = k.field("literals").untilNumber(0).read(int());
          return { cost, weight, literals };
        });
      const soft = over(clauses)
        .named("c")
        .filter((c) => c.get(clause.cost).is("soft"));
      const total = soft.sum((c) => c.get(clause.cost).get(clause.weight));
      s.check(total.lt(TOTAL_LIMIT), "total weight too large");
      return clause;
    });
    return { legacy, current };
  });
  return { formula, ...handles };
}

if (import.meta.main) {
  const [built, { formula, legacy, current }] = spec(wcnf);
  for (const example of ["hard-and-soft", "p-line-top", "top-beyond-64-bits"]) {
    const path = `formats/wcnf/cases/${example}/input.txt`;
    const data = built.read(readFileSync(path), path);
    // The tag of the matched arm; the top of a legacy formula fits no number.
    const isLegacy = data.get(formula, { bigint: true }).$tag === "legacy";
    console.log(`${example}: ${isLegacy ? "legacy" : "current"}`);
    // Weights are bigints, exact beyond 2^53, when read with `bigint: true`.
    if (isLegacy) {
      console.log(`  top ${data.get(legacy.top, { bigint: true })}`);
      const weights = data.get(legacy.weight, { bigint: true });
      const hard = data.get(legacy.hard) ?? [];
      for (const [index, literals] of (data.get(legacy.literals) ?? []).entries()) {
        const cost = hard[index] === true ? "hard" : `soft ${weights?.[index]}`;
        console.log(`  ${cost}: ${literals?.join(" ")}`);
      }
    } else {
      const costs = data.get(current.cost) ?? [];
      const weights = data.get(current.weight, { bigint: true }) ?? [];
      for (const [index, literals] of (data.get(current.literals) ?? []).entries()) {
        const cost = costs[index]?.$tag === "hard" ? "hard" : `soft ${weights[index]}`;
        console.log(`  ${cost}: ${literals?.join(" ")}`);
      }
    }
  }
}
