package dev.gecode.iris.kotlin.build

import dev.gecode.iris.build.Gecode
import dev.gecode.iris.build.IntField
import dev.gecode.iris.build.StringField
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

private const val MSG_DISTINCT = "a job uses a machine twice; each job must use every machine once"
private const val MSG_TOTAL = "the total duration is too large"

/** The handles of a jobshop instance, carried out of the builder. */
class Shop(
    val name: StringField<String?>,
    val nJobs: IntField<Long>,
    val nMachines: IntField<Long>,
    val machine: IntField<List<LongArray>>,
    val duration: IntField<List<LongArray>>,
)

private val jobshop =
    irisBuilder("jobshop") {
        comment("#", "+++")
        instances {
            val name by optionalCapture(word())
            val nJobs by capture(atLeast(1), name = "n_jobs")
            val nMachines by capture(atLeast(1), name = "n_machines")
            val (job, machine, duration) =
                sections(skipOther = true) {
                    arm("instance ", name, optional = true)
                    arm(nJobs, " ", nMachines, last = true) {
                        check(
                            nJobs le (Gecode.intMax - 2) / 2 / nMachines,
                            "there are too many jobs and machines",
                        )
                        repeat(nJobs) {
                            val (machine, duration) =
                                repeat(nMachines) {
                                    read("machine", 0..<nMachines) to read("duration", atLeast(0))
                                }
                            Triple(record, machine, duration)
                        }
                    }
                }
            check(distinct(job[machine]), MSG_DISTINCT)
            check(sum(job) { sum(it[duration]) } le Gecode.intMax, MSG_TOTAL)
            Shop(name, nJobs, nMachines, machine, duration)
        }
    }

/** The running example of `docs/builders.md`, built with the Kotlin builder. */
class JobshopTest {
    @Test
    fun theBuilderPrintsTheRunningExample() {
        assertEquals(
            """
            format jobshop
            comment "#" "+++"
            instances {
              sections skip other {
                "instance {name:word}" optional
                "{n_jobs:1..} {n_machines:1..}" last {
                  check n_jobs <= (gecode.int_max - 2) / 2 / n_machines "there are too many jobs and machines"
                  repeat n_jobs as records_1 {
                    each record_1
                    repeat n_machines {
                      machine: 0..<n_machines
                      duration: 0..
                    }
                  }
                }
              }
              check distinct(record_1.machine) "$MSG_DISTINCT"
              check sum(element_1 in records_1: sum(element_1.duration)) <= gecode.int_max "$MSG_TOTAL"
            }

            """
                .trimIndent(),
            jobshop.source(),
        )
    }
}
