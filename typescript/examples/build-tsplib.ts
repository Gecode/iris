import { readFileSync } from "node:fs";
import {
  float,
  floatLit,
  floatRange,
  int,
  layouts,
  matrix,
  oneOf,
  range,
  rest,
  spec,
  trackCaller,
  ty,
  until,
  word,
  type Arm,
  type Field,
  type Presence,
  type Scalar,
  type SpecBuilder,
} from "gecode-iris/build";

/** The labels of EDGE_WEIGHT_FORMAT and the matrix layouts they name. */
const PACKINGS = [
  ["FULL_MATRIX", "full"],
  ["LOWER_ROW", "lower by rows"],
  ["UPPER_ROW", "upper by rows"],
  ["LOWER_COL", "lower by columns"],
  ["UPPER_COL", "upper by columns"],
  ["LOWER_DIAG_ROW", "lower diagonal by rows"],
  ["UPPER_DIAG_ROW", "upper diagonal by rows"],
  ["LOWER_DIAG_COL", "lower diagonal by columns"],
  ["UPPER_DIAG_COL", "upper diagonal by columns"],
] as const;

/**
 * The section of an arm that lists `n` points after its label line, one per
 * line as `id x y`, placed by their ids from 1.
 */
const points = trackCaller(
  (arm: Arm<0, Presence>, n: Field<"int", 0, "required">, coordinate: Scalar<"float">) =>
    arm.after((r) =>
      r.keyed(n, "id", 1, (point) => ({
        id: point.field("id").read(int()),
        x: point.field("x").read(coordinate),
        y: point.field("y").read(coordinate),
      })),
    ),
);

/**
 * Reads a symmetric travelling salesman instance in TSPLIB: specification
 * lines in any order, then the node coordinates or the edge weights, which
 * the edge weight type requires, in one of nine matrix layouts.
 */
export function tsplib(b: SpecBuilder) {
  const metricType = b.defineType("Metric", (r) =>
    r.read(oneOf(["EXPLICIT", "EUC_2D", "CEIL_2D", "ATT", "GEO"])),
  );
  const coord = b.defineType("Coord", (r) => r.read(floatRange(floatLit(-1e9)).to(floatLit(1e9))));
  const packingType = b.defineType("Packing", (r) => r.read(layouts(PACKINGS)));
  return b.sections(until("EOF"), (s) => {
    const name = s.arm("name", ["NAME :"]).optional().read(rest());
    const comments = s.arm("comments", ["COMMENT :"]).many().read(rest());
    const kind = s.arm("kind", ["TYPE :"]).optional().read(word());
    const n = s.arm("n", ["DIMENSION :"]).read(range(2));
    const metric = s
      .arm("metric", ["EDGE_WEIGHT_TYPE :"])
      .readOr(ty(metricType).scalar(), "EXPLICIT");
    const packing = s
      .arm("packing", ["EDGE_WEIGHT_FORMAT :"])
      .readOr(ty(packingType).scalar(), "FULL_MATRIX");
    const coordType = s.arm("coord_type", ["NODE_COORD_TYPE :"]).optional().read(word());
    const displayType = s.arm("display_type", ["DISPLAY_DATA_TYPE :"]).optional().read(word());
    const [nodes, node] = points(
      s.arm("nodes", ["NODE_COORD_SECTION"]).requiredWhen(metric.ne("EXPLICIT")),
      n,
      ty(coord).scalar(),
    );
    const weights = s
      .arm("weights", ["EDGE_WEIGHT_SECTION"])
      .requiredWhen(metric.eq("EXPLICIT"))
      .after((r) => r.read(matrix(n, n, range(0)).layout(packing)));
    const [display, displayPoint] = points(
      s.arm("display", ["DISPLAY_DATA_SECTION"]).optional(),
      n,
      float(),
    );
    return {
      name,
      comments,
      kind,
      n,
      metric,
      packing,
      coordType,
      displayType,
      nodes,
      node,
      weights,
      display,
      displayPoint,
    };
  });
}

if (import.meta.main) {
  const [tsp, { name, n, metric, nodes, node, weights, display }] = spec(tsplib);
  for (const example of ["explicit-five", "euc-2d-five"]) {
    const path = `formats/tsplib/cases/${example}/input.txt`;
    const data = tsp.read(readFileSync(path), path);
    console.log(`${data.get(name) ?? "unnamed"}: ${data.get(n)} cities, ${data.get(metric)}`);
    // The metric requires one of the sections; a section that is missing is undefined.
    const rows = data.get(weights);
    console.log(`  weights ${rows?.map((row) => row.join(" ")).join(" / ") ?? "absent"}`);
    const [ids, xs, ys] = [data.get(node.id), data.get(node.x), data.get(node.y)];
    const places = ids?.map((id, index) => `${id}:(${xs?.[index]}, ${ys?.[index]})`);
    console.log(`  nodes ${data.get(nodes) === undefined ? "absent" : places?.join(" ")}`);
    console.log(`  display ${data.get(display) === undefined ? "absent" : "given"}`);
  }
}
