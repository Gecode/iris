@file:TrackCaller

package dev.gecode.iris.kotlin.build

import dev.gecode.iris.Library
import dev.gecode.iris.Spec
import dev.gecode.iris.build.BigIntParam
import dev.gecode.iris.build.Builder
import dev.gecode.iris.build.FloatParam
import dev.gecode.iris.build.IntParam
import dev.gecode.iris.build.Iris
import dev.gecode.iris.build.StringParam
import dev.gecode.iris.build.TrackCaller

/**
 * Builds a reader spec from the statements of [body].
 *
 * A handle names a field by its path in the result and fixes the type of its values, and a
 * statement reads the field with a reader:
 * ```
 * val nJobs = intField("n_jobs")
 * val machine = int2("jobs.steps.machine")
 *
 * val jobShop = irisSpec {
 *     read(nJobs, atLeast(1))
 *     read(record1("jobs"), array(nJobs).line()) {
 *         read(record2("jobs.steps"), arrayUntilBlank()) {
 *             read(machine, atLeast(0))
 *         }
 *         check(distinct(machine), "a job uses a machine twice")
 *     }
 * }
 * val machines: List<LongArray> = jobShop.read(input)[machine]
 * ```
 *
 * The errors of the reader spec and of its reads name the line of their statement in the program.
 *
 * @throws dev.gecode.iris.build.BuildException if a check fails or the language rejects the reader
 *   spec
 */
public fun irisSpec(body: SpecScope.() -> Unit): Spec = irisBuilder(body).build()

/** Builds a reader spec that uses the constants of [libraries], which [library] names. */
public fun irisSpec(libraries: List<Library>, body: SpecScope.() -> Unit): Spec =
    irisBuilder(body).build(libraries)

/**
 * Records the statements of [body], to print them with [Builder.source] or to build them later with
 * [Builder.build].
 */
public fun irisBuilder(body: SpecScope.() -> Unit): Builder = Iris.builder { SpecScope().body() }

/**
 * A handle for an integer parameter, which [SpecScope.param] declares and
 * [dev.gecode.iris.Params.with] gives a value.
 */
public fun intParam(name: String): IntParam = Iris.intParam(name)

/** A handle for a parameter that is an integer of any size. */
public fun bigintParam(name: String): BigIntParam = Iris.bigintParam(name)

/** A handle for a float parameter. */
public fun floatParam(name: String): FloatParam = Iris.floatParam(name)

/** A handle for a string parameter. */
public fun stringParam(name: String): StringParam = Iris.stringParam(name)
