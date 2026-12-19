//! Expressions whose operands have one type, as Iris 1.0 requires: a dynamic
//! value goes anywhere, and a local is an expression.
use gecode_iris::build::{ExprExt, SpecBuilder, float, int, over, sum, word};

fn main() {
    let b = SpecBuilder::new();
    let n = b.field("n").read(int());
    let x = b.field("x").read(float());
    let w = b.field("w").read(word());
    let xs = b.field("xs").each(n).read(int());
    let half = b.let_("half", x / 2.0);
    b.check(half.le(x * x), "half is at most the product");
    b.check(w.ne("stop") & n.gt(0), "a word and a count");
    b.check(sum(xs).eq(over(xs).sum(|v| v * 1)), "two sums");
    b.check(w.dynamic().ne("go"), "a dynamic operand");
    b.compute("total", n + sum(xs));
    b.build().unwrap();
}
