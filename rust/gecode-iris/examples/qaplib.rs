use gecode_iris::build::{BuildError, D2, Field, Int, SpecBuilder, int};
use gecode_iris::{Params, Spec};

/// A QAPLIB reader: the size n, then the n x n matrices A and B. QAPLIB says
/// only that one is the flow matrix and the other the distance matrix.
pub struct Qaplib {
    pub spec: Spec,
    pub n: Field<Int>,
    pub a: Field<Int, D2>,
    pub b: Field<Int, D2>,
}

pub fn qaplib() -> Result<Qaplib, BuildError> {
    let mut b = SpecBuilder::new("qaplib");
    // Numbers are separated by any white space, so a matrix row may span lines.
    let n = b.read("n", 1..);
    let matrix_a = b.read("a", int().dim(n).dim(n));
    let matrix_b = b.read("b", int().dim(n).dim(n));
    Ok(Qaplib {
        spec: b.build()?,
        n,
        a: matrix_a,
        b: matrix_b,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let qaplib = qaplib()?;
    let path = "formats/qaplib/cases/wrapped-rows/input.txt";
    let data = qaplib.spec.read_path(path, &Params::new())?;
    let n: i64 = data.get(qaplib.n);
    println!("size {n}");
    for (name, matrix) in [("A", qaplib.a), ("B", qaplib.b)] {
        println!("{name}:");
        for row in data.get(matrix).rows() {
            println!("  {row:?}");
        }
    }
    Ok(())
}
