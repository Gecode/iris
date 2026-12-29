package dev.gecode.iris.consumer;

import dev.gecode.iris.Data;
import java.util.List;

/**
 * One puzzle of a file of Sudokus, read with the reader in {@code formats/sudoku}.
 *
 * @param width the width of a box
 * @param height the height of a box
 * @param cells the cells by rows, where 0 is an empty cell
 */
public record Sudoku(long width, long height, List<List<Long>> cells) {
  /** Copies the cells, so that the puzzle is immutable. */
  public Sudoku {
    cells = cells.stream().map(List::copyOf).toList();
  }

  /**
   * Copies read data.
   *
   * @param data an instance that the Sudoku reader read
   * @return the puzzle
   */
  public static Sudoku of(Data data) {
    return new Sudoku(
        data.root().getLong("width"),
        data.root().getLong("height"),
        Longs.lists(data.root().getArray("cells")));
  }
}
