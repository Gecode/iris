A graph colouring model reads DIMACS graph files (`.col`, the format of the
DIMACS challenge). Write a reader spec for them.
`{RUN_DIR}/work/wheel5.col` is a sample.

The format: lines starting with `c` are comments and can appear anywhere.
The problem line `p edge NODES EDGES` gives the numbers of nodes and edges.
Then each edge is a line `e U V`, with nodes numbered from 1. These files have
no other kinds of lines; in particular they have no node weight lines.

This model differs from the format library's colouring reader: it wants
0-based edges and no node weights. The contract: `iris read --json` must print
exactly these fields and no others.

```text
{
  "nodes": int,
  "edge_count": int,           EDGES from the problem line
  "edges": [{"u": int, "v": int}]
}
```

`u` and `v` are 0-based node indices, the node number minus 1, and the edges
are in file order.

The reader must make these checks:

- every node number is in 1 through NODES; another number fails at that
  number;
- no edge is a self-loop; a self-loop fails at the edge's first node, `u`;
- the file has exactly EDGES edge lines. Too few fail at the end of the file,
  where the next edge line is missing; too many fail as trailing input at the
  first extra edge line.
