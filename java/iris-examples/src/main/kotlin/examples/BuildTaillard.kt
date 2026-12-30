package examples

import dev.gecode.iris.Selector
import dev.gecode.iris.Spec
import dev.gecode.iris.Value.MatrixValue
import dev.gecode.iris.build.Scalar
import dev.gecode.iris.build.ValueKind
import dev.gecode.iris.kotlin.build.*
import dev.gecode.iris.kotlin.component1
import dev.gecode.iris.kotlin.component2
import dev.gecode.iris.kotlin.component3
import kotlin.io.path.Path

private const val FLOW_SHOP =
    "number of jobs, number of machines, initial seed, upper bound and lower bound :"
private const val JOB_SHOP =
    "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound"

private val shop = variantField("shop")

// Both kinds have these fields, so one handle reads either.
private val jobs = intField("shop.jobs")
private val machines = intField("shop.machines")
private val seed = intField("shop.seed")
private val upper = intField("shop.upper")
private val lower = intField("shop.lower")

private val durationByMachine = optional(intMatrixField("shop.duration_by_machine"))

private val machineSeed = optional(intField("shop.machine_seed"))
private val durationByJob = optional(intMatrixField("shop.duration_by_job"))
private val order = optional(intMatrixField("shop.order"))

/**
 * Reads Taillard's flow shop and job shop instances. A file holds several instances, each keyed by
 * its (time) seed, and the label line before the counts tells the two kinds apart. Only a job shop
 * has a machine seed and machine orders, and the two kinds store durations transposed.
 */
val taillard: Spec = irisSpec {
    val count = defineType("Count", atLeast(1))
    instances(key = seed) {
        read(shop, choice()) {
            whenLine(FLOW_SHOP, "flow") { flowShop(count) }
            whenLine(JOB_SHOP, "job") { jobShop(count) }
        }
        check(lower le upper, "bounds reversed")
    }
}

private fun StatementScope.flowShop(count: Scalar<ValueKind.Int>) {
    readLine(
        "{} {} {} {} {}",
        capture(jobs, count),
        capture(machines, count),
        capture(seed, int()),
        capture(upper, int()),
        capture(lower, int()),
    )
    readLine("processing times :")
    read(durationByMachine, matrix(machines, jobs, atLeast(0)).strict())
}

private fun StatementScope.jobShop(count: Scalar<ValueKind.Int>) {
    readLine(
        "{} {} {} {} {} {}",
        capture(jobs, count),
        capture(machines, count),
        capture(seed, int()),
        capture(machineSeed, int()),
        capture(upper, int()),
        capture(lower, int()),
    )
    readLine("Times")
    read(durationByJob, matrix(jobs, machines, atLeast(0)).strict())
    readLine("Machines")
    // The file numbers the machines from 1, and the data from 0.
    read(order, matrix(jobs, machines, (1..machines).subtract(1)).strict())
    check(over(order).all { distinct(it) }, "machine repeated")
}

fun main() {
    // A seed is an int key. Selector.index(1) selects the same, second, instance.
    val flowShops = Path("formats/taillard/cases/flow-shop-second/input.txt")
    val second = taillard.read(flowShops, Selector.key(5678))
    val jobShop = taillard.read(Path("formats/taillard/cases/job-shop/input.txt"))
    for (data in listOf(second, jobShop)) {
        val size = "${data[jobs]} jobs on ${data[machines]} machines"
        println(
            "${data[shop].tag()} shop ${data[seed]}: $size, bounds ${data[lower]}..${data[upper]}"
        )
        println("  machine seed ${data[machineSeed] ?: "absent"}")
        printMatrix("durations by machine", data[durationByMachine])
        printMatrix("durations by job", data[durationByJob])
        printMatrix("machine order", data[order])
    }

    println("catalog")
    val catalog = taillard.catalog(Path("formats/taillard/cases/job-shop-catalog/input.txt"))
    for ((index, key, rejection) in catalog) {
        println("  $index seed $key: ${rejection?.message ?: "ok"}")
    }
}

private fun printMatrix(name: String, matrix: MatrixValue?) {
    println(if (matrix == null) "  $name absent" else "  $name")
    matrix?.forEach { println("    ${it.toLongArray().contentToString()}") }
}
