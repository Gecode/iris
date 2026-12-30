/**
 * Runs the builder programs of the Kotlin round trip, which
 * `rust/gecode-iris/tests/builder_round_trip_kotlin.rs` generates, with the runner of the Java one.
 * Each program is a file `rt/NAME/SpecBuilder.kt` of the package `rt.NAME` with a function
 * `specBuilder()`, and its handles start with those of the object `rt.NAME.View`, the view of its
 * reader spec.
 */
package dev.gecode.iris.roundtrip.kotlin

import dev.gecode.iris.build.Builder
import dev.gecode.iris.roundtrip.Runner

/** Runs every program: the directories of the programs, of their cases and for the results. */
fun main(args: Array<String>) {
    Runner.run(::load, args)
}

private fun load(name: String): Runner.Program {
    val program = Class.forName("rt.$name.SpecBuilderKt")
    val builder = program.getDeclaredMethod("specBuilder").invoke(null) as Builder
    val view = handlesOf(Class.forName("rt.$name.View"))
    // The handles outside the result and the parameters come last.
    val handles = handlesOf(program).take(view.size)
    return Runner.Program(builder, handles, mapOf("View" to view), null)
}
