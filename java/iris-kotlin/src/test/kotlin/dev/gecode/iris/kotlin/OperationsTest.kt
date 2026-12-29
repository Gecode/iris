package dev.gecode.iris.kotlin

import dev.gecode.iris.ErrorClass
import dev.gecode.iris.ErrorCode
import dev.gecode.iris.InstanceKey
import dev.gecode.iris.IrisException
import dev.gecode.iris.Library
import dev.gecode.iris.PathElement
import dev.gecode.iris.ReadOptions
import dev.gecode.iris.ResourceStopException
import dev.gecode.iris.Selector
import dev.gecode.iris.Spec
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows

/** The operations of a reader spec from Kotlin, mostly as Java declares them. */
class OperationsTest {
    private val limited =
        """
        param longest: 0..Gecode.max_int = Gecode.max_int
        xs: line [] 0..longest
        """
            .trimIndent() + "\n"

    private val gecode = Library.of("Gecode").with("max_int", Int.MAX_VALUE)

    /** Three instances under a shared top, of which the second is rejected. */
    private val named =
        Spec.parse(
            "top: line int\ninstances key name {\n  line \"{name:word} {x:int}\"\n  check x >= 0 \"negative\"\n}\n"
        )
    private val three = "9\na 1\nb -2\nc 3\n"

    @Test
    fun aLibraryAndAParameterBoundARead() {
        val spec = Spec.parse(limited, "limited.iris", listOf(gecode))
        assertEquals(Int.MAX_VALUE, spec.read("${Int.MAX_VALUE}\n")["xs"].toIntArray().single())

        val options = ReadOptions.of().withParams(mapOf("longest" to "8").toParams())
        val failure =
            assertThrows<IrisException> { spec.read("7 9\n".toByteArray(), "in.txt", options) }
        assertEquals(ErrorCode.E_INPUT_BOUNDS, failure.code())
        assertEquals("in.txt", failure.error().inputSpan?.origin())

        val beyond = ReadOptions.of().withParams(mapOf("longest" to "$above").toParams())
        val refused =
            assertThrows<IrisException> { spec.read("7\n".toByteArray(), "in.txt", beyond) }
        assertEquals(ErrorCode.E_CALL_PARAMETER, refused.code())
    }

    private val above = Int.MAX_VALUE.toLong() + 1

    @Test
    fun anIntConstantIsTheJavaConstant() {
        val constants = Library.of("L").with("a", Int.MIN_VALUE.toLong()).constants()
        assertEquals(constants, Library.of("L").with("a", Int.MIN_VALUE).constants())
    }

    @Test
    fun anInstanceIsSelectedByKeyOrIndex() {
        assertEquals(3, named.read(three, Selector.key("c"))["x"].asLong())
        val first = named.read(three, Selector.index(0))
        assertEquals(1, first["x"].asLong())
        assertEquals(9, first["top"].asLong())
        val rejected = assertThrows<IrisException> { named.read(three, Selector.key("b")) }
        assertEquals("x", PathElement.text(checkNotNull(rejected.error().path())))
    }

    @Test
    fun aCatalogEntryIsDestructured() {
        val lines =
            named.catalog(three).map { (index, key, rejection) ->
                val name =
                    when (key) {
                        is InstanceKey.StringKey -> key.value
                        is InstanceKey.IntKey -> key.value.toString()
                        null -> "-"
                    }
                "$index $name ${rejection?.code}"
            }
        assertEquals(listOf("0 a null", "1 b E_CHECK_FAILED", "2 c null"), lines)
        val (_, _, rejection) = named.catalog(three)[1]
        assertEquals(ErrorClass.CHECK, rejection?.errorClass())
        assertEquals(1L, rejection?.instance)
    }

    @Test
    fun allInstancesShareTheTopAndOutliveALaterRead() {
        val spec = Spec.parse("top: line int\ninstances {\n  xs: line [] int\n}\n")
        val instances = spec.readAll("9\n1 2\n3\n")
        val second = instances[1]["xs"]
        spec.readAll("8\n4 5\n6\n7\n")
        assertThrows<IrisException> { spec.readAll("8\nx\n") }
        assertEquals(listOf(9L, 9L), instances.map { it["top"].asLong() })
        assertEquals(
            listOf(listOf(1, 2), listOf(3)),
            instances.map { it["xs"].toIntArray().toList() },
        )
        assertEquals("[3]", second.toString())
        val (first, _) = instances.asList()
        val top: Int by first
        assertEquals(9, top)
    }

    @Test
    fun aStopIsNotAnIrisException() {
        val spec = Spec.parse("n: 0..\nxs: [n] int\n")
        val input = "3 1 2 3".toByteArray()
        val little = ReadOptions.of().withMaxWork(2)
        val stop = assertThrows<RuntimeException> { spec.read(input, "in.txt", little) }
        assertEquals(ResourceStopException::class, stop::class)
        assertEquals(
            3,
            spec.read(input, "in.txt", ReadOptions.of().withMaxWork(1000))["n"].asLong(),
        )
    }

    @Test
    fun anErrorIsReadThroughItsProperties() {
        val spec = Spec.parse("jobs: [2] { d: 0.. }\n")
        val error = assertThrows<IrisException> { spec.read("1 -1", "in.txt") }.error()
        assertEquals(ErrorCode.E_INPUT_BOUNDS, error.code)
        assertEquals(2L, error.inputSpan?.start)
        val path =
            error.path.orEmpty().joinToString("/") { step ->
                when (step) {
                    is PathElement.Name -> step.name
                    is PathElement.Index -> step.index.toString()
                }
            }
        assertEquals("jobs/1/d", path)
    }
}
