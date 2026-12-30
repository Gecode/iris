package examples;

import dev.gecode.iris.Data;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;

public final class Access {
  public static void main(String[] args) throws IOException {
    String specPath = "formats/dimacs-cnf/dimacs-cnf.iris";
    Spec spec = Spec.parse(Files.readAllBytes(Path.of(specPath)), specPath);
    Data data = spec.read(Path.of("formats/dimacs-cnf/cases/three-variables/input.txt"));

    Value.RecordValue root = data.root();
    for (String name : root.names()) {
      System.out.println(name + " is " + describe(root.get(name)));
    }

    Value.ArrayValue clauses = root.getArray("clauses");
    System.out.println(clauses.size() + " " + clauses.getArray(1).size());
    System.out.println(clauses.getArray(1).getLong(0));
    for (int i = 0; i < clauses.size(); i++) {
      System.out.println("clause " + i + ": " + Arrays.toString(clauses.getArray(i).toIntArray()));
    }

    try {
      System.out.println(root.getLong("clauses"));
    } catch (IllegalStateException e) {
      System.out.println(e.getMessage());
    }
  }

  private static String describe(Value value) {
    return switch (value) {
      case Value.IntValue(long integer) -> "the integer " + integer;
      case Value.BigIntValue(var integer) -> "the big integer " + integer;
      case Value.FloatValue(double number) -> "the float " + number;
      case Value.BoolValue(boolean truth) -> "the boolean " + truth;
      case Value.StringValue(String text) -> "the string " + text;
      case Value.ArrayValue array -> "an array of " + array.size();
      case Value.MatrixValue matrix -> "a matrix of " + matrix.rows() + " rows";
      case Value.RecordValue fields -> "a record of " + fields.names();
      case Value.VariantValue variant -> "the arm " + variant.tag();
      case Value.AbsentValue _ -> "absent";
    };
  }
}
