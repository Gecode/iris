use gecode_iris::build::{SpecBuilder, int};

fn main() {
    let b = SpecBuilder::new();
    let n = b.field("n").read(int());
    b.check(n, "an int is not a condition");
}
