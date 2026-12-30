package examples

import dev.gecode.iris.IrisException
import dev.gecode.iris.PathElement
import dev.gecode.iris.Spec
import dev.gecode.iris.build.Layout.Packing
import dev.gecode.iris.build.Scalar
import dev.gecode.iris.build.ValueKind
import dev.gecode.iris.kotlin.build.*
import kotlin.io.path.Path

/** The layouts of an explicit weight matrix, by their TSPLIB names. */
private val layoutNames =
    layouts(
        layout("FULL_MATRIX", Packing.FULL),
        layout("LOWER_ROW", Packing.LOWER_BY_ROWS),
        layout("UPPER_ROW", Packing.UPPER_BY_ROWS),
        layout("LOWER_COL", Packing.LOWER_BY_COLUMNS),
        layout("UPPER_COL", Packing.UPPER_BY_COLUMNS),
        layout("LOWER_DIAG_ROW", Packing.LOWER_DIAGONAL_BY_ROWS),
        layout("UPPER_DIAG_ROW", Packing.UPPER_DIAGONAL_BY_ROWS),
        layout("LOWER_DIAG_COL", Packing.LOWER_DIAGONAL_BY_COLUMNS),
        layout("UPPER_DIAG_COL", Packing.UPPER_DIAGONAL_BY_COLUMNS),
    )

/** The handles of an optional [section] with the coordinates of each node. */
private class Points(section: String) {
    private val point = under(section)
    val all = optional(record1(section))
    val id = optional(point.int1("id"))
    val x = optional(point.float1("x"))
    val y = optional(point.float1("y"))
}

private val name = optional(stringField("name"))
private val comments = string1("comments")
private val kind = optional(stringField("kind"))
private val n = intField("n")
private val metric = stringField("metric")
private val packing = stringField("packing")
private val coordType = optional(stringField("coord_type"))
private val displayType = optional(stringField("display_type"))
private val nodes = Points("nodes")
private val weights = optional(intMatrixField("weights"))
private val display = Points("display")

/**
 * Reads TSPLIB files of symmetric travelling salesman problems: `KEY : value` lines in any order,
 * then node coordinates or an explicit weight matrix in any of its nine layouts, and optional
 * display coordinates, up to `EOF`. Nodes are numbered from 1 in the file and from 0 in the arrays.
 */
val tsplib: Spec = irisSpec {
    val metrics = defineType("Metric", oneOf("EXPLICIT", "EUC_2D", "CEIL_2D", "ATT", "GEO"))
    val coordinate = defineType("Coord", floatRange(-1e9, 1e9))
    val packings = defineType("Packing", layoutNames)
    sections(until("EOF")) {
        arm(name, "NAME :", rest(), optional())
        arm(comments, "COMMENT :", rest(), many())
        arm(kind, "TYPE :", word(), optional())
        arm(n, "DIMENSION :", atLeast(2))
        arm(metric, "EDGE_WEIGHT_TYPE :", metrics.withDefault("EXPLICIT"))
        arm(packing, "EDGE_WEIGHT_FORMAT :", packings.withDefault("FULL_MATRIX"))
        arm(coordType, "NODE_COORD_TYPE :", word(), optional())
        arm(displayType, "DISPLAY_DATA_TYPE :", word(), optional())
        arm(
            nodes.all,
            "NODE_COORD_SECTION",
            after(keyed(n, by = nodes.id, from = 1)),
            requiredWhen(metric ne "EXPLICIT"),
        ) {
            point(nodes, coordinate)
        }
        arm(
            weights,
            "EDGE_WEIGHT_SECTION",
            after(matrix(n, n, atLeast(0)).layout(packing)),
            requiredWhen(metric eq "EXPLICIT"),
        )
        arm(
            display.all,
            "DISPLAY_DATA_SECTION",
            after(keyed(n, by = display.id, from = 1)),
            optional(),
        ) {
            point(display, float())
        }
    }
}

/** The line of a node: its number and its coordinates. */
private fun StatementScope.point(points: Points, coordinate: Scalar<ValueKind.Float>) {
    read(points.id, int())
    read(points.x, coordinate)
    read(points.y, coordinate)
}

fun main() {
    for (example in listOf("explicit-five", "euc-2d-five")) {
        val data = tsplib.read(Path("formats/tsplib/cases/$example/input.txt"))
        // A missing EDGE_WEIGHT_FORMAT line leaves the default packing.
        println(
            "${data[name] ?: "unnamed"}: ${data[n]} cities, ${data[metric]}, " +
                "packing ${data[packing]}"
        )
        // Only one of the coordinates and the weights is required.
        val matrix = data[weights]
        if (matrix == null) println("  weights absent")
        matrix?.forEach { println("  ${it.toLongArray().contentToString()}") }
        val points = data[nodes.x]?.zip(data[nodes.y] ?: doubleArrayOf())
        println("  points ${points ?: "absent"}")
    }

    try {
        tsplib.read(Path("formats/tsplib/cases/missing-weights/input.txt"))
    } catch (e: IrisException) {
        println("\n${e.code()}, path ${PathElement.text(checkNotNull(e.error().path))}")
        println(e.error().message)
    }
}
