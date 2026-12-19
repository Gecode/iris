use gecode_iris::build::{discard_capture, int, pattern};

fn main() {
    let _ = pattern!("text", unused = discard_capture(int()));
}
