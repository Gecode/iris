use gecode_iris::iris;

fn main() {
    let spec = iris!("n: int\nlet twice = n * 2");
    let _ = spec.twice;
}
