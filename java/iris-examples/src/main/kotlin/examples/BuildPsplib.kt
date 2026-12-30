package examples

import dev.gecode.iris.IrisException
import dev.gecode.iris.PathElement
import dev.gecode.iris.Spec
import dev.gecode.iris.build.IntExpr
import dev.gecode.iris.build.IntField
import dev.gecode.iris.build.IntOperand
import dev.gecode.iris.build.Scalar
import dev.gecode.iris.build.ValueKind
import dev.gecode.iris.kotlin.build.*
import kotlin.io.path.Path

/** The supersource, a job and the supersink. */
private const val FEWEST_JOBS = 3L

private val basedata = stringField("basedata")
private val seed = intField("seed")
private val jobs = intField("jobs")
private val horizon = intField("horizon")
private val renewable = intField("renewable")
private val nonrenewable = intField("nonrenewable")
private val doubly = intField("doubly")
private val actual = intField("actual")
private val release = intField("release")
private val due = intField("due")
private val cost = intField("cost")
private val mpm = intField("mpm")
private val precedence = record1("precedence")
private val precedenceId = int1("precedence.id")
private val successors = int2("precedence.successors")
private val requests = record1("requests")
private val requestId = int1("requests.id")
private val duration = int1("requests.duration")
private val demand = int2("requests.demand")
private val capacity = int1("capacity")

/** The number of a resource in a label, which the data does not have. */
private val label = intField("k")

/**
 * Reads the single-mode files (.sm) of PSPLIB: a fixed header, the project's line, the successors
 * of each job, the duration and resource demands of each job, and the capacity of each resource.
 * Jobs are numbered from 1. The first is the supersource, and the last the supersink.
 */
val psplib: Spec = irisSpec {
    val count = defineType("Count", atLeast(0))
    header(count)
    val resources = let("resources", renewable + nonrenewable + doubly)
    lineOf("*")
    project(count)
    lineOf("*")
    precedences()
    lineOf("*")
    val labels =
        defineType("ResourceLabels") {
            resourceLabels("R", renewable)
            resourceLabels("N", nonrenewable)
            resourceLabels("D", doubly)
        }
    readLine("REQUESTS/DURATIONS:")
    readLine {
        expect("jobnr.")
        expect("mode")
        expect("duration")
        discard(labels)
    }
    lineOf("-")
    read(
        requests,
        array(jobs) { i ->
            line(
                block {
                    jobNumber(requestId, i)
                    read(duration, count)
                    read(demand, array(resources, count))
                }
            )
        },
    )
    val sink = requests.at(jobs - 1)
    check((requests.at(0)[duration] eq 0) and (sink[duration] eq 0), "nonzero endpoint")
    lineOf("*")
    readLine("RESOURCEAVAILABILITIES:")
    discard(line(labels))
    read(capacity, line(array(resources, count)))
    lineOf("*")
}

private fun StatementScope.header(count: Scalar<ValueKind.Int>) {
    lineOf("*")
    readLine("file with basedata : {}", capture(basedata, word()))
    readLine("initial value random generator : {}", capture(seed, int()))
    lineOf("*")
    readLine("projects : {}", ignored(range(1, 1)))
    readLine("jobs (incl. supersource/sink ) : {}", capture(jobs, count))
    check(jobs ge FEWEST_JOBS, "project needs a job")
    readLine("horizon : {}", capture(horizon, count))
    readLine("RESOURCES")
    readLine("- renewable : {} R", capture(renewable, count))
    readLine("- nonrenewable : {} N", capture(nonrenewable, count))
    readLine("- doubly constrained : {} D", capture(doubly, count))
}

private fun StatementScope.project(count: Scalar<ValueKind.Int>) {
    readLine("PROJECT INFORMATION:")
    readLine("pronr. #jobs rel.date duedate tardcost MPM-Time")
    readLine(
        "{} {} {} {} {} {}",
        ignored(range(1, 1)),
        capture(actual, count),
        capture(release, count),
        capture(due, count),
        capture(cost, count),
        capture(mpm, count),
    )
    check(actual eq jobs - 2, "wrong job count")
}

private fun StatementScope.precedences() {
    readLine("PRECEDENCE RELATIONS:")
    readLine("jobnr. #modes #successors successors")
    read(
        precedence,
        array(jobs) { i ->
            line(
                block {
                    jobNumber(precedenceId, i)
                    read(successors, array(0..<jobs, 2..jobs))
                    check(distinct(successors), "duplicate successor")
                }
            )
        },
    )
    check(size(precedence.at(jobs - 1)[successors]) eq 0, "sink has successors")
}

/** Reads the number of the job at index [i] and its number of modes, 1. */
private fun StatementScope.jobNumber(id: IntField<LongArray>, i: IntExpr) {
    read(id, int())
    check(id eq i + 1, "wrong job number")
    discard(range(1, 1))
}

/** Reads the labels of one kind of resource, such as `R 1 R 2`. */
private fun StatementScope.resourceLabels(letter: String, count: IntOperand) {
    discard(
        array(count) { i ->
            block {
                expect(letter)
                read(label, int())
                check(label eq i + 1, "wrong $letter")
            }
        }
    )
}

fun main() {
    val data = psplib.read(Path("formats/psplib/cases/nonrenewable/input.txt"))
    println("${data[basedata]}: ${data[jobs]} jobs, horizon ${data[horizon]}")
    println(
        "${data[renewable]} renewable and ${data[nonrenewable]} nonrenewable resources, " +
            "capacities ${data[capacity].contentToString()}"
    )
    for ((job, time) in data[duration].withIndex()) {
        val demands = data[demand][job].contentToString()
        val after = data[successors][job].contentToString()
        println("job ${job + 1}: duration $time, demand $demands, successors $after")
    }

    try {
        psplib.read(Path("formats/psplib/cases/unknown-successor/input.txt"))
    } catch (e: IrisException) {
        val path = PathElement.text(checkNotNull(e.error().path))
        println("\n${e.code()} at line ${e.line()}, path $path")
        println(e.error().message)
    }
}
