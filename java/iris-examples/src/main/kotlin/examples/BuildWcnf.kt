package examples

import dev.gecode.iris.Params
import dev.gecode.iris.build.Gecode
import dev.gecode.iris.build.IntField
import dev.gecode.iris.kotlin.build.IrisSpec
import dev.gecode.iris.kotlin.build.atLeast
import dev.gecode.iris.kotlin.build.eq
import dev.gecode.iris.kotlin.build.int1
import dev.gecode.iris.kotlin.build.int2
import dev.gecode.iris.kotlin.build.irisSpec
import dev.gecode.iris.kotlin.build.lit
import dev.gecode.iris.kotlin.build.lt
import dev.gecode.iris.kotlin.build.over
import dev.gecode.iris.kotlin.build.rangeTo
import dev.gecode.iris.kotlin.build.sum
import dev.gecode.iris.kotlin.build.unaryMinus
import dev.gecode.iris.kotlin.build.word
import java.nio.file.Path

/** The literal that ends a clause. */
private const val END_OF_CLAUSE = 0L

/** The handles of a weighted CNF formula. */
class WeightedCnf(
    val clause: IntField<List<LongArray>?>,
    val hard: IntField<LongArray?>,
    val weight: IntField<LongArray?>,
)

/**
 * A weighted CNF reader for MaxSAT: one row of literals per clause, and whether each clause is
 * hard. The parameter `variant` selects the file format of the MaxSAT Evaluations.
 */
val wcnf: IrisSpec<WeightedCnf> =
    irisSpec("wcnf") {
        comment("c")
        // The MaxSAT Evaluations use two variants: since 2022 a hard clause starts with "h" and
        // there is no p line; until 2021 a "p wcnf" line gives top, the weight of a hard clause.
        val variant = param("variant", lit("2022"))
        // Both variants define these; an exhaustive if/else does not make them required.
        val clause = int2("clause").optional()
        val hard = int1("hard").optional()
        ifThen(variant eq "2022") {
            repeatUntilEof {
                // "h" or a soft clause's weight, which 0.1 cannot check
                val weightText = read("weight_text", word())
                list(clause, (-Gecode.intMax..Gecode.intMax).until(END_OF_CLAUSE))
                let(hard, weightText eq "h")
            }
        }
        val weight = otherwise {
            check(variant eq "2021", "variant must be 2022 or 2021")
            val vars by capture(0..Gecode.intMax)
            val clauses by capture(atLeast(0))
            val top by capture(atLeast(1))
            line("p wcnf ", vars, " ", clauses, " ", top)
            val weight =
                repeat(clauses) {
                    val weight = read("weight", 1..top)
                    list(clause, (-vars..vars).until(END_OF_CLAUSE))
                    let(hard, weight eq top)
                    weight
                }
            check(
                sum(over(weight).named("w")) { (it lt top) * it } lt top,
                "top must exceed the sum of the soft weights",
            )
            weight
        }
        WeightedCnf(clause, hard, weight)
    }

fun main() {
    val (spec, cnf) = wcnf
    for ((example, variant) in listOf("hard-and-soft" to "2022", "p-line-top" to "2021")) {
        val data =
            spec.read(
                Path.of("formats/wcnf/cases/$example/input.txt"),
                Params.of("variant", variant),
            )
        println("variant $variant:")
        // Both variants read the clauses and whether each is hard.
        val hard = checkNotNull(data[cnf.hard])
        for ((c, literals) in checkNotNull(data[cnf.clause]).withIndex()) {
            println("  ${if (hard[c] != 0L) "hard" else "soft"} ${literals.contentToString()}")
        }
        data[cnf.weight]?.let { println("  weights ${it.contentToString()}") }
    }
}
