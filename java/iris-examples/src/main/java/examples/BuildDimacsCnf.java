package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Data;
import dev.gecode.iris.Spec;
import dev.gecode.iris.build.IntField;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;

/**
 * Reads DIMACS CNF files: the problem line, then the clauses as literals ended by 0, which may run
 * across lines.
 */
public final class BuildDimacsCnf {
  public static final IntField<Long> vars = intField("vars");
  public static final IntField<Long> n = intField("n");
  public static final IntField<List<long[]>> clauses = int2("clauses");

  public static final Spec spec = spec(BuildDimacsCnf::cnf);

  private BuildDimacsCnf() {}

  static void cnf() {
    comment("c");
    stop("%");
    readLine("p cnf {} {}", capture(vars, atLeast(0)), capture(n, atLeast(0)));
    read(clauses, array(n, arrayUntil(0, range(vars.neg(), vars))));
  }

  public static void main(String[] args) {
    for (String example : List.of("three-variables", "clause-across-lines")) {
      Data data = spec.read(Path.of("formats/dimacs-cnf/cases", example, "input.txt"));
      System.out.printf("%s: %d variables%n", example, data.get(vars));
      for (long[] clause : data.get(clauses)) {
        System.out.println("  " + Arrays.toString(clause));
      }
    }
  }
}
