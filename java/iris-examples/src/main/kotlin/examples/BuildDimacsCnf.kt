package examples

import dev.gecode.iris.Spec
import dev.gecode.iris.kotlin.build.*
import kotlin.io.path.Path

private val vars = intField("vars")
private val n = intField("n")
private val clauses = int2("clauses")

/**
 * Reads DIMACS CNF files: the problem line, then the clauses as literals ended by 0, which may run
 * across lines.
 */
val dimacsCnf: Spec = irisSpec {
    comment("c")
    stop("%")
    readLine("p cnf {} {}", capture(vars, atLeast(0)), capture(n, atLeast(0)))
    read(clauses, array(n, arrayUntil(0, -vars..vars)))
}

fun main() {
    for (example in listOf("three-variables", "clause-across-lines")) {
        val data = dimacsCnf.read(Path("formats/dimacs-cnf/cases/$example/input.txt"))
        println("$example: ${data[vars]} variables")
        for (clause in data[clauses]) {
            println("  ${clause.contentToString()}")
        }
    }
}
