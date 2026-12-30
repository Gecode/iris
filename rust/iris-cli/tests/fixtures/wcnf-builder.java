import static dev.gecode.iris.build.Iris.*;

import dev.gecode.iris.Value;
import dev.gecode.iris.build.BigIntField;
import dev.gecode.iris.build.BoolField;
import dev.gecode.iris.build.Builder;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.RecordField;
import dev.gecode.iris.build.Scalar;
import dev.gecode.iris.build.ValueKind;
import java.math.BigInteger;
import java.util.List;
import org.jspecify.annotations.Nullable;

final class SpecBuilder {
  static final RecordField<Value.VariantValue> formula = variantField("formula");
  static final IntField<@Nullable Long> formulaVars = optional(intField("formula.vars"));
  static final IntField<@Nullable Long> formulaN = optional(intField("formula.n"));
  static final BigIntField<@Nullable BigInteger> formulaTop = optional(bigintField("formula.top"));
  static final RecordField<List<Value.RecordValue>> formulaClauses = record1("formula.clauses");
  static final BigIntField<@Nullable List<@Nullable BigInteger>> formulaClausesWeight =
      optionalBigint1("formula.clauses.weight");
  static final IntField<List<long[]>> formulaClausesLiterals = int2("formula.clauses.literals");
  static final BoolField<@Nullable List<@Nullable Boolean>> formulaClausesHard =
      optionalBool1("formula.clauses.hard");
  static final RecordField<@Nullable List<Value.@Nullable VariantValue>> formulaClausesCost =
      optionalVariant1("formula.clauses.cost");
  static final BigIntField<@Nullable List<@Nullable BigInteger>> formulaClausesCostWeight =
      optionalBigint1("formula.clauses.cost.weight");

  private SpecBuilder() {}

  static Builder specBuilder() {
    return builder(SpecBuilder::body);
  }

  private static void body() {
    comment("c");
    var weight =
        defineType("Weight", bigintAtLeast(1).below(new BigInteger("9223372036854775808")));
    read(
        formula,
        choice(() -> {
          when(
              "p",
              "legacy",
              () -> {
                expect("wcnf");
                read(formulaVars, atLeast(0));
                read(formulaN, atLeast(0));
                read(formulaTop, bigintAtLeast(1));
                read(
                    formulaClauses,
                    array(
                        formulaN,
                        block(() -> {
                          read(formulaClausesWeight, weight);
                          read(
                              formulaClausesLiterals,
                              arrayUntil(0, range(formulaVars.neg(), formulaVars)));
                          compute(formulaClausesHard, formulaClausesWeight.eq(formulaTop));
                          check(formulaClausesWeight.le(formulaTop), "weight above top");
                        })));
                check(
                    over(formulaClauses)
                        .filter(c -> c.get(formulaClausesHard).not())
                        .sum(c -> c.get(formulaClausesWeight))
                        .lt(formulaTop),
                    "soft weights reach top");
                check(
                    sum(formulaClausesWeight).lt(new BigInteger("18446744073709551615")),
                    "total weight too large");
              });
          otherwise(
              "current",
              () -> {
                read(
                    formulaClauses,
                    openArray(
                        block(() -> {
                          read(formulaClausesCost, choice(() -> costBody(weight)));
                          read(formulaClausesLiterals, arrayUntil(0, intType()));
                        })));
                check(
                    over(formulaClauses)
                        .filter(c -> c.get(formulaClausesCost).is("soft"))
                        .sum(c -> c.get(formulaClausesCost).get(formulaClausesCostWeight))
                        .lt(new BigInteger("18446744073709551615")),
                    "total weight too large");
              });
        }));
  }

  private static void costBody(Scalar<ValueKind.BigInt> weight) {
    when("h", "hard", () -> {});
    otherwise(
        "soft",
        () -> {
          read(formulaClausesCostWeight, weight);
        });
  }

  public static void main(String[] args) {
    System.out.print(specBuilder().source());
  }
}
