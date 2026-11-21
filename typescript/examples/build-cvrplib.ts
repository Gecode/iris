import { readFileSync } from "node:fs";
import {
  all,
  atLeast,
  defined,
  distinct,
  div,
  float,
  floatLit,
  gecode,
  over,
  p,
  range,
  rest,
  size,
  spec,
  word,
} from "gecode-iris/build";

/**
 * Reads a CVRPLIB file for the capacitated vehicle routing problem: the
 * vehicle capacity, the demand of each node, the depots, and either an
 * explicit distance matrix or node coordinates.
 */
export function cvrplib() {
  return spec("cvrplib", (b) => {
    const name = b.optionalCapture("name", rest);
    const comment = b.optionalCapture("comment", rest);
    const n = b.capture("n", range(2, 46340));
    const capacity = b.capture("capacity", atLeast(1));
    const edgeWeightType = b.capture("edge_weight_type", word);
    const edgeWeightFormat = b.optionalCapture("edge_weight_format", word);
    const displayDataType = b.optionalCapture("display_data_type", word);
    const { coordinates, weight, demands, depot } = b.sections({ until: "EOF" }, (s) => {
      s.arm(p`NAME : ${name}`, { optional: true });
      s.arm(p`COMMENT : ${comment}`, { optional: true });
      s.arm("TYPE : CVRP");
      s.arm(p`DIMENSION : ${n}`);
      s.arm(p`CAPACITY : ${capacity}`);
      s.arm(p`EDGE_WEIGHT_TYPE : ${edgeWeightType}`);
      s.arm(p`EDGE_WEIGHT_FORMAT : ${edgeWeightFormat}`, { optional: true });
      s.arm(p`DISPLAY_DATA_TYPE : ${displayDataType}`, { optional: true });
      return {
        coordinates: s.arm("NODE_COORD_SECTION", { optional: true }, (a) =>
          a.repeat(n, (node) => {
            node.asName("nodes");
            node.index(1);
            return { x: node.read("x", float), y: node.read("y", float) };
          }),
        ),
        weight: s.arm("EDGE_WEIGHT_SECTION", { optional: true }, (a) => {
          a.if(defined(edgeWeightFormat).not(), (t) => t.set(edgeWeightFormat, "FULL_MATRIX"));
          const weights = range(0, div(gecode.intMax, n)).dims(n, n).layout(edgeWeightFormat);
          return a.read("weight", weights);
        }),
        demands: s.arm("DEMAND_SECTION", (a) =>
          a.repeat(n, (node) => {
            node.asName("demands");
            node.index(1);
            return { records: node.record, demand: node.read("demand", atLeast(0)) };
          }),
        ),
        depot: s.arm("DEPOT_SECTION", (a) => a.list("depot", range(1, n).until(-1))),
      };
    });

    const { x, y } = coordinates;
    const { demand } = demands;
    const limit = floatLit(1e9);
    b.if(edgeWeightType.eq("EXPLICIT"), (t) => {
      t.check(defined(weight), "EXPLICIT needs an EDGE_WEIGHT_SECTION");
    }).else((e) => {
      e.check(edgeWeightType.eq("EUC_2D"), "EDGE_WEIGHT_TYPE must be EXPLICIT or EUC_2D");
      e.check(defined(x), "EUC_2D needs a NODE_COORD_SECTION");
      e.check(
        x.ge(limit.neg()).and(x.le(limit)).and(y.ge(limit.neg())).and(y.le(limit)),
        "coordinates must be between -1e9 and 1e9",
      );
    });
    b.check(demand.le(capacity), "a demand exceeds CAPACITY");
    b.check(size(depot).ge(1), "DEPOT_SECTION lists no depot");
    b.check(distinct(depot), "DEPOT_SECTION lists a depot twice");
    b.check(
      all(over(depot, "d"), (d) => demands.records.list.at(d.minus(1)).get(demand).eq(0)),
      "a depot must have demand 0",
    );
    return { name, n, capacity, edgeWeightType, weight, x, y, demand, depot };
  });
}

if (import.meta.main) {
  const problem = cvrplib();
  for (const example of ["explicit-four", "six-nodes"]) {
    const data = problem.read(readFileSync(`formats/cvrplib/cases/${example}/input.txt`));
    console.log(`${data.name ?? "unnamed"}: ${data.n} nodes, capacity ${data.capacity}`);
    console.log(`  ${data.edgeWeightType}, depots ${data.depot.join(" ")}`);
    console.log(`  demands ${data.demand.join(" ")}`);
    for (const row of data.weight ?? []) {
      console.log(`  ${row.join(" ")}`);
    }
    if (data.x !== undefined && data.y !== undefined) {
      console.log(`  x ${data.x.join(" ")}\n  y ${data.y.join(" ")}`);
    }
  }
}
