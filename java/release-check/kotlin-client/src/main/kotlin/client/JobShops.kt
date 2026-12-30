package client.kotlin

import client.kotlin.views.Jobshop
import client.kotlin.views.Qaplib
import client.views.Jobshop as JavaJobshop
import dev.gecode.iris.Data
import dev.gecode.iris.ErrorClass
import dev.gecode.iris.ErrorCode
import dev.gecode.iris.Library
import dev.gecode.iris.NarrowingException
import dev.gecode.iris.PathElement
import dev.gecode.iris.ReadOptions
import dev.gecode.iris.ResourceStopException
import dev.gecode.iris.Span
import dev.gecode.iris.Spec
import dev.gecode.iris.Value
import dev.gecode.iris.kotlin.asArray
import dev.gecode.iris.kotlin.asLong
import dev.gecode.iris.kotlin.asSequence
import dev.gecode.iris.kotlin.fields
import dev.gecode.iris.kotlin.get
import dev.gecode.iris.kotlin.getInt
import dev.gecode.iris.kotlin.getValue
import dev.gecode.iris.kotlin.leaves
import dev.gecode.iris.kotlin.project
import dev.gecode.iris.kotlin.toIntArray
import dev.gecode.iris.kotlin.toLongArray
import dev.gecode.iris.kotlin.with
import java.io.UncheckedIOException
import java.util.concurrent.Callable
import java.util.concurrent.Executors

private const val MAX_INT = 2147483646

/** The opening job shop: preparation with a library, typed and untyped reads, errors, limits. */
class JobShops(private val files: Files) {
    private val spec = files.spec("jobshop.iris")

    fun check() {
        preparation()
        typedReads()
        readsByName()
        retained()
        errors()
        narrowing()
        hostFailures()
        threads()
    }

    private fun preparation() {
        val table = Library.of("Gecode").with("max_int", MAX_INT).with("min_int", -MAX_INT)
        equal(files.gecode.constants(), table.constants(), "the constants of the declaration")
        val source = files.text("jobshop.iris")
        val withTable = Spec.parse(source, "jobshop.iris", listOf(table))
        equal(
            spec.read(files.path("jobs.txt")).toJson(),
            withTable.read(files.path("jobs.txt")).toJson(),
            "a read with the table and with the declaration",
        )
        equal(source, spec.source(), "the text of the spec")
        equal("1.0", Spec.languageVersion(), "the language")

        val unbound = failure(ErrorCode.E_SOURCE_LIBRARY) { Spec.parse(source, "jobshop.iris") }
        equal(Span("jobshop.iris", 6, 12, 1, 7), unbound.specSpan, "the place of the namespace")
        equal(null, unbound.inputSpan, "the input of an error before any input")
        equal(ErrorClass.SOURCE, unbound.errorClass(), "the class of a source error")
        val declaration = "library Gecode\nlet max_int = \n"
        val malformed =
            failure(ErrorCode.E_LIBRARY_SYNTAX) { Library.parse(declaration, "bad.iris-library") }
        equal("bad.iris-library", malformed.specSpan?.origin, "the name of the declaration")
        equal(2L, malformed.specSpan?.line, "the line in the declaration")
    }

    /** A job of two steps, a job of none and a job of one, through the handles of the views. */
    private fun typedReads() {
        val data = spec.read(files.path("jobs.txt"))
        val n: Long = data[Jobshop.n]
        val narrow: Int = data.getInt(Jobshop.n)
        val sizes: LongArray = data[Jobshop.jobsM]
        val machines: List<LongArray> = data[Jobshop.jobsStepsMachine]
        val durations: List<LongArray> = data[Jobshop.jobsStepsDuration]
        val steps: List<List<Value.RecordValue>> = data[Jobshop.jobsSteps]
        equal(3L, n, "n")
        equal(3, narrow, "n as an Int")
        equal(longArrayOf(2, 0, 1), sizes, "the sizes")
        rows(machines, longArrayOf(0, 1), longArrayOf(), longArrayOf(0))
        rows(durations, longArrayOf(4, 3), longArrayOf(), longArrayOf(5))
        equal(listOf(2, 0, 1), steps.map { it.size }, "the steps of each job")
        equal(3L, steps[0][1].getLong("duration"), "a field of a step")
        equal(3, data[Jobshop.jobs].size, "a record for each job")

        // The handles that `iris gen --lang java` prints have the same types in Kotlin.
        val sameSizes: LongArray = data[JavaJobshop.jobsM]
        val sameDurations: List<LongArray> = data[JavaJobshop.jobsStepsDuration]
        equal(sizes, sameSizes, "the sizes through the Java view")
        rows(sameDurations, *durations.toTypedArray())

        sameByName(data, JOB_SHOP)
        sameByName(spec.read(files.path("wide.txt")), JOB_SHOP)
        thrown<IllegalArgumentException> { data[Qaplib.a] }
    }

    /** The same input through properties, names, indices and projections. */
    private fun readsByName() {
        val data = spec.read(files.path("jobs.txt"))
        val n: Int by data
        val jobs: Value.ArrayValue by data
        equal(3, n, "a property as an Int")
        equal(3, jobs.size(), "a property as an array")
        for ((job, record) in jobs.withIndex()) {
            val m: Long by record
            val steps: Value.ArrayValue by record
            equal(data[Jobshop.jobsM][job], m, "the size of job $job")
            equal(m.toInt(), steps.size(), "the steps of job $job")
            for ((step, view) in steps.withIndex()) {
                val duration: Long by view
                equal(data[Jobshop.jobsStepsDuration][job][step], duration, "a duration")
                equal(duration, data["jobs"][job]["steps"][step]["duration"].asLong(), "by index")
            }
        }
        equal(listOf("n", "jobs"), data.asSequence().map { it.first }.toList(), "the fields")
        equal(listOf("m", "steps"), jobs[0].fields().map { it.first }.toList(), "those of a job")

        // A projection keeps the empty job.
        val durations = data["jobs"].project("steps", "duration")
        equal("[[4,3],[],[5]]", durations.toString(), "the projection")
        equal(3, durations.asArray().size(), "its rows")
        equal(longArrayOf(), durations[1].toLongArray(), "the row of the empty job")
        equal(listOf(4L, 3L, 5L), durations.leaves().map { it.asLong() }.toList(), "its ints")
        thrown<IndexOutOfBoundsException> { durations[1, 0] }
        thrown<IllegalArgumentException> { data["absent"] }
        thrown<IllegalStateException> { data["n"].asArray() }
    }

    /**
     * Results stay as they are: after another read, without their spec, and when a copy changes.
     */
    private fun retained() {
        val first = files.spec("jobshop.iris").read(files.path("jobs.txt"))
        val step = first["jobs"][0]["steps"][1]
        val n: Long by first
        val sizes = first[Jobshop.jobsM]
        val row = first["jobs"].project("steps", "duration")[0].toIntArray()
        spec.read(files.path("wide.txt"))
        failure(ErrorCode.E_INPUT_MISSING) { spec.read("2\n1 0\n0\n") }
        equal(3L, step["duration"].asLong(), "a view after another read")
        equal(3L, n, "a property after another read")
        sizes[0] = 7
        row[0] = 7
        equal(longArrayOf(2, 0, 1), first[Jobshop.jobsM], "the data after a change to a copy")
        equal(4L, first["jobs"][0]["steps"][0]["duration"].asLong(), "and after another")
        val durations = first[Jobshop.jobsStepsDuration]
        thrown<UnsupportedOperationException> { (durations as MutableList<LongArray>)[0] = sizes }
    }

    /**
     * What a program does with a code. A minor release can add codes, so the `when` has an `else`.
     */
    private fun handling(code: ErrorCode): String =
        when (code) {
            ErrorCode.E_CHECK_FAILED -> "reject the instance"
            ErrorCode.E_CALL_SELECTION,
            ErrorCode.E_CALL_SELECTOR -> "ask for another instance"
            else -> code.errorClass().text()
        }

    private fun errors() {
        val bounds = failure(ErrorCode.E_INPUT_BOUNDS) { spec.read("2147483647\n", "big.txt") }
        equal(Span("jobshop.iris", 3, 20, 1, 4), bounds.specSpan, "the place of the bounds")
        equal(Span("big.txt", 0, 10, 1, 1), bounds.inputSpan, "the place of the int")
        equal(listOf(PathElement.Name("n")), bounds.path, "the path of the int")
        equal(null, bounds.instance, "the instance of a file without instances")
        equal(null, bounds.callSite, "the call site of a spec that no builder made")
        equal("input", handling(bounds.code), "the handling of a code without a case")
        equal("E-INPUT-BOUNDS", "${bounds.code}", "a code in text")

        val reused = failure(ErrorCode.E_CHECK_FAILED) { spec.read("1\n2 0 4 0 3\n", "reused.txt") }
        equal("machine used twice", reused.message, "the message of the check")
        equal("reject the instance", handling(reused.code), "the handling of a failed check")
        equal(Span("reused.txt", 8, 9, 2, 7), reused.inputSpan, "the second use")
        val steps =
            reused.path.orEmpty().map { step ->
                when (step) {
                    is PathElement.Name -> step.name
                    is PathElement.Index -> step.index
                }
            }
        equal(listOf<Any>("jobs", 0L, "steps", 1L, "machine"), steps, "the path of the second use")

        val missing = failure(ErrorCode.E_INPUT_MISSING) { spec.read("2\n1 0\n0\n", "short.txt") }
        equal("jobs[0].steps[0].duration", path(missing), "the path of a missing value")
        equal(Span("short.txt", 5, 5, 2, 4), missing.inputSpan, "the place of a missing value")
    }

    private fun narrowing() {
        val wide = spec.read(files.path("wide.txt"))
        val durations = wide["jobs"].project("steps", "duration")
        val misfit = thrown<NarrowingException> { durations[1].toIntArray() }
        equal("jobs[1].steps[0].duration", PathElement.text(misfit.path()), "the first misfit")
        equal(3_000_000_000, misfit.value(), "its value")
        val duration: Int by wide["jobs"][1]["steps"][0]
        val property = thrown<NarrowingException> { println(duration) }
        equal(misfit.path(), property.path(), "the misfit of a property")
        // The read stays, and the rows that fit narrow.
        equal(longArrayOf(3_000_000_000, 5), durations[1].toLongArray(), "the wide row")
        equal(intArrayOf(4), durations[0].toIntArray(), "a row that fits")
        equal(intArrayOf(1, 2, 1), wide["jobs"].project("m").toIntArray(), "the sizes")
        equal(5, durations[1].asArray().getInt(1), "an element that fits")
    }

    /** A stop and an unreadable file are no language errors. */
    private fun hostFailures() {
        val jobs = files.path("jobs.txt")
        thrown<ResourceStopException> { spec.read(jobs, ReadOptions.of().withMaxWork(1)) }
        val enough = ReadOptions.of().withMaxWork(1_000_000)
        equal(3L, spec.read(jobs, enough)[Jobshop.n], "a read within its limit")
        thrown<UncheckedIOException> { spec.read(files.path("absent.txt")) }
    }

    /** One spec serves several threads, and they share one result. */
    private fun threads() {
        val shared = spec.read(files.path("jobs.txt"))
        val document = shared.toJson()
        val durations = shared["jobs"].project("steps", "duration")
        Executors.newFixedThreadPool(4).use { executor ->
            val reads =
                List(16) {
                    executor.submit(
                        Callable {
                            val n: Int by shared
                            val own: Data = spec.read(files.path("jobs.txt"))
                            "$n $durations ${own.toJson()}"
                        }
                    )
                }
            for (read in reads) equal("3 [[4,3],[],[5]] $document", read.get(), "a thread's read")
        }
    }

    private fun rows(actual: List<LongArray>, vararg expected: LongArray) {
        equal(expected, actual.toTypedArray(), "the rows")
    }
}
