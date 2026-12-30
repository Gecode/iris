package examples

import dev.gecode.iris.Spec
import dev.gecode.iris.Value.MatrixValue
import dev.gecode.iris.kotlin.build.*
import kotlin.io.path.Path

private val n = intField("n")
private val a = intMatrixField("a")
private val b = intMatrixField("b")

/** Reads QAPLIB files: the size, then two square matrices whose rows may run across lines. */
val qaplib: Spec = irisSpec {
    read(n, atLeast(1))
    read(a, matrix(n, n, int()).wrapped())
    read(b, matrix(n, n, int()).wrapped())
}

fun main() {
    val data = qaplib.read(Path("formats/qaplib/cases/wrapped-rows/input.txt"))
    println("size ${data[n]}")
    printMatrix("A", data[a])
    printMatrix("B", data[b])
}

private fun printMatrix(name: String, matrix: MatrixValue) {
    println("$name, ${matrix.rows()} by ${matrix.columns()}")
    for (row in matrix) {
        println("  ${row.toLongArray().contentToString()}")
    }
}
