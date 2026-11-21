package examples

import dev.gecode.iris.build.IntField
import dev.gecode.iris.kotlin.build.IrisSpec
import dev.gecode.iris.kotlin.build.atLeast
import dev.gecode.iris.kotlin.build.int
import dev.gecode.iris.kotlin.build.int2
import dev.gecode.iris.kotlin.build.irisSpec
import java.nio.file.Path

/**
 * A QAPLIB reader: the size n, then the n x n matrices A and B. QAPLIB says only that one is the
 * flow matrix and the other the distance matrix.
 */
val qaplib: IrisSpec<Assignment> =
    irisSpec("qaplib") {
        // Numbers are separated by any white space, so a matrix row may span lines.
        val n = read("n", atLeast(1))
        val a = int2("a")
        read(a, int().dim(n).dim(n))
        val b = int2("b")
        read(b, int().dim(n).dim(n))
        Assignment(n, a, b)
    }

/** The handles of a quadratic assignment problem: the size and the two matrices. */
class Assignment(
    val n: IntField<Long>,
    val a: IntField<List<LongArray>>,
    val b: IntField<List<LongArray>>,
)

fun main() {
    val (spec, assignment) = qaplib
    val data = spec.read(Path.of("formats/qaplib/cases/wrapped-rows/input.txt"))
    println("size ${data[assignment.n]}")
    for ((name, matrix) in listOf("A" to data[assignment.a], "B" to data[assignment.b])) {
        println("$name:")
        for (row in matrix) {
            println("  ${row.contentToString()}")
        }
    }
}
