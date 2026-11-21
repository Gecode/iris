use gecode_iris::build::{
    BuildError, D0, D1, D2, Field, Float, Int, Maybe, SpecBuilder, Str, all, defined, distinct,
    float, gecode, lit, over, pattern, rest, size, ty, word,
};
use gecode_iris::{Params, Spec};

/// A CVRPLIB reader for the capacitated vehicle routing problem: the vehicle
/// capacity, the demand of each node, the depots, and either an explicit
/// distance matrix or node coordinates.
pub struct Cvrplib {
    pub spec: Spec,
    pub name: Field<Str, D0, Maybe>,
    pub n: Field<Int>,
    pub capacity: Field<Int>,
    pub edge_weight_type: Field<Str>,
    pub weight: Field<Int, D2, Maybe>,
    pub x: Field<Float, D1, Maybe>,
    pub y: Field<Float, D1, Maybe>,
    pub demand: Field<Int, D1>,
    pub depot: Field<Int, D1>,
}

pub fn cvrplib() -> Result<Cvrplib, BuildError> {
    let mut b = SpecBuilder::new("cvrplib");
    let name = b.optional_capture("name", rest());
    let comment = b.optional_capture("comment", rest());
    let n = b.capture("n", 2..=46340);
    let capacity = b.capture("capacity", 1..);
    let edge_weight_type = b.capture("edge_weight_type", word());
    let edge_weight_format = b.optional_capture("edge_weight_format", word());
    let display_data_type = b.optional_capture("display_data_type", word());
    let (x, y, weight, demands, demand, depot) = b.sections().until("EOF").body(|s| {
        s.arm(pattern!("NAME : {name}")).optional();
        s.arm(pattern!("COMMENT : {comment}")).optional();
        s.arm("TYPE : CVRP");
        s.arm(pattern!("DIMENSION : {n}"));
        s.arm(pattern!("CAPACITY : {capacity}"));
        s.arm(pattern!("EDGE_WEIGHT_TYPE : {edge_weight_type}"));
        s.arm(pattern!("EDGE_WEIGHT_FORMAT : {edge_weight_format}"))
            .optional();
        s.arm(pattern!("DISPLAY_DATA_TYPE : {display_data_type}"))
            .optional();
        let (x, y) = s.arm("NODE_COORD_SECTION").optional().body(|a| {
            a.repeat(n, |node| {
                node.as_name("nodes");
                node.index(1);
                (node.read("x", float()), node.read("y", float()))
            })
        });
        let weight = s.arm("EDGE_WEIGHT_SECTION").optional().body(|a| {
            a.if_(!defined(edge_weight_format), |t| {
                t.set(edge_weight_format, lit("FULL_MATRIX"));
            });
            let bound = gecode::INT_MAX / n;
            a.read(
                "weight",
                ty(lit(0)..=bound).dim(n).dim(n).layout(edge_weight_format),
            )
        });
        let (demands, demand) = s.arm("DEMAND_SECTION").body(|a| {
            a.repeat(n, |node| {
                node.as_name("demands");
                node.index(1);
                (node.record(), node.read("demand", 0..))
            })
        });
        let depot = s
            .arm("DEPOT_SECTION")
            .body(|a| a.list("depot", ty(lit(1)..=n.ex()).until(-1)));
        (x, y, weight, demands, demand, depot)
    });

    b.if_(edge_weight_type.eq("EXPLICIT"), |t| {
        t.check(defined(weight))
            .message("EXPLICIT needs an EDGE_WEIGHT_SECTION");
    })
    .else_(|e| {
        e.check(edge_weight_type.eq("EUC_2D"))
            .message("EDGE_WEIGHT_TYPE must be EXPLICIT or EUC_2D");
        e.check(defined(x))
            .message("EUC_2D needs a NODE_COORD_SECTION");
        e.check(x.ge(-1e9) & x.le(1e9) & y.ge(-1e9) & y.le(1e9))
            .message("coordinates must be between -1e9 and 1e9");
    });
    b.check(demand.le(capacity))
        .message("a demand exceeds CAPACITY");
    b.check(size(depot).ge(1))
        .message("DEPOT_SECTION lists no depot");
    b.check(distinct(depot))
        .message("DEPOT_SECTION lists a depot twice");
    // Depots are numbered from 1, the records of the demands from 0.
    b.check(all(over(depot).named("d"), |d| {
        demands.at(d - 1).get(demand).eq(0)
    }))
    .message("a depot must have demand 0");
    Ok(Cvrplib {
        spec: b.build()?,
        name,
        n,
        capacity,
        edge_weight_type,
        weight,
        x,
        y,
        demand,
        depot,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cvrplib = cvrplib()?;
    for case in ["explicit-four", "six-nodes"] {
        let path = format!("formats/cvrplib/cases/{case}/input.txt");
        let data = cvrplib.spec.read_path(&path, &Params::new())?;
        let name: Option<&str> = data.get(cvrplib.name);
        let n: i64 = data.get(cvrplib.n);
        let capacity: i64 = data.get(cvrplib.capacity);
        let weight_type: &str = data.get(cvrplib.edge_weight_type);
        println!(
            "{}: {n} nodes, capacity {capacity}",
            name.unwrap_or("unnamed")
        );
        println!("  {weight_type}, depots {:?}", data.get(cvrplib.depot));
        println!("  demands {:?}", data.get(cvrplib.demand));
        if let Some(weight) = data.get(cvrplib.weight) {
            for row in weight.rows() {
                println!("  {row:?}");
            }
        }
        if let (Some(x), Some(y)) = (data.get(cvrplib.x), data.get(cvrplib.y)) {
            println!("  x {x:?}\n  y {y:?}");
        }
    }
    Ok(())
}
