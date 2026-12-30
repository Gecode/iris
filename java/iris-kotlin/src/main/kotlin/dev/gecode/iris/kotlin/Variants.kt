package dev.gecode.iris.kotlin

import dev.gecode.iris.Value
import kotlin.enums.enumEntries

/**
 * Returns the tag of the arm that was read, first in `val (tag, arm) = value.asVariant()`.
 *
 * Taking a variant apart needs the import of both components, or of the whole package:
 * ```
 * import dev.gecode.iris.kotlin.component1
 * import dev.gecode.iris.kotlin.component2
 * ```
 */
public operator fun Value.VariantValue.component1(): String = tag()

/**
 * Returns the record of the arm that was read, second in `val (tag, arm) = value.asVariant()`,
 * which needs `import dev.gecode.iris.kotlin.component2`.
 */
public operator fun Value.VariantValue.component2(): Value.RecordValue = record()

/**
 * Returns the constant of [E] that names the arm that was read, so that a `when` over the arms
 * needs no `else`:
 * ```
 * enum class Cost { HARD, SOFT }
 *
 * val cost = clause["cost"].asVariant()
 * when (cost.tagAs<Cost>()) {
 *     Cost.HARD -> hard.add(literals)
 *     Cost.SOFT -> soft.add(cost["weight"].asBigInteger() to literals)
 * }
 * ```
 *
 * A constant names the arm whose tag equals its name, ignoring case. Every arm of the variant's
 * schema must have one, whichever arm was read, so an arm added to the reader spec shows at the
 * first read.
 *
 * @throws IllegalArgumentException if an arm has no constant, or several
 */
public inline fun <reified E : Enum<E>> Value.VariantValue.tagAs(): E = armOf(enumEntries<E>())

@PublishedApi
internal fun <E : Enum<E>> Value.VariantValue.armOf(constants: List<E>): E {
    val named =
        schema().arms().associate { arm ->
            val matches = constants.filter { it.name.equals(arm.tag(), ignoreCase = true) }
            require(matches.size == 1) { "arm '${arm.tag()}' matches $matches of $constants" }
            arm.tag() to matches.single()
        }
    return named.getValue(tag())
}
