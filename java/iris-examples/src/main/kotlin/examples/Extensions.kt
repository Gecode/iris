package examples

import dev.gecode.iris.ReadOptions
import dev.gecode.iris.Selector
import dev.gecode.iris.Spec
import dev.gecode.iris.kotlin.asLong
import dev.gecode.iris.kotlin.asSequence
import dev.gecode.iris.kotlin.asVariant
import dev.gecode.iris.kotlin.get
import dev.gecode.iris.kotlin.getValue
import dev.gecode.iris.kotlin.leaves
import dev.gecode.iris.kotlin.orNull
import dev.gecode.iris.kotlin.tagAs
import dev.gecode.iris.kotlin.toIntArray
import dev.gecode.iris.kotlin.toParams
import java.math.BigDecimal
import kotlin.io.path.Path
import kotlin.io.path.readBytes

private const val SOURCE =
    """
param k: 1..
xs: [k] int
sections until eof {
  optional best: "best" int
}
"""

private enum class Kind {
    HARD,
    SOFT,
}

fun main() {
    // Fields by name, with the type of the property. A decimal keeps its places.
    val binpack = load("formats/binpack/binpack.iris")
    val uniform = Path("formats/binpack/cases/uniform-by-name/input.txt")
    val data = binpack.read(uniform, Selector.key("u8_01"))
    val name: String by data
    val n: Int by data
    val capacity: BigDecimal by data
    println("$name: $n items, capacity $capacity")

    // Indices, bulk copies and sequences.
    val cnf = load("formats/dimacs-cnf/dimacs-cnf.iris")
    val clauses = cnf.read(Path("formats/dimacs-cnf/cases/three-variables/input.txt"))["clauses"]
    println(clauses[1][0].asLong())
    println(clauses[1, 0].asLong())
    val clause: IntArray = clauses[1].toIntArray()
    println(clause.sum())
    println(clauses.asSequence().maxOf { it.toIntArray().size })
    println(clauses.leaves().count())

    // An enum for the arms of a choice, so that the compiler checks the cases.
    val wcnf = load("formats/wcnf/wcnf.iris")
    val formula = wcnf.read(Path("formats/wcnf/cases/hard-and-soft/input.txt"))["formula"]
    val kinds = formula["clauses"].asSequence().map { it["cost"].asVariant().tagAs<Kind>() }
    println(
        kinds.joinToString { kind ->
            when (kind) {
                Kind.HARD -> "must hold"
                Kind.SOFT -> "may fail"
            }
        }
    )

    // A field that the input leaves out is null, and a map gives the parameters.
    val options = ReadOptions.of().withParams(mapOf("k" to "3").toParams())
    val sparse = Spec.parse(SOURCE, "sparse.iris").read("5 6 7\n".toByteArray(), "in.txt", options)
    val best: Long? by sparse
    println("${sparse["xs"]} $best ${sparse["best"].orNull()}")
}

private fun load(path: String) = Spec.parse(Path(path).readBytes(), path)
