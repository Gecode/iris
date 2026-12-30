package client.kotlin

import dev.gecode.iris.ErrorCode
import dev.gecode.iris.kotlin.build.array
import dev.gecode.iris.kotlin.build.atLeast
import dev.gecode.iris.kotlin.build.below
import dev.gecode.iris.kotlin.build.distinct
import dev.gecode.iris.kotlin.build.int1
import dev.gecode.iris.kotlin.build.int2
import dev.gecode.iris.kotlin.build.intField
import dev.gecode.iris.kotlin.build.irisSpec
import dev.gecode.iris.kotlin.build.line
import dev.gecode.iris.kotlin.build.record1
import dev.gecode.iris.kotlin.build.record2

private val n = intField("n")
private val jobs = record1("jobs")
private val m = int1("jobs.m")
private val steps = record2("jobs.steps")
private val machine = int2("jobs.steps.machine")
private val duration = int2("jobs.steps.duration")

/**
 * Builds the opening job shop and compares its data, read through the handles of the view, with
 * those of the text. The builder has no stability tier, so this records a use and promises nothing.
 */
fun checkBuilder(files: Files) {
    val spec = irisSpec {
        read(n, atLeast(1))
        read(jobs, array(n).line()) {
            read(m, atLeast(0))
            read(steps, array(m)) {
                read(machine, atLeast(0).below(m))
                read(duration, atLeast(0))
            }
            check(distinct(machine), "machine used twice")
        }
    }
    val data = spec.read(files.path("jobs.txt"))
    sameByName(data, JOB_SHOP)
    val parsed = files.spec("jobshop.iris").read(files.path("jobs.txt"))
    equal(parsed.toJson(), data.toJson(), "the data of the built spec")
    val reused = failure(ErrorCode.E_CHECK_FAILED) { spec.read("1\n2 0 4 0 3\n") }
    equal("jobs[0].steps[1].machine", path(reused), "the path of a failed check")
    equal("Builder.kt", reused.callSite?.fileName, "the file of the check")
}
