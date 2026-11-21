package examples

import dev.gecode.iris.build.Gecode
import dev.gecode.iris.build.IntField
import dev.gecode.iris.kotlin.build.IrisSpec
import dev.gecode.iris.kotlin.build.Scope0
import dev.gecode.iris.kotlin.build.and
import dev.gecode.iris.kotlin.build.atLeast
import dev.gecode.iris.kotlin.build.discard
import dev.gecode.iris.kotlin.build.distinct
import dev.gecode.iris.kotlin.build.eq
import dev.gecode.iris.kotlin.build.int
import dev.gecode.iris.kotlin.build.int1
import dev.gecode.iris.kotlin.build.int2
import dev.gecode.iris.kotlin.build.irisSpec
import dev.gecode.iris.kotlin.build.le
import dev.gecode.iris.kotlin.build.over
import dev.gecode.iris.kotlin.build.range
import dev.gecode.iris.kotlin.build.recordName
import dev.gecode.iris.kotlin.build.restOfLine
import dev.gecode.iris.kotlin.build.sum
import dev.gecode.iris.kotlin.build.validate
import dev.gecode.iris.kotlin.build.word
import java.nio.file.Path

/** The fewest jobs of a project: the supersource, one job and the supersink. */
private const val MIN_JOBS = 3L

/** The handles of the resources: how many there are, and the capacity of each. */
class Resources(val count: IntField<Long>, val capacity: IntField<LongArray>)

/** The handles of a project: each job's successors, duration and resource requests. */
class Project(
    val nJobs: IntField<Long>,
    val horizon: IntField<Long>,
    val successor: IntField<List<LongArray>>,
    val duration: IntField<LongArray>,
    val request: IntField<List<LongArray>>,
    val resources: Resources,
)

/**
 * A PSPLIB reader for single-mode resource-constrained project scheduling: each job's successors,
 * duration and resource requests, and the capacity of each resource. Jobs are numbered from 1; the
 * first is the supersource and the last the supersink.
 */
val psplib: IrisSpec<Project> =
    irisSpec("psplib") {
        stars()
        val basedata by capture(word())
        line("file with basedata : ", basedata)
        val seed by capture(int())
        line("initial value random generator : ", seed)
        stars()
        val projectOne = validate(range(1).to(1)) // a file holds one project, number 1
        line("projects : ", projectOne)
        val nJobs by capture(atLeast(MIN_JOBS), name = "n_jobs")
        line("jobs (incl. supersource/sink ) : ", nJobs)
        val horizon by capture(atLeast(0))
        line("horizon : ", horizon)
        line("RESOURCES")
        val nRenewable by capture(atLeast(0), name = "n_renewable")
        line("- renewable : ", nRenewable, " R")
        val nNonrenewable by capture(atLeast(0), name = "n_nonrenewable")
        line("- nonrenewable : ", nNonrenewable, " N")
        val nDoubly by capture(atLeast(0), name = "n_doubly")
        line("- doubly constrained : ", nDoubly, " D")
        stars()

        line("PROJECT INFORMATION:")
        line("pronr. #jobs rel.date duedate tardcost MPM-Time")
        val nProjectJobs by capture(int(), name = "n_project_jobs")
        val releaseDate by capture(atLeast(0), name = "release_date")
        val dueDate by capture(atLeast(0), name = "due_date")
        val tardinessCost by capture(atLeast(0), name = "tardiness_cost")
        val mpmTime by capture(atLeast(0), name = "mpm_time")
        line(
            projectOne,
            " ",
            nProjectJobs,
            " ",
            releaseDate,
            " ",
            dueDate,
            " ",
            tardinessCost,
            " ",
            mpmTime,
        )
        check(
            nProjectJobs eq nJobs - 2,
            "#jobs must be the number of jobs without the supersource and the supersink",
        )

        stars()
        line("PRECEDENCE RELATIONS:")
        line("jobnr. #modes #successors successors")
        val jobs = recordName("job", "jobs")
        val successor = int2("successor")
        val nSuccessors =
            repeat(nJobs, jobs) {
                index(1)
                read(discard(), range(1).to(1)) // the number of modes
                val nSuccessors = read("n_successors", range(0).to(nJobs - 1))
                read(successor, range(2).to(nJobs).dim(nSuccessors))
                nSuccessors
            }
        check(distinct(jobs[successor]), "a job lists a successor twice")
        check(jobs.at(nJobs - 1)[nSuccessors] eq 0, "the supersink must have no successors")

        stars()
        line("REQUESTS/DURATIONS:")
        line("jobnr. mode duration ", restOfLine())
        line("-", restOfLine())
        val nResources = let("n_resources", nRenewable + nNonrenewable + nDoubly)
        val requests = recordName("_", "requests")
        val request = int2("request")
        val duration =
            repeat(nJobs, requests) {
                index(1)
                read(discard(), range(1).to(1)) // the mode
                val duration = read("duration", atLeast(0))
                read(request, atLeast(0).dim(nResources))
                duration
            }
        check(
            (requests.at(0)[duration] eq 0) and (requests.at(nJobs - 1)[duration] eq 0),
            "the supersource and the supersink must have duration 0",
        )
        check(
            sum(over(duration).named("d")) { it } le Gecode.intMax,
            "the total duration is too large",
        )

        stars()
        line("RESOURCEAVAILABILITIES:")
        line(restOfLine())
        val capacity = int1("capacity")
        read(capacity, atLeast(0).dim(nResources))
        stars()
        Project(nJobs, horizon, successor, duration, request, Resources(nResources, capacity))
    }

/** Reads a line of asterisks, which separates the parts of a file. */
private fun Scope0.stars() = line("*", restOfLine())

fun main() {
    val (spec, project) = psplib
    val data = spec.read(Path.of("formats/psplib/cases/four-jobs/input.txt"))
    val resources = project.resources
    println("${data[project.nJobs]} jobs, horizon ${data[project.horizon]}")
    println(
        "${data[resources.count]} resources with capacities " +
            data[resources.capacity].contentToString()
    )
    val successors = data[project.successor]
    val requests = data[project.request]
    for ((j, duration) in data[project.duration].withIndex()) {
        println(
            "job ${j + 1}: duration $duration, requests ${requests[j].contentToString()}, " +
                "successors ${successors[j].contentToString()}"
        )
    }
}
