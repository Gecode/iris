import { readFileSync } from "node:fs";
import { matrix, range, spec, ty, type SpecBuilder } from "gecode-iris/build";

/**
 * Reads a travelling salesman instance with time windows: the number of
 * nodes, the distance matrix, then one line per node with the times its
 * window opens and closes. Node 0 is the depot.
 */
export function tsptw(b: SpecBuilder) {
  b.comment("#");
  const n = b.field("n").read(range(2).to(1000));
  const dist = b.field("dist").read(matrix(n, n, range(0)));
  const time = b.defineType("Time", (r) => r.read(range(0)));
  const [nodes, node] = b
    .field("nodes")
    .each(n)
    .line()
    .block((line) => {
      const ready = line.field("ready").read(ty(time));
      const due = line.field("due").read(ty(time));
      line.checkAt(ready.le(due), due, "window closes before it opens");
      return { ready, due };
    });
  b.check(nodes.at(0).get(node.ready).eq(0), "depot must open at zero");
  return { n, dist, ready: node.ready, due: node.due };
}

if (import.meta.main) {
  const [problem, { n, dist, ready, due }] = spec(tsptw);
  const path = "formats/tsptw/cases/three-nodes/input.txt";
  const data = problem.read(readFileSync(path), path);
  console.log(`${data.get(n)} nodes`);
  const [opens, closes] = [data.get(ready), data.get(due)];
  for (const [node, row] of data.get(dist).entries()) {
    console.log(`node ${node}: open ${opens[node]}..${closes[node]}, distances ${row.join(" ")}`);
  }
}
