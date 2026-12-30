package client.kotlin

import client.views.Jobshop
import client.views.Wcnf
import dev.gecode.iris.ErrorCode
import dev.gecode.iris.IrisException
import dev.gecode.iris.Library
import dev.gecode.iris.NarrowingException
import dev.gecode.iris.PathElement
import dev.gecode.iris.Selector
import dev.gecode.iris.Spec
import dev.gecode.iris.Value
import dev.gecode.iris.kotlin.asSequence
import dev.gecode.iris.kotlin.get
import dev.gecode.iris.kotlin.getValue
import dev.gecode.iris.kotlin.orNull
import dev.gecode.iris.kotlin.project
import dev.gecode.iris.kotlin.toBigIntegerArray
import dev.gecode.iris.kotlin.toIntArray
import java.math.BigInteger
import java.nio.file.Path
import kotlin.io.path.readText

/**
 * An independent Kotlin client of the published artifacts: it reads through the extensions of
 * iris-kotlin, and through the views that `iris gen --lang java` writes.
 */
fun main(args: Array<String>) {
    val specs = Path.of(args.single())
    jobShop(specs)
    suite(specs)
    maxSat(specs)
    println("Kotlin client: every check passed")
}

private fun prepare(specs: Path, name: String): Spec {
    val gecode =
        Library.parse(specs.resolve("gecode.iris-library").readText(), "gecode.iris-library")
    return Spec.parse(specs.resolve(name).readText(), name, listOf(gecode))
}

private fun jobShop(specs: Path) {
    val spec = prepare(specs, "jobshop.iris")
    val data = spec.read(specs.resolve("jobs.txt"))

    // A property reads the field of its name, and an extension a path of names and indices.
    val n: Int by data
    val jobs: Value by data
    check(n == 3)
    check(jobs[1]["steps"].asSequence().none())
    check(jobs[0].project("steps", "duration").toIntArray().contentEquals(intArrayOf(4, 3)))

    // The Java views give Kotlin types: an int handle a Long, a nested one a list of arrays.
    val size: Long = data[Jobshop.n]
    val machines: List<LongArray> = data[Jobshop.jobsStepsMachine]
    check(size == 3L)
    check(machines.map { it.toList() } == listOf(listOf(0L, 1L), listOf(), listOf(0L)))

    val wide = spec.read(specs.resolve("wide.txt"))
    val misfit =
        thrown<NarrowingException> { wide["jobs"][1].project("steps", "duration").toIntArray() }
    check(PathElement.text(misfit.path()) == "jobs[1].steps[0].duration")
    val bounds = thrown<IrisException> { spec.read("2147483647\n", "big.txt") }
    check(bounds.code() == ErrorCode.E_INPUT_BOUNDS)
}

private fun suite(specs: Path) {
    val spec = prepare(specs, "suite.iris")
    val file = specs.resolve("suite.txt")
    val instance = spec.read(file, Selector.key("ft03"))
    val name: String by instance
    check(name == "ft03")
    val rejection = spec.catalog(file)[1].rejection()
    check(rejection?.code() == ErrorCode.E_CHECK_FAILED && rejection.instance() == 1L)
}

private fun maxSat(specs: Path) {
    val spec = prepare(specs, "wcnf.iris")
    val heavy = BigInteger.valueOf(Long.MAX_VALUE)
    val legacy = spec.read("p wcnf 1 1 18446744073709551615\n$heavy -1 0\n")
    val top: BigInteger? = legacy[Wcnf.formulaTop]
    check(top == BigInteger("18446744073709551615"))
    val weights = legacy["formula"]["clauses"].project("weight").toBigIntegerArray()
    check(weights.contentEquals(arrayOf(heavy)))
    val current = spec.read("h 1 0\n")
    val none: BigInteger? = current[Wcnf.formulaTop]
    check(none == null)
    check(current["formula"]["clauses"][0]["cost"].orNull() != null)
}

private inline fun <reified X : Throwable> thrown(call: () -> Unit): X {
    try {
        call()
    } catch (exception: Throwable) {
        return exception as? X ?: throw exception
    }
    error("no ${X::class.simpleName}")
}
