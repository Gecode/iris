//! The view `Data::get` returns for each value type, depth and presence.
use gecode_iris::build::{
    Column, D0, D1, Dyn, DynDepth, Field, Int, Maybe, Record, Required, Rows, SpecBuilder, Values,
    bigint, float, int, matrix, pattern, word,
};
use gecode_iris::record::{IntMatrix, RecordRef};
use gecode_iris::{BigInt, Params};

fn main() {
    let b = SpecBuilder::new();
    let n = b.field("n").read(int());
    let f = b.field("f").read(float());
    let w = b.field("w").read(word());
    let g = b.field("g").read(bigint());
    let xs = b.field("xs").each(n).read(int());
    let grid = b.field("grid").each(n).each(n).read(int());
    let square = b.field("square").read(matrix(n, n, int()));
    let (rows, _) = b.field("rows").each(n).block(|s| s.field("v").read(int()));
    let (_, label) = b.field("tag").choice(|c| {
        c.line("label", |s| {
            let label = s.capture("label", word());
            s.pattern(pattern!("label {label}"));
            label
        })
    });
    let spec = b.build().unwrap();
    let input = b"2 1.5 w 123456789012345678901234567890 1 2 1 2 3 4 1 2 3 4 5 6\nlabel x\n";
    let data = spec.read(input, "input.txt", &Params::new()).unwrap();

    let n: i64 = data.get(n);
    let f: f64 = data.get(f);
    let w: &str = data.get(w);
    let g: &BigInt = data.get(g);
    let xs: Column<'_, Int, Required> = data.get(xs);
    let grid: Rows<'_, Int, D1, Required> = data.get(grid);
    let square: IntMatrix<'_> = data.get(square);
    let rows: Column<'_, Record, Required> = data.get(rows);
    let label: Option<&str> = data.get(label);
    let any: RecordRef<'_> = data.get(Field::<Dyn>::declared(&["w"]));
    let deep: Values<'_, Dyn> = data.get(Field::<Dyn, DynDepth>::declared(&["grid"]));
    let maybe: Option<i64> = data.get(Field::<Int, D0, Maybe>::declared(&["n"]));

    assert_eq!((n, f, w), (2, 1.5, "w"));
    assert_eq!(g.to_string(), "123456789012345678901234567890");
    assert_eq!(xs.iter().collect::<Vec<_>>(), [1, 2]);
    assert_eq!(grid.row(1).iter().collect::<Vec<_>>(), [3, 4]);
    assert_eq!(square.cells(), [1, 2, 3, 4]);
    assert_eq!(rows.len(), 2);
    assert_eq!(label, Some("x"));
    assert_eq!(any.as_str().unwrap(), "w");
    assert_eq!(deep.len(), Some(2));
    assert_eq!(maybe, Some(2));
}
