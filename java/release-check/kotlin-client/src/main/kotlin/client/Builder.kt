package client.kotlin

import client.kotlin.views.Jobshop
import dev.gecode.iris.ErrorCode
import dev.gecode.iris.kotlin.build.array
import dev.gecode.iris.kotlin.build.atLeast
import dev.gecode.iris.kotlin.build.below
import dev.gecode.iris.kotlin.build.distinct
import dev.gecode.iris.kotlin.build.irisSpec
import dev.gecode.iris.kotlin.build.line

/**
 * Builds the opening job shop with the handles of the view and compares its data with those of the
 * text. The builder has no stability tier, so this records a use and promises nothing.
 */
fun checkBuilder(files: Files) {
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
    val data = spec.read(files.path("jobs.txt"))
    sameByName(data, JOB_SHOP)
    val parsed = files.spec("jobshop.iris").read(files.path("jobs.txt"))
    equal(parsed.toJson(), data.toJson(), "the data of the built spec")
    val reused = failure(ErrorCode.E_CHECK_FAILED) { spec.read("1\n2 0 4 0 3\n") }
    equal("jobs[0].steps[1].machine", path(reused), "the path of a failed check")
    equal("Builder.kt", reused.callSite?.fileName, "the file of the check")
}
