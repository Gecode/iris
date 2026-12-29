use gecode_iris::build::{BuildError, Field, Int, Matrix, SpecBuilder, int, lit, matrix, range};
use gecode_iris::{Failure, Params, Spec, display_path};
use std::error::Error;

/// A QAPLIB reader: the size and the two matrices of a quadratic assignment
/// problem.
pub struct Qaplib {
    pub spec: Spec,
    pub n: Field<Int>,
    pub a: Field<Matrix<Int>>,
    pub b: Field<Matrix<Int>>,
}

/// Reads QAPLIB files: the size `n`, then the two `n` by `n` matrices, whose
/// rows may wrap across lines.
pub fn qaplib() -> Result<Qaplib, BuildError> {
    let b = SpecBuilder::new();
    let n = b.field("n").read(range(lit(1)..));
    let a = b.field("a").read(matrix(n, n, int()).wrapped());
    let b_matrix = b.field("b").read(matrix(n, n, int()).wrapped());
    Ok(Qaplib {
        spec: b.build()?,
        n,
        a,
        b: b_matrix,
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let qaplib = qaplib()?;
    let path = "formats/qaplib/cases/wrapped-rows/input.txt";
    let data = qaplib.spec.read_path(path, &Params::new())?;
    println!("size {}", data.get(qaplib.n));
    for (label, matrix) in [("A", data.get(qaplib.a)), ("B", data.get(qaplib.b))] {
        println!("{label}:");
        matrix.rows().for_each(|row| println!("  {row:?}"));
    }

    let path = "formats/qaplib/cases/short-row/input.txt";
    let Err(Failure::Language(error)) = qaplib.spec.read_path(path, &Params::new()) else {
        return Err("a short row must fail".into());
    };
    println!("\n{error}");
    let path = display_path(error.path().unwrap_or_default());
    println!("code {}, path {path}", error.code.as_str());
    Ok(())
}
