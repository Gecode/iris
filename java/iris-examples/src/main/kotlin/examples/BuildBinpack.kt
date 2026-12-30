package examples

import dev.gecode.iris.Selector
import dev.gecode.iris.Spec
import dev.gecode.iris.kotlin.build.*
import dev.gecode.iris.kotlin.component1
import dev.gecode.iris.kotlin.component2
import dev.gecode.iris.kotlin.component3
import dev.gecode.iris.kotlin.getValue
import java.math.BigDecimal
import kotlin.io.path.Path

private val problems = intField("problems")
private val name = stringField("name")
private val capacity = intField("capacity")
private val n = intField("n")
private val bestBins = intField("best_bins")
private val sizes = int1("sizes")

/**
 * Reads OR-Library bin packing files. A file counts its problems, and each is an instance named by
 * its identifier, such as `u120_00`. Capacities and sizes are exact decimals, read as ints in
 * tenths.
 */
val binpack: Spec = irisSpec {
    val count = defineType("Count", atLeast(1))
    val tenths = defineType("Tenths", decimal(1).gt(0))
    read(problems, line(count))
    instances(problems, key = name) {
        read(name, line(word()))
        readLine("{} {} {}", capture(capacity, tenths), capture(n, count), capture(bestBins, count))
        check(bestBins le n, "more bins than items")
        read(sizes, array(n, line(tenths)))
        check(over(sizes).all { it le capacity }, "item does not fit")
        check(sum(sizes) le bestBins * capacity, "too much for the stated bins")
    }
}

fun main() {
    val uniform = Path("formats/binpack/cases/uniform-by-name/input.txt")
    val triplets = Path("formats/binpack/cases/triplets/input.txt")
    for (data in listOf(binpack.read(uniform, Selector.key("u8_01")), binpack.read(triplets))) {
        println("${data[name]}: ${data[n]} items")
        // The property takes the places of the decimal from the spec: 150.0, not 1500.
        val capacity: BigDecimal by data
        println("  capacity $capacity, at best ${data[bestBins]} bins")
        println("  sizes " + data[sizes].joinToString { BigDecimal.valueOf(it, 1).toString() })
    }

    println("catalog")
    val catalog = binpack.catalog(Path("formats/binpack/cases/catalog/input.txt"))
    for ((index, key, rejection) in catalog) {
        println("  $index $key: ${rejection?.message ?: "ok"}")
    }
}
