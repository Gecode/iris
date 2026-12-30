package examples

import dev.gecode.iris.Data
import dev.gecode.iris.Spec
import dev.gecode.iris.Value.RecordValue
import dev.gecode.iris.build.Scalar
import dev.gecode.iris.build.ValueKind
import dev.gecode.iris.kotlin.asBigInteger
import dev.gecode.iris.kotlin.asBoolean
import dev.gecode.iris.kotlin.asVariant
import dev.gecode.iris.kotlin.build.*
import dev.gecode.iris.kotlin.get
import dev.gecode.iris.kotlin.tagAs
import dev.gecode.iris.kotlin.toLongArray
import java.math.BigInteger
import kotlin.io.path.Path

private val formula = variantField("formula")

// Both forms have clauses with literals, so these handles read either.
private val clauses = record1("formula.clauses")
private val literals = int2("formula.clauses.literals")

// The legacy form, absent from the current one.
private val vars = optional(intField("formula.vars"))
private val n = optional(intField("formula.n"))
private val top = optional(bigintField("formula.top"))
private val weight = optionalBigint1("formula.clauses.weight")
private val hard = optionalBool1("formula.clauses.hard")

// The current form, where a hard clause has no weight.
private val cost = optionalVariant1("formula.clauses.cost")
private val softWeight = optionalBigint1("formula.clauses.cost.weight")

/** A weight stays below 2^63, and the weights of a formula together below 2^64 - 1. */
private val WEIGHT_BOUND = BigInteger.TWO.pow(63)
private val TOTAL_BOUND = BigInteger.TWO.pow(64) - BigInteger.ONE

/**
 * Reads weighted CNF files for MaxSAT, in both forms of the MaxSAT Evaluations: the legacy form,
 * with a `p wcnf` line whose top weight marks the hard clauses, and the current form, which marks a
 * hard clause with `h`. The tag of `formula` names the form. Weights and their sums are exact
 * integers of any size.
 */
val wcnf: Spec = irisSpec {
    comment("c")
    val weights = defineType("Weight", bigintAtLeast(1).below(WEIGHT_BOUND))
    read(formula, choice()) {
        whenToken("p", "legacy") { legacy(weights) }
        otherwise("current") { current(weights) }
    }
}

private fun StatementScope.legacy(weights: Scalar<ValueKind.BigInt>) {
    expect("wcnf")
    read(vars, atLeast(0))
    read(n, atLeast(0))
    read(top, bigintAtLeast(1))
    read(clauses, array(n)) {
        read(weight, weights)
        read(literals, arrayUntil(0, -vars..vars))
        compute(hard, weight eq top)
        check(weight le top, "weight above top")
    }
    val soft = over(clauses).filter { !it[hard] }
    check(soft.sum { it[weight] } lt top, "soft weights reach top")
    check(sum(weight) lt TOTAL_BOUND, "total weight too large")
}

private fun StatementScope.current(weights: Scalar<ValueKind.BigInt>) {
    read(clauses, openArray()) {
        read(cost, choice()) {
            whenToken("h", "hard") {}
            otherwise("soft") { read(softWeight, weights) }
        }
        read(literals, arrayUntil(0, int()))
    }
    val soft = over(clauses).filter { it[cost] isTag "soft" }
    check(soft.sum { it[cost][softWeight] } lt TOTAL_BOUND, "total weight too large")
}

private enum class Form {
    LEGACY,
    CURRENT,
}

private enum class Cost {
    HARD,
    SOFT,
}

fun main() {
    printFormula(wcnf.read(Path("formats/wcnf/cases/top-beyond-64-bits/input.txt")))
    printFormula(wcnf.read(Path("formats/wcnf/cases/hard-and-soft/input.txt")))
}

private fun printFormula(data: Data) {
    println("${data[formula].tag()} form, top ${data[top] ?: "absent"}")
    val form = data[formula].tagAs<Form>()
    for (clause in data[clauses]) {
        println("  ${label(form, clause)} ${clause["literals"].toLongArray().contentToString()}")
    }
}

/** Whether a clause is hard, and its exact weight. A hard clause of the current form has none. */
private fun label(form: Form, clause: RecordValue): String =
    when (form) {
        Form.LEGACY -> {
            val kind = if (clause["hard"].asBoolean()) "hard" else "soft"
            "$kind ${clause["weight"].asBigInteger()}"
        }
        Form.CURRENT ->
            when (clause["cost"].asVariant().tagAs<Cost>()) {
                Cost.HARD -> "hard"
                Cost.SOFT -> "soft ${clause["cost"]["weight"].asBigInteger()}"
            }
    }
