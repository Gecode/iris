package dev.gecode.iris.kotlin.build

import org.junit.jupiter.api.Assertions.assertEquals

/** Expects [body] to print [expected] and the printed text to be a valid reader spec. */
internal fun prints(expected: String, body: SpecScope.() -> Unit) {
    val builder = irisBuilder(body)
    assertEquals(expected.trimIndent() + "\n", builder.source())
    builder.build()
}
