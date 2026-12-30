import dev.gecode.iris.build.Builder
import dev.gecode.iris.kotlin.build.array
import dev.gecode.iris.kotlin.build.atLeast
import dev.gecode.iris.kotlin.build.int
import dev.gecode.iris.kotlin.build.int0
import dev.gecode.iris.kotlin.build.int1
import dev.gecode.iris.kotlin.build.intParam
import dev.gecode.iris.kotlin.build.irisBuilder
import dev.gecode.iris.kotlin.build.library
import dev.gecode.iris.kotlin.build.rangeTo

private val n = int0("n")
private val values = int1("values")
private val limit = intParam("limit")

fun specBuilder(): Builder = irisBuilder {
    param(limit, atLeast(1).withDefault(library("Gecode", "max_int")))
    read(n, 1..limit)
    read(values, array(n, int()))
}

fun main() {
    print(specBuilder().source())
}
