use gecode_iris::build::{
    BuildError, D1, Field, Int, SpecBuilder, distinct, lit, pattern, untyped,
};
use gecode_iris::{Params, Spec};
use std::collections::HashMap;

/// A DIMACS graph coloring reader: the numbers of nodes and edges, the edges,
/// and the weights of the multicoloring node lines.
pub struct DimacsCol {
    pub spec: Spec,
    pub nodes: Field<Int>,
    pub u: Field<Int, D1>,
    pub v: Field<Int, D1>,
    pub node: Field<Int, D1>,
    pub weight: Field<Int, D1>,
}

pub fn dimacs_col() -> Result<DimacsCol, BuildError> {
    let mut b = SpecBuilder::new("dimacs-col");
    b.comment("c"); // comment lines may come anywhere, also among the edges
    let format = b.capture("format", untyped());
    let nodes = b.capture("nodes", 0..);
    let edges = b.capture("edges", 0..);
    b.line(pattern!("p {format} {nodes} {edges}"));
    b.check(format.eq("edge") | format.eq("edges"))
        .message("the problem line must be p edge or p edges");
    // One line per edge; files that list each edge in both directions count
    // both lines, and self-loops and repeated edges are kept as read.
    let (u, v) = b.repeat(edges, |edge| {
        let u = edge.capture("u", lit(1)..=nodes.ex());
        let v = edge.capture("v", lit(1)..=nodes.ex());
        edge.line(pattern!("e {u} {v}"));
        (u, v)
    });
    // Multicoloring files end with node lines: node needs weight colors, and a
    // node without a line needs one.
    let (node, weight) = b.repeat_until_eof().body(|line| {
        let node = line.capture("node", lit(1)..=nodes.ex());
        let weight = line.capture("weight", 1..);
        line.line(pattern!("n {node} {weight}"));
        (node, weight)
    });
    // A check would lift node to one record, where distinct always holds, so
    // the whole column is tested outside the check.
    b.if_(!distinct(node), |t| {
        t.check(0).message("a node has two n lines");
    });
    Ok(DimacsCol {
        spec: b.build()?,
        nodes,
        u,
        v,
        node,
        weight,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let graph = dimacs_col()?;
    let path = "formats/dimacs-col/cases/both-directions-weights/input.txt";
    let data = graph.spec.read_path(path, &Params::new())?;
    let nodes: i64 = data.get(graph.nodes);
    let (u, v) = (data.get(graph.u), data.get(graph.v));
    let edges: Vec<_> = u.iter().zip(v).collect();
    println!("{nodes} nodes, {} edge lines", edges.len());
    println!("edges: {edges:?}");
    let (lines, weight) = (data.get(graph.node), data.get(graph.weight));
    let weights: HashMap<i64, i64> = lines.iter().copied().zip(weight.iter().copied()).collect();
    for node in 1..=nodes {
        // A node without an n line needs one color.
        let weight = weights.get(&node).copied().unwrap_or(1);
        println!("node {node}: weight {weight}");
    }
    Ok(())
}
