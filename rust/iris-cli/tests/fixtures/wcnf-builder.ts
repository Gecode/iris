import {
  bigintRange,
  int,
  over,
  p,
  range,
  SpecBuilder,
  sum,
  ty,
  type Field,
} from "gecode-iris/build";

export interface Handles {
  readonly formula: Field<"record", 0, "required">;
  readonly formula_vars: Field<"int", 0, "maybe">;
  readonly formula_n: Field<"int", 0, "maybe">;
  readonly formula_top: Field<"bigint", 0, "maybe">;
  readonly formula_clauses: Field<"record", 1, "required">;
  readonly formula_clauses_weight: Field<"bigint", 1, "maybe">;
  readonly formula_clauses_literals: Field<"int", 2, "required">;
  readonly formula_clauses_hard: Field<"bool", 1, "maybe">;
  readonly formula_clauses_cost: Field<"record", 1, "maybe">;
  readonly formula_clauses_cost_weight: Field<"bigint", 1, "maybe">;
}

export function builder(): [SpecBuilder, Handles] {
  const b = new SpecBuilder();
  b.comment("c");
  const Weight = b.defineType("Weight", (r1) => {
    return r1.read(bigintRange(1n).below(9223372036854775808n));
  });
  const [formula, o1] = b.field("formula").choice((c1) => {
    const o2 = c1.token("legacy", (s2) => {
      s2.pattern(p`p`);
      s2.expect("wcnf");
      const vars = s2.field("vars").read(range(0));
      const n = s2.field("n").read(range(0));
      const top = s2.field("top").read(bigintRange(1n));
      const k1 = s2.field("clauses").each(n);
      const [clauses, o3] = k1.block((s3) => {
        const weight = s3.field("weight").read(ty(Weight));
        const literals = s3.field("literals").untilNumber(0).read(range(vars.neg()).to(vars));
        const hard = s3.compute("hard", weight.eq(top));
        s3.check(weight.le(top), "weight above top");
        return { weight, literals, hard };
      });
      const f1 = over(clauses).filter((cv) => cv.get(o3.hard).not());
      const e1 = f1.sum((cv) => cv.get(o3.weight));
      s2.check(e1.lt(top), "soft weights reach top");
      s2.check(sum(o3.weight).lt(18446744073709551615n), "total weight too large");
      return { vars, n, top, clauses, weight: o3.weight, literals: o3.literals, hard: o3.hard };
    });
    const o4 = c1.otherwise("current", (s2) => {
      const k2 = s2.field("clauses").open();
      const [clauses2, o5] = k2.block((s3) => {
        const [cost, o6] = s3.field("cost").choice((c4) => {
          c4.token("hard", (s5) => {
            s5.pattern(p`h`);
          });
          const o7 = c4.otherwise("soft", (s5) => {
            const weight2 = s5.field("weight").read(ty(Weight));
            return { weight2 };
          });
          return { weight2: o7.weight2 };
        });
        s3.field("literals").untilNumber(0).read(int());
        return { cost, weight2: o6.weight2 };
      });
      const f2 = over(clauses2).filter((cv2) => cv2.get(o5.cost).is("soft"));
      const e2 = f2.sum((cv2) => cv2.get(o5.cost).get(o5.weight2));
      s2.check(e2.lt(18446744073709551615n), "total weight too large");
      return { cost: o5.cost, weight2: o5.weight2 };
    });
    return {
      vars: o2.vars,
      n: o2.n,
      top: o2.top,
      clauses: o2.clauses,
      weight: o2.weight,
      literals: o2.literals,
      hard: o2.hard,
      cost: o4.cost,
      weight2: o4.weight2,
    };
  });
  const handles: Handles = {
    formula,
    formula_vars: o1.vars,
    formula_n: o1.n,
    formula_top: o1.top,
    formula_clauses: b.required(o1.clauses),
    formula_clauses_weight: o1.weight,
    formula_clauses_literals: b.required(o1.literals),
    formula_clauses_hard: o1.hard,
    formula_clauses_cost: o1.cost,
    formula_clauses_cost_weight: o1.weight2,
  };
  return [b, handles];
}

if (import.meta.main) {
  const [b] = builder();
  process.stdout.write(b.source());
}
