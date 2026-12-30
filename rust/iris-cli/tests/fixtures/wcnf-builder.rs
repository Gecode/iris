use gecode_iris::build::{
    BigInt, Bool, D0, D1, D2, ExprExt, Field, Int, Maybe, Record, SpecBuilder, big, bigint_range,
    int, lit, over, pattern, range, sum, ty,
};

pub struct Handles {
    pub formula: Field<Record>,
    pub formula_vars: Field<Int, D0, Maybe>,
    pub formula_n: Field<Int, D0, Maybe>,
    pub formula_top: Field<BigInt, D0, Maybe>,
    pub formula_clauses: Field<Record, D1>,
    pub formula_clauses_weight: Field<BigInt, D1, Maybe>,
    pub formula_clauses_literals: Field<Int, D2>,
    pub formula_clauses_hard: Field<Bool, D1, Maybe>,
    pub formula_clauses_cost: Field<Record, D1, Maybe>,
    pub formula_clauses_cost_weight: Field<BigInt, D1, Maybe>,
}

pub fn builder() -> (SpecBuilder, Handles) {
    let b = SpecBuilder::new();
    b.comment(&["c"]);
    let weight = b.define_type("Weight", |r| {
        r.read(bigint_range(lit(big("1"))..lit(big("9223372036854775808"))))
    });
    let r5 = b.field("formula");
    let t6 = r5.choice(|c| {
        let (vars, n, top, clauses, weight_2, literals, hard) = c.token("legacy", |s| {
            s.pattern(pattern!("p"));
            s.expect("wcnf");
            let vars = s.field("vars").read(range(lit(0)..));
            let n = s.field("n").read(range(lit(0)..));
            let top = s.field("top").read(bigint_range(lit(big("1"))..));
            let (clauses, (weight_2, literals, hard)) = s.field("clauses").each(n).block(|s| {
                let weight_2 = s.field("weight").read(ty(&weight));
                let r1 = s.field("literals").until_number(0);
                let literals = r1.read(range(lit(-vars)..=lit(vars)));
                let hard = s.compute("hard", weight_2.eq(top));
                s.check(weight_2.le(top), "weight above top");
                (weight_2, literals, hard)
            });
            let e2 = over(clauses).filter(|c_2| !c_2.get(hard));
            s.check(
                e2.sum(|c_2| c_2.get(weight_2)).lt(top),
                "soft weights reach top",
            );
            s.check(
                sum(weight_2).lt(big("18446744073709551615")),
                "total weight too large",
            );
            (vars, n, top, clauses, weight_2, literals, hard)
        });
        let (cost, weight_3) = c.otherwise("current", |s| {
            let (clauses_2, (cost, weight_3)) = s.field("clauses").open().block(|s| {
                let (cost, weight_3) = s.field("cost").choice(|c| {
                    c.token("hard", |s| {
                        s.pattern(pattern!("h"));
                    });
                    c.otherwise("soft", |s| s.field("weight").read(ty(&weight)))
                });
                s.field("literals").until_number(0).read(int());
                (cost, weight_3)
            });
            let e3 = over(clauses_2).filter(|c_3| c_3.get(cost).is("soft"));
            let e4 = e3.sum(|c_3| c_3.get(cost).get(weight_3));
            s.check(e4.lt(big("18446744073709551615")), "total weight too large");
            (cost, weight_3)
        });
        (
            vars, n, top, clauses, weight_2, literals, hard, cost, weight_3,
        )
    });
    let formula = t6.0;
    let vars = t6.1.0;
    let n = t6.1.1;
    let top = t6.1.2;
    let clauses = t6.1.3;
    let weight_2 = t6.1.4;
    let literals = t6.1.5;
    let hard = t6.1.6;
    let cost = t6.1.7;
    let weight_3 = t6.1.8;
    let handles = Handles {
        formula,
        formula_vars: vars,
        formula_n: n,
        formula_top: top,
        formula_clauses: b.required(clauses),
        formula_clauses_weight: weight_2,
        formula_clauses_literals: b.required(literals),
        formula_clauses_hard: hard,
        formula_clauses_cost: cost,
        formula_clauses_cost_weight: weight_3,
    };
    (b, handles)
}

fn main() {
    let (b, _) = builder();
    print!("{}", b.source());
}
