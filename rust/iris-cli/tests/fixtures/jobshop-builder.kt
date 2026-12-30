import dev.gecode.iris.build.Builder
import dev.gecode.iris.kotlin.build.array
import dev.gecode.iris.kotlin.build.atLeast
import dev.gecode.iris.kotlin.build.distinct
import dev.gecode.iris.kotlin.build.int1
import dev.gecode.iris.kotlin.build.int2
import dev.gecode.iris.kotlin.build.intField
import dev.gecode.iris.kotlin.build.irisBuilder
import dev.gecode.iris.kotlin.build.record1
import dev.gecode.iris.kotlin.build.record2

private val n = intField("n")
private val jobs = record1("jobs")
private val jobsM = int1("jobs.m")
private val jobsSteps = record2("jobs.steps")
private val jobsStepsMachine = int2("jobs.steps.machine")
private val jobsStepsDuration = int2("jobs.steps.duration")

fun specBuilder(): Builder = irisBuilder {
    read(n, atLeast(1))
    read(jobs, array(n).line()) {
        read(jobsM, atLeast(0))
        read(jobsSteps, array(jobsM)) {
            read(jobsStepsMachine, atLeast(0).below(jobsM))
            read(jobsStepsDuration, atLeast(0))
        }
        check(distinct(jobsStepsMachine), "machine used twice")
    }
}

fun main() {
    print(specBuilder().source())
}
