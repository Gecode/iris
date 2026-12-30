use gecode_iris::build::{D1, ExprExt, Field, Int, SpecBuilder, int, lit, name, range};

pub struct Handles {
    pub n: Field<Int>,
    pub values: Field<Int, D1>,
}

pub fn builder() -> (SpecBuilder, Handles) {
    let b = SpecBuilder::new();
    let limit = b.param_or("limit", range(lit(1)..), name("Gecode").member("max_int"));
    let n = b.field("n").read(range(lit(1)..=lit(limit)));
    let values = b.field("values").each(n).read(int());
    let handles = Handles { n, values };
    (b, handles)
}

fn main() {
    let (b, _) = builder();
    print!("{}", b.source());
}
