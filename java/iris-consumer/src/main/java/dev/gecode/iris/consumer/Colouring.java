package dev.gecode.iris.consumer;

import dev.gecode.iris.Data;
import dev.gecode.iris.Value;
import java.util.ArrayList;
import java.util.List;

/**
 * A DIMACS graph colouring instance, read with the reader of the Specification.
 *
 * @param nodes the number of nodes, which count from 1
 * @param edges the edges in the order of the file
 * @param weights the weight of each node from node 1, where a node without a weight line has 1
 */
public record Colouring(long nodes, List<Edge> edges, List<Long> weights) {
  /** Copies the lists, so that the instance is immutable. */
  public Colouring {
    edges = List.copyOf(edges);
    weights = List.copyOf(weights);
  }

  /**
   * An edge.
   *
   * @param u one node
   * @param v the other node
   */
  public record Edge(long u, long v) {}

  /**
   * Copies read data.
   *
   * @param data data that the colouring reader read
   * @return the instance
   */
  public static Colouring of(Data data) {
    List<Edge> edges = new ArrayList<>();
    Value.ArrayValue lines = data.root().getArray("edges");
    for (int k = 0; k < lines.size(); k++) {
      Value.RecordValue line = lines.getRecord(k);
      edges.add(new Edge(line.getLong("u"), line.getLong("v")));
    }
    return new Colouring(
        data.root().getLong("nodes"), edges, Longs.of(data.root().getArray("weights")));
  }
}
