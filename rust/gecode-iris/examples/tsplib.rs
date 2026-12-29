use gecode_iris::build::{
    BuildError, D0, D1, ExprExt, Field, Float, Inline, Int, Matrix, Maybe, Packing, Read, Reads,
    SpecBuilder, Str, float, float_range, int, layouts, lit, matrix, one_of, range, rest, ty,
    until, word,
};
use gecode_iris::{Failure, Params, Spec, display_path};
use std::error::Error;

/// A TSPLIB reader and the entries a tour solver needs. Nodes are numbered
/// from 1 in the file and from 0 in the arrays.
pub struct Tsplib {
    pub spec: Spec,
    pub name: Field<Str, D0, Maybe>,
    pub kind: Field<Str, D0, Maybe>,
    pub n: Field<Int>,
    pub metric: Field<Str>,
    pub packing: Field<Str>,
    pub coord_type: Field<Str, D0, Maybe>,
    pub display_type: Field<Str, D0, Maybe>,
    pub x: Field<Float, D1, Maybe>,
    pub y: Field<Float, D1, Maybe>,
    pub weights: Field<Matrix<Int>, D0, Maybe>,
    pub display_x: Field<Float, D1, Maybe>,
}

/// The layouts of an explicit weight matrix, by their TSPLIB names.
const PACKINGS: [(&str, Packing); 9] = [
    ("FULL_MATRIX", Packing::Full),
    ("LOWER_ROW", Packing::LowerByRows),
    ("UPPER_ROW", Packing::UpperByRows),
    ("LOWER_COL", Packing::LowerByColumns),
    ("UPPER_COL", Packing::UpperByColumns),
    ("LOWER_DIAG_ROW", Packing::LowerDiagonalByRows),
    ("UPPER_DIAG_ROW", Packing::UpperDiagonalByRows),
    ("LOWER_DIAG_COL", Packing::LowerDiagonalByColumns),
    ("UPPER_DIAG_COL", Packing::UpperDiagonalByColumns),
];

/// Reads TSPLIB files of symmetric travelling salesman problems: `KEY : value`
/// lines in any order, then node coordinates or an explicit weight matrix in
/// any of its nine layouts, and optional display coordinates, up to `EOF`.
pub fn tsplib() -> Result<Tsplib, BuildError> {
    let b = SpecBuilder::new();
    let metric = b.define_type("Metric", |r| {
        r.read(one_of(&["EXPLICIT", "EUC_2D", "CEIL_2D", "ATT", "GEO"]))
    });
    let coord = b.define_type("Coord", |r| r.read(float_range(lit(-1e9)..=lit(1e9))));
    let packing = b.define_type("Packing", |r| r.read(layouts(&PACKINGS)));
    let (name, kind, n, metric, packing, coord_type, display_type, (x, y), weights, (display_x, _)) =
        b.sections(until("EOF")).arms(|a| {
            let name = a.arm("name", &["NAME :"]).optional().read(rest());
            a.arm("comments", &["COMMENT :"]).many().read(rest());
            let kind = a.arm("kind", &["TYPE :"]).optional().read(word());
            let n = a.arm("n", &["DIMENSION :"]).read(range(lit(2)..));
            let metric = a
                .arm("metric", &["EDGE_WEIGHT_TYPE :"])
                .read_or(ty(&metric).scalar(), "EXPLICIT");
            let packing = a
                .arm("packing", &["EDGE_WEIGHT_FORMAT :"])
                .read_or(ty(&packing).scalar(), "FULL_MATRIX");
            let coord_type = a
                .arm("coord_type", &["NODE_COORD_TYPE :"])
                .optional()
                .read(word());
            let display_type = a
                .arm("display_type", &["DISPLAY_DATA_TYPE :"])
                .optional()
                .read(word());
            let nodes = a
                .arm("nodes", &["NODE_COORD_SECTION"])
                .required_when(metric.ne("EXPLICIT"))
                .after(|r| points(r, n, ty(&coord)));
            let weights = a
                .arm("weights", &["EDGE_WEIGHT_SECTION"])
                .required_when(metric.eq("EXPLICIT"))
                .after(|r| r.read(matrix(n, n, range(lit(0)..)).layout(packing)));
            let display = a
                .arm("display", &["DISPLAY_DATA_SECTION"])
                .optional()
                .after(|r| points(r, n, float()));
            (
                name,
                kind,
                n,
                metric,
                packing,
                coord_type,
                display_type,
                nodes,
                weights,
                display,
            )
        });
    Ok(Tsplib {
        spec: b.build()?,
        name,
        kind,
        n,
        metric,
        packing,
        coord_type,
        display_type,
        x,
        y,
        weights,
        display_x,
    })
}

/// `keyed n by id from 1 line { id: int, x: C, y: C }`: one line per node,
/// placed by its number, and the handles of its coordinates.
#[track_caller]
fn points<C: Reads<Value = Float, Arrays = D0> + Clone>(
    section: Read<D0, Maybe, Inline>,
    n: Field<Int>,
    coordinate: C,
) -> (Field<Float, D1, Maybe>, Field<Float, D1, Maybe>) {
    let (_, coordinates) = section.keyed(n, "id", 1, |node| {
        node.field("id").read(int());
        let x = node.field("x").read(coordinate.clone());
        let y = node.field("y").read(coordinate);
        (x, y)
    });
    coordinates
}

fn main() -> Result<(), Box<dyn Error>> {
    let tsplib = tsplib()?;
    for case in ["explicit-five", "euc-2d-five"] {
        let path = format!("formats/tsplib/cases/{case}/input.txt");
        let data = tsplib.spec.read_path(&path, &Params::new())?;
        let name: Option<&str> = data.get(tsplib.name);
        println!("{name:?}: {} cities", data.get(tsplib.n));
        let kind: Option<&str> = data.get(tsplib.kind);
        let coord_type: Option<&str> = data.get(tsplib.coord_type);
        println!("  type {kind:?}, node coordinates {coord_type:?}");
        // A missing EDGE_WEIGHT_FORMAT line leaves the default packing.
        let (metric, packing) = (data.get(tsplib.metric), data.get(tsplib.packing));
        println!("  {metric}, packing {packing}");
        // A handle has one presence for its whole path, so the coordinates of
        // a present section are optional too, though every node has them.
        match (data.get(tsplib.x), data.get(tsplib.y)) {
            (Some(x), Some(y)) => {
                let x = x.iter().flatten();
                let points: Vec<(f64, f64)> = x.zip(y.iter().flatten()).collect();
                println!("  points {points:?}");
            }
            _ => println!("  no coordinates"),
        }
        match data.get(tsplib.weights) {
            Some(weights) => weights.rows().for_each(|row| println!("  {row:?}")),
            None => println!("  no weights"),
        }
        let display_type: Option<&str> = data.get(tsplib.display_type);
        let display_x: Option<Vec<f64>> = data
            .get(tsplib.display_x)
            .map(|x| x.iter().flatten().collect());
        println!("  display type {display_type:?}, display x {display_x:?}");
    }

    let path = "formats/tsplib/cases/missing-weights/input.txt";
    let Err(Failure::Language(error)) = tsplib.spec.read_path(path, &Params::new()) else {
        return Err("explicit distances without weights must fail".into());
    };
    println!("\n{error}");
    let path = display_path(error.path().unwrap_or_default());
    println!("code {}, path {path}", error.code.as_str());
    Ok(())
}
