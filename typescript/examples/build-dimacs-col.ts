import { readFileSync } from "node:fs";
import {
  discardCapture,
  eof,
  oneOf,
  p,
  range,
  size,
  spec,
  ty,
  type SpecBuilder,
} from "gecode-iris/build";

/**
 * Reads a DIMACS graph colouring file: a "p edge" line with the numbers of
 * nodes and edge lines, then edges "e u v" and node weights "n v w" in any
 * order. A node without a weight line weighs 1.
 */
export function dimacsCol(b: SpecBuilder) {
  b.comment("c");
  b.ignoreBlankLines();
  const kind = b.defineType("Kind", (r) => r.read(oneOf(["edge", "edges"])));
  const nodes = b.capture("nodes", range(0));
  const n = b.capture("n", range(0));
  b.line(p`p ${discardCapture(ty(kind).scalar())} ${nodes} ${n}`);
  const node = b.defineType("Node", (r) => r.read(range(1).to(nodes)));
  const graph = b.sections(eof(), (s) => {
    const [edges, { u, v }] = s
      .arm("edges", ["e"])
      .many()
      .block((edge) => ({
        u: edge.field("u").read(ty(node)),
        v: edge.field("v").read(ty(node)),
      }));
    const weights = s.arm("weights", ["n"]).keyed(1, nodes).readOr(range(1), 1);
    return { edges, u, v, weights };
  });
  b.check(size(graph.edges).eq(n), "wrong number of edges");
  return { nodes, n, u: graph.u, v: graph.v, weights: graph.weights };
}

if (import.meta.main) {
  const [graph, { nodes, n, u, v, weights }] = spec(dimacsCol);
  for (const example of ["both-directions-weights", "five-cycle"]) {
    const path = `formats/dimacs-col/cases/${example}/input.txt`;
    const data = graph.read(readFileSync(path), path);
    console.log(`${example}: ${data.get(nodes)} nodes, ${data.get(n)} edge lines`);
    const ends = data.get(v);
    console.log(
      `  edges ${data
        .get(u)
        .map((from, edge) => `${from}-${ends[edge]}`)
        .join(" ")}`,
    );
    // A node without an "n" line has the default weight 1.
    console.log(`  weights ${data.get(weights).join(" ")}`);
  }
}
