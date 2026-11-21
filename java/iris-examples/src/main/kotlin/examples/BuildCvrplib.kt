package examples

import dev.gecode.iris.build.FloatField
import dev.gecode.iris.build.Gecode
import dev.gecode.iris.build.IntField
import dev.gecode.iris.build.StringField
import dev.gecode.iris.kotlin.build.IrisSpec
import dev.gecode.iris.kotlin.build.all
import dev.gecode.iris.kotlin.build.and
import dev.gecode.iris.kotlin.build.atLeast
import dev.gecode.iris.kotlin.build.defined
import dev.gecode.iris.kotlin.build.distinct
import dev.gecode.iris.kotlin.build.eq
import dev.gecode.iris.kotlin.build.float
import dev.gecode.iris.kotlin.build.ge
import dev.gecode.iris.kotlin.build.int1
import dev.gecode.iris.kotlin.build.int2
import dev.gecode.iris.kotlin.build.irisSpec
import dev.gecode.iris.kotlin.build.le
import dev.gecode.iris.kotlin.build.over
import dev.gecode.iris.kotlin.build.range
import dev.gecode.iris.kotlin.build.recordName
import dev.gecode.iris.kotlin.build.rest
import dev.gecode.iris.kotlin.build.size
import dev.gecode.iris.kotlin.build.until
import dev.gecode.iris.kotlin.build.word
import java.nio.file.Path

private const val MAX_DIMENSION = 46_340L
private const val COORDINATE_BOUND = 1e9

/** The handles of the distances: an explicit matrix or node coordinates, as the type says. */
class Distances(
    val edgeWeightType: StringField<String>,
    val weight: IntField<List<LongArray>?>,
    val x: FloatField<DoubleArray?>,
    val y: FloatField<DoubleArray?>,
)

/** The handles of a vehicle routing problem. */
class VehicleRouting(
    val name: StringField<String?>,
    val n: IntField<Long>,
    val capacity: IntField<Long>,
    val distances: Distances,
    val demand: IntField<LongArray>,
    val depot: IntField<LongArray>,
)

/**
 * A CVRPLIB reader for the capacitated vehicle routing problem: the vehicle capacity, the demand of
 * each node, the depots, and either an explicit distance matrix or node coordinates.
 */
val cvrplib: IrisSpec<VehicleRouting> =
    irisSpec("cvrplib") {
        val name by optionalCapture(rest())
        val comment by optionalCapture(rest())
        val n by capture(range(2).to(MAX_DIMENSION))
        val capacity by capture(atLeast(1))
        val edgeWeightType by capture(word(), name = "edge_weight_type")
        val edgeWeightFormat by optionalCapture(word(), name = "edge_weight_format")
        val displayDataType by optionalCapture(word(), name = "display_data_type")
        val weight = int2("weight").optional()
        val depot = int1("depot")
        // The demands are named for the depot check. Records named only by `as`, with `each _`,
        // can be named once in a spec, so the coordinate lines, which nothing refers to, stay
        // unnamed.
        val demands = recordName("_", "demands")
        val (coordinates, demand) =
            sections(until("EOF")) {
                arm("NAME : ", name, optional = true)
                arm("COMMENT : ", comment, optional = true)
                arm("TYPE : CVRP")
                arm("DIMENSION : ", n)
                arm("CAPACITY : ", capacity)
                arm("EDGE_WEIGHT_TYPE : ", edgeWeightType)
                arm("EDGE_WEIGHT_FORMAT : ", edgeWeightFormat, optional = true)
                arm("DISPLAY_DATA_TYPE : ", displayDataType, optional = true)
                val coordinates =
                    optionalArm("NODE_COORD_SECTION") {
                        repeat(n) {
                            index(1)
                            read("x", float()) to read("y", float())
                        }
                    }
                optionalArm("EDGE_WEIGHT_SECTION") {
                    ifThen(!defined(edgeWeightFormat)) { set(edgeWeightFormat, "FULL_MATRIX") }
                    val bound = Gecode.intMax / n
                    read(weight, range(0).to(bound).dim(n).dim(n).layout(edgeWeightFormat))
                }
                val demand =
                    arm("DEMAND_SECTION") {
                        repeat(n, demands) {
                            index(1)
                            read("demand", atLeast(0))
                        }
                    }
                arm("DEPOT_SECTION") { list(depot, range(1).to(n).until(-1)) }
                coordinates to demand
            }

        val (x, y) = coordinates
        ifThen(edgeWeightType eq "EXPLICIT") {
            check(defined(weight), "EXPLICIT needs an EDGE_WEIGHT_SECTION")
        }
        otherwise {
            check(edgeWeightType eq "EUC_2D", "EDGE_WEIGHT_TYPE must be EXPLICIT or EUC_2D")
            check(defined(x), "EUC_2D needs a NODE_COORD_SECTION")
            check(
                (x ge -COORDINATE_BOUND) and
                    (x le COORDINATE_BOUND) and
                    (y ge -COORDINATE_BOUND) and
                    (y le COORDINATE_BOUND),
                "coordinates must be between -1e9 and 1e9",
            )
        }
        check(demand le capacity, "a demand exceeds CAPACITY")
        check(size(depot) ge 1, "DEPOT_SECTION lists no depot")
        check(distinct(depot), "DEPOT_SECTION lists a depot twice")
        check(
            all(over(depot).named("d")) { demands.at(it - 1)[demand] eq 0 },
            "a depot must have demand 0",
        )
        VehicleRouting(name, n, capacity, Distances(edgeWeightType, weight, x, y), demand, depot)
    }

fun main() {
    val (spec, routing) = cvrplib
    val distances = routing.distances
    for (example in listOf("explicit-four", "six-nodes")) {
        val data = spec.read(Path.of("formats/cvrplib/cases/$example/input.txt"))
        println(
            "${data[routing.name] ?: "unnamed"}: ${data[routing.n]} nodes, " +
                "capacity ${data[routing.capacity]}"
        )
        println(
            "  ${data[distances.edgeWeightType]}, depots ${data[routing.depot].contentToString()}"
        )
        println("  demands ${data[routing.demand].contentToString()}")
        data[distances.weight]?.forEach { println("  ${it.contentToString()}") }
        val x = data[distances.x]
        val y = data[distances.y]
        if (x != null && y != null) {
            println("  x ${x.contentToString()}")
            println("  y ${y.contentToString()}")
        }
    }
}
