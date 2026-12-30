package client.kotlin

import client.kotlin.views.Jobshop
import client.kotlin.views.Suite
import client.kotlin.views.Wcnf
import client.views.Jobshop as JavaJobshop
import dev.gecode.iris.ErrorCode
import dev.gecode.iris.Field
import dev.gecode.iris.IrisException
import dev.gecode.iris.Library
import dev.gecode.iris.NarrowingException
import dev.gecode.iris.PathElement
import dev.gecode.iris.Selector
import dev.gecode.iris.Spec
import dev.gecode.iris.Value
import dev.gecode.iris.build.BigIntField
import dev.gecode.iris.build.BoolField
import dev.gecode.iris.build.IntField
import dev.gecode.iris.build.RecordField
import dev.gecode.iris.build.StringField
import dev.gecode.iris.kotlin.asSequence
import dev.gecode.iris.kotlin.build.array
import dev.gecode.iris.kotlin.build.atLeast
import dev.gecode.iris.kotlin.build.below
import dev.gecode.iris.kotlin.build.distinct
import dev.gecode.iris.kotlin.build.irisSpec
import dev.gecode.iris.kotlin.build.line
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
 * iris-kotlin, through the views that `iris gen` writes for Kotlin and for Java, and through a spec
 * that the builder makes. [handles] spells out the names and types of the Kotlin views.
 */
fun main(args: Array<String>) {
    val specs = Path.of(args.single())
    jobShop(specs)
    suite(specs)
    maxSat(specs)
    handles()
    built(specs)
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

    // A view gives an int handle a Long, and a nested one a list of arrays.
    val size: Long = data[Jobshop.n]
    val machines: List<LongArray> = data[Jobshop.jobsStepsMachine]
    check(size == 3L)
    check(machines.map { it.toList() } == listOf(listOf(0L, 1L), listOf(), listOf(0L)))
    val same: List<LongArray> = data[JavaJobshop.jobsStepsMachine]
    check(same.map { it.toList() } == machines.map { it.toList() })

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
    check(name == "ft03" && instance[Suite.name] == name)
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

/** Every handle of the Kotlin views, with the type and path that a program relies on. */
private fun handles() {
    val jobs: Map<String, Field<*>> = run {
        val n: IntField<Long> = Jobshop.n
        val jobs: RecordField<List<Value.RecordValue>> = Jobshop.jobs
        val m: IntField<LongArray> = Jobshop.jobsM
        val steps: RecordField<List<List<Value.RecordValue>>> = Jobshop.jobsSteps
        val machine: IntField<List<LongArray>> = Jobshop.jobsStepsMachine
        val duration: IntField<List<LongArray>> = Jobshop.jobsStepsDuration
        mapOf(
            "n" to n,
            "jobs" to jobs,
            "jobs.m" to m,
            "jobs.steps" to steps,
            "jobs.steps.machine" to machine,
            "jobs.steps.duration" to duration,
        )
    }
    val suite: Map<String, Field<*>> = run {
        val count: IntField<Long> = Suite.count
        val name: StringField<String> = Suite.name
        val n: IntField<Long> = Suite.n
        val jobs: RecordField<List<Value.RecordValue>> = Suite.jobs
        val m: IntField<LongArray> = Suite.jobsM
        val steps: RecordField<List<List<Value.RecordValue>>> = Suite.jobsSteps
        val machine: IntField<List<LongArray>> = Suite.jobsStepsMachine
        val duration: IntField<List<LongArray>> = Suite.jobsStepsDuration
        mapOf(
            "count" to count,
            "name" to name,
            "n" to n,
            "jobs" to jobs,
            "jobs.m" to m,
            "jobs.steps" to steps,
            "jobs.steps.machine" to machine,
            "jobs.steps.duration" to duration,
        )
    }
    val wcnf: Map<String, Field<*>> = run {
        val formula: RecordField<Value.VariantValue> = Wcnf.formula
        val vars: IntField<Long?> = Wcnf.formulaVars
        val n: IntField<Long?> = Wcnf.formulaN
        val top: BigIntField<BigInteger?> = Wcnf.formulaTop
        val clauses: RecordField<List<Value.RecordValue>> = Wcnf.formulaClauses
        val weight: BigIntField<List<BigInteger?>?> = Wcnf.formulaClausesWeight
        val literals: IntField<List<LongArray>> = Wcnf.formulaClausesLiterals
        val hard: BoolField<List<Boolean?>?> = Wcnf.formulaClausesHard
        val cost: RecordField<List<Value.VariantValue?>?> = Wcnf.formulaClausesCost
        val costWeight: BigIntField<List<BigInteger?>?> = Wcnf.formulaClausesCostWeight
        mapOf(
            "formula" to formula,
            "formula.vars" to vars,
            "formula.n" to n,
            "formula.top" to top,
            "formula.clauses" to clauses,
            "formula.clauses.weight" to weight,
            "formula.clauses.literals" to literals,
            "formula.clauses.hard" to hard,
            "formula.clauses.cost" to cost,
            "formula.clauses.cost.weight" to costWeight,
        )
    }
    for ((view, expected) in listOf(Jobshop to jobs, Suite to suite, Wcnf to wcnf)) {
        for ((path, handle) in expected) check(handle.path() == path)
        val getters =
            view.javaClass.methods.filter { Field::class.java.isAssignableFrom(it.returnType) }
        check(getters.size == expected.size) { "${view.javaClass.simpleName}: ${getters.size}" }
    }
}

/** The opening job shop, built with the handles of the view. */
private fun built(specs: Path) {
    val spec = irisSpec {
        read(Jobshop.n, atLeast(1))
        read(Jobshop.jobs, array(Jobshop.n).line()) {
            read(Jobshop.jobsM, atLeast(0))
            read(Jobshop.jobsSteps, array(Jobshop.jobsM)) {
                read(Jobshop.jobsStepsMachine, atLeast(0).below(Jobshop.jobsM))
                read(Jobshop.jobsStepsDuration, atLeast(0))
            }
            check(distinct(Jobshop.jobsStepsMachine), "machine used twice")
        }
    }
    val data = spec.read(specs.resolve("jobs.txt"))
    val parsed = prepare(specs, "jobshop.iris").read(specs.resolve("jobs.txt"))
    check(data.toJson() == parsed.toJson())
    val failure = thrown<IrisException> { spec.read("1\n2 0 4 0 3\n") }
    check(failure.code() == ErrorCode.E_CHECK_FAILED)
    check(failure.error().callSite()?.fileName == "Main.kt")
}

private inline fun <reified X : Throwable> thrown(call: () -> Unit): X {
    try {
        call()
    } catch (exception: Throwable) {
        return exception as? X ?: throw exception
    }
    error("no ${X::class.simpleName}")
}
