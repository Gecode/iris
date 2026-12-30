package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Data;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.IntMatrixField;
import dev.gecode.iris.build.RecordField;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.Objects;

/**
 * Reads travelling salesman problems with time windows: the number of nodes, the distance matrix,
 * then one line per node with the times when it opens and closes. The depot comes first.
 */
public final class BuildTsptw {
  public static final IntField<Long> n = intField("n");
  public static final IntMatrixField<Value.MatrixValue> dist = intMatrixField("dist");
  public static final RecordField<List<Value.RecordValue>> nodes = record1("nodes");
  public static final IntField<long[]> ready = int1("nodes.ready");
  public static final IntField<long[]> due = int1("nodes.due");

  public static final Spec spec = spec(BuildTsptw::tsptw);

  private BuildTsptw() {}

  static void tsptw() {
    comment("#");
    read(n, range(2, 1000));
    read(dist, matrix(n, n, atLeast(0)));
    var time = defineType("Time", atLeast(0));
    read(
        nodes,
        array(
            n,
            line(
                block(() -> {
                  read(ready, time);
                  read(due, time);
                  checkAt(ready.le(due), due, "window closes before it opens");
                }))));
    check(nodes.at(0).get(ready).eq(0), "depot must open at zero");
  }

  public static void main(String[] args) {
    Data data = spec.read(Path.of("formats/tsptw/cases/three-nodes/input.txt"));
    System.out.println(data.get(n) + " nodes");
    long[] opens = data.get(ready);
    long[] closes = data.get(due);
    for (int node = 0; node < opens.length; node++) {
      System.out.printf(
          "node %d: open %d..%d, distances %s%n",
          node, opens[node], closes[node], Arrays.toString(data.get(dist).row(node).toLongArray()));
    }

    try {
      var _ = spec.read(Path.of("formats/tsptw/cases/reversed-window/input.txt"));
    } catch (IrisException e) {
      String path = PathElement.text(Objects.requireNonNull(e.error().path()));
      System.out.printf("%n%s at line %d, path %s%n", e.code(), e.line(), path);
      System.out.println(e.error().message());
    }
  }
}
