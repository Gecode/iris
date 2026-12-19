use gecode_iris::build::{ExprExt, SpecBuilder, int};

fn main() {
    let b = SpecBuilder::new();
    let n = b.field("n").read(int());
    b.check(n.eq("one"), "a string is not an int");
}
