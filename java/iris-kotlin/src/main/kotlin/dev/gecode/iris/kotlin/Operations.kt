package dev.gecode.iris.kotlin

import dev.gecode.iris.CatalogEntry
import dev.gecode.iris.InstanceKey
import dev.gecode.iris.IrisError
import dev.gecode.iris.Library
import dev.gecode.iris.Params

/**
 * Makes parameters from this map, in its iteration order, which for `mapOf(...)` is the order
 * written.
 *
 * @throws IllegalArgumentException if a name or value has an unpaired surrogate, which is not text
 */
public fun Map<String, String>.toParams(): Params = Params.of(this)

/**
 * Returns this library with an int constant as well, as in `Library.of("Gecode").with("max_int",
 * Int.MAX_VALUE)`: Kotlin does not widen an `Int` to the `long` of the Java method.
 *
 * @throws IllegalArgumentException if the library has the constant, or the name is not one
 */
public fun Library.with(constant: String, value: Int): Library = with(constant, value.toLong())

/**
 * Returns the index of the instance, first in `for ((index, key, rejection) in catalog)`.
 *
 * Taking an entry apart needs the import of each component, or of the whole package:
 * ```
 * import dev.gecode.iris.kotlin.component1
 * import dev.gecode.iris.kotlin.component2
 * import dev.gecode.iris.kotlin.component3
 * ```
 */
public operator fun CatalogEntry.component1(): Long = index

/**
 * Returns the key of the instance, or null if the reader spec declares none or it is absent. It is
 * the second component, `import dev.gecode.iris.kotlin.component2`.
 */
public operator fun CatalogEntry.component2(): InstanceKey? = key

/**
 * Returns the first check that the instance failed, or null if it is valid. It is the third
 * component, `import dev.gecode.iris.kotlin.component3`.
 */
public operator fun CatalogEntry.component3(): IrisError? = rejection
