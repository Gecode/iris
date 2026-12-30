package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Data;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.RecordField;
import java.nio.file.Path;
import java.util.List;
import java.util.stream.Collectors;

/**
 * Reads DIMACS graph colouring files: the problem line, then edges and node weights in any order. A
 * node without a weight line has weight 1. Nodes are numbered from 1 in the edges, and the weight
 * of node 1 is the first.
 */
public final class BuildDimacsCol {
  public static final IntField<Long> nodes = intField("nodes");
  public static final IntField<Long> n = intField("n");
  public static final RecordField<List<Value.RecordValue>> edges = record1("edges");
  public static final IntField<long[]> u = int1("edges.u");
  public static final IntField<long[]> v = int1("edges.v");
  public static final IntField<long[]> weights = int1("weights");

  public static final Spec spec = spec(BuildDimacsCol::colouring);

  private BuildDimacsCol() {}

  static void colouring() {
    comment("c");
    ignoreBlankLines();
    var kind = defineType("Kind", oneOf("edge", "edges"));
    readLine("p {} {} {}", ignored(kind), capture(nodes, atLeast(0)), capture(n, atLeast(0)));
    var node = defineType("Node", range(1, nodes));
    sections(
        untilEof(),
        () -> {
          arm(
              edges,
              "e",
              many(),
              block(() -> {
                read(u, node);
                read(v, node);
              }));
          arm(weights, "n", keyed(range(1, nodes), atLeast(1).withDefault(1)));
        });
    check(size(edges).eq(n), "wrong number of edges");
  }

  public static void main(String[] args) {
    Path input = Path.of("formats/dimacs-col/cases/both-directions-weights/input.txt");
    Data data = spec.read(input);
    System.out.printf("%d nodes, %d edge lines%n", data.get(nodes), data.get(n));
    System.out.println(
        data.get(edges).stream()
            .map(edge -> edge.getLong("u") + "-" + edge.getLong("v"))
            .collect(Collectors.joining(" ", "edges ", "")));
    long[] weight = data.get(weights);
    for (int node = 1; node <= weight.length; node++) {
      System.out.printf("node %d: weight %d%n", node, weight[node - 1]);
    }
  }
}
