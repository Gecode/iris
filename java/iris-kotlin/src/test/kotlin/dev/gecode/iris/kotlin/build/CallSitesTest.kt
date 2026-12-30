package dev.gecode.iris.kotlin.build

import dev.gecode.iris.ErrorCode
import dev.gecode.iris.IrisException
import dev.gecode.iris.Spec
import dev.gecode.iris.build.BuildException
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows

/** Every error names the line of its statement in this file. */
class CallSitesTest {
    private var line = 0

    /** Expects the error of a read or a check on the line after the caller's. */
    private fun next() {
        line = callerLine() + 1
    }

    private fun callerLine(): Int =
        StackWalker.getInstance()
            .walk { frames -> frames.skip(2).findFirst().orElseThrow() }
            .lineNumber

    private fun assertHere(site: StackTraceElement?) {
        assertEquals("CallSitesTest.kt:$line", "${site?.fileName}:${site?.lineNumber}")
    }

    private fun readFails(spec: Spec, input: String, code: ErrorCode) {
        val failure = assertThrows<IrisException> { spec.read(input) }
        assertEquals(code, failure.code())
        assertHere(failure.callSite().orElseThrow())
    }

    @Test
    fun aFailedCheckNamesTheCheckInItsNestedBlock() {
        val machine = int2("jobs.steps.machine")
        val spec = irisSpec {
            read(record1("jobs"), array(2).line()) {
                read(record2("jobs.steps"), array(2)) { read(machine, atLeast(0)) }
                next()
                check(distinct(machine), "machine used twice")
            }
        }
        readFails(spec, "0 1\n1 1\n", ErrorCode.E_CHECK_FAILED)
    }

    @Test
    fun aMissingInputNamesTheStatementThatRead() {
        val spec = irisSpec {
            read(intField("n"), int())
            next()
            read(int1("xs"), array(intField("n"), int()))
        }
        readFails(spec, "3 1 2", ErrorCode.E_INPUT_MISSING)
    }

    private fun StatementScope.positive(name: String) {
        next()
        read(intField(path(name)), atLeast(1))
    }

    @Test
    fun aHelperRecordsItsOwnLine() {
        val spec = irisSpec { read(recordField("r")) { positive("x") } }
        readFails(spec, "0", ErrorCode.E_INPUT_BOUNDS)
    }

    /** The language refuses the statement on the line after [next], whatever its form. */
    private fun rejects(body: SpecScope.() -> Unit) {
        assertHere(assertThrows<BuildException> { irisSpec(body) }.callSite())
    }

    /** Each statement names `nowhere`, which is not in scope, or repeats a name. */
    @Test
    fun everyReadAndDefinitionNamesItsLine() {
        val nowhere = name("nowhere")
        val x = intField("x")
        val r = recordField("r")
        rejects {
            next()
            read(x, atLeast(nowhere))
        }
        rejects {
            next()
            read(record1("r"), array(nowhere).line()) {}
        }
        rejects {
            read(r) {}
            next()
            read(r) {}
        }
        rejects {
            next()
            discard(atLeast(nowhere))
        }
        rejects {
            next()
            discard(array(nowhere)) {}
        }
        rejects {
            next()
            compute(x, nowhere.asInt())
        }
        rejects {
            next()
            let("y", nowhere)
        }
        rejects {
            next()
            defineType("T", atLeast(nowhere))
        }
        rejects {
            next()
            defineType("T", array(nowhere)) {}
        }
    }

    @Test
    fun checksPatternsAndSettingsNameTheirLine() {
        val nowhere = name("nowhere")
        val x = intField("x")
        rejects {
            next()
            check(nowhere gt 0, "message")
        }
        rejects {
            next()
            checkAt(lit(true), nowhere, "message")
        }
        rejects {
            read(x, int())
            next()
            readLine("{}", capture(x, int()))
        }
        rejects {
            next()
            sections(until("END {}", capture(x, atLeast(nowhere)))) {}
        }
        rejects {
            next()
            param(intParam("p"), int().withDefault(nowhere))
        }
        rejects {
            next()
            instances(count = nowhere) { read(x, int()) }
        }
    }

    @Test
    fun everyArmNamesItsLine() {
        val nowhere = name("nowhere")
        val x = intField("x")
        rejects {
            sections(untilEof()) {
                next()
                arm(x, "X", atLeast(nowhere))
            }
        }
        rejects {
            sections(untilEof()) {
                next()
                arm(record1("r"), "R", after(array(nowhere).line())) {}
            }
        }
        rejects {
            sections(untilEof()) {
                next()
                discardArm("R", keyed(range(nowhere, 2))) {}
            }
        }
        rejects {
            read(variantField("t"), choice()) {
                whenToken("a", "a") {}
                next()
                whenLine("a", "a") {}
            }
        }
        rejects {
            read(variantField("t"), choice()) {
                next()
                otherwise("not a name") {}
            }
        }
    }

    /** The layer hides no frame of the program: a class of the caller is never skipped. */
    @Test
    fun aStatementInALambdaOfTheProgramNamesTheLambda() {
        rejects {
            listOf("x", "x").forEach { name ->
                next()
                read(intField(name), int())
            }
        }
    }
}
