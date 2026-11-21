package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Data;
import dev.gecode.iris.Spec;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.StringField;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * A DIMACS graph coloring reader: the numbers of nodes and edges, the edges, and the weights of the
 * multicoloring node lines.
 */
public final class BuildDimacsCol {
  public static final IntField<Long> nodes = int0("nodes");
  public static final IntField<long[]> u = int1("u");
  public static final IntField<long[]> v = int1("v");
  public static final IntField<long[]> node = int1("node");
  public static final IntField<long[]> weight = int1("weight");

  private static final StringField<String> problemFormat = string0("format");
  private static final IntField<Long> edges = int0("edges");

  public static final Spec spec =
      spec(
          "dimacs-col",
          () -> {
            comment("c"); // comment lines may come anywhere, also among the edges
            line(
                "p ",
                problemFormat,
                " ",
                capture(nodes, atLeast(0)),
                " ",
                capture(edges, atLeast(0)));
            check(
                problemFormat.eq("edge").or(problemFormat.eq("edges")),
                "the problem line must be p edge or p edges");
            // One line per edge; files that list each edge in both directions count both lines,
            // and self-loops and repeated edges are kept as read.
            repeat(
                edges,
                () ->
                    line(
                        "e ", capture(u, range(1).to(nodes)), " ", capture(v, range(1).to(nodes))));
            // Multicoloring files end with node lines: node needs weight colors, and a node
            // without a line needs one.
            repeatUntilEof(() ->
                line("n ", capture(node, range(1).to(nodes)), " ", capture(weight, atLeast(1))));
            // A check would lift node to one record, where distinct always holds, so the whole
            // column is tested outside the check.
            ifThen(distinct(node).not(), () -> check(lit(0), "a node has two n lines"));
          });

  private BuildDimacsCol() {}

  public static void main(String[] args) {
    Data data = spec.read(Path.of("formats/dimacs-col/cases/both-directions-weights/input.txt"));
    long[] from = data.get(u);
    long[] to = data.get(v);
    List<String> edgeList = new ArrayList<>();
    for (int e = 0; e < from.length; e++) {
      edgeList.add("(" + from[e] + ", " + to[e] + ")");
    }
    long count = data.get(nodes);
    System.out.printf("%d nodes, %d edge lines%n", count, from.length);
    System.out.println("edges: " + edgeList);

    // A node without an n line needs one color.
    long[] weights = new long[(int) count + 1];
    Arrays.fill(weights, 1);
    long[] weighted = data.get(node);
    long[] colors = data.get(weight);
    for (int k = 0; k < weighted.length; k++) {
      weights[(int) weighted[k]] = colors[k];
    }
    for (int k = 1; k <= count; k++) {
      System.out.printf("node %d: weight %d%n", k, weights[k]);
    }
  }
}
