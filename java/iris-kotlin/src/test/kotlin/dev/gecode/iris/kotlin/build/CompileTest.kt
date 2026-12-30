package dev.gecode.iris.kotlin.build

import java.io.ByteArrayOutputStream
import java.io.PrintStream
import java.nio.file.Path
import kotlin.io.path.createTempDirectory
import kotlin.io.path.writeText
import org.jetbrains.kotlin.cli.common.ExitCode
import org.jetbrains.kotlin.cli.jvm.K2JVMCompiler
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.io.TempDir

/**
 * Compiles user code against the builder with the module's own compiler arguments: typed reads have
 * the handles' types, and misuse fails to compile.
 */
class CompileTest {
    @TempDir lateinit var directory: Path

    private class Compilation(val exitCode: ExitCode, val messages: String)

    private fun compile(body: String): Compilation {
        val source = directory.resolve("Snippet.kt")
        source.writeText(
            """
            import dev.gecode.iris.Data
            import dev.gecode.iris.build.FloatField
            import dev.gecode.iris.build.IntField
            import dev.gecode.iris.kotlin.build.*

            private val n = intField("n")
            private val x = float1("x")
            private val w = optional(stringField("w"))
            private val ws = optionalString1("ws")

            """
                .trimIndent() + body
        )
        val messages = ByteArrayOutputStream()
        val arguments =
            listOf(
                source.toString(),
                "-d",
                createTempDirectory(directory).toString(),
                "-classpath",
                System.getProperty("java.class.path"),
                "-jdk-home",
                System.getProperty("java.home"),
                "-no-stdlib",
                "-no-reflect",
            ) + System.getProperty("iris.kotlinArguments").split(' ')
        val exitCode = K2JVMCompiler().exec(PrintStream(messages, true), *arguments.toTypedArray())
        return Compilation(exitCode, messages.toString())
    }

    private fun assertCompiles(body: String) {
        val compilation = compile(body)
        assertEquals(ExitCode.OK, compilation.exitCode, compilation.messages)
    }

    private fun assertFails(body: String, message: String) {
        val compilation = compile(body)
        assertEquals(ExitCode.COMPILATION_ERROR, compilation.exitCode, compilation.messages)
        assertTrue(message in compilation.messages, compilation.messages)
    }

    private fun assertStatementFails(statement: String, message: String) {
        assertFails("private val bad = irisBuilder { $statement }", message)
    }

    @Test
    fun readsHaveTheHandlesTypesWithoutPlatformTypes() {
        val compilation =
            compile(
                """
                private fun f(data: Data): Long = data[n]
                private fun g(data: Data): DoubleArray = data[x]
                private fun h(data: Data): String? = data[w]
                private fun i(data: Data): List<String?>? = data[ws]
                private fun j(data: Data): Long? = data[n]?.plus(1)
                """
                    .trimIndent()
            )
        assertEquals(ExitCode.OK, compilation.exitCode, compilation.messages)
        val warnings =
            compilation.messages.lines().filter { it.startsWith("warning:") || ": warning:" in it }
        assertEquals(1, warnings.size, compilation.messages)
        assertTrue("nnecessary safe call" in warnings.single(), compilation.messages)
    }

    @Test
    fun anOptionalFieldIsNotNonNull() {
        assertFails("private fun h(data: Data): String = data[w]", "actual 'String?'")
        assertFails("private fun h(data: Data): List<String> = data[ws]!!", "List<String?>")
    }

    @Test
    fun aHandleOfAnotherTypeIsRejected() {
        assertFails(
            "private val wrong: FloatField<Double> = intField(\"n\")",
            "expected 'FloatField<Double>', actual 'IntField<Long>'",
        )
        assertStatementFails("read(n, float())", "argument type mismatch")
        assertStatementFails("read(n, array(2)) {}", "argument type mismatch")
        assertStatementFails("compute(n, lit(1.5))", "FloatExpr")
    }

    @Test
    fun helpersNameTheReadersThatTheyTake() {
        val helper =
            """
            private fun StatementScope.values(
                a: IntReader, b: BigIntReader, c: FloatReader, d: StringReader,
            ) {
                read(n, a)
                read(bigintField("b"), b)
                read(floatField("c"), c)
                read(stringField("d"), d)
            }

            """
                .trimIndent()
        assertCompiles(
            helper +
                "private val s = irisSpec { values(0..n, bigint(), atLeastHalf(), oneOf(\"a\")) }\n" +
                "private fun atLeastHalf(): FloatReader = floatAtLeast(0.5)"
        )
        assertFails(
            helper +
                "private val s = irisSpec { values(array(2, int()), bigint(), float(), word()) }",
            "argument type mismatch",
        )
    }

    @Test
    fun aComparisonOfAStringWithANumberIsRejected() {
        assertStatementFails(
            "check(stringField(\"s\") lt 1, \"\")",
            "none of the following candidates is applicable",
        )
    }

    @Test
    fun aBlockHasOnlyTheStatementsOfItsReceiver() {
        val receiver = "cannot be called in this context with an implicit receiver"
        assertStatementFails("instances { comment(\"#\") }", receiver)
        assertStatementFails("sections(untilEof()) { read(n, int()) }", receiver)
        assertStatementFails("read(variantField(\"t\"), choice()) { expect(\"x\") }", receiver)
        assertStatementFails(
            "read(recordField(\"r\"), array(2)) { whenToken(\"a\", \"a\") {} }",
            "unresolved reference 'whenToken'",
        )
    }

    /** Kotlin's `check(Boolean)` would compare two handles while the spec is built. */
    @Test
    fun kotlinsOwnCheckIsRejected() {
        val message = "is deprecated. This is Kotlin's check"
        assertStatementFails("check(n == n)", message)
        assertStatementFails("check(n == n) { \"different\" }", message)
        assertStatementFails("read(record1(\"r\"), array(2)) { check(n == n) { \"\" } }", message)
        assertStatementFails("sections(untilEof()) { check(n == n) { \"\" } }", message)
        assertStatementFails("read(variantField(\"v\"), choice()) { check(n == n) }", message)
    }

    /** `label: after [n] line { ... }`: the language wants `after` before an opening. */
    @Test
    fun anArmTakesAnOpeningOnlyAfterAfter() {
        assertStatementFails(
            "sections(untilEof()) { arm(record1(\"r\"), \"R\", array(2).line()) {} }",
            "none of the following candidates is applicable",
        )
    }

    /** `label: after "R" int default 1`: a reader without a default follows `after`. */
    @Test
    fun anArmTakesOnlyAReaderAfterAfter() {
        val message = "none of the following candidates is applicable"
        assertStatementFails(
            "sections(untilEof()) { arm(n, after(\"N\"), int().withDefault(1)) }",
            message,
        )
        assertStatementFails(
            "sections(untilEof()) { arm(record1(\"r\"), after(\"R\"), keyed(1..2)) {} }",
            message,
        )
    }
}
