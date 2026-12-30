package dev.gecode.iris.kotlin

import dev.gecode.iris.build.BuildException
import dev.gecode.iris.build.Builder
import dev.gecode.iris.build.IntField
import dev.gecode.iris.build.Iris.arm
import dev.gecode.iris.build.Iris.array
import dev.gecode.iris.build.Iris.atLeast
import dev.gecode.iris.build.Iris.block
import dev.gecode.iris.build.Iris.builder
import dev.gecode.iris.build.Iris.check
import dev.gecode.iris.build.Iris.distinct
import dev.gecode.iris.build.Iris.int2
import dev.gecode.iris.build.Iris.intField
import dev.gecode.iris.build.Iris.line
import dev.gecode.iris.build.Iris.optional
import dev.gecode.iris.build.Iris.read
import dev.gecode.iris.build.Iris.record1
import dev.gecode.iris.build.Iris.record2
import dev.gecode.iris.build.Iris.sections
import dev.gecode.iris.build.Iris.stringField
import dev.gecode.iris.build.Iris.until
import dev.gecode.iris.build.Iris.word
import dev.gecode.iris.build.StringField
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows

/**
 * Builds and reads a reader spec from Kotlin through the Java builder, whose handles have types.
 */
class JavaBuilderTest {
    private val name: StringField<String?> = optional(stringField("name"))
    private val n: IntField<Long> = intField("n")
    private val machine: IntField<List<LongArray>> = int2("jobs.steps.machine")

    private val shop: Builder = builder {
        sections(until("jobs")) { arm(name, "name", optional(), word()) }
        read(n, atLeast(0))
        read(
            record1("jobs"),
            array(
                n,
                line(
                    block {
                        read(
                            record2("jobs.steps"),
                            array(n, block { read(machine, atLeast(0).below(n)) }),
                        )
                        check(distinct(machine), "a job uses a machine twice")
                    }
                ),
            ),
        )
    }

    @Test
    fun typedHandlesHaveKotlinTypes() {
        val data = shop.build().read("jobs\n2\n0 1\n1 0\n")
        val jobs: Long = data[n]
        val label: String? = data[name]
        val machines: List<LongArray> = data[machine]
        assertEquals(2, jobs)
        assertNull(label)
        assertEquals(listOf(1L, 0L), machines[1].toList())
    }

    @Test
    fun anErrorNamesTheKotlinLine() {
        val failure = assertThrows<BuildException> { builder { readTwice() }.build() }
        assertEquals("readTwice", failure.callSite()?.methodName)
        assertEquals("JavaBuilderTest.kt", failure.callSite()?.fileName)
    }

    /** `n` twice in one record, which the language refuses at the second call. */
    private fun readTwice() {
        read(n, atLeast(0))
        read(n, atLeast(1))
    }
}
