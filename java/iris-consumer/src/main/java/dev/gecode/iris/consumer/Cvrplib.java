package dev.gecode.iris.consumer;

import dev.gecode.iris.Data;
import java.util.List;

/**
 * A CVRPLIB instance, read with the CVRPLIB reader of the Specification.
 *
 * @param capacity the capacity of each vehicle
 * @param distance the distance from each node to each other, by rows
 * @param demands the demand of each node from node 1, in whichever order the file lists them
 * @param depots the depots, which count from 1
 */
public record Cvrplib(
    long capacity, List<List<Long>> distance, List<Long> demands, List<Long> depots) {
  /** Copies the lists, so that the instance is immutable. */
  public Cvrplib {
    distance = distance.stream().map(List::copyOf).toList();
    demands = List.copyOf(demands);
    depots = List.copyOf(depots);
  }

  /**
   * Copies read data.
   *
   * @param data data that the CVRPLIB reader read
   * @return the instance
   */
  public static Cvrplib of(Data data) {
    return new Cvrplib(
        data.root().getLong("capacity"),
        Distances.of(data.root()),
        Longs.of(data.root().getArray("demands").project("amount")),
        Longs.of(data.root().getArray("depots")));
  }
}
