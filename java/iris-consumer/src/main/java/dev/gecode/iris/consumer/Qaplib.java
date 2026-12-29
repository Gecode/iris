package dev.gecode.iris.consumer;

import dev.gecode.iris.Data;
import java.util.List;

/**
 * A QAPLIB instance, read with the QAPLIB reader of the Specification.
 *
 * @param a the first matrix, by rows
 * @param b the second matrix, by rows
 */
public record Qaplib(List<List<Long>> a, List<List<Long>> b) {
  /** Copies the matrices, so that the instance is immutable. */
  public Qaplib {
    a = a.stream().map(List::copyOf).toList();
    b = b.stream().map(List::copyOf).toList();
  }

  /**
   * Copies read data.
   *
   * @param data data that the QAPLIB reader read
   * @return the instance
   */
  public static Qaplib of(Data data) {
    return new Qaplib(
        Longs.rows(data.root().getMatrix("a")), Longs.rows(data.root().getMatrix("b")));
  }

  /**
   * Returns the cost of an assignment.
   *
   * @param assignment the index in {@link #b} of each index in {@link #a}
   * @return the sum over all pairs of the product of their entries
   */
  public long cost(List<Integer> assignment) {
    long cost = 0;
    for (int i = 0; i < a.size(); i++) {
      for (int j = 0; j < a.size(); j++) {
        cost += a.get(i).get(j) * b.get(assignment.get(i)).get(assignment.get(j));
      }
    }
    return cost;
  }
}
