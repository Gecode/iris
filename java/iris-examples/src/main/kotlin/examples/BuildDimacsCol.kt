package examples

import dev.gecode.iris.build.IntField
import dev.gecode.iris.kotlin.build.IrisSpec
import dev.gecode.iris.kotlin.build.atLeast
import dev.gecode.iris.kotlin.build.distinct
import dev.gecode.iris.kotlin.build.eq
import dev.gecode.iris.kotlin.build.irisSpec
import dev.gecode.iris.kotlin.build.lit
import dev.gecode.iris.kotlin.build.or
import dev.gecode.iris.kotlin.build.rangeTo
import dev.gecode.iris.kotlin.build.string0
import java.nio.file.Path

/**
 * A DIMACS graph coloring reader: the numbers of nodes and edges, the edges, and the weights of the
 * multicoloring node lines.
 */
val dimacsCol: IrisSpec<Graph> =
    irisSpec("dimacs-col") {
        comment("c") // comment lines may come anywhere, also among the edges
        val problemFormat = string0("format")
        val nodes by capture(atLeast(0))
        val edges by capture(atLeast(0))
        line("p ", problemFormat, " ", nodes, " ", edges)
        check(
            (problemFormat eq "edge") or (problemFormat eq "edges"),
            "the problem line must be p edge or p edges",
        )
        // One line per edge; files that list each edge in both directions count both lines, and
        // self-loops and repeated edges are kept as read.
        val (u, v) =
            repeat(edges) {
                val u by capture(1..nodes)
                val v by capture(1..nodes)
                line("e ", u, " ", v)
                u to v
            }
        // Multicoloring files end with node lines: node needs weight colors, and a node without a
        // line needs one.
        val (node, weight) =
            repeatUntilEof {
                val node by capture(1..nodes)
                val weight by capture(atLeast(1))
                line("n ", node, " ", weight)
                node to weight
            }
        // A check would lift node to one record, where distinct always holds, so the whole column
        // is tested outside the check.
        ifThen(!distinct(node)) { check(lit(0), "a node has two n lines") }
        Graph(nodes, u, v, node, weight)
    }

/** The handles of a graph: its edges, and the weights of the multicoloring node lines. */
class Graph(
    val nodes: IntField<Long>,
    val u: IntField<LongArray>,
    val v: IntField<LongArray>,
    val node: IntField<LongArray>,
    val weight: IntField<LongArray>,
)

fun main() {
    val (spec, graph) = dimacsCol
    val data = spec.read(Path.of("formats/dimacs-col/cases/both-directions-weights/input.txt"))
    val edges = data[graph.u].zip(data[graph.v])
    println("${data[graph.nodes]} nodes, ${edges.size} edge lines")
    println("edges: $edges")
    val weights = data[graph.node].zip(data[graph.weight]).toMap()
    for (node in 1..data[graph.nodes]) {
        // A node without an n line needs one color.
        println("node $node: weight ${weights[node] ?: 1}")
    }
}
