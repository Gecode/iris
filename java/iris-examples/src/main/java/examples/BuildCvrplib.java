package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Data;
import dev.gecode.iris.Spec;
import dev.gecode.iris.build.FloatField;
import dev.gecode.iris.build.Gecode;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.RecordName;
import dev.gecode.iris.build.StringField;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * A CVRPLIB reader for the capacitated vehicle routing problem: the vehicle capacity, the demand of
 * each node, the depots, and either an explicit distance matrix or node coordinates.
 */
public final class BuildCvrplib {
  public static final StringField<@Nullable String> name = string0("name").optional();
  public static final IntField<Long> n = int0("n");
  public static final IntField<Long> capacity = int0("capacity");
  public static final StringField<String> edgeWeightType = string0("edge_weight_type");
  public static final IntField<@Nullable List<long[]>> weight = int2("weight").optional();
  public static final FloatField<double @Nullable []> x = float1("x").optional();
  public static final FloatField<double @Nullable []> y = float1("y").optional();
  public static final IntField<long[]> demand = int1("demand");
  public static final IntField<long[]> depot = int1("depot");

  private static final StringField<@Nullable String> comment = string0("comment").optional();
  private static final StringField<@Nullable String> edgeWeightFormat =
      string0("edge_weight_format").optional();
  private static final StringField<@Nullable String> displayDataType =
      string0("display_data_type").optional();

  // The demands are named for the depot check. Records named only by `as`, with `each _`, can be
  // named once in a spec, so the coordinate lines, which nothing refers to, stay unnamed.
  private static final RecordName demands = recordName("_", "demands");

  public static final Spec spec =
      spec(
          "cvrplib",
          () -> {
            sections(
                until("EOF"),
                () -> {
                  arm(pattern("NAME : ", capture(name, rest())), optional());
                  arm(pattern("COMMENT : ", capture(comment, rest())), optional());
                  arm("TYPE : CVRP");
                  arm(pattern("DIMENSION : ", capture(n, range(2).to(46340))));
                  arm(pattern("CAPACITY : ", capture(capacity, atLeast(1))));
                  arm(pattern("EDGE_WEIGHT_TYPE : ", capture(edgeWeightType, word())));
                  arm(
                      pattern("EDGE_WEIGHT_FORMAT : ", capture(edgeWeightFormat, word())),
                      optional());
                  arm(
                      pattern("DISPLAY_DATA_TYPE : ", capture(displayDataType, word())),
                      optional());
                  arm(
                      "NODE_COORD_SECTION",
                      optional(),
                      () ->
                          repeat(
                              n,
                              () -> {
                                index(1);
                                read(x, floatType());
                                read(y, floatType());
                              }));
                  arm(
                      "EDGE_WEIGHT_SECTION",
                      optional(),
                      () -> {
                        ifThen(
                            defined(edgeWeightFormat).not(),
                            () -> set(edgeWeightFormat, "FULL_MATRIX"));
                        var bound = Gecode.intMax.div(n);
                        read(weight, range(0).to(bound).dim(n).dim(n).layout(edgeWeightFormat));
                      });
                  arm(
                      "DEMAND_SECTION",
                      () ->
                          repeat(
                              n,
                              demands,
                              () -> {
                                index(1);
                                read(demand, atLeast(0));
                              }));
                  arm("DEPOT_SECTION", () -> list(depot, range(1).to(n).until(-1)));
                });

            ifThen(
                edgeWeightType.eq("EXPLICIT"),
                () -> check(defined(weight), "EXPLICIT needs an EDGE_WEIGHT_SECTION"));
            otherwise(() -> {
              check(edgeWeightType.eq("EUC_2D"), "EDGE_WEIGHT_TYPE must be EXPLICIT or EUC_2D");
              check(defined(x), "EUC_2D needs a NODE_COORD_SECTION");
              check(
                  x.ge(-1e9).and(x.le(1e9)).and(y.ge(-1e9)).and(y.le(1e9)),
                  "coordinates must be between -1e9 and 1e9");
            });
            check(demand.le(capacity), "a demand exceeds CAPACITY");
            check(size(depot).ge(1), "DEPOT_SECTION lists no depot");
            check(distinct(depot), "DEPOT_SECTION lists a depot twice");
            check(
                all(over(depot).named("d"), d -> demands.at(d.minus(1)).get(demand).eq(0)),
                "a depot must have demand 0");
          });

  private BuildCvrplib() {}

  public static void main(String[] args) {
    for (String example : List.of("explicit-four", "six-nodes")) {
      Data data = spec.read(Path.of("formats/cvrplib/cases/" + example + "/input.txt"));
      String problem = data.get(name);
      System.out.printf(
          "%s: %d nodes, capacity %d%n",
          problem == null ? "unnamed" : problem, data.get(n), data.get(capacity));
      System.out.printf(
          "  %s, depots %s%n", data.get(edgeWeightType), Arrays.toString(data.get(depot)));
      System.out.println("  demands " + Arrays.toString(data.get(demand)));
      List<long[]> weights = data.get(weight);
      if (weights != null) {
        for (long[] row : weights) {
          System.out.println("  " + Arrays.toString(row));
        }
      }
      double[] xs = data.get(x);
      double[] ys = data.get(y);
      if (xs != null && ys != null) {
        System.out.println("  x " + Arrays.toString(xs));
        System.out.println("  y " + Arrays.toString(ys));
      }
    }
  }
}
