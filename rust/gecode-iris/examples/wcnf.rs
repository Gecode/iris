use gecode_iris::build::{
    BuildError, D1, D2, Field, Int, Maybe, SpecBuilder, gecode, lit, over, pattern, sum_over, ty,
    word,
};
use gecode_iris::{Params, Spec};

/// A weighted CNF reader for MaxSAT: one row of literals per clause, and
/// whether each clause is hard. The parameter `variant` selects the file format
/// of the MaxSAT Evaluations.
pub struct Wcnf {
    pub spec: Spec,
    pub clause: Field<Int, D2, Maybe>,
    pub hard: Field<Int, D1, Maybe>,
    pub weight: Field<Int, D1, Maybe>,
}

pub fn wcnf() -> Result<Wcnf, BuildError> {
    let mut b = SpecBuilder::new("wcnf");
    b.comment("c");
    // The MaxSAT Evaluations use two variants: since 2022 a hard clause starts
    // with "h" and there is no p line; until 2021 a "p wcnf" line gives top,
    // the weight of a hard clause.
    let variant = b.param_default("variant", lit("2022"));
    // Both branches define these, but a builder does not count an exhaustive
    // if/else as always defining a handle, so they are optional.
    let clause: Field<Int, D2, Maybe> = b.forward("clause");
    let hard: Field<Int, D1, Maybe> = b.forward("hard");
    let ((), weight) = b
        .if_(variant.eq("2022"), |t| {
            t.repeat_until_eof().body(|c| {
                // "h" or a soft clause's weight, which 0.1 cannot check
                let weight_text = c.read("weight_text", word());
                c.list(clause, ty(-gecode::INT_MAX..=gecode::INT_MAX.ex()).until(0));
                c.set(hard, weight_text.eq("h"));
            });
        })
        .else_(|e| {
            e.check(variant.eq("2021"))
                .message("variant must be 2022 or 2021");
            let vars = e.capture("vars", lit(0)..=gecode::INT_MAX.ex());
            let clauses = e.capture("clauses", 0..);
            let top = e.capture("top", 1..);
            e.line(pattern!("p wcnf {vars} {clauses} {top}"));
            let weight = e.repeat(clauses, |c| {
                let weight = c.read("weight", lit(1)..=top.ex());
                c.list(clause, ty(-vars..=vars.ex()).until(0));
                c.set(hard, weight.eq(top));
                weight
            });
            e.check(sum_over(over(weight).named("w"), |w| w.clone().lt(top) * w).lt(top))
                .message("top must exceed the sum of the soft weights");
            weight
        });
    Ok(Wcnf {
        spec: b.build()?,
        clause,
        hard,
        weight,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let wcnf = wcnf()?;
    for (case, variant) in [("hard-and-soft", "2022"), ("p-line-top", "2021")] {
        let mut params = Params::new();
        params.set("variant", variant);
        let path = format!("formats/wcnf/cases/{case}/input.txt");
        let data = wcnf.spec.read_path(&path, &params)?;
        println!("variant {variant}:");
        let read = "both variants read it";
        let clauses = data.get(wcnf.clause).expect(read).rows();
        for (clause, &hard) in clauses.zip(data.get(wcnf.hard).expect(read)) {
            println!("  {} {clause:?}", if hard != 0 { "hard" } else { "soft" });
        }
        if let Some(weight) = data.get(wcnf.weight) {
            println!("  weights {weight:?}");
        }
    }
    Ok(())
}
