package examples

import dev.gecode.iris.IrisException
import dev.gecode.iris.PathElement
import dev.gecode.iris.Spec
import dev.gecode.iris.kotlin.build.*
import kotlin.io.path.Path

private val n = intField("n")
private val dist = intMatrixField("dist")
private val nodes = record1("nodes")
private val ready = int1("nodes.ready")
private val due = int1("nodes.due")

/**
 * Reads travelling salesman problems with time windows: the number of nodes, the distance matrix,
 * then one line per node with the times when it opens and closes. The depot comes first.
 */
val tsptw: Spec = irisSpec {
    comment("#")
    read(n, range(2, 1000))
    read(dist, matrix(n, n, atLeast(0)))
    val time = defineType("Time", atLeast(0))
    read(nodes, array(n).line()) {
        read(ready, time)
        read(due, time)
        checkAt(ready le due, at = due, "window closes before it opens")
    }
    check(nodes.at(0)[ready] eq 0, "depot must open at zero")
}

fun main() {
    val data = tsptw.read(Path("formats/tsptw/cases/three-nodes/input.txt"))
    println("${data[n]} nodes")
    val opens = data[ready]
    val closes = data[due]
    for ((node, distances) in data[dist].withIndex()) {
        val row = distances.toLongArray().contentToString()
        println("node $node: open ${opens[node]}..${closes[node]}, distances $row")
    }

    try {
        tsptw.read(Path("formats/tsptw/cases/reversed-window/input.txt"))
    } catch (e: IrisException) {
        val path = PathElement.text(checkNotNull(e.error().path))
        println("\n${e.code()} at line ${e.line()}, path $path")
        println(e.error().message)
    }
}
