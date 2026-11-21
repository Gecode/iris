package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Data;
import dev.gecode.iris.Spec;
import dev.gecode.iris.build.IntField;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;

/**
 * A QAPLIB reader: the size n, then the n x n matrices A and B. QAPLIB says only that one is the
 * flow matrix and the other the distance matrix.
 */
public final class BuildQaplib {
  public static final IntField<Long> n = int0("n");
  public static final IntField<List<long[]>> a = int2("a");
  public static final IntField<List<long[]>> b = int2("b");

  public static final Spec spec =
      spec(
          "qaplib",
          () -> {
            // Numbers are separated by any white space, so a matrix row may span lines.
            read(n, atLeast(1));
            read(a, intType().dim(n).dim(n));
            read(b, intType().dim(n).dim(n));
          });

  private BuildQaplib() {}

  public static void main(String[] args) {
    Data data = spec.read(Path.of("formats/qaplib/cases/wrapped-rows/input.txt"));
    System.out.println("size " + data.get(n));
    printMatrix("A", data.get(a));
    printMatrix("B", data.get(b));
  }

  /** Prints {@code matrix} under its name, one row per line. */
  private static void printMatrix(String name, List<long[]> matrix) {
    System.out.println(name + ":");
    for (long[] row : matrix) {
      System.out.println("  " + Arrays.toString(row));
    }
  }
}
