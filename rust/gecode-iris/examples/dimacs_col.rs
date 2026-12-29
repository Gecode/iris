use gecode_iris::build::{
    BuildError, D1, ExprExt, Field, Int, SpecBuilder, discard_capture, eof, lit, one_of, pattern,
    range, size, ty,
};
use gecode_iris::{Failure, Params, Spec, display_path};
use std::error::Error;

/// A DIMACS graph colouring reader: the number of nodes, the edges and the
/// weight of each node.
pub struct DimacsCol {
    pub spec: Spec,
    pub nodes: Field<Int>,
    pub u: Field<Int, D1>,
    pub v: Field<Int, D1>,
    pub weights: Field<Int, D1>,
}

/// Reads DIMACS colouring files: comment lines, a `p edge` or `p edges` line
/// with the numbers of nodes and edge lines, then `e u v` edge lines and
/// `n node weight` lines in any order. A node without an `n` line weighs 1.
pub fn dimacs_col() -> Result<DimacsCol, BuildError> {
    let b = SpecBuilder::new();
    b.comment(&["c"]);
    b.ignore_blank_lines();
    let kind = b.define_type("Kind", |r| r.read(one_of(&["edge", "edges"])));
    let nodes = b.capture("nodes", range(lit(0)..));
    let n = b.capture("n", range(lit(0)..));
    b.line(pattern!(
        "p {kind} {nodes} {n}",
        kind = discard_capture(ty(&kind).scalar()),
    ));
    let node = b.define_type("Node", |r| r.read(range(lit(1)..=lit(nodes))));
    let (edges, u, v, weights) = b.sections(eof()).arms(|a| {
        let (edges, (u, v)) = a.arm("edges", &["e"]).many().block(|edge| {
            let u = edge.field("u").read(ty(&node));
            let v = edge.field("v").read(ty(&node));
            (u, v)
        });
        let weights = a
            .arm("weights", &["n"])
            .keyed(1, nodes)
            .read_or(range(lit(1)..), 1);
        (edges, u, v, weights)
    });
    b.check(size(edges).eq(n), "wrong number of edges");
    Ok(DimacsCol {
        spec: b.build()?,
        nodes,
        u,
        v,
        weights,
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let col = dimacs_col()?;
    let path = "formats/dimacs-col/cases/both-directions-weights/input.txt";
    let data = col.spec.read_path(path, &Params::new())?;
    let edges: Vec<(i64, i64)> = data.get(col.u).iter().zip(data.get(col.v).iter()).collect();
    println!("{} nodes, {} edge lines", data.get(col.nodes), edges.len());
    println!("edges: {edges:?}");
    // Node 3 has no `n` line, so it has the default weight.
    for (node, weight) in (1..).zip(data.get(col.weights).iter()) {
        println!("node {node}: weight {weight}");
    }

    let path = "formats/dimacs-col/cases/repeated-node-line/input.txt";
    let Err(Failure::Language(error)) = col.spec.read_path(path, &Params::new()) else {
        return Err("a node with two weights must fail".into());
    };
    println!("\n{error}");
    let path = display_path(error.path().unwrap_or_default());
    println!("code {}, path {path}", error.code.as_str());
    Ok(())
}
