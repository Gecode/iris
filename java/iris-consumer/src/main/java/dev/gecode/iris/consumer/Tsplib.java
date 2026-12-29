package dev.gecode.iris.consumer;

import dev.gecode.iris.Data;
import java.util.List;

/**
 * A TSPLIB instance, read with the TSPLIB reader of the Specification.
 *
 * @param distance the distance from each node to each other, by rows
 */
public record Tsplib(List<List<Long>> distance) {
  /** Copies the matrix, so that the instance is immutable. */
  public Tsplib {
    distance = distance.stream().map(List::copyOf).toList();
  }

  /**
   * Copies read data, working out the distances of nodes with coordinates.
   *
   * @param data data that the TSPLIB reader read
   * @return the instance
   * @throws UnsupportedOperationException if the distances are geographical or pseudo-Euclidean
   */
  public static Tsplib of(Data data) {
    return new Tsplib(Distances.of(data.root()));
  }

  /**
   * Returns the length of a tour.
   *
   * @param tour every node once, counted from 0
   * @return the sum of the distances from each node to the next, and from the last to the first
   */
  public long length(List<Integer> tour) {
    long length = 0;
    int from = tour.getLast();
    for (int to : tour) {
      length += distance.get(from).get(to);
      from = to;
    }
    return length;
  }
}
