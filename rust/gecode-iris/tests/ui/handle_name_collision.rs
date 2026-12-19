// Two result paths that would give one handle name.
fn main() {
    let _ = gecode_iris::iris!("a_b: int\na: { b: int }");
}
