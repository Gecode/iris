use gecode_iris::build::{
    BuildError, D1, D2, ExprExt, Field, Int, Required, Rows, SpecBuilder, eof, lit, min, over,
    range, size, sum, ty,
};
use gecode_iris::{Failure, Params, Spec, display_path};
use std::error::Error;

/// A nonogram reader: the board's size and the clues of each row and column.
pub struct Nonogram {
    pub spec: Spec,
    pub width: Field<Int>,
    pub height: Field<Int>,
    pub rows: Field<Int, D2>,
    pub cols: Field<Int, D2>,
}

/// Reads the `.non` puzzle files that webpbn exports: `width` (or `columns`)
/// and `height` (or `rows`) lines, then the `rows` and `columns` sections,
/// with the comma-separated clues of one row or column per line. Other
/// keyword lines are skipped.
pub fn nonogram() -> Result<Nonogram, BuildError> {
    let b = SpecBuilder::new();
    b.separators(",");
    let size_ty = b.define_type("Size", |r| r.read(range(lit(1)..)));
    let (width, height, rows, cols) = b.sections(eof()).skip_other().arms(|a| {
        let width = a.arm("width", &["width", "columns"]).read(ty(&size_ty));
        let height = a.arm("height", &["height", "rows"]).read(ty(&size_ty));
        let rows = a
            .arm("rows", &["rows"])
            .after(|r| r.each(height).line().open().read(range(lit(0)..)));
        let cols = a
            .arm("cols", &["columns"])
            .after(|r| r.each(width).line().open().read(range(lit(0)..)));
        (width, height, rows, cols)
    });
    b.check(height.le(lit(1_000_000) / width), "board too large");
    b.check(
        over(rows).all(|r| size(r).eq(1) | (size(r).gt(1) & min(r).gt(0))),
        "bad row clues",
    );
    b.check(
        over(cols).all(|c| size(c).eq(1) | (size(c).gt(1) & min(c).gt(0))),
        "bad column clues",
    );
    b.check(
        over(rows).all(|r| (sum(r) + size(r) - lit(1)).le(width)),
        "row does not fit",
    );
    b.check(
        over(cols).all(|c| (sum(c) + size(c) - lit(1)).le(height)),
        "column does not fit",
    );
    Ok(Nonogram {
        spec: b.build()?,
        width,
        height,
        rows,
        cols,
    })
}

/// The clues of each line, one row of the board or one column.
fn clues(lines: Rows<'_, Int, D1, Required>) -> Vec<Vec<i64>> {
    lines.iter().map(|line| line.iter().collect()).collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    let nonogram = nonogram()?;
    // The second file gives the width as `columns`, which also heads the
    // column clues.
    for case in ["five-by-five", "columns-alias"] {
        let path = format!("formats/nonogram/cases/{case}/input.txt");
        let data = nonogram.spec.read_path(&path, &Params::new())?;
        let (width, height) = (data.get(nonogram.width), data.get(nonogram.height));
        println!("{case}: {width}x{height} board");
        println!("  rows: {:?}", clues(data.get(nonogram.rows)));
        println!("  columns: {:?}", clues(data.get(nonogram.cols)));
    }

    let path = "formats/nonogram/cases/row-too-wide/input.txt";
    let Err(Failure::Language(error)) = nonogram.spec.read_path(path, &Params::new()) else {
        return Err("a clue wider than the board must fail".into());
    };
    println!("\n{error}");
    let path = display_path(error.path().unwrap_or_default());
    println!("code {}, path {path}", error.code.as_str());
    Ok(())
}
