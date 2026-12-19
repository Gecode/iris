use gecode_iris::build::{SpecBuilder, int};
use gecode_iris::Params;

fn main() {
    let b = SpecBuilder::new();
    let n = b.field("n").read(int());
    let twice = b.let_("twice", n * 2);
    let data = b.build().unwrap().read(b"2", "input", &Params::new()).unwrap();
    let _ = data.get(twice);
}
