package dev.gecode.iris.consumer;

import dev.gecode.iris.Data;
import dev.gecode.iris.Value;
import java.util.ArrayList;
import java.util.List;

/**
 * A travelling salesperson instance with time windows, read with the reader of the Specification.
 *
 * @param distance the distance from each node to each other, by rows
 * @param windows the time window of each node, the depot first
 */
public record TspTw(List<List<Long>> distance, List<Window> windows) {
  /** Copies the lists, so that the instance is immutable. */
  public TspTw {
    distance = distance.stream().map(List::copyOf).toList();
    windows = List.copyOf(windows);
  }

  /**
   * A time window.
   *
   * @param ready the earliest time of a visit
   * @param due the latest time of a visit
   */
  public record Window(long ready, long due) {}

  /**
   * Copies read data.
   *
   * @param data data that the reader read
   * @return the instance
   */
  public static TspTw of(Data data) {
    List<Window> windows = new ArrayList<>();
    Value.ArrayValue nodes = data.root().getArray("nodes");
    for (int k = 0; k < nodes.size(); k++) {
      Value.RecordValue node = nodes.getRecord(k);
      windows.add(new Window(node.getLong("ready"), node.getLong("due")));
    }
    return new TspTw(Longs.rows(data.root().getMatrix("dist")), windows);
  }
}
