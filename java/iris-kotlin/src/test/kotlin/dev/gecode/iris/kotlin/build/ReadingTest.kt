package dev.gecode.iris.kotlin.build

import dev.gecode.iris.Library
import dev.gecode.iris.NarrowingException
import dev.gecode.iris.Params
import dev.gecode.iris.ReadOptions
import dev.gecode.iris.Spec
import dev.gecode.iris.Value
import dev.gecode.iris.build.BuildException
import dev.gecode.iris.build.IntField
import dev.gecode.iris.build.Values
import dev.gecode.iris.kotlin.get
import dev.gecode.iris.kotlin.getInt
import dev.gecode.iris.kotlin.getValue
import java.math.BigInteger
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows

/** The Kotlin types that handles read, beside the extensions of `dev.gecode.iris.kotlin`. */
class ReadingTest {
    /** `data[handle]` is the typed read, and `data["name"]` and `by data` stay the extensions. */
    @Test
    fun aHandleReadsItsTypeBesideTheExtensions() {
        val n = intField("n")
        val spec = irisSpec {
            read(n, int())
            read(int1("xs"), array(n, int()))
            read(floatField("f"), float())
            read(bigintField("b"), bigint())
            read(stringField("s"), word())
            read(recordField("r")) { read(intField("r.x"), int()) }
            compute(boolField("ok"), n gt 0)
        }
        val data = spec.read("2  5 6  1.5  7  a  8")
        val typed: Long = data[n]
        val xs: LongArray = data[int1("xs")]
        val f: Double = data[floatField("f")]
        val b: BigInteger = data[bigintField("b")]
        val s: String = data[stringField("s")]
        val ok: Boolean = data[boolField("ok")]
        val r: Value.RecordValue = data[recordField("r")]
        val any: Values = data[dynamic("xs")]
        val named: Value = data["n"]
        assertEquals(2L, typed)
        assertEquals(listOf(5L, 6L), xs.toList())
        assertEquals(1.5, f)
        assertEquals(BigInteger.valueOf(7), b)
        assertEquals("a", s)
        assertEquals(true, ok)
        assertEquals(8L, r.getLong("x"))
        assertEquals(2, any.size())
        assertEquals(Value.IntValue(2), named)
        val s2 = data.let {
            val s: String by it
            s
        }
        assertEquals("a", s2)
    }

    @Test
    fun anIntHandleNarrows() {
        val data = Spec.parse("n: int\nr: { x: int }").read("3 2147483648")
        assertEquals(3, data.getInt(intField("n")))
        val failure = assertThrows<NarrowingException> { data.getInt(intField("r.x")) }
        assertEquals("r.x: 2147483648", failure.message?.substringBefore(" does"))
        assertThrows<IllegalArgumentException> { data.getInt(intField("r")) }
    }

    @Test
    fun anAbsentFieldIsNull() {
        val o = optional(intField("o"))
        val rows = optionalInt1("rows.a")
        val spec = irisSpec {
            sections(untilEof()) {
                arm(o, "O", int(), optional())
                arm(optionalRecord1("rows"), "ROW", keyed(range(1, 3))) { read(rows, int()) }
            }
        }
        val data = spec.read("ROW 1 4\nROW 3 6\n")
        val absent: Long? = data[o]
        val some: List<Long?>? = data[rows]
        assertNull(absent)
        assertEquals(listOf(4L, null, 6L), some)
        assertEquals(1L, spec.read("O 1\n")[o])
    }

    @Test
    fun armsWithDifferentTypesReadThroughADynamicHandle() {
        val spec = irisSpec {
            read(variantField("t"), choice()) {
                whenToken("a", "a") { read(intField("t.y"), int()) }
                whenToken("b", "b") {
                    read(recordField("t.y")) { read(optional(intField("t.y.z")), int()) }
                }
            }
        }
        assertEquals(Value.IntValue(3), spec.read("a 3")[dynamic("t.y")].value())
        assertNull(spec.read("a 3")[optional(intField("t.y.z"))])
        assertEquals(4L, spec.read("b 4")[optional(intField("t.y.z"))])
        assertThrows<IllegalArgumentException> { spec.read("a 3")[intField("t.y")] }
    }

    /** The handle states the presence in the result, where the other arm has no such field. */
    @Test
    fun aSectionWithADefaultInsideAnArmIsOptionalOutsideIt() {
        fun SpecScope.arms(w: IntField<*>) {
            read(variantField("t"), choice()) {
                whenToken("a", "a") {
                    sections(until("END")) { arm(w, "W", int().withDefault(7)) }
                }
                whenToken("b", "b") {}
            }
        }
        val w = optional(intField("t.w"))
        val spec = irisSpec { arms(w) }
        assertEquals(7L, spec.read("a\nEND\n")[w])
        assertEquals(3L, spec.read("a\nW 3\nEND\n")[w])
        assertNull(spec.read("b\n")[w])
        val failure = assertThrows<BuildException> { irisSpec { arms(intField("t.w")) } }
        assertEquals(BuildException.Kind.PRESENCE, failure.kind())
    }

    @Test
    fun localsAreAbsentFromTheResult() {
        val n = intField("n")
        val more = intField("more")
        val spec = irisSpec {
            read(n, int())
            val twice = let("twice", n * 2)
            compute(more, twice + 1)
        }
        assertEquals("{\"n\":4,\"more\":9}", spec.read("4").root().toString())
        assertEquals(9L, spec.read("4")[more])
    }

    @Test
    fun parametersAndLibraries() {
        val k = intParam("k")
        val x = intField("x")
        val libraries = listOf(Library.of("Limits").with("top", 9))
        val spec =
            irisSpec(libraries) {
                param(k, atLeast(1))
                read(x, k..library("Limits", "top"))
            }
        val options = ReadOptions.of().withParams(Params.of().with(k, 2L))
        assertEquals(9L, spec.read("9".toByteArray(), "input", options)[x])
    }
}
