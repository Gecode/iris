package dev.gecode.iris.consumer;

import dev.gecode.iris.Data;
import java.util.List;

/**
 * A nonogram, read with the reader of the Specification.
 *
 * @param width the number of columns
 * @param height the number of rows
 * @param rows the lengths of the runs in each row; an empty row has the one length 0
 * @param columns the lengths of the runs in each column
 */
public record Nonogram(long width, long height, List<List<Long>> rows, List<List<Long>> columns) {
  /** Copies the clues, so that the puzzle is immutable. */
  public Nonogram {
    rows = rows.stream().map(List::copyOf).toList();
    columns = columns.stream().map(List::copyOf).toList();
  }

  /**
   * Copies read data.
   *
   * @param data data that the nonogram reader read
   * @return the puzzle
   */
  public static Nonogram of(Data data) {
    return new Nonogram(
        data.root().getLong("width"),
        data.root().getLong("height"),
        Longs.lists(data.root().getArray("rows")),
        Longs.lists(data.root().getArray("cols")));
  }
}
