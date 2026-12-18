package dev.gecode.iris.kotlin

import dev.gecode.iris.Data
import dev.gecode.iris.ErrorClass
import dev.gecode.iris.ErrorCode
import dev.gecode.iris.IrisError
import dev.gecode.iris.IrisException
import dev.gecode.iris.PathElement
import dev.gecode.iris.Span
import dev.gecode.iris.consumer.JobShop
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows

/**
 * Reads the opening job shop of the Java consumer from Kotlin, through paths and projections, and
 * compares what Kotlin sees with what the consumer copies out of the same data.
 */
class JobShopTest {
    private val instance = "2\n2 0 4 1 3\n0\n"

    /** Copies data by walking it with the Kotlin extensions, as the consumer does in Java. */
    private fun shopOf(data: Data): JobShop =
        JobShop(
            data["jobs"]
                .asSequence()
                .map { job ->
                    JobShop.Job(
                        job["steps"]
                            .asSequence()
                            .map { step ->
                                JobShop.Step(step["machine"].asLong(), step["duration"].asLong())
                            }
                            .toList()
                    )
                }
                .toList()
        )

    private fun durationsOf(data: Data): List<List<Long>> =
        data["jobs"]
            .project("steps", "duration")
            .asSequence()
            .map { it.toLongArray().toList() }
            .toList()

    private fun failure(input: String): IrisError =
        assertThrows<IrisException> { JobShop.SPEC.read(input, "instance") }.error()

    private fun pathOf(error: IrisError): String = PathElement.text(checkNotNull(error.path()))

    @Test
    fun readsNestedRecordsThroughPaths() {
        val data = JobShop.SPEC.read(instance)
        assertEquals(1, data["jobs"][0]["steps"][1]["machine"].asLong())
        assertEquals(3, data["jobs"][0]["steps"][1]["duration"].asLong())
        assertEquals(0, data["jobs"][1]["m"].asLong())
        assertEquals(0, data["jobs"][1]["steps"].asArray().size())
        assertEquals(JobShop.of(data), shopOf(data))
    }

    @Test
    fun projectsTheDurationsWithTheEmptyJob() {
        val data = JobShop.SPEC.read(instance)
        assertEquals(listOf(listOf(4L, 3L), listOf()), durationsOf(data))
        assertEquals(JobShop.durations(data).map { it.toList() }, durationsOf(data))
        assertTrue(data.toJson().contains("{\"m\":0,\"steps\":[]}"), data.toJson())
    }

    @Test
    fun keepsAnEmptyJobInTheMiddle() {
        val data = JobShop.SPEC.read("3\n1 0 7\n0\n1 0 9\n")
        assertEquals(listOf(listOf(7L), listOf(), listOf(9L)), durationsOf(data))
        assertEquals(JobShop.of(data), shopOf(data))
    }

    @Test
    fun aRepeatedMachineFailsTheCheckOfItsJob() {
        val error = failure("1\n2 0 4 0 3\n")
        assertEquals(ErrorCode.E_CHECK_FAILED, error.code())
        assertEquals(ErrorClass.CHECK, error.errorClass())
        assertEquals(Span("jobshop.iris", 91, 96, 8, 3), error.specSpan())
        assertEquals(Span("instance", 8, 9, 2, 7), error.inputSpan())
        assertEquals("jobs[0].steps[1].machine", pathOf(error))
    }

    @Test
    fun aMissingDurationIsMissingAtTheEndOfItsLine() {
        val error = failure("2\n1 0\n0\n")
        assertEquals(ErrorCode.E_INPUT_MISSING, error.code())
        assertEquals(Span("jobshop.iris", 81, 84, 6, 15), error.specSpan())
        assertEquals(Span("instance", 5, 5, 2, 4), error.inputSpan())
        assertEquals("jobs[0].steps[0].duration", pathOf(error))
    }

    @Test
    fun aLaterReadLeavesRetainedValuesIntact() {
        val first = JobShop.SPEC.read(instance)
        val step = first["jobs"][0]["steps"][1]
        val durations = first["jobs"].project("steps", "duration")
        val document = first.toJson()

        JobShop.SPEC.read("1\n1 0 9\n")
        assertThrows<IrisException> { JobShop.SPEC.read("1\n2 0 4 0 3\n") }

        assertEquals(3, step["duration"].asLong())
        assertEquals(
            listOf(listOf(4L, 3L), listOf()),
            durations.asSequence().map { it.toLongArray().toList() }.toList(),
        )
        assertEquals(document, first.toJson())
    }
}
