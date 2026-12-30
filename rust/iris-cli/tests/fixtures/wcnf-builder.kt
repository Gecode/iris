import dev.gecode.iris.build.Builder
import dev.gecode.iris.build.Scalar
import dev.gecode.iris.build.ValueKind
import dev.gecode.iris.kotlin.build.ChoiceScope
import dev.gecode.iris.kotlin.build.array
import dev.gecode.iris.kotlin.build.arrayUntil
import dev.gecode.iris.kotlin.build.atLeast
import dev.gecode.iris.kotlin.build.bigintAtLeast
import dev.gecode.iris.kotlin.build.bigintField
import dev.gecode.iris.kotlin.build.choice
import dev.gecode.iris.kotlin.build.eq
import dev.gecode.iris.kotlin.build.int
import dev.gecode.iris.kotlin.build.int2
import dev.gecode.iris.kotlin.build.intField
import dev.gecode.iris.kotlin.build.irisBuilder
import dev.gecode.iris.kotlin.build.isTag
import dev.gecode.iris.kotlin.build.le
import dev.gecode.iris.kotlin.build.lt
import dev.gecode.iris.kotlin.build.openArray
import dev.gecode.iris.kotlin.build.optional
import dev.gecode.iris.kotlin.build.optionalBigint1
import dev.gecode.iris.kotlin.build.optionalBool1
import dev.gecode.iris.kotlin.build.optionalVariant1
import dev.gecode.iris.kotlin.build.over
import dev.gecode.iris.kotlin.build.rangeTo
import dev.gecode.iris.kotlin.build.record1
import dev.gecode.iris.kotlin.build.sum
import dev.gecode.iris.kotlin.build.unaryMinus
import dev.gecode.iris.kotlin.build.variantField
import java.math.BigInteger

private val formula = variantField("formula")
private val formulaVars = optional(intField("formula.vars"))
private val formulaN = optional(intField("formula.n"))
private val formulaTop = optional(bigintField("formula.top"))
private val formulaClauses = record1("formula.clauses")
private val formulaClausesWeight = optionalBigint1("formula.clauses.weight")
private val formulaClausesLiterals = int2("formula.clauses.literals")
private val formulaClausesHard = optionalBool1("formula.clauses.hard")
private val formulaClausesCost = optionalVariant1("formula.clauses.cost")
private val formulaClausesCostWeight = optionalBigint1("formula.clauses.cost.weight")

fun specBuilder(): Builder = irisBuilder {
    comment("c")
    val weight = defineType("Weight", bigintAtLeast(1).below(BigInteger("9223372036854775808")))
    read(formula, choice()) {
        whenToken("p", "legacy") {
            expect("wcnf")
            read(formulaVars, atLeast(0))
            read(formulaN, atLeast(0))
            read(formulaTop, bigintAtLeast(1))
            read(formulaClauses, array(formulaN)) {
                read(formulaClausesWeight, weight)
                read(formulaClausesLiterals, arrayUntil(0, -formulaVars..formulaVars))
                compute(formulaClausesHard, formulaClausesWeight eq formulaTop)
                check(formulaClausesWeight le formulaTop, "weight above top")
            }
            check(
                over(formulaClauses)
                    .filter { c -> !c[formulaClausesHard] }
                    .sum { c -> c[formulaClausesWeight] } lt formulaTop,
                "soft weights reach top",
            )
            check(
                sum(formulaClausesWeight) lt BigInteger("18446744073709551615"),
                "total weight too large",
            )
        }
        otherwise("current") {
            read(formulaClauses, openArray()) {
                read(formulaClausesCost, choice()) { costBody(weight) }
                read(formulaClausesLiterals, arrayUntil(0, int()))
            }
            check(
                over(formulaClauses)
                    .filter { c -> c[formulaClausesCost] isTag "soft" }
                    .sum { c -> c[formulaClausesCost][formulaClausesCostWeight] } lt
                    BigInteger("18446744073709551615"),
                "total weight too large",
            )
        }
    }
}

private fun ChoiceScope.costBody(weight: Scalar<ValueKind.BigInt>) {
    whenToken("h", "hard") {}
    otherwise("soft") {
        read(formulaClausesCostWeight, weight)
    }
}

fun main() {
    print(specBuilder().source())
}
