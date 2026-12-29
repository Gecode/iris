use gecode_iris::build::{
    BuildError, D2, ExprExt, Field, Int, SpecBuilder, chars_of, lit, over, pattern, range, size, ty,
};
use gecode_iris::{Failure, Params, Spec, display_path};
use std::error::Error;

/// A Sudoku reader: the size and boxes of the grid and its cells, with 0 for
/// an empty cell.
pub struct Sudoku {
    pub spec: Spec,
    pub n: Field<Int>,
    pub width: Field<Int>,
    pub height: Field<Int>,
    pub cells: Field<Int, D2>,
}

/// Reads grids of any size up to 36: a `# size=n box=wxh` line, then one line
/// of characters per row, `.` for an empty cell and `1` to `9`, `A` to `Z`
/// and `0` for the digits.
pub fn sudoku() -> Result<Sudoku, BuildError> {
    let b = SpecBuilder::new();
    let size_ty = b.define_type("Size", |r| r.read(range(lit(1)..=lit(36))));
    let (n, width, height, cells) = b.instances(|i| {
        let n = i.capture("n", ty(&size_ty).scalar());
        let width = i.capture("width", ty(&size_ty).scalar());
        let height = i.capture("height", ty(&size_ty).scalar());
        i.line(pattern!("# size={n} box={width}x{height}"));
        i.check((width * height).eq(n), "wrong box area");
        let digits = chars_of(".123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0").as_indices_from(0);
        let cells = i.field("cells").each(n).line().read(digits);
        i.check(over(cells).all(|row| size(row).eq(n)), "wrong row width");
        i.check(
            over(cells).all(|row| over(row).all(|cell| cell.le(n))),
            "digit too large",
        );
        (n, width, height, cells)
    });
    Ok(Sudoku {
        spec: b.build()?,
        n,
        width,
        height,
        cells,
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let sudoku = sudoku()?;
    let path = "formats/sudoku/cases/four-by-four/input.txt";
    let data = sudoku.spec.read_path(path, &Params::new())?;
    let n = data.get(sudoku.n);
    let (width, height) = (data.get(sudoku.width), data.get(sudoku.height));
    println!("{n}x{n} grid with {width}x{height} boxes");
    for row in data.get(sudoku.cells).iter() {
        println!("{:?}", row.iter().collect::<Vec<i64>>());
    }

    let path = "formats/sudoku/cases/bad-box-size/input.txt";
    let Err(Failure::Language(error)) = sudoku.spec.read_path(path, &Params::new()) else {
        return Err("boxes that do not tile the grid must fail".into());
    };
    println!("\n{error}");
    let path = display_path(error.path().unwrap_or_default());
    println!("code {}, path {path}", error.code.as_str());
    Ok(())
}
