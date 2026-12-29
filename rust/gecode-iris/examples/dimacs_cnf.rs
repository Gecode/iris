use gecode_iris::build::{BuildError, D2, Field, Int, SpecBuilder, lit, pattern, range};
use gecode_iris::{Failure, Params, Spec, display_path};
use std::error::Error;

/// A DIMACS CNF reader: the number of variables and the clauses, each a row
/// of literals.
pub struct DimacsCnf {
    pub spec: Spec,
    pub vars: Field<Int>,
    pub clauses: Field<Int, D2>,
}

/// Reads DIMACS CNF files: comment lines, a `p cnf` line with the numbers of
/// variables and clauses, then clauses that each end in `0`, across lines or
/// several to a line, up to the end or a `%` line.
pub fn dimacs_cnf() -> Result<DimacsCnf, BuildError> {
    let b = SpecBuilder::new();
    b.comment(&["c"]);
    b.stop("%");
    let vars = b.capture("vars", range(lit(0)..));
    let n = b.capture("n", range(lit(0)..));
    b.line(pattern!("p cnf {vars} {n}"));
    let clauses = b
        .field("clauses")
        .each(n)
        .until_number(0)
        .read(range(lit(-vars)..=lit(vars)));
    Ok(DimacsCnf {
        spec: b.build()?,
        vars,
        clauses,
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let cnf = dimacs_cnf()?;
    for case in ["three-variables", "clause-across-lines"] {
        let path = format!("formats/dimacs-cnf/cases/{case}/input.txt");
        let data = cnf.spec.read_path(&path, &Params::new())?;
        println!("{case}: {} variables", data.get(cnf.vars));
        for clause in data.get(cnf.clauses).iter() {
            println!("  {:?}", clause.iter().collect::<Vec<i64>>());
        }
    }

    let path = "formats/dimacs-cnf/cases/literal-out-of-range/input.txt";
    let Err(Failure::Language(error)) = cnf.spec.read_path(path, &Params::new()) else {
        return Err("a literal beyond the variables must fail".into());
    };
    println!("\n{error}");
    let path = display_path(error.path().unwrap_or_default());
    println!("code {}, path {path}", error.code.as_str());
    Ok(())
}
