package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Data;
import dev.gecode.iris.Spec;
import dev.gecode.iris.build.IntExpr;
import dev.gecode.iris.build.IntField;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.stream.Collectors;

/**
 * Reads nonograms: the size of the board, then the clues of each row and column, one line each with
 * commas between the clues. The sections come in any order, and others are skipped.
 */
public final class BuildNonogram {
  public static final IntField<Long> width = intField("width");
  public static final IntField<Long> height = intField("height");
  public static final IntField<List<long[]>> rows = int2("rows");
  public static final IntField<List<long[]>> cols = int2("cols");

  public static final Spec spec = spec(BuildNonogram::nonogram);

  private BuildNonogram() {}

  static void nonogram() {
    separators(",");
    var size = defineType("Size", atLeast(1));
    sections(
        untilEof(),
        skipOther(),
        () -> {
          arm(width, labels("width", "columns"), size);
          arm(height, labels("height", "rows"), size);
          arm(rows, "rows", after(array(height, line(openArray(atLeast(0))))));
          arm(cols, "columns", after(array(width, line(openArray(atLeast(0))))));
        });
    check(height.le(lit(1_000_000).div(width)), "board too large");
    checkClues(rows, "bad row clues");
    checkClues(cols, "bad column clues");
    checkFits(rows, width, "row does not fit");
    checkFits(cols, height, "column does not fit");
  }

  /** A line without a block has the single clue 0; any other clue is a block of cells. */
  private static void checkClues(IntField<List<long[]>> lines, String message) {
    check(
        over(lines).all(clues -> size(clues).eq(1).or(size(clues).gt(1).and(min(clues).gt(0)))),
        message);
  }

  /** The blocks of a line fit with a gap between each two. */
  private static void checkFits(IntField<List<long[]>> lines, IntExpr length, String message) {
    check(over(lines).all(clues -> sum(clues).plus(size(clues)).minus(1).le(length)), message);
  }

  public static void main(String[] args) {
    for (String example : List.of("five-by-five", "columns-alias")) {
      Data data = spec.read(Path.of("formats/nonogram/cases", example, "input.txt"));
      System.out.printf("%s: %dx%d board%n", example, data.get(width), data.get(height));
      System.out.println("  rows " + text(data.get(rows)));
      System.out.println("  columns " + text(data.get(cols)));
    }
  }

  private static String text(List<long[]> lines) {
    return lines.stream().map(Arrays::toString).collect(Collectors.joining(" "));
  }
}
