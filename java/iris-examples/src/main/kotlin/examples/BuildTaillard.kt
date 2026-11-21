package examples

import dev.gecode.iris.Params
import dev.gecode.iris.build.Gecode
import dev.gecode.iris.build.IntField
import dev.gecode.iris.kotlin.build.IrisSpec
import dev.gecode.iris.kotlin.build.atLeast
import dev.gecode.iris.kotlin.build.capture
import dev.gecode.iris.kotlin.build.distinct
import dev.gecode.iris.kotlin.build.int
import dev.gecode.iris.kotlin.build.int0
import dev.gecode.iris.kotlin.build.int2
import dev.gecode.iris.kotlin.build.irisSpec
import dev.gecode.iris.kotlin.build.le
import dev.gecode.iris.kotlin.build.range
import dev.gecode.iris.kotlin.build.recordName
import dev.gecode.iris.kotlin.build.sum
import java.nio.file.Path

/** The label line before the counts of a flow shop instance. */
private const val FLOW_SHOP =
    "number of jobs, number of machines, initial seed, upper bound and lower bound :"

/** The label line before the counts of a job shop instance. */
private const val JOB_SHOP =
    "Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound"

/** The handles of the bounds on the optimal makespan. */
class MakespanBounds(val lower: IntField<Long?>, val upper: IntField<Long?>)

/**
 * The handles of one of Taillard's instances. Each kind defines them in its own optional arm, so
 * they may be absent; a flow shop instance has no machine orders.
 */
class TaillardInstance(
    val name: IntField<Long?>,
    val nJobs: IntField<Long?>,
    val nMachines: IntField<Long?>,
    val bounds: MakespanBounds,
    val duration: IntField<List<LongArray>?>,
    val machine: IntField<List<LongArray>?>,
)

/**
 * A reader for Taillard's flow shop and job shop instances. A file holds several instances, each
 * named by its (time) seed; the label line before the counts tells the two kinds apart.
 */
val taillard: IrisSpec<TaillardInstance> =
    irisSpec("taillard") {
        instances {
            // Both kinds of instance define these entries, each in its own arm.
            val name = int0("name").optional()
            val nJobs = int0("n_jobs").optional()
            val nMachines = int0("n_machines").optional()
            val upperBound = int0("upper_bound").optional()
            val lowerBound = int0("lower_bound").optional()
            val duration = int2("duration").optional()
            val machine = sections {
                optionalArm(FLOW_SHOP, last = true) {
                    val seed by capture(int())
                    line(
                        capture(nJobs, atLeast(1)),
                        " ",
                        capture(nMachines, atLeast(1)),
                        " ",
                        seed,
                        " ",
                        capture(upperBound, int()),
                        " ",
                        capture(lowerBound, int()),
                    )
                    let(name, seed)
                    line("processing times :")
                    // One row per machine, one column per job
                    read(duration, atLeast(0).dim(nMachines).dim(nJobs))
                }
                optionalArm(JOB_SHOP, last = true) {
                    val timeSeed by capture(int(), name = "time_seed")
                    val machineSeed by capture(int(), name = "machine_seed")
                    line(
                        capture(nJobs, atLeast(1)),
                        " ",
                        capture(nMachines, atLeast(1)),
                        " ",
                        timeSeed,
                        " ",
                        machineSeed,
                        " ",
                        capture(upperBound, int()),
                        " ",
                        capture(lowerBound, int()),
                    )
                    let(name, timeSeed)
                    line("Times")
                    read(duration, atLeast(0).dim(nJobs).dim(nMachines))
                    line("Machines")
                    val jobs = recordName("job", "jobs")
                    val machine = int2("machine").optional()
                    repeat(nJobs, jobs) {
                        read(machine, range(1).to(nMachines).dim(nMachines).offset(-1))
                    }
                    check(
                        distinct(jobs[machine]),
                        "a job uses a machine twice; each job must use every machine once",
                    )
                    machine
                }
            }

            check(lowerBound le upperBound, "the lower bound exceeds the upper bound")
            check(sum(duration) le Gecode.intMax, "the total duration is too large")
            TaillardInstance(
                name,
                nJobs,
                nMachines,
                MakespanBounds(lowerBound, upperBound),
                duration,
                machine,
            )
        }
    }

fun main() {
    val (spec, instance) = taillard
    val bounds = instance.bounds
    // A number selects an instance by its position, so a seed is no selector.
    val examples =
        listOf("flow-shop-second" to Params.of("instance", "2"), "job-shop" to Params.of())
    for ((example, params) in examples) {
        val data = spec.read(Path.of("formats/taillard/cases/$example/input.txt"), params)
        println(
            "instance ${data[instance.name]}: ${data[instance.nJobs]} jobs on " +
                "${data[instance.nMachines]} machines, " +
                "bounds ${data[bounds.lower]}..${data[bounds.upper]}"
        )
        // Each kind of instance reads the durations.
        for (row in checkNotNull(data[instance.duration])) {
            println("  durations ${row.contentToString()}")
        }
        data[instance.machine]?.forEach { println("  machines ${it.contentToString()}") }
    }
}
