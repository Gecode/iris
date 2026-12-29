package dev.gecode.iris.kotlin

import dev.gecode.iris.Data
import dev.gecode.iris.PathElement
import dev.gecode.iris.Selector
import dev.gecode.iris.Spec
import dev.gecode.iris.Value
import dev.gecode.iris.consumer.BinPacking
import dev.gecode.iris.consumer.Colouring
import dev.gecode.iris.consumer.Taillard
import dev.gecode.iris.consumer.Wcnf
import java.math.BigDecimal
import java.math.BigInteger
import java.nio.file.Path
import kotlin.io.path.Path
import kotlin.io.path.readBytes
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

/**
 * Reads four readers of the format library as a Kotlin application would, and compares what it
 * builds with what the Java consumer builds from the same data.
 */
class FormatsTest {
    private val formats = Path(System.getProperty("iris.repository")).resolve("formats")

    private fun reader(format: String): Spec =
        Spec.parse(formats.resolve("$format/$format.iris").readBytes(), "$format.iris")

    private fun input(format: String, case: String): Path =
        formats.resolve("$format/cases/$case/input.txt")

    private enum class Formula {
        LEGACY,
        CURRENT,
    }

    private enum class Cost {
        HARD,
        SOFT,
    }

    private fun wcnfOf(data: Data): Wcnf {
        val formula = data["formula"].asVariant()
        val hard = mutableListOf<List<Long>>()
        val soft = mutableListOf<Wcnf.Soft>()
        for (clause in formula["clauses"].asSequence()) {
            val literals = clause["literals"].toLongArray().toList()
            val cost: Value? =
                when (formula.tagAs<Formula>()) {
                    Formula.LEGACY -> clause.takeUnless { it["hard"].asBoolean() }
                    Formula.CURRENT -> {
                        val cost = clause["cost"].asVariant()
                        when (cost.tagAs<Cost>()) {
                            Cost.HARD -> null
                            Cost.SOFT -> cost
                        }
                    }
                }
            if (cost == null) hard += literals
            else soft += Wcnf.Soft(cost["weight"].asBigInteger(), literals)
        }
        return Wcnf(hard, soft)
    }

    @Test
    fun readsBothFormsOfWcnf() {
        val spec = reader("wcnf")
        for (case in listOf("hard-and-soft", "p-line-top", "top-beyond-64-bits")) {
            val data = spec.read(input("wcnf", case))
            assertEquals(Wcnf.of(data), wcnfOf(data), case)
        }
        val wide = wcnfOf(spec.read(input("wcnf", "top-beyond-64-bits")))
        assertEquals(BigInteger("18446744073709551614"), wide.soft().sumOf { it.weight() })
    }

    private enum class Shop {
        FLOW,
        JOB,
    }

    /** Copies an instance whose steps are given job by job, or machine by machine transposed. */
    private fun taillardOf(data: Data): Taillard {
        val shop = data["shop"].asVariant()
        val seed: Long by shop
        val lower: Long by shop
        val upper: Long by shop
        fun rows(name: String): List<List<Long>> =
            shop[name].asSequence().map { it.toLongArray().toList() }.toList()
        return when (shop.tagAs<Shop>()) {
            Shop.JOB -> Taillard(seed, lower, upper, rows("duration_by_job"), rows("order"))
            Shop.FLOW -> {
                val times = shop["duration_by_machine"].asMatrix()
                val jobs = 0..<times.columns().toInt()
                val machines = 0..<times.rows()
                Taillard(
                    seed,
                    lower,
                    upper,
                    jobs.map { job -> machines.map { times.getLong(it, job) } },
                    jobs.map { machines.map(Int::toLong) },
                )
            }
        }
    }

    @Test
    fun readsBothKindsOfTaillardShops() {
        val spec = reader("taillard")
        val job = spec.read(input("taillard", "job-shop-catalog"), Selector.key(1111))
        assertEquals(Taillard.of(job), taillardOf(job))
        assertEquals(listOf(listOf(3L, 4L), listOf(5L, 2L)), taillardOf(job).durations())
        val flow = spec.read(input("taillard", "flow-shop-second"), Selector.index(1))
        assertEquals(Taillard.of(flow), taillardOf(flow))
    }

    @Test
    fun listsTheRejectionsOfATaillardFile() {
        val catalog = reader("taillard").catalog(input("taillard", "job-shop-catalog"))
        val rejected = buildList {
            for ((index, key, rejection) in catalog) {
                val path = rejection?.path ?: continue
                add("$index $key ${rejection.code} ${PathElement.text(path)}")
            }
        }
        assertEquals(
            listOf(
                "1 3333 E_CHECK_FAILED shop.order[0][1]",
                "2 5555 E_CHECK_FAILED shop.lower",
            ),
            rejected,
        )
    }

    @Test
    fun readsBinPackingInItsUnits() {
        val data = reader("binpack").read(input("binpack", "triplets"), Selector.key("t6_00"))
        val name: String by data
        val capacity: Long by data
        val best = data["best_bins"].asLong()
        val sizes = data["sizes"].toLongArray()
        assertEquals(BinPacking.of(data), BinPacking(name, capacity, best, sizes.toList()))
        assertEquals(366L, sizes.first())
        val places = checkNotNull(data["sizes"].schema().decimalPlaces)
        assertEquals(BigDecimal("36.6"), BigDecimal.valueOf(sizes.first(), places))
    }

    @Test
    fun readsAColouringThroughProjections() {
        val data = reader("dimacs-col").read(input("dimacs-col", "both-directions-weights"))
        val nodes: Int by data
        val edges: Value.ArrayValue by data
        val pairs = edges.project("u").toLongArray().zip(edges.project("v").toLongArray())
        val weights = data["weights"].toIntArray()
        assertEquals(
            Colouring.of(data),
            Colouring(
                nodes.toLong(),
                pairs.map { (u, v) -> Colouring.Edge(u, v) },
                weights.map(Int::toLong),
            ),
        )
        assertArrayEquals(intArrayOf(2, 3, 1, 2), weights)
    }
}
