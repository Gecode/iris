package examples

import dev.gecode.iris.ErrorClass
import dev.gecode.iris.IrisError
import dev.gecode.iris.IrisException
import dev.gecode.iris.PathElement
import dev.gecode.iris.ReadOptions
import dev.gecode.iris.ResourceStopException
import dev.gecode.iris.Selector
import dev.gecode.iris.Spec
import kotlin.io.path.Path
import kotlin.io.path.readBytes

fun main() {
    val cnf = load("formats/dimacs-cnf/dimacs-cnf.iris")
    val path = "formats/dimacs-cnf/cases/literal-out-of-range/input.txt"
    try {
        cnf.read(Path(path).readBytes(), path)
    } catch (e: IrisException) {
        println("${e.code()} at ${e.line()}:${e.column()}")
        describe(e.error())
    }

    val jobshop = load("formats/jobshop/jobshop.iris")
    val duplicate = Path("formats/jobshop/cases/duplicate-machine/input.txt")
    try {
        jobshop.read(duplicate, Selector.key("handmade-invalid"))
    } catch (e: IrisException) {
        describe(e.error())
    }

    // A resource limit stops a read without a result. It is not an error of the input.
    try {
        jobshop.read(duplicate, ReadOptions.of().withMaxWork(1))
    } catch (e: ResourceStopException) {
        println(e.message)
    }
}

private fun load(path: String) = Spec.parse(Path(path).readBytes(), path)

private fun describe(error: IrisError) {
    val kind =
        when (error.errorClass()) {
            ErrorClass.CHECK -> "a check failed"
            else -> "the input does not match"
        }
    println("$kind at ${error.path?.let(PathElement::text)}: ${error.message}")
}
