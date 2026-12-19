//! Iris 1.0 has no numeric promotion: an int times a float is an error.
use gecode_iris::build::{SpecBuilder, float, int};

fn main() {
    let b = SpecBuilder::new();
    let n = b.field("n").read(int());
    let x = b.field("x").read(float());
    b.compute("product", x * n);
}
