package examples

import dev.gecode.iris.Spec
import dev.gecode.iris.build.IntExpr
import dev.gecode.iris.build.IntField
import dev.gecode.iris.kotlin.build.*
import kotlin.io.path.Path

private val width = intField("width")
private val height = intField("height")
private val rows = int2("rows")
private val cols = int2("cols")

/**
 * Reads nonograms: the size of the board, then the clues of each row and column, one line each with
 * commas between the clues. The sections come in any order, and others are skipped.
 */
val nonogram: Spec = irisSpec {
    separators(",")
    val size = defineType("Size", atLeast(1))
    sections(untilEof(), skipOther = true) {
        arm(width, labels("width", "columns"), size)
        arm(height, labels("height", "rows"), size)
        arm(rows, after("rows"), array(height, line(openArray(atLeast(0)))))
        arm(cols, after("columns"), array(width, line(openArray(atLeast(0)))))
    }
    check(height le lit(1_000_000) / width, "board too large")
    checkClues(rows, "bad row clues")
    checkClues(cols, "bad column clues")
    checkFits(rows, width, "row does not fit")
    checkFits(cols, height, "column does not fit")
}

/** A line without a block has the single clue 0; any other clue is a block of cells. */
private fun StatementScope.checkClues(lines: IntField<List<LongArray>>, message: String) {
    val fine = over(lines).all { anyOf(size(it) eq 1, allOf(size(it) gt 1, min(it) gt 0)) }
    check(fine, message)
}

/** The blocks of a line fit with a gap between each two. */
private fun StatementScope.checkFits(
    lines: IntField<List<LongArray>>,
    length: IntExpr,
    message: String,
) {
    check(over(lines).all { sum(it) + size(it) - 1 le length }, message)
}

fun main() {
    for (example in listOf("five-by-five", "columns-alias")) {
        val data = nonogram.read(Path("formats/nonogram/cases/$example/input.txt"))
        println("$example: ${data[width]}x${data[height]} board")
        println("  rows ${text(data[rows])}")
        println("  columns ${text(data[cols])}")
    }
}

private fun text(lines: List<LongArray>) = lines.joinToString(" ") { it.contentToString() }
