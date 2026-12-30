package client.kotlin

import client.kotlin.views.Qaplib
import client.kotlin.views.Wcnf
import dev.gecode.iris.Data
import dev.gecode.iris.Value
import dev.gecode.iris.kotlin.asBigInteger
import dev.gecode.iris.kotlin.asLong
import dev.gecode.iris.kotlin.asMatrix
import dev.gecode.iris.kotlin.asSequence
import dev.gecode.iris.kotlin.asVariant
import dev.gecode.iris.kotlin.component1
import dev.gecode.iris.kotlin.component2
import dev.gecode.iris.kotlin.get
import dev.gecode.iris.kotlin.getValue
import dev.gecode.iris.kotlin.orNull
import dev.gecode.iris.kotlin.project
import dev.gecode.iris.kotlin.tagAs
import dev.gecode.iris.kotlin.toBigIntegerArray
import dev.gecode.iris.kotlin.toIntArray
import dev.gecode.iris.kotlin.toLongArray
import java.math.BigInteger

/** Matrices with their shape, and WCNF: a choice, exact big integers and absent fields. */
class Formats(private val files: Files) {
    private enum class Form {
        LEGACY,
        CURRENT,
    }

    private enum class Cost {
        HARD,
        SOFT,
    }

    private val heavy = BigInteger.valueOf(Long.MAX_VALUE)
    private val beyond = BigInteger.TWO.pow(64) - BigInteger.ONE

    fun check() {
        matrices()
        legacy()
        current()
    }

    private fun matrices() {
        // The first row goes on over two lines.
        val input = "3\n0 1\n2\n1 0 1\n2 1 0\n0 5 6\n5 0 7\n6 7 0\n"
        val data = files.spec("qaplib.iris").read(input, "three.dat")
        val flows: Value.MatrixValue = data[Qaplib.a]
        equal(3 to 3L, flows.rows() to flows.columns(), "the shape")
        equal(2L, flows.getLong(0, 2), "a cell")
        equal(longArrayOf(1, 0, 1), flows.row(1).toLongArray(), "a row")
        equal(longArrayOf(0, 1, 2, 1, 0, 1, 2, 1, 0), flows.toLongArray(), "the cells by rows")
        val b: Value.MatrixValue by data
        equal(3 to 3L, b.rows() to b.columns(), "the shape through a property")
        equal(intArrayOf(0, 5, 6, 5, 0, 7, 6, 7, 0), b.toIntArray(), "narrowed")
        equal(7L, data["b"][1, 2].asLong(), "a cell by its indices")
        equal(
            listOf(11, 12, 13),
            data["b"].asSequence().map { it.toIntArray().sum() }.toList(),
            "sums",
        )
        equal(flows.toString(), data["a"].asMatrix().toString(), "a matrix by its name")
        sameByName(data, QAPLIB)
    }

    private fun read(input: String): Data = files.spec("wcnf.iris").read(input, "in.wcnf")

    private fun legacy() {
        val data = read("p wcnf 2 2 $beyond\n$heavy -1 0\n$heavy -2 0\n")
        val top: BigInteger? = data[Wcnf.formulaTop]
        val variables: Long? = data[Wcnf.formulaVars]
        val weights: List<BigInteger?>? = data[Wcnf.formulaClausesWeight]
        equal(BigInteger("18446744073709551615"), top, "a weight beyond 64 bits")
        equal(2L, variables, "a field of one arm")
        equal(listOf(heavy, heavy), weights, "the exact weights")
        equal(listOf(false, false), data[Wcnf.formulaClausesHard], "a computed field")
        equal(longArrayOf(-2), data[Wcnf.formulaClausesLiterals][1], "a field of both arms")
        // What only the other arm has is absent for each clause.
        equal(listOf(null, null), data[Wcnf.formulaClausesCost], "the other arm's field")
        equal(listOf(null, null), data[Wcnf.formulaClausesCostWeight], "and below it")

        val formula: Value.VariantValue by data
        equal(Form.LEGACY, formula.tagAs<Form>(), "the arm")
        val exact: Array<BigInteger> = formula["clauses"].project("weight").toBigIntegerArray()
        equal(arrayOf(heavy, heavy), exact, "the projected weights")
        val byArm: BigInteger = formula["top"].asBigInteger()
        equal(top, byArm, "a field of the arm")
        sameByName(data, WCNF)
    }

    private fun current() {
        val data = read("h 1 -2 0\n$heavy 2 0\n")
        equal(null, data[Wcnf.formulaTop], "a field that this arm lacks")
        equal(listOf(null, heavy), data[Wcnf.formulaClausesCostWeight], "the soft weights")
        val costs: List<Value.VariantValue?>? = data[Wcnf.formulaClausesCost]
        equal(listOf("hard", "soft"), costs?.map { it?.tag() }, "the kinds of the clauses")

        val (tag, arm) = data["formula"].asVariant()
        equal("current", tag, "the form")
        equal(listOf("clauses"), arm.names(), "the fields of the arm")
        val soft =
            arm["clauses"].asSequence().sumOf { clause ->
                val cost: Value.VariantValue by clause
                when (cost.tagAs<Cost>()) {
                    Cost.HARD -> BigInteger.ZERO
                    Cost.SOFT -> {
                        val weight: BigInteger by cost
                        weight
                    }
                }
            }
        equal(heavy, soft, "the sum of the soft weights")
        thrown<IllegalArgumentException> { data["formula"]["top"].orNull() }
        sameByName(data, WCNF)
    }
}
