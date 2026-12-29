use gecode_iris::build::{
    BuildError, D0, D1, ExprExt, Field, Float, Int, Matrix, Maybe, Packing, SpecBuilder, Str,
    distinct, float_range, int, layouts, lit, matrix, one_of, over, range, rest, size, ty, until,
    word,
};
use gecode_iris::{Failure, Params, Spec, display_path};
use std::error::Error;

/// A CVRPLIB reader and the entries a vehicle router needs. Nodes are
/// numbered from 1 in the file and from 0 in the arrays.
pub struct Cvrplib {
    pub spec: Spec,
    pub name: Field<Str, D0, Maybe>,
    pub n: Field<Int>,
    pub capacity: Field<Int>,
    pub metric: Field<Str>,
    pub packing: Field<Str>,
    pub display_type: Field<Str, D0, Maybe>,
    pub x: Field<Float, D1, Maybe>,
    pub y: Field<Float, D1, Maybe>,
    pub weights: Field<Matrix<Int>, D0, Maybe>,
    pub demand: Field<Int, D1>,
    pub depots: Field<Int, D1>,
}

/// Reads the CVRPLIB variant of TSPLIB: `KEY : value` lines in any order,
/// coordinates or an explicit weight matrix, the demand of each node and the
/// depots up to `-1`, all up to `EOF`.
pub fn cvrplib() -> Result<Cvrplib, BuildError> {
    let b = SpecBuilder::new();
    let metric = b.define_type("Metric", |r| r.read(one_of(&["EXPLICIT", "EUC_2D"])));
    let coord = b.define_type("Coord", |r| r.read(float_range(lit(-1e9)..=lit(1e9))));
    let packing = b.define_type("Packing", |r| {
        r.read(layouts(&[
            ("FULL_MATRIX", Packing::Full),
            ("LOWER_ROW", Packing::LowerByRows),
        ]))
    });
    let (name, n, capacity, metric, packing, display_type, x, y, weights, demands, demand, depots) =
        b.sections(until("EOF")).arms(|a| {
            let name = a.arm("name", &["NAME :"]).optional().read(rest());
            a.arm("comments", &["COMMENT :"]).many().read(rest());
            a.discard(&["TYPE :"]).read(one_of(&["CVRP"]));
            let n = a.arm("n", &["DIMENSION :"]).read(range(lit(2)..));
            let capacity = a.arm("capacity", &["CAPACITY :"]).read(range(lit(1)..));
            let metric = a.arm("metric", &["EDGE_WEIGHT_TYPE :"]).read(ty(&metric));
            let packing = a
                .arm("packing", &["EDGE_WEIGHT_FORMAT :"])
                .read_or(ty(&packing).scalar(), "FULL_MATRIX");
            let display_type = a
                .arm("display_type", &["DISPLAY_DATA_TYPE :"])
                .optional()
                .read(word());
            let nodes = a.arm("nodes", &["NODE_COORD_SECTION"]);
            let (_, (x, y)) = nodes.required_when(metric.eq("EUC_2D")).after(|r| {
                r.keyed(n, "id", 1, |node| {
                    node.field("id").read(int());
                    let x = node.field("x").read(ty(&coord));
                    let y = node.field("y").read(ty(&coord));
                    (x, y)
                })
            });
            let weights = a
                .arm("weights", &["EDGE_WEIGHT_SECTION"])
                .required_when(metric.eq("EXPLICIT"))
                .after(|r| r.read(matrix(n, n, range(lit(0)..)).layout(packing)));
            let (demands, demand) = a.arm("demands", &["DEMAND_SECTION"]).after(|r| {
                r.keyed(n, "id", 1, |node| {
                    node.field("id").read(int());
                    node.field("amount").read(range(lit(0)..))
                })
            });
            let depots = a
                .arm("depots", &["DEPOT_SECTION"])
                .after(|r| r.until_number(-1).read(range(lit(1)..=lit(n))));
            (
                name,
                n,
                capacity,
                metric,
                packing,
                display_type,
                x,
                y,
                weights,
                demands,
                demand,
                depots,
            )
        });
    b.check(
        over(demands).all(|d| d.get(demand).le(capacity)),
        "demand over capacity",
    );
    b.check(
        size(depots).gt(0) & distinct(depots),
        "need distinct depots",
    );
    b.check(
        over(depots).all(|d| demands.at(d - lit(1)).get(demand).eq(0)),
        "depot has demand",
    );
    Ok(Cvrplib {
        spec: b.build()?,
        name,
        n,
        capacity,
        metric,
        packing,
        display_type,
        x,
        y,
        weights,
        demand,
        depots,
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let cvrplib = cvrplib()?;
    for case in ["explicit-four", "six-nodes"] {
        let path = format!("formats/cvrplib/cases/{case}/input.txt");
        let data = cvrplib.spec.read_path(&path, &Params::new())?;
        let name: Option<&str> = data.get(cvrplib.name);
        let (n, capacity) = (data.get(cvrplib.n), data.get(cvrplib.capacity));
        println!("{name:?}: {n} nodes, capacity {capacity}");
        let (metric, packing) = (data.get(cvrplib.metric), data.get(cvrplib.packing));
        println!("  {metric}, packing {packing}");
        println!("  display type {:?}", data.get(cvrplib.display_type));
        let depots: Vec<i64> = data.get(cvrplib.depots).iter().collect();
        let demands: Vec<i64> = data.get(cvrplib.demand).iter().collect();
        println!("  depots {depots:?}, demands {demands:?}");
        // Coordinates or weights, as the metric requires: the other is absent.
        // A handle has one presence for its whole path, so the coordinates of
        // a present section are optional too, though every node has them.
        match (data.get(cvrplib.x), data.get(cvrplib.y)) {
            (Some(x), Some(y)) => {
                let x = x.iter().flatten();
                let points: Vec<(f64, f64)> = x.zip(y.iter().flatten()).collect();
                println!("  points {points:?}");
            }
            _ => println!("  no coordinates"),
        }
        match data.get(cvrplib.weights) {
            Some(weights) => weights.rows().for_each(|row| println!("  {row:?}")),
            None => println!("  no weights"),
        }
    }

    let path = "formats/cvrplib/cases/depot-demand/input.txt";
    let Err(Failure::Language(error)) = cvrplib.spec.read_path(path, &Params::new()) else {
        return Err("a depot with a demand must fail".into());
    };
    println!("\n{error}");
    let path = display_path(error.path().unwrap_or_default());
    println!("code {}, path {path}", error.code.as_str());
    Ok(())
}
