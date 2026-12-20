//! Each kind of handle field, read with the type `Data::get` documents, and
//! the borrowed record views of `root`.
use gecode_iris::handle::{Column, D1, Int, Record, Required, Rows};
use gecode_iris::{Params, iris};

fn main() {
    let grid = iris!(
        r#"
n: 1..
scale: float
row: [n] float
cells: [n] {
  pair: [2] int
  label: word
}
note: choice {
  "note" => text { name: word }
  otherwise => none {}
}
fn: int
"#
    );
    let input = b"2 1.5 0.5 0.25 1 2 a 3 4 b\nnote hello\n9";
    let data = grid.spec.read(input, "input.txt", &Params::new()).unwrap();
    let n: i64 = data.get(grid.n);
    let scale: f64 = data.get(grid.scale);
    let row: Column<'_, gecode_iris::handle::Float, Required> = data.get(grid.row);
    let cells: Column<'_, Record, Required> = data.get(grid.cells);
    let pairs: Rows<'_, Int, D1, Required> = data.get(grid.cells_pair);
    let labels: Column<'_, gecode_iris::handle::Str, Required> = data.get(grid.cells_label);
    let name: Option<&str> = data.get(grid.note_name);
    let entry_fn: i64 = data.get(grid.r#fn);
    assert_eq!((n, scale), (2, 1.5));
    assert_eq!(row.iter().collect::<Vec<_>>(), [0.5, 0.25]);
    assert_eq!(cells.len(), 2);
    assert_eq!(pairs.row(1).iter().collect::<Vec<_>>(), [3, 4]);
    assert_eq!(labels.iter().collect::<Vec<_>>(), ["a", "b"]);
    assert_eq!(name, Some("hello"));
    assert_eq!(entry_fn, 9);
    let root = grid.root(&data);
    assert_eq!(root.cells().map(|cell| cell.label()).collect::<Vec<_>>(), ["a", "b"]);
}
