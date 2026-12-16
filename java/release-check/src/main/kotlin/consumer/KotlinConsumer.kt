package consumer

import dev.gecode.iris.Spec
import dev.gecode.iris.kotlin.build.atLeast
import dev.gecode.iris.kotlin.build.int
import dev.gecode.iris.kotlin.build.irisSpec
import dev.gecode.iris.kotlin.toIntArray

/** Reads through the staged Kotlin builder and extensions, including its transitive Java API. */
fun main() {
    val (spec, values) =
        irisSpec("numbers") {
            val n = read("n", atLeast(0))
            repeat(n) { read("x", int()) }
        }
    val data = spec.read("2 7 9")
    val typed: LongArray = data[values]
    val integers: IntArray = data["x"].toIntArray()
    check(Spec.languageVersion() == "0.1")
    check(typed.contentEquals(longArrayOf(7, 9)))
    check(integers.contentEquals(intArrayOf(7, 9)))
    check(data.find("missing") == null)
    println("Kotlin consumer: Iris 0.1, typed builder and extensions passed")
}
