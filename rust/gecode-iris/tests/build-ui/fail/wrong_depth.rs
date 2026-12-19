use gecode_iris::build::{SpecBuilder, int};
use gecode_iris::Params;

fn main() {
    let b = SpecBuilder::new();
    let xs = b.field("xs").each(2).read(int());
    let data = b.build().unwrap().read(b"1 2", "input", &Params::new()).unwrap();
    let _: i64 = data.get(xs);
}
