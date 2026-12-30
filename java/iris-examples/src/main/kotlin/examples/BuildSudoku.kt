package examples

import dev.gecode.iris.Spec
import dev.gecode.iris.kotlin.build.*
import kotlin.io.path.Path

/** An empty cell, the digits 1 to 35 and the digit 36, by their value. */
private const val DIGITS = ".123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0"

private val n = intField("n")
private val width = intField("width")
private val height = intField("height")
private val cells = int2("cells")

/**
 * Reads Sudoku grids, one or more to a file: a header line with the size of the grid and its boxes,
 * then one line of characters per row. A cell is a digit, or 0 for an empty cell.
 */
val sudoku: Spec = irisSpec {
    val size = defineType("Size", range(1, 36))
    instances {
        readLine(
            "# size={} box={}x{}",
            capture(n, size),
            capture(width, size),
            capture(height, size),
        )
        check(width * height eq n, "wrong box area")
        read(cells, array(n, line(chars(DIGITS).asIndicesFrom(0))))
        check(over(cells).all { size(it) eq n }, "wrong row width")
        check(over(cells).all { row -> over(row).all { it le n } }, "digit too large")
    }
}

fun main() {
    val data = sudoku.read(Path("formats/sudoku/cases/four-by-four/input.txt"))
    println("${data[n]}x${data[n]} grid with ${data[width]}x${data[height]} boxes")
    for (row in data[cells]) {
        println(row.joinToString(" ", "  ") { if (it == 0L) "." else "$it" })
    }
}
