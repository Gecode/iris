package dev.gecode.iris.kotlin.build

import dev.gecode.iris.ErrorCode
import dev.gecode.iris.IrisException
import dev.gecode.iris.Selector
import dev.gecode.iris.Value.RecordValue
import dev.gecode.iris.build.IntField
import dev.gecode.iris.build.RecordField
import dev.gecode.iris.build.StringField
import java.nio.file.Path
import kotlin.io.path.Path
import kotlin.io.path.readText
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows

/** The running example of `docs/builders.md`. */
class JobshopTest {
    private val name: StringField<String?> = optional(stringField("name"))
    private val nJobs: IntField<Long> = intField("n_jobs")
    private val nMachines: IntField<Long> = intField("n_machines")
    private val steps: RecordField<List<List<RecordValue>>> = record2("jobs.steps")
    private val machine: IntField<List<LongArray>> = int2("jobs.steps.machine")
    private val duration: IntField<List<LongArray>> = int2("jobs.steps.duration")

    private val builder = irisBuilder {
        comment("#", "+++")
        ignoreBlankLines()
        instances(key = name) {
            sections(
                until("{} {}", capture(nJobs, atLeast(1)), capture(nMachines, atLeast(1))),
                skipOther = true,
            ) {
                arm(name, "instance", word(), optional())
            }
            read(record1("jobs"), array(nJobs).line()) { job() }
        }
    }

    private fun StatementScope.job() {
        read(steps, array(nMachines)) {
            read(machine, 0..<nMachines)
            read(duration, atLeast(0))
        }
        check(distinct(machine), "a job uses a machine twice")
    }

    private val format: Path = Path(System.getProperty("iris.repository"), "formats", "jobshop")

    private fun input(test: String): Path =
        format.resolve("cases").resolve(test).resolve("input.txt")

    @Test
    fun theBuilderPrintsTheFormatsReaderSpec() {
        assertEquals(format.resolve("jobshop.iris").readText(), builder.source())
    }

    @Test
    fun theHandlesReadTheFormatsCases() {
        val data = builder.build().read(input("jsplib"))
        val label: String? = data[name]
        assertNull(label)
        assertEquals(3L, data[nJobs])
        assertEquals(listOf(0L, 2L, 1L), data[machine][0].toList())
        assertEquals(listOf(4L, 3L, 2L), data[duration][2].toList())
        assertEquals(2L, data[steps][0][1].getLong("machine"))
        val chosen = builder.build().read(input("or-library"), Selector.key("handmade-or"))
        assertEquals("handmade-or", chosen[name])
    }

    @Test
    fun aFailedCheckNamesItsCall() {
        val error =
            assertThrows<IrisException> {
                builder.build().read(input("duplicate-machine"), Selector.key("handmade-invalid"))
            }
        assertEquals(ErrorCode.E_CHECK_FAILED, error.code())
        val site = error.callSite().orElseThrow()
        assertEquals("job", site.methodName)
        assertEquals("JobshopTest.kt", site.fileName)
    }
}
