use gecode_iris::build::{SpecBuilder, int};
use gecode_iris::Params;

fn main() {
    let b = SpecBuilder::new();
    let (point, _) = b.field("point").block(|s| s.field("x").read(int()));
    let data = b.build().unwrap().read(b"1", "input", &Params::new()).unwrap();
    let _: i64 = data.get(point);
}
