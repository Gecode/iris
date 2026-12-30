package examples;

import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Data;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import dev.gecode.iris.build.BigIntField;
import dev.gecode.iris.build.BoolField;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.RecordField;
import dev.gecode.iris.build.Scalar;
import dev.gecode.iris.build.ValueKind;
import java.math.BigInteger;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/**
 * Reads weighted CNF files for MaxSAT, in both forms of the MaxSAT Evaluations: the legacy form,
 * with a {@code p wcnf} line whose top weight marks the hard clauses, and the current form, which
 * marks a hard clause with {@code h}. The tag of {@code formula} names the form. Weights and their
 * sums are exact integers of any size.
 */
public final class BuildWcnf {
  public static final RecordField<Value.VariantValue> formula = variantField("formula");

  // Both forms have clauses with literals, so these handles read either.
  public static final RecordField<List<Value.RecordValue>> clauses = record1("formula.clauses");
  public static final IntField<List<long[]>> literals = int2("formula.clauses.literals");

  // The legacy form, absent from the current one.
  public static final IntField<@Nullable Long> vars = optional(intField("formula.vars"));
  public static final IntField<@Nullable Long> n = optional(intField("formula.n"));
  public static final BigIntField<@Nullable BigInteger> top = optional(bigintField("formula.top"));
  public static final BigIntField<@Nullable List<@Nullable BigInteger>> weight =
      optionalBigint1("formula.clauses.weight");
  public static final BoolField<@Nullable List<@Nullable Boolean>> hard =
      optionalBool1("formula.clauses.hard");

  // The current form, where a hard clause has no weight.
  public static final RecordField<@Nullable List<Value.@Nullable VariantValue>> cost =
      optionalVariant1("formula.clauses.cost");
  public static final BigIntField<@Nullable List<@Nullable BigInteger>> softWeight =
      optionalBigint1("formula.clauses.cost.weight");

  /** A weight stays below 2^63, and the weights of a formula together below 2^64 - 1. */
  private static final BigInteger WEIGHT_BOUND = BigInteger.TWO.pow(63);

  private static final BigInteger TOTAL_BOUND = BigInteger.TWO.pow(64).subtract(BigInteger.ONE);

  public static final Spec spec = spec(BuildWcnf::wcnf);

  private BuildWcnf() {}

  static void wcnf() {
    comment("c");
    var weights = defineType("Weight", bigintAtLeast(1).below(WEIGHT_BOUND));
    read(
        formula,
        choice(() -> {
          when("p", "legacy", () -> legacy(weights));
          otherwise("current", () -> current(weights));
        }));
  }

  private static void legacy(Scalar<ValueKind.BigInt> weights) {
    expect("wcnf");
    read(vars, atLeast(0));
    read(n, atLeast(0));
    read(top, bigintAtLeast(1));
    read(
        clauses,
        array(
            n,
            block(() -> {
              read(weight, weights);
              read(literals, arrayUntil(0, range(vars.neg(), vars)));
              compute(hard, weight.eq(top));
              check(weight.le(top), "weight above top");
            })));
    var soft = over(clauses).filter(clause -> clause.get(hard).not());
    check(soft.sum(clause -> clause.get(weight)).lt(top), "soft weights reach top");
    check(sum(weight).lt(TOTAL_BOUND), "total weight too large");
  }

  private static void current(Scalar<ValueKind.BigInt> weights) {
    read(
        clauses,
        openArray(
            block(() -> {
              read(
                  cost,
                  choice(() -> {
                    when("h", "hard", () -> {});
                    otherwise("soft", () -> read(softWeight, weights));
                  }));
              read(literals, arrayUntil(0, intType()));
            })));
    var soft = over(clauses).filter(clause -> clause.get(cost).is("soft"));
    check(
        soft.sum(clause -> clause.get(cost).get(softWeight)).lt(TOTAL_BOUND),
        "total weight too large");
  }

  public static void main(String[] args) {
    print(spec.read(Path.of("formats/wcnf/cases/top-beyond-64-bits/input.txt")));
    print(spec.read(Path.of("formats/wcnf/cases/hard-and-soft/input.txt")));
  }

  private static void print(Data data) {
    System.out.printf(
        "%s form, top %s%n",
        data.get(formula).tag(), Objects.requireNonNullElse(data.get(top), "absent"));
    for (Value.RecordValue clause : data.get(clauses)) {
      System.out.println(
          "  " + label(clause) + " " + Arrays.toString(clause.getArray("literals").toLongArray()));
    }
  }

  /** Whether a clause is hard, and its exact weight. A hard clause of the current form has none. */
  private static String label(Value.RecordValue clause) {
    if (clause.names().contains("weight")) {
      String kind = clause.getBoolean("hard") ? "hard" : "soft";
      return kind + " " + clause.getBigInteger("weight");
    }
    Value.VariantValue cost = clause.getVariant("cost");
    return switch (cost.tag()) {
      case "soft" -> "soft " + cost.record().getBigInteger("weight");
      default -> cost.tag();
    };
  }
}
