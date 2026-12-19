//! The same calls give the same text, whatever else the process has done:
//! fresh names come from print order, never from a global counter.
use gecode_iris_build::{ExprExt, SpecBuilder, int, lit, over};
use std::thread;

fn program() -> String {
    let b = SpecBuilder::new();
    let n = b.field("n").read(int());
    let xs = b.field("xs").each(n).read(int());
    let (r, i) = b.field("ys").each_as(n);
    r.read(gecode_iris_build::range(lit(0)..=lit(i)));
    b.check(
        over(xs).all(|a| over(xs).sum(|c| a * c).ge(0)),
        "non-negative",
    );
    b.source()
}

#[test]
fn the_same_program_prints_the_same_text() {
    let first = program();
    assert_eq!(first, program());
    assert!(
        first.contains("all(x in xs: sum(x2 in xs: x * x2) >= 0)"),
        "{first}"
    );
    assert!(first.contains("[n as i]"), "{first}");
}

#[test]
fn concurrent_builders_print_the_same_text() {
    let expected = program();
    let threads: Vec<_> = (0..2)
        .map(|_| thread::spawn(|| (0..200).map(|_| program()).collect::<Vec<_>>()))
        .collect();
    for thread in threads {
        for text in thread.join().unwrap() {
            assert_eq!(text, expected);
        }
    }
}
