use gecode_iris::build::{SpecBuilder, word};

fn main() {
    let b = SpecBuilder::new();
    let w = b.field("w").read(word());
    b.compute("more", w + 1);
}
