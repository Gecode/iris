package dev.gecode.iris.kotlin

import dev.gecode.iris.Data
import dev.gecode.iris.NarrowingException
import dev.gecode.iris.PathElement
import dev.gecode.iris.Schema
import dev.gecode.iris.Spec
import dev.gecode.iris.Value
import java.math.BigDecimal
import java.math.BigInteger
import kotlin.jvm.optionals.getOrNull
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows

/** Every kind of value through the Kotlin extensions, and the properties that read fields. */
class DataTest {
    private enum class Shape {
        CIRCLE,
        BOX,
    }

    private val above = Int.MAX_VALUE.toLong() + 1

    private val shapes =
        """
        shapes: [2] choice {
          "c" => circle { r: int }
          "b" => box { w: int, h: int }
        }
        """
            .trimIndent()

    private fun read(spec: String, input: String): Data = Spec.parse("$spec\n").read(input)

    private fun assertMisfit(path: String, value: Long, conversion: () -> Unit) {
        val failure = assertThrows<NarrowingException> { conversion() }
        assertEquals(path, PathElement.text(failure.path()))
        assertEquals(value, failure.value())
    }

    @Test
    fun wideIntegersStayExact() {
        val data =
            read("a: int\nb: bigint\nbs: [2] bigint", "${Long.MIN_VALUE} ${"9".repeat(40)} 1 2")
        assertEquals(Long.MIN_VALUE, data["a"].asLong())
        assertEquals(BigInteger("9".repeat(40)), data["b"].asBigInteger())
        assertArrayEquals(
            arrayOf(BigInteger.ONE, BigInteger.TWO),
            data["bs"].toBigIntegerArray(),
        )
        assertThrows<IllegalStateException> { data["b"].asLong() }
        assertThrows<IllegalStateException> { data["bs"].toLongArray() }
    }

    @Test
    fun aFailedConversionNamesThePathFromTheRoot() {
        val data =
            read("n: 0..\njobs: [n] line {\n  m: 0..\n  xs: [m] int\n}", "2\n1 7\n2 5 $above\n")
        assertMisfit("jobs[1].xs[1]", above) { data["jobs"][1]["xs"].toIntArray() }
        val projected = data["jobs"].project("xs")
        assertArrayEquals(intArrayOf(7), projected[0].toIntArray())
        assertMisfit("jobs[1].xs[1]", above) { projected[1].toIntArray() }
        assertEquals(above, projected[1][1].asLong())
    }

    @Test
    fun readsBoolsAndStrings() {
        val data = read("s: word\nn: int\nb = n > 1", "x 2")
        assertEquals("x", data["s"].asString())
        assertTrue(data["b"].asBoolean())
        assertThrows<IllegalStateException> { data["n"].asBoolean() }
        assertThrows<IllegalStateException> { data["n"].asString() }
    }

    @Test
    fun aMatrixIsReadByCellRowAndCopy() {
        val cost = read("cost: matrix[2, 3] int", "1 2 3 4 5 $above")["cost"]
        assertEquals(2, cost.asMatrix().rows())
        assertEquals(3, cost.asMatrix().columns())
        assertEquals(2, cost[0, 1].asLong())
        assertEquals("[4,5,$above]", cost[1].toString())
        assertArrayEquals(longArrayOf(1, 2, 3, 4, 5, above), cost.toLongArray())
        assertMisfit("cost[1][2]", above) { cost.toIntArray() }
        assertEquals(
            listOf(6L, 9L + above),
            cost.asSequence().map { it.toLongArray().sum() }.toList(),
        )
        assertEquals(listOf(1L, 2L, 3L), cost.leaves().take(3).map { it.asLong() }.toList())
        assertThrows<IllegalStateException> { cost.asArray() }
        assertThrows<IllegalStateException> { cost[0, 1, 0] }
    }

    @Test
    fun anEmptyMatrixKeepsItsOtherDimension() {
        val data = read("n: 0..\nm: 0..\na: matrix[n, m] int\nb: matrix[m, n] float", "0 3")
        assertEquals(0 to 3L, data["a"].asMatrix().run { rows() to columns() })
        assertEquals(3 to 0L, data["b"].asMatrix().run { rows() to columns() })
        assertEquals(0, data["a"].toIntArray().size)
        assertEquals(0, data["b"].toDoubleArray().size)
        assertEquals(3, data["b"].asSequence().count())
        assertEquals(0, data["b"].leaves().count())
    }

    @Test
    fun anAbsentValueIsNull() {
        val spec = "sections until eof {\n  optional best: \"b\" int\n  optional top: \"t\" int\n}"
        val data = read(spec, "t 4\n")
        assertNull(data["best"].orNull())
        assertEquals(4, data["top"].orNull()?.asLong())
        assertThrows<IllegalStateException> { data["best"].asLong() }
        assertThrows<IllegalArgumentException> { data["missing"].orNull() }

        val best: Long? by data
        val top: Int? by data
        assertNull(best)
        assertEquals(4, top)
        val required = {
            val best: Long by data
            best
        }
        assertThrows<IllegalStateException> { required() }
        val absent = {
            val best: Value by data
            best
        }
        assertTrue(absent() is Value.AbsentValue)
        assertEquals(listOf("best", "top"), data.root().fields().map { it.first }.toList())
    }

    @Test
    fun anEnumMakesTheArmsExhaustive() {
        val areas =
            read(shapes, "c 2 b 3 4")["shapes"]
                .asSequence()
                .map { it.asVariant() }
                .map { shape ->
                    when (shape.tagAs<Shape>()) {
                        Shape.CIRCLE -> 3 * shape["r"].asLong() * shape["r"].asLong()
                        Shape.BOX -> shape["w"].asLong() * shape["h"].asLong()
                    }
                }
        assertEquals(listOf(12L, 12L), areas.toList())
    }

    private enum class Round {
        CIRCLE
    }

    private enum class Twice {
        CIRCLE,
        BOX,
        Box,
    }

    @Test
    fun anEnumThatDoesNotCoverTheArmsFailsAtOnce() {
        val circle = read(shapes, "c 2 c 3")["shapes"][0].asVariant()
        val missing = assertThrows<IllegalArgumentException> { circle.tagAs<Round>() }
        assertEquals("arm 'box' matches [] of [CIRCLE]", missing.message)
        val ambiguous = assertThrows<IllegalArgumentException> { circle.tagAs<Twice>() }
        assertEquals("arm 'box' matches [BOX, Box] of [CIRCLE, BOX, Box]", ambiguous.message)
    }

    @Test
    fun aVariantIsDestructuredAndReadThroughItsArm() {
        val box = read(shapes, "c 2 b 3 4")["shapes"][1]
        val (tag, arm) = box.asVariant()
        assertEquals("box", tag)
        assertEquals(listOf("w", "h"), arm.names())
        assertEquals(4, box["h"].asLong())
        assertEquals(3, box.project("w").asLong())
        assertEquals("[(w, 3), (h, 4)]", box.fields().toList().toString())
        val h: Int by box
        assertEquals(4, h)
        assertThrows<IllegalArgumentException> { box["r"] }
    }

    @Test
    fun aPropertyReadsTheFieldOfItsName() {
        val data =
            read(
                "i: int\nb: bigint\nf: float\ns: word\nt = i > 0\nxs: [2] int\nc: matrix[1, 1] int",
                "$above 5 0.5 x 1 2 3",
            )
        val i: Long by data
        val b: BigInteger by data
        val f: Double by data
        val s: String by data
        val t: Boolean by data
        val xs: Value.ArrayValue by data
        val c: Value.MatrixValue by data
        assertEquals(listOf(above, BigInteger("5"), 0.5, "x", true), listOf(i, b, f, s, t))
        assertEquals(3, xs.getLong(0) + xs.getLong(1))
        assertEquals(3, c.getInt(0, 0))
        val narrow = {
            val i: Int by data
            i
        }
        assertMisfit("i", above) { narrow() }
    }

    @Test
    fun aPropertyOfAnotherTypeIsMisuse() {
        val data = read("i: int\nxs: [1] { a: int }", "1 2")
        val asFloat = {
            val i: Double by data
            i
        }
        val asShort = {
            val i: Short by data
            i
        }
        val missing = {
            val j: Int by data
            j
        }
        val ofArray = {
            val a: Int by data["xs"]
            a
        }
        assertThrows<IllegalStateException> { asFloat() }
        assertThrows<IllegalArgumentException> { asShort() }
        assertThrows<IllegalArgumentException> { missing() }
        assertThrows<IllegalStateException> { ofArray() }
    }

    @Test
    fun decimalsKeepTheirPlacesInTheSchema() {
        val data =
            read(
                "type Cents = decimal places 2\nprice: Cents\nn: int\nxs: [2] Cents\nm: matrix[1, 1] Cents",
                "1.5 3 0.01 2 4",
            )
        assertEquals(150, data["price"].asLong())
        val price: BigDecimal by data
        assertEquals(BigDecimal("1.50"), price)
        val places = checkNotNull(data["xs"].schema().decimalPlaces)
        assertEquals(
            listOf(BigDecimal("0.01"), BigDecimal("2.00")),
            data["xs"].toLongArray().map { BigDecimal.valueOf(it, places) },
        )
        assertEquals(2, data["m"].schema().decimalPlaces)
        assertEquals(2, Schema.OptionalSchema(data["xs"].schema()).decimalPlaces)
        assertEquals(2, data.schema().field("price").getOrNull()?.decimalPlaces)
        assertNull(data.schema().field("n").getOrNull()?.decimalPlaces)
        assertNull(data.schema().decimalPlaces)
        val n = {
            val n: BigDecimal by data
            n
        }
        assertThrows<IllegalStateException> { n() }
    }
}
