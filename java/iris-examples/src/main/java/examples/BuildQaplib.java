package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Data;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.IntMatrixField;
import java.nio.file.Path;
import java.util.Arrays;

/** Reads QAPLIB files: the size, then two square matrices whose rows may run across lines. */
public final class BuildQaplib {
  public static final IntField<Long> n = intField("n");
  public static final IntMatrixField<Value.MatrixValue> a = intMatrixField("a");
  public static final IntMatrixField<Value.MatrixValue> b = intMatrixField("b");

  public static final Spec spec = spec(BuildQaplib::qaplib);

  private BuildQaplib() {}

  static void qaplib() {
    read(n, atLeast(1));
    read(a, matrix(n, n, intType()).wrapped());
    read(b, matrix(n, n, intType()).wrapped());
  }

  public static void main(String[] args) {
    Data data = spec.read(Path.of("formats/qaplib/cases/wrapped-rows/input.txt"));
    System.out.println("size " + data.get(n));
    print("A", data.get(a));
    print("B", data.get(b));
  }

  private static void print(String name, Value.MatrixValue matrix) {
    System.out.printf("%s, %d by %d%n", name, matrix.rows(), matrix.columns());
    for (Value.ArrayValue row : matrix) {
      System.out.println("  " + Arrays.toString(row.toLongArray()));
    }
  }
}
