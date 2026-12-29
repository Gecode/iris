package dev.gecode.iris.kotlin

import dev.gecode.iris.Data
import dev.gecode.iris.ErrorCode
import dev.gecode.iris.IrisException
import dev.gecode.iris.ReadOptions
import dev.gecode.iris.Spec
import dev.gecode.iris.Value
import java.math.BigInteger
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows

class ExtensionsTest {
    private fun read(spec: String, input: String): Data = Spec.parse(spec).read(input)

    /** Three records, whose `xs` are `[1, 2]`, `[]` and `[3]`. */
    private val rows: Value =
        read("n: 0..\nrows: [n] line {\n  m: 0..\n  xs: [m] int\n}\n", "3\n2 1 2\n0\n1 3\n")["rows"]

    @Test
    fun reportsThePackageLanguageVersion() {
        assertEquals("1.0", Spec.languageVersion())
    }

    @Test
    fun getSelectsByNameAndIndex() {
        assertEquals(2, rows[0]["xs"][1].asLong())
        assertEquals(1, rows[2]["m"].asLong())
    }

    @Test
    fun getFollowsSeveralIndices() {
        val data = read("grid: [2] [3] int\n", "1 2 3 4 5 6")
        assertEquals(6, data["grid"][1, 2].asLong())
        assertEquals(data["grid"][1][2].asLong(), data["grid"][1, 2].asLong())
    }

    @Test
    fun theCheckedFormsAreTheValuesOfTheJavaApi() {
        val record: Value.RecordValue = rows[0].asRecord()
        assertEquals(listOf("m", "xs"), record.names())
        assertEquals(3, rows.asArray().size())
        assertEquals(record.getArray("xs").getLong(0), rows[0]["xs"][0].asLong())
    }

    @Test
    fun getMisuseIsNotAnIrisException() {
        val data = read("a: [2] int\nb: int\n", "1 2 3")
        assertThrows<IllegalArgumentException> { data["missing"] }
        assertThrows<IndexOutOfBoundsException> { data["a"][2] }
        assertThrows<IllegalStateException> { data["a"][0, 0] }
        assertThrows<IllegalStateException> { data["b"][0] }
        assertThrows<IllegalStateException> { data["b"]["c"] }
        assertThrows<IllegalStateException> { data["a"].asLong() }
        assertThrows<IllegalStateException> { data["b"].asRecord() }
        assertThrows<IllegalStateException> { data["b"].project("c") }
        assertThrows<IllegalArgumentException> { rows.project("missing") }
    }

    @Test
    fun projectSelectsThroughArraysAndKeepsEmptyRows() {
        val lists = rows.project("xs").asSequence().map { it.toLongArray().toList() }.toList()
        assertEquals(listOf(listOf(1L, 2L), listOf(), listOf(3L)), lists)
        assertEquals("[3]", rows[2].project("xs").toString())
    }

    @Test
    fun convertsToPrimitiveArrays() {
        assertArrayEquals(intArrayOf(1, 2), rows[0]["xs"].toIntArray())
        assertArrayEquals(longArrayOf(1, 2), rows[0]["xs"].toLongArray())
    }

    @Test
    fun readsFloatsAsDoubles() {
        val data = read("x: float\nxs: [2] float\n", "0.5 1 -2e3")
        assertEquals(0.5, data["x"].asDouble())
        assertArrayEquals(doubleArrayOf(1.0, -2000.0), data["xs"].toDoubleArray())
        assertThrows<IllegalStateException> { data["x"].asLong() }
        assertThrows<IllegalStateException> { rows[0]["xs"].toDoubleArray() }
    }

    @Test
    fun readsTheArmOfAChoice() {
        val data = read("x: choice { \"p\" => p { top: bigint } }\n", "p 18446744073709551616")
        assertEquals("p", data["x"].asVariant().tag())
        assertEquals(
            BigInteger("18446744073709551616"),
            data["x"].asVariant().record()["top"].asBigInteger(),
        )
        assertThrows<IllegalStateException> { data["x"].asRecord() }
        assertThrows<IllegalStateException> { rows[0].asVariant() }
        assertThrows<IllegalStateException> { rows[0]["xs"].asBigInteger() }
    }

    @Test
    fun convertsARowOfARaggedArray() {
        val xs = rows.project("xs")
        assertArrayEquals(intArrayOf(1, 2), xs[0].toIntArray())
        assertArrayEquals(intArrayOf(), xs[1].toIntArray())
    }

    @Test
    fun eachArrayIsANewCopy() {
        val value = rows[0]["xs"]
        value.toIntArray()[0] = 9
        value.toLongArray()[0] = 9
        assertArrayEquals(longArrayOf(1, 2), value.toLongArray())
    }

    @Test
    fun anIntegerAboveTheRangeOfIntIsAnError() {
        val fits = read("a: [2] int\n", "${Int.MIN_VALUE} ${Int.MAX_VALUE}")["a"]
        assertArrayEquals(intArrayOf(Int.MIN_VALUE, Int.MAX_VALUE), fits.toIntArray())

        val above = Int.MAX_VALUE.toLong() + 1
        val value = read("a: [2] int\n", "1 $above")["a"]
        assertThrows<ArithmeticException> { value.toIntArray() }
        assertArrayEquals(longArrayOf(1, above), value.toLongArray())
    }

    @Test
    fun anIntIsNeverRoundedToADouble() {
        val value = read("a: [1] int\n", "9007199254740993")["a"]
        assertThrows<IllegalStateException> { value.toDoubleArray() }
        assertThrows<IllegalStateException> { value[0].asDouble() }
        assertArrayEquals(longArrayOf(9007199254740993), value.toLongArray())
    }

    @Test
    fun arrayMisuseIsNotAnIrisException() {
        assertThrows<IllegalStateException> { rows.toLongArray() }
        assertThrows<IllegalStateException> { rows.toIntArray() }
        assertThrows<IllegalStateException> { rows[0]["m"].toLongArray() }
    }

    @Test
    fun asSequenceViewsTheElements() {
        val sizes = rows.asSequence().map { row -> row["xs"].asArray().size() }.toList()
        assertEquals(listOf(2, 0, 1), sizes)
    }

    @Test
    fun aSequenceCanRunAgainAndStopEarly() {
        val elements = rows.asSequence()
        assertEquals(rows[0].toString(), elements.first().toString())
        assertEquals(3, elements.count())
    }

    @Test
    fun aSingleValueHasNoElements() {
        assertThrows<IllegalStateException> { rows[0]["m"].asSequence().count() }
    }

    @Test
    fun dataAsSequenceKeepsDefinitionOrder() {
        val data = read("b: int\na: int\n", "1 2")
        assertEquals(listOf("b", "a"), data.asSequence().map { (name, _) -> name }.toList())
        assertEquals(listOf(1L, 2L), data.asSequence().map { (_, it) -> it.asLong() }.toList())
    }

    @Test
    fun leavesWalkRaggedArraysInRowOrder() {
        assertEquals(listOf(1L, 2L, 3L), rows.project("xs").leaves().map { it.asLong() }.toList())
    }

    @Test
    fun leavesStopAtRecords() {
        assertEquals(listOf(2L, 0L, 1L), rows.leaves().map { it["m"].asLong() }.toList())
    }

    @Test
    fun leavesOfASingleValueAreTheValue() {
        val value = rows[0]["m"]
        assertEquals(listOf(value), value.leaves().toList())
    }

    @Test
    fun anEmptyArrayHasNoLeaves() {
        assertEquals(0, rows[1]["xs"].leaves().count())
    }

    @Test
    fun leavesWalkAValueOfManyDimensions() {
        val depth = 250
        val value = read("a: " + "[1] ".repeat(depth) + "int\n", "7")["a"]
        assertEquals(listOf(7L), value.leaves().map { it.asLong() }.toList())
    }

    @Test
    fun paramsComeFromAMapInItsOrder() {
        val params = mapOf("b" to "1", "a" to "2").toParams()
        assertEquals(listOf("b" to "1", "a" to "2"), params.values().toList())
    }

    @Test
    fun paramsOfAMapReachARead() {
        val spec = Spec.parse("param k: int = 1\na = k\n")
        val options = ReadOptions.of().withParams(mapOf("k" to "5").toParams())
        assertEquals(5, spec.read(byteArrayOf(), "input", options)["a"].asLong())
        assertEquals(1, spec.read("")["a"].asLong())
    }

    @Test
    fun paramsKeepTheirValuesWhenTheMapChanges() {
        val map = mutableMapOf("k" to "1")
        val params = map.toParams()
        map["k"] = "2"
        assertEquals(mapOf("k" to "1"), params.values())
    }

    @Test
    fun anUnpairedSurrogateIsNotAParameter() {
        assertThrows<IllegalArgumentException> { mapOf("k" to "\uD83D").toParams() }
    }

    @Test
    fun aReadStillFailsWithAnIrisException() {
        val error = assertThrows<IrisException> { read("a: int\n", "x") }
        assertEquals(ErrorCode.E_INPUT_TOKEN, error.code())
    }
}
