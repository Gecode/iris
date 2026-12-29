use gecode_iris::build::{
    BigInt, Bool, BuildError, D0, D1, D2, ExprExt, Field, Int, Maybe, Record, SpecBuilder, big,
    bigint_range, int, lit, over, pattern, range, sum, ty,
};
use gecode_iris::{Failure, Params, Spec, display_path};
use std::error::Error;

/// A weighted CNF reader for MaxSAT. `formula` is a choice between the two
/// layouts of the MaxSAT Evaluations, and a clause of the current layout has a
/// `cost` choice, hard or soft. Weights and `top` are exact big integers.
pub struct Wcnf {
    pub spec: Spec,
    pub formula: Field<Record>,
    pub top: Field<BigInt, D0, Maybe>,
    pub weight: Field<BigInt, D1, Maybe>,
    pub hard: Field<Bool, D1, Maybe>,
    pub cost: Field<Record, D1, Maybe>,
    pub soft_weight: Field<BigInt, D1, Maybe>,
    pub literals: Field<Int, D2, Maybe>,
}

/// Reads the WCNF files of the MaxSAT Evaluations. Until 2021 a `p wcnf` line
/// gives the numbers of variables and clauses and `top`, the weight of a hard
/// clause, and every clause starts with its weight. Since 2022 there is no
/// `p` line, and a clause starts with `h` or its weight. Each clause's
/// literals end with `0`.
pub fn wcnf() -> Result<Wcnf, BuildError> {
    let b = SpecBuilder::new();
    b.comment(&["c"]);
    let weight_ty = b.define_type("Weight", |r| {
        r.read(bigint_range(lit(big("1"))..lit(big("9223372036854775808"))))
    });
    // The sum of all soft weights must stay below 2^64 - 1.
    let total = || big("18446744073709551615");
    let (formula, ((top, weight, hard, literals), (cost, soft_weight))) =
        b.field("formula").choice(|formula| {
            let legacy = formula.token("legacy", |legacy| {
                legacy.pattern(pattern!("p"));
                legacy.expect("wcnf");
                let vars = legacy.field("vars").read(range(lit(0)..));
                let n = legacy.field("n").read(range(lit(0)..));
                let top = legacy.field("top").read(bigint_range(lit(big("1"))..));
                let (clauses, (weight, literals, hard)) =
                    legacy.field("clauses").each(n).block(|clause| {
                        let weight = clause.field("weight").read(ty(&weight_ty));
                        let literals = clause
                            .field("literals")
                            .until_number(0)
                            .read(range(lit(-vars)..=lit(vars)));
                        let hard = clause.compute("hard", weight.eq(top));
                        clause.check(weight.le(top), "weight above top");
                        (weight, literals, hard)
                    });
                let soft = over(clauses).filter(|c| !c.get(hard));
                legacy.check(
                    soft.sum(|c| c.get(weight)).lt(top),
                    "soft weights reach top",
                );
                legacy.check(sum(weight).lt(total()), "total weight too large");
                (top, weight, hard, literals)
            });
            let current = formula.otherwise("current", |current| {
                let (clauses, (cost, weight)) = current.field("clauses").open().block(|clause| {
                    let (cost, weight) = clause.field("cost").choice(|cost| {
                        cost.token("hard", |hard| hard.pattern(pattern!("h")));
                        cost.otherwise("soft", |soft| soft.field("weight").read(ty(&weight_ty)))
                    });
                    clause.field("literals").until_number(0).read(int());
                    (cost, weight)
                });
                let soft = over(clauses).filter(|c| c.get(cost).is("soft"));
                current.check(
                    soft.sum(|c| c.get(cost).get(weight)).lt(total()),
                    "total weight too large",
                );
                (cost, weight)
            });
            (legacy, current)
        });
    Ok(Wcnf {
        spec: b.build()?,
        formula,
        top,
        weight,
        hard,
        cost,
        soft_weight,
        // Both layouts read the literals of a clause at one path.
        literals,
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let wcnf = wcnf()?;
    for case in ["hard-and-soft", "top-beyond-64-bits"] {
        let path = format!("formats/wcnf/cases/{case}/input.txt");
        let data = wcnf.spec.read_path(&path, &Params::new())?;
        let layout = data.get(wcnf.formula).arm()?.tag.as_str();
        // Every field is in one layout or the other, so every handle is
        // optional, at each position too.
        let top = data.get(wcnf.top).map(ToString::to_string);
        println!("{case}: {layout} layout, top {top:?}");
        // Both layouts have clauses, so every clause handle gives a column,
        // but a clause has values only for its own layout's fields.
        let column = "both layouts have clauses";
        let literals = data.get(wcnf.literals).expect(column);
        let clauses: Vec<Vec<i64>> = literals
            .iter()
            .flatten()
            .map(|clause| clause.iter().flatten().collect())
            .collect();
        let weight = data.get(wcnf.weight).expect(column);
        let hard = data.get(wcnf.hard).expect(column);
        let cost = data.get(wcnf.cost).expect(column);
        let soft_weight = data.get(wcnf.soft_weight).expect(column);
        for (index, clause) in clauses.iter().enumerate() {
            // A current clause has a cost, hard or soft with a weight; a
            // legacy clause is hard when it weighs top.
            let (kind, weight) = match cost.get(index).flatten() {
                Some(cost) => (cost.arm()?.tag.as_str(), soft_weight.get(index)),
                None => {
                    let hard = hard.get(index).flatten() == Some(true);
                    (if hard { "hard" } else { "soft" }, weight.get(index))
                }
            };
            let weight = weight.flatten().map(ToString::to_string);
            println!("  {kind} {weight:?} {clause:?}");
        }
    }

    let path = "formats/wcnf/cases/weight-beyond-64-bits/input.txt";
    let Err(Failure::Language(error)) = wcnf.spec.read_path(path, &Params::new()) else {
        return Err("a weight of 2^63 must fail".into());
    };
    println!("\n{error}");
    let path = display_path(error.path().unwrap_or_default());
    println!("code {}, path {path}", error.code.as_str());
    Ok(())
}
