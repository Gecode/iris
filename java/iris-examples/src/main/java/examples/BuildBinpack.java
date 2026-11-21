package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Data;
import dev.gecode.iris.Params;
import dev.gecode.iris.Spec;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.NumField;
import dev.gecode.iris.build.StringField;
import java.nio.file.Path;
import java.util.List;

/**
 * An OR-Library bin packing reader. A file holds several problems, and each is an instance named by
 * its identifier, such as {@code u120_00}.
 */
public final class BuildBinpack {
  public static final StringField<String> name = string0("name");
  public static final NumField<Number> capacity = num0("capacity");
  public static final IntField<Long> nItems = int0("n_items");
  public static final IntField<Long> bestBins = int0("best_bins");
  public static final NumField<List<Number>> size = num1("size");

  private static final IntField<Long> problems = int0("problems");

  public static final Spec spec =
      spec(
          "binpack",
          () -> {
            // A file starts with the number of problems; each problem is an instance.
            line(capture(problems, atLeast(1)));
            instances(() -> {
              // The identifier, such as u120_00, is the instance's name.
              line(name);
              // The triplet files write the capacity and the sizes with one decimal, so both are
              // num: int in the uniform files and float in the triplet files.
              line(
                  capture(capacity, numType()),
                  " ",
                  capture(nItems, atLeast(1)),
                  " ",
                  capture(bestBins, range(1).to(nItems)));
              repeat(
                  nItems,
                  () -> {
                    line(capture(size, numType()));
                    check(
                        size.gt(0).and(size.le(capacity)),
                        "an item must be larger than 0 and fit in a bin");
                  });
            });
          });

  private BuildBinpack() {}

  public static void main(String[] args) {
    printProblem("uniform-by-name", Params.of("instance", "u8_01"));
    printProblem("triplets", Params.of());
  }

  /** Reads the case {@code example} and prints its problem. */
  private static void printProblem(String example, Params params) {
    Data data = spec.read(Path.of("formats/binpack/cases/" + example + "/input.txt"), params);
    System.out.printf("%s: %d items%n", data.get(name), data.get(nItems));
    System.out.printf("  capacity %s, at best %d bins%n", data.get(capacity), data.get(bestBins));
    System.out.println("  sizes " + data.get(size));
  }
}
