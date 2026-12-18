package dev.gecode.iris.kotlin.build

import dev.gecode.iris.build.BuildException
import dev.gecode.iris.build.FloatField
import dev.gecode.iris.build.IntField
import dev.gecode.iris.build.NumField
import dev.gecode.iris.build.StringField
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows

/** Returns the line after the caller's. */
internal fun next(): Int =
    StackWalker.getInstance().walk { it.skip(1).findFirst().get() }.lineNumber + 1

/** Checks that [failure] names line [line] of this file. */
private fun assertNamesLine(line: Int, failure: BuildException) {
    val site = failure.callSite()
    assertEquals("BuilderTest.kt", site?.fileName, failure.message)
    assertEquals(line, site?.lineNumber, failure.message)
}

/** The line of [matrix] that defines its entry. */
internal var matrixLine = 0

/** A helper: an `n` by `n` matrix named [name], made through the caller's scope. */
context(scope: Scope0)
fun matrix(name: String, n: IntField<Long>): IntField<List<LongArray>> =
    scope.repeat(n) {
        repeat(n) {
            matrixLine = next()
            read(name, int())
        }
    }

class BuilderTest {
    private fun source(body: SpecScope.() -> Unit): String = irisBuilder(body = body).source()

    @Test
    fun everyBlockPrintsItsStatement() {
        assertEquals(
            EVERY_BLOCK,
            source {
                stop("END")
                separators(";")
                ignoreTrailing()
                val n = read("n", int())
                val records =
                    repeat(n) {
                        read("a", int())
                        record
                    }
                val b: FloatField<Double?> = ifThen(n gt 1) { read("b", float()) }
                val c: NumField<Number?> = elseIf(n gt 0) { read("c", num()) }
                val d: StringField<String?> = otherwise { read("d", word()) }
                repeatUntilEof { skipLine() }
                val end = forwardString("_")
                repeatUntil(until("end").store(end)) { read("e", rest()) }
                val x by capture(int())
                val f: IntField<Long?> =
                    sections(until("STOP"), skipOther()) {
                        arm("A ", x)
                        val f = optionalArm("B") { read("f", int()) }
                        arm("C", last = true)
                        f
                    }
                instances {}
                check(count(records) ge 0)
                listOf(b, c, d, f)
            },
        )
    }

    @Test
    fun operatorsPrintTheirIrisOperators() {
        val text = source {
            val a = read("a", int())
            val b = read("b", int())
            val f = read("f", float())
            val s = read("s", word())
            check((a + b) * 2 - a / b lt -a % 3)
            check((a le b) and !(a eq 1) or (b ne a))
            check((a ge 0) and (f gt 0.5) and (s eq "x") and (s ne lit("y")))
            check(-f lt f.neg())
            check(a.pow(2) eq -(-b))
            read("r", a..b)
            read("u", 0..<a)
        }
        assertEquals(
            """
            a: int
            b: int
            f: float
            s: word
            check (a + b) * 2 - a / b < -a % 3
            check a <= b && !(a == 1) || b != a
            check a >= 0 && f > 0.5 && s == "x" && s != "y"
            check -f < -f
            check a ^ 2 == --b
            r: a..b
            u: 0..<a

            """
                .trimIndent(),
            text,
        )
    }

    /** Principle 3: a name-based definition of a declared name is a redefinition by mistake. */
    @Test
    fun aHelperCalledTwiceWithOneNameFailsAtTheHelpersLine() {
        val failure =
            assertThrows<BuildException> {
                irisBuilder {
                    val n = read("n", atLeast(0))
                    matrix("a", n)
                    matrix("a", n)
                }
            }
        assertEquals(BuildException.Kind.REDEFINITION, failure.kind(), failure.message)
        assertNamesLine(matrixLine, failure)
    }

    @Test
    fun everyDefinitionByNameTakesOnlyANewName() {
        var line = 0
        val definitions: List<Scope0.() -> Unit> =
            listOf(
                {
                    line = next()
                    read("x", word())
                },
                {
                    line = next()
                    let("x", lit(1))
                },
                {
                    line = next()
                    let("x", lit("1").dynamic())
                },
                {
                    line = next()
                    param("x")
                },
                {
                    line = next()
                    param("x", lit(1.5))
                },
                {
                    line = next()
                    forwardInt("x")
                },
                {
                    line = next()
                    undefined("x")
                },
                {
                    line = next()
                    capture(int()).named("x")
                },
            )
        for (definition in definitions) {
            val failure =
                assertThrows<BuildException> {
                    irisBuilder {
                        read("x", int())
                        definition()
                    }
                }
            assertEquals(BuildException.Kind.REDEFINITION, failure.kind(), failure.message)
            assertNamesLine(line, failure)
        }
    }

    @Test
    fun aHelpersStatementNamesTheHelpersLine() {
        val failure =
            assertThrows<BuildException> { irisBuilder { matrix("1a", read("n", int())) } }
        assertNamesLine(matrixLine, failure)
    }

    @Test
    fun aStatementNamesTheCallersLine() {
        var line = 0
        val failure =
            assertThrows<BuildException> {
                irisBuilder {
                    line = next()
                    read("1x", int())
                }
            }
        assertNamesLine(line, failure)
    }

    @Test
    fun aCheckOfTheWholeSpecNamesTheCallersLine() {
        var line = 0
        val builder = irisBuilder {
            val n = read("n", int())
            ifThen(n gt 0) {
                line = next()
                read(int0("x"), int())
            }
        }
        assertNamesLine(line, assertThrows<BuildException> { builder.build() })
    }

    @Test
    fun aKeptScopeIsNotOpen() {
        var kept: Scope0? = null
        val failure =
            assertThrows<IllegalStateException> {
                irisBuilder {
                    instances { kept = this }
                    kept?.check(lit(1))
                }
            }
        assertTrue("innermost open block" in failure.message.orEmpty(), failure.message)
        assertThrows<IllegalStateException> {
            irisBuilder { repeat(1) { this@irisBuilder.skipLine() } }
        }
    }

    @Test
    fun anOuterBuildersScopeIsNotOpenInANestedBuilder() {
        val failure =
            assertThrows<IllegalStateException> {
                irisBuilder {
                    val outer = this
                    irisBuilder { outer.read("x", int()) }
                }
            }
        assertTrue("another builder" in failure.message.orEmpty(), failure.message)
        val outer = irisBuilder {
            val inner = irisBuilder { read("y", int()) }
            read("x", int())
            inner.source()
        }
        assertEquals("x: int\n", outer.source())
        assertEquals("y: int\n", outer.handles)
    }
}

/** What [BuilderTest.everyBlockPrintsItsStatement] prints. */
private val EVERY_BLOCK =
    """
    stop "END"
    separators ";"
    ignore trailing
    n: int
    repeat n as records_1 {
      a: int
    }
    if n > 1 {
      b: float
    } else if n > 0 {
      c: num
    } else {
      d: word
    }
    repeat until eof {
      skip line
    }
    repeat until "end" store _ {
      e: rest
    }
    sections until "STOP" skip other {
      "A {x:int}"
      "B" optional {
        f: int
      }
      "C" last
    }
    instances {}
    check count(records_1) >= 0

    """
        .trimIndent()
