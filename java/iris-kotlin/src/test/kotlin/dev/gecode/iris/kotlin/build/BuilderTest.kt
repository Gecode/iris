package dev.gecode.iris.kotlin.build

import dev.gecode.iris.Library
import dev.gecode.iris.build.BuildException
import dev.gecode.iris.build.BuildException.Kind
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows

/** Records, dynamic fields, helpers and the checks of the builder itself. */
class BuilderTest {
    @Test
    fun recordsTagsAndLibraryConstants() {
        val shape = variantField("shape")
        val r = intField("shape.r")
        val builder = irisBuilder {
            read(shape, choice()) { whenToken("circle", "circle") { read(r, int()) } }
            check(shape isTag "circle", "a circle")
            check(shape[r] ge 0, "positive")
            check(shape.member("r") ge 0, "positive")
            check(name("shape") isTag "circle", "named")
            check(lit(1) le library("Gecode", "max_int"), "bounded")
            checkAt(r gt 0, r, "located")
        }
        assertEquals(
            """
            shape: choice {
              "circle" => circle {
                r: int
              }
            }
            check shape is circle "a circle"
            check shape.r >= 0 "positive"
            check shape.r >= 0 "positive"
            check shape is circle "named"
            check 1 <= Gecode.max_int "bounded"
            check shape.r > 0 at shape.r "located"
            """
                .trimIndent() + "\n",
            builder.source(),
        )
        builder.build(listOf(Library.of("Gecode").with("max_int", 2147483647L)))
    }

    /** `jobs[0][machine]` projects a record, and a binder over records starts its paths there. */
    @Test
    fun recordsOfArrays() {
        val n = intField("n")
        val jobs = record1("jobs")
        val steps = record2("jobs.steps")
        val machine = int2("jobs.steps.machine")
        prints(
            """
            n: int
            jobs: [n] line {
              steps: [n] {
                machine: 0..<n
              }
            }
            check all(job in jobs: all(step in job.steps: step.machine < n)) "machine"
            check distinct(jobs[0].steps.machine) "first"
            """
        ) {
            read(n, int())
            read(jobs, array(n).line()) { read(steps, array(n)) { read(machine, 0..<n) } }
            check(
                over(jobs).named("job").all { job ->
                    over(job[steps]).named("step").all { step -> step[machine] lt n }
                },
                "machine",
            )
            check(distinct(jobs.at(0)[machine]), "first")
        }
    }

    @Test
    fun dynamicForms() {
        val y = dynamic("t.y")
        prints(
            """
            t: choice {
              "a" => a {
                y: int
                check y > 0 && y != 7 "positive"
              }
              "b" => b {
                y: float
                check y * 2.0 > 0.0 || -y == 1.0 "positive"
              }
              "c" => c {
                y: word
                check y == "x" "x"
              }
              "d" => d {
                y: {}
              }
            }
            u = 1 + 2
            v = !(true == false)
            """
        ) {
            read(variantField("t"), choice()) {
                whenToken("a", "a") {
                    read(y, int())
                    check((y gt 0) and (y ne 7), "positive")
                }
                whenToken("b", "b") {
                    read(y, float())
                    check((y.asFloat() * 2.0 gt 0.0) or (-y eq 1.0), "positive")
                }
                whenToken("c", "c") {
                    read(y, word())
                    check(y eq "x", "x")
                }
                whenToken("d", "d") { read(y) {} }
            }
            compute(dynamic("u"), lit(1).dynamic() + 2)
            compute(dynamic("v"), !(lit(true).dynamic() eq false).dynamic())
        }
    }

    private fun StatementScope.point() {
        read(intField(path("x")), int())
        read(intField(path("y")), int())
    }

    @Test
    fun aHelperIsAnExtensionThatNamesFieldsBelowTheOpenRecord() {
        prints(
            """
            depot: {
              x: int
              y: int
            }
            x: int
            y: int
            """
        ) {
            read(recordField("depot")) { point() }
            point()
        }
    }

    // The checks

    /** `@DslMarker` refuses an outer statement without a label. With one, the builder does. */
    @Test
    fun aStatementOfAnOuterBlockFails() {
        val failure =
            assertThrows<BuildException> {
                irisBuilder outer@{
                    read(recordField("r")) { this@outer.read(intField("r.x"), int()) }
                }
            }
        assertEquals(Kind.SCOPE, failure.kind())
        assertEquals("BuilderTest.kt", failure.callSite()?.fileName)
        assertTrue("not the innermost open one" in failure.message, failure.message)
    }

    /**
     * Also in a block of another type, where Java would report the statement for its own reason.
     */
    @Test
    fun aStatementAroundArmsFails() {
        val failure =
            assertThrows<BuildException> {
                irisBuilder outer@{
                    sections(untilEof()) { this@outer.sections(untilEof()) {} }
                }
            }
        assertEquals(Kind.SCOPE, failure.kind())
    }

    @Test
    fun aScopeKeptAfterItsBlockFails() {
        var kept: StatementScope? = null
        val failure =
            assertThrows<BuildException> {
                irisBuilder {
                    read(recordField("r")) { kept = this }
                    kept?.expect("x")
                }
            }
        assertEquals(Kind.SCOPE, failure.kind())
        assertThrows<IllegalStateException> { kept?.expect("x") }
    }

    /** The first failure stands, even if the body goes on. */
    @Test
    fun aFailureThatTheBodyCatchesIsThrownAgain() {
        val builder = irisBuilder outer@{
            read(recordField("r")) { runCatching { this@outer.expect("x") } }
        }
        assertEquals(Kind.SCOPE, assertThrows<BuildException> { builder.build() }.kind())
    }

    @Test
    fun wrongHandlesFail() {
        fun kind(body: SpecScope.() -> Unit) =
            assertThrows<BuildException> { irisSpec(body) }.kind()
        assertEquals(Kind.HANDLE, kind { read(int1("n"), int()) })
        assertEquals(Kind.HANDLE, kind { read(recordField("n"), array(2)) {} })
        assertEquals(Kind.REFERENCE, kind { read(intField("a.b"), int()) })
        assertEquals(Kind.PRINTABLE, kind { compute(floatField("n"), lit(Double.NaN)) })
        assertEquals(
            Kind.PRESENCE,
            kind { sections(untilEof()) { arm(intField("n"), "N", int(), optional()) } },
        )
    }
}
