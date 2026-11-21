package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Data;
import dev.gecode.iris.Params;
import dev.gecode.iris.Spec;
import dev.gecode.iris.build.Gecode;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.StringField;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/**
 * A weighted CNF reader for MaxSAT: one row of literals per clause, and whether each clause is
 * hard. The parameter {@code variant} selects the file format of the MaxSAT Evaluations.
 */
public final class BuildWcnf {
  // Both variants define these; an exhaustive if/else does not make them required.
  public static final IntField<@Nullable List<long[]>> clause = int2("clause").optional();
  public static final IntField<long @Nullable []> hard = int1("hard").optional();
  public static final IntField<long @Nullable []> weight = int1("weight").optional();

  private static final StringField<String> variant = string0("variant");
  private static final StringField<@Nullable List<String>> weightText =
      string1("weight_text").optional();
  private static final IntField<@Nullable Long> vars = int0("vars").optional();
  private static final IntField<@Nullable Long> clauses = int0("clauses").optional();
  private static final IntField<@Nullable Long> top = int0("top").optional();

  public static final Spec spec =
      spec(
          "wcnf",
          () -> {
            comment("c");
            // The MaxSAT Evaluations use two variants: since 2022 a hard clause starts with "h"
            // and there is no p line; until 2021 a "p wcnf" line gives top, the weight of a hard
            // clause.
            param(variant, lit("2022"));
            ifThen(
                variant.eq("2022"),
                () ->
                    repeatUntilEof(() -> {
                      // "h" or a soft clause's weight, which 0.1 cannot check
                      read(weightText, word());
                      list(clause, range(Gecode.intMax.neg()).to(Gecode.intMax).until(0));
                      let(hard, weightText.eq("h"));
                    }));
            otherwise(() -> {
              check(variant.eq("2021"), "variant must be 2022 or 2021");
              line(
                  "p wcnf ",
                  capture(vars, range(0).to(Gecode.intMax)),
                  " ",
                  capture(clauses, atLeast(0)),
                  " ",
                  capture(top, atLeast(1)));
              repeat(
                  clauses,
                  () -> {
                    read(weight, range(1).to(top));
                    list(clause, range(vars.neg()).to(vars).until(0));
                    let(hard, weight.eq(top));
                  });
              check(
                  sum(over(weight).named("w"), w -> w.lt(top).times(w)).lt(top),
                  "top must exceed the sum of the soft weights");
            });
          });

  private BuildWcnf() {}

  public static void main(String[] args) {
    printClauses("hard-and-soft", "2022");
    printClauses("p-line-top", "2021");
  }

  /** Reads the case {@code example} as the variant {@code chosenVariant} and prints its clauses. */
  private static void printClauses(String example, String chosenVariant) {
    Data data =
        spec.read(
            Path.of("formats/wcnf/cases/" + example + "/input.txt"),
            Params.of("variant", chosenVariant));
    System.out.println("variant " + chosenVariant + ":");
    // Both variants read the clauses and whether each is hard.
    List<long[]> literals = Objects.requireNonNull(data.get(clause));
    long[] hardness = Objects.requireNonNull(data.get(hard));
    for (int c = 0; c < literals.size(); c++) {
      System.out.printf(
          "  %s %s%n", hardness[c] != 0 ? "hard" : "soft", Arrays.toString(literals.get(c)));
    }
    long[] weights = data.get(weight);
    if (weights != null) {
      System.out.println("  weights " + Arrays.toString(weights));
    }
  }
}
