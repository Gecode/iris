package examples

import dev.gecode.iris.Data
import dev.gecode.iris.IrisException
import dev.gecode.iris.PathElement
import dev.gecode.iris.Selector
import dev.gecode.iris.Spec
import dev.gecode.iris.kotlin.asLong
import dev.gecode.iris.kotlin.build.*
import dev.gecode.iris.kotlin.get
import kotlin.io.path.Path
import kotlin.io.path.readBytes

private val name = optional(stringField("name"))
private val nJobs = intField("n_jobs")
private val nMachines = intField("n_machines")
private val jobs = record1("jobs")
private val steps = record2("jobs.steps")
private val machine = int2("jobs.steps.machine")
private val duration = int2("jobs.steps.duration")

/**
 * Reads OR-Library and JSPLIB files, one or more instances to a file: wrapper lines, an optional
 * name, a header line with the numbers of jobs and machines, then one line per job of machine and
 * duration pairs.
 */
val jobshop: Spec = irisSpec {
    comment("#", "+++")
    ignoreBlankLines()
    instances(key = name) {
        sections(
            until("{} {}", capture(nJobs, atLeast(1)), capture(nMachines, atLeast(1))),
            skipOther = true,
        ) {
            arm(name, "instance", word(), optional())
        }
        read(jobs, array(nJobs).line()) { job() }
    }
}

private fun StatementScope.job() {
    read(steps, array(nMachines)) {
        read(machine, 0..<nMachines)
        read(duration, atLeast(0))
    }
    check(distinct(machine), "a job uses a machine twice")
}

fun main() {
    val orLibrary = Path("formats/jobshop/cases/or-library/input.txt")
    printShop(jobshop.read(orLibrary, Selector.key("handmade-or")))
    val unnamed = jobshop.read(Path("formats/jobshop/cases/jsplib/input.txt"))
    printShop(unnamed)
    println("  total duration ${unnamed[duration].sumOf { it.sum() }}")

    // The read names its input itself, to print the same on every platform.
    val path = "formats/jobshop/cases/duplicate-machine/input.txt"
    val input = Path(path).readBytes()
    try {
        jobshop.read(input, path, Selector.key("handmade-invalid"))
    } catch (e: IrisException) {
        val error = e.error()
        val span = checkNotNull(error.inputSpan)
        println("\n${error.code} at ${span.origin}:${span.line}:${span.column}")
        println(error.message)
        println("path ${PathElement.text(checkNotNull(error.path))}")
        println("token ${input.decodeToString(span.start.toInt(), span.end.toInt())}")
        // The call site of the statement: the line of the check in job().
        println("call site ${e.callSite().orElseThrow()}")
    }
}

/** Prints each step with its machine and its duration, which its record keeps together. */
private fun printShop(data: Data) {
    println("${data[name] ?: "unnamed"}: ${data[nJobs]} jobs on ${data[nMachines]} machines")
    for ((job, steps) in data[steps].withIndex()) {
        val pairs = steps.joinToString {
            "m${it["machine"].asLong()} for ${it["duration"].asLong()}"
        }
        println("  job $job: $pairs")
    }
}
