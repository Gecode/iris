package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.CatalogEntry;
import dev.gecode.iris.Data;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.Selector;
import dev.gecode.iris.Spec;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.StringField;
import java.math.BigDecimal;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.stream.Collectors;

/**
 * Reads OR-Library bin packing files. A file counts its problems, and each is an instance named by
 * its identifier, such as {@code u120_00}. Capacities and sizes are exact decimals, read as ints in
 * tenths.
 */
public final class BuildBinpack {
  public static final IntField<Long> problems = intField("problems");
  public static final StringField<String> name = stringField("name");
  public static final IntField<Long> capacity = intField("capacity");
  public static final IntField<Long> n = intField("n");
  public static final IntField<Long> bestBins = intField("best_bins");
  public static final IntField<long[]> sizes = int1("sizes");

  public static final Spec spec = spec(BuildBinpack::binpack);

  private BuildBinpack() {}

  static void binpack() {
    var count = defineType("Count", atLeast(1));
    var tenths = defineType("Tenths", decimal(1).gt(0));
    read(problems, line(count));
    instances(
        problems,
        key(name),
        () -> {
          read(name, line(word()));
          readLine(
              "{} {} {}", capture(capacity, tenths), capture(n, count), capture(bestBins, count));
          check(bestBins.le(n), "more bins than items");
          read(sizes, array(n, line(tenths)));
          check(over(sizes).all(size -> size.le(capacity)), "item does not fit");
          check(sum(sizes).le(bestBins.times(capacity)), "too much for the stated bins");
        });
  }

  public static void main(String[] args) {
    Path uniform = Path.of("formats/binpack/cases/uniform-by-name/input.txt");
    Path triplets = Path.of("formats/binpack/cases/triplets/input.txt");
    for (Data data : List.of(spec.read(uniform, Selector.key("u8_01")), spec.read(triplets))) {
      System.out.printf("%s: %d items%n", data.get(name), data.get(n));
      System.out.printf(
          "  capacity %s, at best %d bins%n", exact(data, capacity), data.get(bestBins));
      System.out.println(
          Arrays.stream(data.get(sizes))
              .mapToObj(size -> BigDecimal.valueOf(size, 1).toString())
              .collect(Collectors.joining(", ", "  sizes ", "")));
    }

    System.out.println("catalog");
    for (CatalogEntry entry : spec.catalog(Path.of("formats/binpack/cases/catalog/input.txt"))) {
      IrisError rejection = entry.rejection();
      System.out.printf(
          "  %d %s: %s%n",
          entry.index(), entry.key(), rejection == null ? "ok" : rejection.message());
    }
  }

  /** The exact decimal that a number of tenths stands for. */
  private static BigDecimal exact(Data data, IntField<Long> tenths) {
    return BigDecimal.valueOf(data.get(tenths), 1);
  }
}
