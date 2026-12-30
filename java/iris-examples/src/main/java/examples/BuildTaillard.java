package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.CatalogEntry;
import dev.gecode.iris.Data;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.IntMatrixField;
import dev.gecode.iris.build.RecordField;
import dev.gecode.iris.build.Scalar;
import dev.gecode.iris.build.ValueKind;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/**
 * Reads Taillard's flow shop and job shop instances. A file holds several instances, each keyed by
 * its (time) seed, and the label line before the counts tells the two kinds apart. Only a job shop
 * has a machine seed and machine orders, and the two kinds store durations transposed.
 */
public final class BuildTaillard {
  public static final RecordField<Value.VariantValue> shop = variantField("shop");

  // Both kinds have these fields, so one handle reads either.
  public static final IntField<Long> jobs = intField("shop.jobs");
  public static final IntField<Long> machines = intField("shop.machines");
  public static final IntField<Long> seed = intField("shop.seed");
  public static final IntField<Long> upper = intField("shop.upper");
  public static final IntField<Long> lower = intField("shop.lower");

  public static final IntMatrixField<Value.@Nullable MatrixValue> durationByMachine =
      optional(intMatrixField("shop.duration_by_machine"));

  public static final IntField<@Nullable Long> machineSeed =
      optional(intField("shop.machine_seed"));
  public static final IntMatrixField<Value.@Nullable MatrixValue> durationByJob =
      optional(intMatrixField("shop.duration_by_job"));
  public static final IntMatrixField<Value.@Nullable MatrixValue> order =
      optional(intMatrixField("shop.order"));

  private static final String FLOW_SHOP =
      "number of jobs, number of machines, initial seed, upper bound and lower bound :";
  private static final String JOB_SHOP =
      "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound";

  public static final Spec spec = spec(BuildTaillard::taillard);

  private BuildTaillard() {}

  static void taillard() {
    var count = defineType("Count", atLeast(1));
    instances(
        key(seed),
        () -> {
          read(
              shop,
              choice(() -> {
                whenLine(FLOW_SHOP, "flow", () -> flowShop(count));
                whenLine(JOB_SHOP, "job", () -> jobShop(count));
              }));
          check(lower.le(upper), "bounds reversed");
        });
  }

  private static void flowShop(Scalar<ValueKind.Int> count) {
    readLine(
        "{} {} {} {} {}",
        capture(jobs, count),
        capture(machines, count),
        capture(seed, intType()),
        capture(upper, intType()),
        capture(lower, intType()));
    readLine("processing times :");
    read(durationByMachine, matrix(machines, jobs, atLeast(0)).strict());
  }

  private static void jobShop(Scalar<ValueKind.Int> count) {
    readLine(
        "{} {} {} {} {} {}",
        capture(jobs, count),
        capture(machines, count),
        capture(seed, intType()),
        capture(machineSeed, intType()),
        capture(upper, intType()),
        capture(lower, intType()));
    readLine("Times");
    read(durationByJob, matrix(jobs, machines, atLeast(0)).strict());
    readLine("Machines");
    // The file numbers the machines from 1, and the data from 0.
    read(order, matrix(jobs, machines, range(1, machines).subtract(1)).strict());
    check(over(order).all(row -> distinct(row)), "machine repeated");
  }

  public static void main(String[] args) {
    // A seed is an int key. Selector.index(1) selects the same, second, instance.
    Path flowShops = Path.of("formats/taillard/cases/flow-shop-second/input.txt");
    Data second = spec.read(flowShops, Selector.key(5678));
    Data jobShop = spec.read(Path.of("formats/taillard/cases/job-shop/input.txt"));
    for (Data data : List.of(second, jobShop)) {
      System.out.printf(
          "%s shop %d: %d jobs on %d machines, bounds %d..%d%n",
          data.get(shop).tag(),
          data.get(seed),
          data.get(jobs),
          data.get(machines),
          data.get(lower),
          data.get(upper));
      System.out.println(
          "  machine seed " + Objects.requireNonNullElse(data.get(machineSeed), "absent"));
      print("durations by machine", data.get(durationByMachine));
      print("durations by job", data.get(durationByJob));
      print("machine order", data.get(order));
    }

    System.out.println("catalog");
    Path catalog = Path.of("formats/taillard/cases/job-shop-catalog/input.txt");
    for (CatalogEntry entry : spec.catalog(catalog)) {
      IrisError rejection = entry.rejection();
      System.out.printf(
          "  %d seed %s: %s%n",
          entry.index(), entry.key(), rejection == null ? "ok" : rejection.message());
    }
  }

  private static void print(String name, Value.@Nullable MatrixValue matrix) {
    if (matrix == null) {
      System.out.println("  " + name + " absent");
      return;
    }
    System.out.println("  " + name);
    for (int i = 0; i < matrix.rows(); i++) {
      System.out.println("    " + Arrays.toString(matrix.row(i).toLongArray()));
    }
  }
}
