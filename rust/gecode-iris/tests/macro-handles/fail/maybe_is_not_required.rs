use gecode_iris::{Params, iris};

fn main() {
    let labelled = iris!("note: choice {\n  \"note\" => text { name: word }\n  otherwise => none {}\n}");
    let data = labelled.spec.read(b"note w", "input.txt", &Params::new()).unwrap();
    let _: &str = data.get(labelled.note_name);
}
