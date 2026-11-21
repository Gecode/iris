import { readFileSync } from "node:fs";
import { atLeast, distinct, p, range, spec } from "gecode-iris/build";

/**
 * Reads a DIMACS graph coloring file: the numbers of nodes and edges, the
 * edges, and the weights of the multicoloring node lines.
 */
export function dimacsCol() {
  return spec("dimacs-col", (b) => {
    b.comment("c"); // comment lines may come anywhere, also among the edges
    const problemFormat = b.capture("format");
    const nodes = b.capture("nodes", atLeast(0));
    const edges = b.capture("edges", atLeast(0));
    b.line(p`p ${problemFormat} ${nodes} ${edges}`);
    b.check(
      problemFormat.eq("edge").or(problemFormat.eq("edges")),
      "the problem line must be p edge or p edges",
    );
    // One line per edge; files that list each edge in both directions count
    // both lines, and self-loops and repeated edges are kept as read.
    const edgeLines = b.repeat(edges, (edge) => {
      const u = edge.capture("u", range(1, nodes));
      const v = edge.capture("v", range(1, nodes));
      edge.line(p`e ${u} ${v}`);
      return { u, v };
    });
    // Multicoloring files end with node lines: node needs weight colors, and
    // a node without a line needs one.
    const nodeLines = b.repeatUntilEof((line) => {
      const node = line.capture("node", range(1, nodes));
      const weight = line.capture("weight", atLeast(1));
      line.line(p`n ${node} ${weight}`);
      return { node, weight };
    });
    // A check would lift node to one record, where distinct always holds, so
    // the whole column is tested outside the check.
    b.if(distinct(nodeLines.node).not(), (t) => t.check(0, "a node has two n lines"));
    return { nodes, ...edgeLines, ...nodeLines };
  });
}

if (import.meta.main) {
  const path = "formats/dimacs-col/cases/both-directions-weights/input.txt";
  const data = dimacsCol().read(readFileSync(path));
  const edges = data.u.map((u, index) => `${u}-${data.v[index]}`);
  console.log(`${data.nodes} nodes, ${edges.length} edge lines`);
  console.log(`edges: ${edges.join(" ")}`);
  const weights = new Map(data.node.map((node, index) => [node, data.weight[index]]));
  for (let node = 1; node <= data.nodes; node++) {
    console.log(`node ${node}: weight ${weights.get(node) ?? 1}`);
  }
}
