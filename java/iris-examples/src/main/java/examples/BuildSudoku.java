package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Data;
import dev.gecode.iris.Spec;
import dev.gecode.iris.build.IntField;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.stream.Collectors;

/**
 * Reads Sudoku grids, one or more to a file: a header line with the size of the grid and its boxes,
 * then one line of characters per row. A cell is a digit, or 0 for an empty cell.
 */
public final class BuildSudoku {
  public static final IntField<Long> n = intField("n");
  public static final IntField<Long> width = intField("width");
  public static final IntField<Long> height = intField("height");
  public static final IntField<List<long[]>> cells = int2("cells");

  /** An empty cell, the digits 1 to 35 and the digit 36, by their value. */
  private static final String DIGITS = ".123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0";

  public static final Spec spec = spec(BuildSudoku::sudoku);

  private BuildSudoku() {}

  static void sudoku() {
    var size = defineType("Size", range(1, 36));
    instances(() -> {
      readLine(
          "# size={} box={}x{}", capture(n, size), capture(width, size), capture(height, size));
      check(width.times(height).eq(n), "wrong box area");
      read(cells, array(n, line(chars(DIGITS).asIndicesFrom(0))));
      check(over(cells).all(row -> size(row).eq(n)), "wrong row width");
      check(over(cells).all(row -> over(row).all(cell -> cell.le(n))), "digit too large");
    });
  }

  public static void main(String[] args) {
    Data data = spec.read(Path.of("formats/sudoku/cases/four-by-four/input.txt"));
    System.out.printf(
        "%1$dx%1$d grid with %2$dx%3$d boxes%n", data.get(n), data.get(width), data.get(height));
    for (long[] row : data.get(cells)) {
      System.out.println(
          Arrays.stream(row)
              .mapToObj(cell -> cell == 0 ? "." : Long.toString(cell))
              .collect(Collectors.joining(" ", "  ", "")));
    }
  }
}
