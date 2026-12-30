package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.IrisException;
import dev.gecode.iris.PathElement;
import dev.gecode.iris.RecordReader;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import dev.gecode.iris.build.FloatField;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.IntMatrixField;
import dev.gecode.iris.build.Layout.Packing;
import dev.gecode.iris.build.RecordField;
import dev.gecode.iris.build.StringField;
import java.lang.invoke.MethodHandles;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/**
 * Reads the CVRPLIB variant of TSPLIB: {@code KEY : value} lines in any order, coordinates or an
 * explicit weight matrix, the demand of each node and the depots up to {@code -1}, all up to {@code
 * EOF}. Nodes are numbered from 1 in the file, and the first of an array is node 1.
 */
public final class BuildCvrplib {
  public static final StringField<@Nullable String> name = optionalString0("name");
  public static final StringField<List<String>> comments = string1("comments");
  public static final IntField<Long> n = int0("n");
  public static final IntField<Long> capacity = int0("capacity");
  public static final StringField<String> metric = string0("metric");
  public static final StringField<String> packing = string0("packing");
  public static final StringField<@Nullable String> displayType = optionalString0("display_type");
  public static final RecordField<@Nullable List<Value.@Nullable RecordValue>> nodes =
      optionalRecord1("nodes");
  public static final IntField<@Nullable List<@Nullable Long>> nodeId = optionalInt1("nodes.id");
  public static final FloatField<@Nullable List<@Nullable Double>> x = optionalFloat1("nodes.x");
  public static final FloatField<@Nullable List<@Nullable Double>> y = optionalFloat1("nodes.y");
  public static final IntMatrixField<Value.@Nullable MatrixValue> weights =
      optionalIntMatrix0("weights");
  public static final RecordField<List<Value.RecordValue>> demands = record1("demands");
  public static final IntField<long[]> demandId = int1("demands.id");
  public static final IntField<long[]> amount = int1("demands.amount");
  public static final IntField<long[]> depots = int1("depots");

  public static final Spec spec = spec(BuildCvrplib::cvrplib);

  /** What a vehicle router needs. The metric tells which of coordinates and weights a file has. */
  record Routing(
      @Nullable String name,
      long n,
      long capacity,
      String metric,
      @Nullable List<Point> nodes,
      Value.@Nullable MatrixValue weights,
      List<Demand> demands,
      List<Long> depots) {}

  record Point(double x, double y) {
    @Override
    public String toString() {
      return "(" + x + ", " + y + ")";
    }
  }

  record Demand(long id, long amount) {}

  private BuildCvrplib() {}

  static void cvrplib() {
    var metrics = defineType("Metric", oneOf("EXPLICIT", "EUC_2D"));
    var coordinate = defineType("Coord", floatRange(-1e9, 1e9));
    var packings =
        defineType(
            "Packing",
            layouts(
                layout("FULL_MATRIX", Packing.FULL), layout("LOWER_ROW", Packing.LOWER_BY_ROWS)));
    sections(
        until("EOF"),
        () -> {
          arm(name, "NAME :", optional(), rest());
          arm(comments, "COMMENT :", many(), rest());
          discardArm("TYPE :", oneOf("CVRP"));
          arm(n, "DIMENSION :", atLeast(2));
          arm(capacity, "CAPACITY :", atLeast(1));
          arm(metric, "EDGE_WEIGHT_TYPE :", metrics);
          arm(packing, "EDGE_WEIGHT_FORMAT :", packings.withDefault("FULL_MATRIX"));
          arm(displayType, "DISPLAY_DATA_TYPE :", optional(), word());
          arm(
              nodes,
              "NODE_COORD_SECTION",
              requiredWhen(metric.eq("EUC_2D")),
              after(
                  keyed(
                      n,
                      nodeId,
                      1,
                      () -> {
                        read(nodeId, intType());
                        read(x, coordinate);
                        read(y, coordinate);
                      })));
          arm(
              weights,
              "EDGE_WEIGHT_SECTION",
              requiredWhen(metric.eq("EXPLICIT")),
              after(matrix(n, n, atLeast(0)).layout(packing)));
          arm(
              demands,
              "DEMAND_SECTION",
              after(
                  keyed(
                      n,
                      demandId,
                      1,
                      () -> {
                        read(demandId, intType());
                        read(amount, atLeast(0));
                      })));
          arm(depots, "DEPOT_SECTION", after(arrayUntil(-1, range(1, n))));
        });
    check(over(demands).all(d -> d.get(amount).le(capacity)), "demand over capacity");
    check(size(depots).gt(0).and(distinct(depots)), "need distinct depots");
    check(over(depots).all(d -> demands.at(d.minus(1)).get(amount).eq(0)), "depot has demand");
  }

  public static void main(String[] args) {
    RecordReader<Routing> reader = spec.reader(Routing.class, MethodHandles.lookup());
    for (String example : List.of("explicit-four", "six-nodes")) {
      Routing routing = reader.read(Path.of("formats/cvrplib/cases", example, "input.txt"));
      System.out.printf(
          "%s: %d nodes, capacity %d, %s%n",
          Objects.requireNonNullElse(routing.name(), "unnamed"),
          routing.n(),
          routing.capacity(),
          routing.metric());
      System.out.println("  depots " + routing.depots());
      System.out.println("  demands " + routing.demands().stream().map(Demand::amount).toList());
      Value.MatrixValue weights = routing.weights();
      if (weights == null) {
        System.out.println("  weights absent");
      } else {
        weights.forEach(row -> System.out.println("  " + Arrays.toString(row.toLongArray())));
      }
      System.out.println("  points " + Objects.requireNonNullElse(routing.nodes(), "absent"));
    }

    try {
      var _ = spec.read(Path.of("formats/cvrplib/cases/depot-demand/input.txt"));
    } catch (IrisException e) {
      String path = PathElement.text(Objects.requireNonNull(e.error().path()));
      System.out.printf("%n%s at line %d, path %s%n", e.code().text(), e.line(), path);
      System.out.println(e.error().message());
    }
  }
}
