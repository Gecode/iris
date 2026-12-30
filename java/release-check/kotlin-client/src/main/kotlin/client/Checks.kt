package client.kotlin

import dev.gecode.iris.ErrorCode
import dev.gecode.iris.IrisError
import dev.gecode.iris.IrisException
import dev.gecode.iris.Library
import dev.gecode.iris.PathElement
import dev.gecode.iris.Spec
import java.nio.file.Path
import kotlin.io.path.readText

/** The files of `specs/`. */
class Files(private val specs: Path) {
    val gecode: Library
        get() = Library.parse(text("gecode.iris-library"), "gecode.iris-library")

    fun path(name: String): Path = specs.resolve(name)

    fun text(name: String): String = path(name).readText()

    fun spec(name: String): Spec = Spec.parse(text(name), name, listOf(gecode))
}

/** Requires [actual] to equal [expected], arrays by their elements. */
fun equal(expected: Any?, actual: Any?, what: String) {
    if (!arrayOf(expected).contentDeepEquals(arrayOf(actual))) {
        throw AssertionError("$what: ${written(actual)}, not ${written(expected)}")
    }
}

private fun written(value: Any?): String = arrayOf(value).contentDeepToString()

/** Returns the exception of type [X] that [call] throws. */
inline fun <reified X : Throwable> thrown(call: () -> Unit): X {
    try {
        call()
    } catch (exception: Throwable) {
        return exception as? X ?: throw exception
    }
    throw AssertionError("no ${X::class.simpleName}")
}

/** Returns the language error that [call] throws, which must have [code]. */
inline fun failure(code: ErrorCode, call: () -> Unit): IrisError {
    val exception = thrown<IrisException>(call)
    if (exception.code() != code) throw AssertionError("not $code", exception)
    return exception.error()
}

/** The path of [error] as text. */
fun path(error: IrisError): String = PathElement.text(checkNotNull(error.path))
