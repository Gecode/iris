package examples

import dev.gecode.iris.Spec
import dev.gecode.iris.kotlin.asLong
import dev.gecode.iris.kotlin.build.*
import dev.gecode.iris.kotlin.get
import kotlin.io.path.Path

private val nodes = intField("nodes")
private val n = intField("n")
private val edges = record1("edges")
private val u = int1("edges.u")
private val v = int1("edges.v")
private val weights = int1("weights")

/**
 * Reads DIMACS graph colouring files: the problem line, then edges and node weights in any order. A
 * node without a weight line has weight 1. Nodes are numbered from 1 in the edges, and the weight
 * of node 1 is the first.
 */
val dimacsCol: Spec = irisSpec {
    comment("c")
    ignoreBlankLines()
    val kind = defineType("Kind", oneOf("edge", "edges"))
    readLine("p {} {} {}", ignored(kind), capture(nodes, atLeast(0)), capture(n, atLeast(0)))
    val node = defineType("Node", 1..nodes)
    sections(untilEof()) {
        arm(edges, "e", many()) {
            read(u, node)
            read(v, node)
        }
        arm(weights, "n", keyed(1..nodes, atLeast(1).withDefault(1)))
    }
    check(size(edges) eq n, "wrong number of edges")
}

fun main() {
    val data = dimacsCol.read(Path("formats/dimacs-col/cases/both-directions-weights/input.txt"))
    println("${data[nodes]} nodes, ${data[n]} edge lines")
    println(data[edges].joinToString(" ", "edges ") { "${it["u"].asLong()}-${it["v"].asLong()}" })
    for ((index, weight) in data[weights].withIndex()) {
        println("node ${index + 1}: weight $weight")
    }
}
