package examples

import dev.gecode.iris.IrisException
import dev.gecode.iris.PathElement
import dev.gecode.iris.Spec
import dev.gecode.iris.build.Layout.Packing
import dev.gecode.iris.kotlin.build.*
import kotlin.io.path.Path

private val name = optional(stringField("name"))
private val comments = string1("comments")
private val n = intField("n")
private val capacity = intField("capacity")
private val metric = stringField("metric")
private val packing = stringField("packing")
private val displayType = optional(stringField("display_type"))
private val nodes = optional(record1("nodes"))
private val nodeId = optional(int1("nodes.id"))
private val x = optional(float1("nodes.x"))
private val y = optional(float1("nodes.y"))
private val weights = optional(intMatrixField("weights"))
private val demands = record1("demands")
private val demandId = int1("demands.id")
private val amount = int1("demands.amount")
private val depots = int1("depots")

/**
 * Reads the CVRPLIB variant of TSPLIB: `KEY : value` lines in any order, coordinates or an explicit
 * weight matrix, the demand of each node and the depots up to `-1`, all up to `EOF`. Nodes are
 * numbered from 1 in the file, and the first of an array is node 1.
 */
val cvrplib: Spec = irisSpec {
    val metrics = defineType("Metric", oneOf("EXPLICIT", "EUC_2D"))
    val coordinate = defineType("Coord", floatRange(-1e9, 1e9))
    val packings =
        defineType(
            "Packing",
            layouts(
                layout("FULL_MATRIX", Packing.FULL),
                layout("LOWER_ROW", Packing.LOWER_BY_ROWS),
            ),
        )
    sections(until("EOF")) {
        arm(name, "NAME :", rest(), optional())
        arm(comments, "COMMENT :", rest(), many())
        discardArm("TYPE :", oneOf("CVRP"))
        arm(n, "DIMENSION :", atLeast(2))
        arm(capacity, "CAPACITY :", atLeast(1))
        arm(metric, "EDGE_WEIGHT_TYPE :", metrics)
        arm(packing, "EDGE_WEIGHT_FORMAT :", packings.withDefault("FULL_MATRIX"))
        arm(displayType, "DISPLAY_DATA_TYPE :", word(), optional())
        arm(
            nodes,
            "NODE_COORD_SECTION",
            after(keyed(n, by = nodeId, from = 1)),
            requiredWhen(metric eq "EUC_2D"),
        ) {
            read(nodeId, int())
            read(x, coordinate)
            read(y, coordinate)
        }
        arm(
            weights,
            "EDGE_WEIGHT_SECTION",
            after(matrix(n, n, atLeast(0)).layout(packing)),
            requiredWhen(metric eq "EXPLICIT"),
        )
        arm(demands, "DEMAND_SECTION", after(keyed(n, by = demandId, from = 1))) {
            read(demandId, int())
            read(amount, atLeast(0))
        }
        arm(depots, "DEPOT_SECTION", after(arrayUntil(-1, 1..n)))
    }
    check(over(demands).all { it[amount] le capacity }, "demand over capacity")
    check((size(depots) gt 0) and distinct(depots), "need distinct depots")
    check(over(depots).all { demands.at(it - 1)[amount] eq 0 }, "depot has demand")
}

fun main() {
    for (example in listOf("explicit-four", "six-nodes")) {
        val data = cvrplib.read(Path("formats/cvrplib/cases/$example/input.txt"))
        println(
            "${data[name] ?: "unnamed"}: ${data[n]} nodes, capacity ${data[capacity]}, " +
                data[metric]
        )
        println("  depots ${data[depots].contentToString()}")
        println("  demands ${data[amount].contentToString()}")
        // The metric tells which of the coordinates and the weights a file has.
        val matrix = data[weights]
        if (matrix == null) println("  weights absent")
        matrix?.forEach { println("  ${it.toLongArray().contentToString()}") }
        val points = data[x]?.zip(data[y] ?: doubleArrayOf())
        println("  points ${points ?: "absent"}")
    }

    try {
        cvrplib.read(Path("formats/cvrplib/cases/depot-demand/input.txt"))
    } catch (e: IrisException) {
        val path = PathElement.text(checkNotNull(e.error().path))
        println("\n${e.code()} at line ${e.line()}, path $path")
        println(e.error().message)
    }
}
