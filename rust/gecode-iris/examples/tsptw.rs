use gecode_iris::build::{
    BuildError, D1, ExprExt, Field, Int, Matrix, SpecBuilder, lit, matrix, range, ty,
};
use gecode_iris::{Failure, Params, Spec, display_path};
use std::error::Error;

/// A reader for the travelling salesman problem with time windows: the
/// distances between nodes and the window of each node, the depot first.
pub struct Tsptw {
    pub spec: Spec,
    pub dist: Field<Matrix<Int>>,
    pub ready: Field<Int, D1>,
    pub due: Field<Int, D1>,
}

/// Reads López-Ibáñez and Blum's instance files: the number of nodes, the
/// distance matrix, then one line per node with the opening and closing of
/// its window.
pub fn tsptw() -> Result<Tsptw, BuildError> {
    let b = SpecBuilder::new();
    b.comment(&["#"]);
    let n = b.field("n").read(range(lit(2)..=lit(1000)));
    let dist = b.field("dist").read(matrix(n, n, range(lit(0)..)));
    let time = b.define_type("Time", |r| r.read(range(lit(0)..)));
    let (nodes, (ready, due)) = b.field("nodes").each(n).line().block(|node| {
        let ready = node.field("ready").read(ty(&time));
        let due = node.field("due").read(ty(&time));
        node.check_at(ready.le(due), due, "window closes before it opens");
        (ready, due)
    });
    b.check(nodes.at(0).get(ready).eq(0), "depot must open at zero");
    Ok(Tsptw {
        spec: b.build()?,
        dist,
        ready,
        due,
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let tsptw = tsptw()?;
    let path = "formats/tsptw/cases/three-nodes/input.txt";
    let data = tsptw.spec.read_path(path, &Params::new())?;
    let dist = data.get(tsptw.dist);
    println!("{} nodes", dist.shape().0);
    let windows = data.get(tsptw.ready).iter().zip(data.get(tsptw.due).iter());
    for ((node, (ready, due)), distances) in windows.enumerate().zip(dist.rows()) {
        println!("node {node}: open {ready}..{due}, distances {distances:?}");
    }

    let path = "formats/tsptw/cases/reversed-window/input.txt";
    let Err(Failure::Language(error)) = tsptw.spec.read_path(path, &Params::new()) else {
        return Err("a window that closes before it opens must fail".into());
    };
    println!("\n{error}");
    let path = display_path(error.path().unwrap_or_default());
    println!("code {}, path {path}", error.code.as_str());
    Ok(())
}
