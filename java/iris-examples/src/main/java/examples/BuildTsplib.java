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
import dev.gecode.iris.build.Layout;
import dev.gecode.iris.build.Layout.Packing;
import dev.gecode.iris.build.Reader;
import dev.gecode.iris.build.RecordField;
import dev.gecode.iris.build.Scalar;
import dev.gecode.iris.build.StringField;
import dev.gecode.iris.build.Under;
import dev.gecode.iris.build.ValueKind;
import java.lang.invoke.MethodHandles;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/**
 * Reads TSPLIB files of symmetric travelling salesman problems: {@code KEY : value} lines in any
 * order, then node coordinates or an explicit weight matrix in any of its nine layouts, and
 * optional display coordinates, up to {@code EOF}. Nodes are numbered from 1 in the file and from 0
 * in the arrays.
 */
public final class BuildTsplib {
  public static final StringField<@Nullable String> name = optional(stringField("name"));
  public static final StringField<List<String>> comments = string1("comments");
  public static final StringField<@Nullable String> kind = optional(stringField("kind"));
  public static final IntField<Long> n = intField("n");
  public static final StringField<String> metric = stringField("metric");
  public static final StringField<String> packing = stringField("packing");
  public static final StringField<@Nullable String> coordType = optional(stringField("coord_type"));
  public static final StringField<@Nullable String> displayType =
      optional(stringField("display_type"));
  public static final Points nodes = Points.at("nodes");
  public static final IntMatrixField<Value.@Nullable MatrixValue> weights =
      optional(intMatrixField("weights"));
  public static final Points display = Points.at("display");

  /** The handles of an optional section with the coordinates of each node. */
  public record Points(
      RecordField<@Nullable List<Value.RecordValue>> all,
      IntField<long @Nullable []> id,
      FloatField<double @Nullable []> x,
      FloatField<double @Nullable []> y) {
    static Points at(String section) {
      Under point = under(section);
      return new Points(
          optional(record1(section)),
          optional(point.int1("id")),
          optional(point.float1("x")),
          optional(point.float1("y")));
    }
  }

  /** The layouts of an explicit weight matrix, by their TSPLIB names. */
  private static final Layout[] PACKINGS = {
    layout("FULL_MATRIX", Packing.FULL),
    layout("LOWER_ROW", Packing.LOWER_BY_ROWS),
    layout("UPPER_ROW", Packing.UPPER_BY_ROWS),
    layout("LOWER_COL", Packing.LOWER_BY_COLUMNS),
    layout("UPPER_COL", Packing.UPPER_BY_COLUMNS),
    layout("LOWER_DIAG_ROW", Packing.LOWER_DIAGONAL_BY_ROWS),
    layout("UPPER_DIAG_ROW", Packing.UPPER_DIAGONAL_BY_ROWS),
    layout("LOWER_DIAG_COL", Packing.LOWER_DIAGONAL_BY_COLUMNS),
    layout("UPPER_DIAG_COL", Packing.UPPER_DIAGONAL_BY_COLUMNS),
  };

  public static final Spec spec = spec(BuildTsplib::tsplib);

  /** What a tour solver needs. Only one of the coordinates and the weights is required. */
  record Tour(
      @Nullable String name,
      long n,
      String metric,
      String packing,
      @Nullable List<Point> nodes,
      Value.@Nullable MatrixValue weights) {}

  record Point(double x, double y) {
    @Override
    public String toString() {
      return "(" + x + ", " + y + ")";
    }
  }

  private BuildTsplib() {}

  static void tsplib() {
    var metrics = defineType("Metric", oneOf("EXPLICIT", "EUC_2D", "CEIL_2D", "ATT", "GEO"));
    var coordinate = defineType("Coord", floatRange(-1e9, 1e9));
    var packings = defineType("Packing", layouts(PACKINGS));
    sections(
        until("EOF"),
        () -> {
          arm(name, "NAME :", optional(), rest());
          arm(comments, "COMMENT :", many(), rest());
          arm(kind, "TYPE :", optional(), word());
          arm(n, "DIMENSION :", atLeast(2));
          arm(metric, "EDGE_WEIGHT_TYPE :", metrics.withDefault("EXPLICIT"));
          arm(packing, "EDGE_WEIGHT_FORMAT :", packings.withDefault("FULL_MATRIX"));
          arm(coordType, "NODE_COORD_TYPE :", optional(), word());
          arm(displayType, "DISPLAY_DATA_TYPE :", optional(), word());
          arm(
              nodes.all(),
              "NODE_COORD_SECTION",
              requiredWhen(metric.ne("EXPLICIT")),
              after(points(nodes, coordinate)));
          arm(
              weights,
              "EDGE_WEIGHT_SECTION",
              requiredWhen(metric.eq("EXPLICIT")),
              after(matrix(n, n, atLeast(0)).layout(packing)));
          arm(
              display.all(),
              "DISPLAY_DATA_SECTION",
              optional(),
              after(points(display, floatType())));
        });
  }

  /** One line per node with its number and its coordinates, in any order of the nodes. */
  private static Reader<ValueKind.Record> points(
      Points points, Scalar<ValueKind.Float> coordinate) {
    return keyed(
        n,
        points.id(),
        1,
        () -> {
          read(points.id(), intType());
          read(points.x(), coordinate);
          read(points.y(), coordinate);
        });
  }

  public static void main(String[] args) {
    RecordReader<Tour> reader = spec.reader(Tour.class, MethodHandles.lookup());
    for (String example : List.of("explicit-five", "euc-2d-five")) {
      Tour tour = reader.read(Path.of("formats/tsplib/cases", example, "input.txt"));
      // A missing EDGE_WEIGHT_FORMAT line leaves the default packing.
      System.out.printf(
          "%s: %d cities, %s, packing %s%n",
          Objects.requireNonNullElse(tour.name(), "unnamed"),
          tour.n(),
          tour.metric(),
          tour.packing());
      Value.MatrixValue weights = tour.weights();
      if (weights == null) {
        System.out.println("  weights absent");
      } else {
        weights.forEach(row -> System.out.println("  " + Arrays.toString(row.toLongArray())));
      }
      System.out.println("  points " + Objects.requireNonNullElse(tour.nodes(), "absent"));
    }

    try {
      var _ = spec.read(Path.of("formats/tsplib/cases/missing-weights/input.txt"));
    } catch (IrisException e) {
      String path = PathElement.text(Objects.requireNonNull(e.error().path()));
      System.out.printf("%n%s, path %s%n", e.code(), path);
      System.out.println(e.error().message());
    }
  }
}
