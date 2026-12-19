use gecode_iris::build::{SpecBuilder, pattern, word};
use gecode_iris::Params;

fn main() {
    let b = SpecBuilder::new();
    let (_, label) = b.field("tag").choice(|c| {
        c.line("label", |s| {
            let label = s.capture("label", word());
            s.pattern(pattern!("label {label}"));
            label
        })
    });
    let data = b.build().unwrap().read(b"label x\n", "input", &Params::new()).unwrap();
    let _: &str = data.get(label);
}
