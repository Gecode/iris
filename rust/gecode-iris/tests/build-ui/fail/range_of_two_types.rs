use gecode_iris::build::{SpecBuilder, float, lit, range};

fn main() {
    let b = SpecBuilder::new();
    let x = b.field("x").read(float());
    b.field("n").read(range(lit(0)..x));
}
