import { readFileSync } from "node:fs";
import {
  distinct,
  floatLit,
  floatRange,
  int,
  layouts,
  matrix,
  oneOf,
  over,
  range,
  rest,
  size,
  spec,
  ty,
  until,
  word,
  type SpecBuilder,
} from "gecode-iris/build";

/**
 * Reads a capacitated vehicle routing instance in CVRPLIB, the TSPLIB format
 * extended with a vehicle capacity, the demand of each node and the depots.
 * The edge weight type requires node coordinates or a matrix of weights,
 * given in full or as its lower triangle.
 */
export function cvrplib(b: SpecBuilder) {
  const metricType = b.defineType("Metric", (r) => r.read(oneOf(["EXPLICIT", "EUC_2D"])));
  const coord = b.defineType("Coord", (r) => r.read(floatRange(floatLit(-1e9)).to(floatLit(1e9))));
  const packingType = b.defineType("Packing", (r) =>
    r.read(
      layouts([
        ["FULL_MATRIX", "full"],
        ["LOWER_ROW", "lower by rows"],
      ]),
    ),
  );
  const sections = b.sections(until("EOF"), (s) => {
    const name = s.arm("name", ["NAME :"]).optional().read(rest());
    const comments = s.arm("comments", ["COMMENT :"]).many().read(rest());
    s.discard(["TYPE :"]).read(oneOf(["CVRP"]));
    const n = s.arm("n", ["DIMENSION :"]).read(range(2));
    const capacity = s.arm("capacity", ["CAPACITY :"]).read(range(1));
    const metric = s.arm("metric", ["EDGE_WEIGHT_TYPE :"]).read(ty(metricType));
    const packing = s
      .arm("packing", ["EDGE_WEIGHT_FORMAT :"])
      .readOr(ty(packingType).scalar(), "FULL_MATRIX");
    const displayType = s.arm("display_type", ["DISPLAY_DATA_TYPE :"]).optional().read(word());
    const [nodes, node] = s
      .arm("nodes", ["NODE_COORD_SECTION"])
      .requiredWhen(metric.eq("EUC_2D"))
      .after((r) =>
        r.keyed(n, "id", 1, (point) => ({
          id: point.field("id").read(int()),
          x: point.field("x").read(ty(coord)),
          y: point.field("y").read(ty(coord)),
        })),
      );
    const weights = s
      .arm("weights", ["EDGE_WEIGHT_SECTION"])
      .requiredWhen(metric.eq("EXPLICIT"))
      .after((r) => r.read(matrix(n, n, range(0)).layout(packing)));
    const [demands, demand] = s.arm("demands", ["DEMAND_SECTION"]).after((r) =>
      r.keyed(n, "id", 1, (line) => ({
        id: line.field("id").read(int()),
        amount: line.field("amount").read(range(0)),
      })),
    );
    const depots = s
      .arm("depots", ["DEPOT_SECTION"])
      .after((r) => r.untilNumber(-1).read(range(1).to(n)));
    return {
      name,
      comments,
      n,
      capacity,
      metric,
      packing,
      displayType,
      nodes,
      node,
      weights,
      demands,
      demand,
      depots,
    };
  });
  const { capacity, demands, demand, depots } = sections;
  b.check(
    over(demands)
      .named("d")
      .all((d) => d.get(demand.amount).le(capacity)),
    "demand over capacity",
  );
  b.check(size(depots).gt(0).and(distinct(depots)), "need distinct depots");
  b.check(
    over(depots)
      .named("d")
      .all((d) => demands.at(d.minus(1)).get(demand.amount).eq(0)),
    "depot has demand",
  );
  return sections;
}

if (import.meta.main) {
  const [vrp, { name, n, capacity, metric, nodes, node, weights, demand, depots }] = spec(cvrplib);
  for (const example of ["explicit-four", "six-nodes"]) {
    const path = `formats/cvrplib/cases/${example}/input.txt`;
    const data = vrp.read(readFileSync(path), path);
    console.log(
      `${data.get(name) ?? "unnamed"}: ${data.get(n)} nodes, capacity ${data.get(capacity)}`,
    );
    console.log(`  ${data.get(metric)}, depots ${data.get(depots).join(" ")}`);
    console.log(`  demands ${data.get(demand.amount).join(" ")}`);
    // The metric requires one of the sections; a section that is missing is undefined.
    const rows = data.get(weights);
    console.log(`  weights ${rows?.map((row) => row.join(" ")).join(" / ") ?? "absent"}`);
    const [xs, ys] = [data.get(node.x), data.get(node.y)];
    const places = xs?.map((x, index) => `(${x}, ${ys?.[index]})`).join(" ");
    console.log(`  nodes ${data.get(nodes) === undefined ? "absent" : places}`);
  }
}
