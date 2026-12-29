package dev.gecode.iris.kotlin

import dev.gecode.iris.Params
import dev.gecode.iris.Value

/**
 * Returns a new array of the ints of this array.
 *
 * @throws IllegalStateException if this is not an array of ints
 */
public fun Value.toLongArray(): LongArray = asArray().toLongArray()

/**
 * Returns a new array of the ints of this array.
 *
 * @throws ArithmeticException if an int does not fit an [Int]
 * @throws IllegalStateException if this is not an array of ints
 */
public fun Value.toIntArray(): IntArray {
    val ints = toLongArray()
    return IntArray(ints.size) { index -> Math.toIntExact(ints[index]) }
}

/**
 * Returns a new array of the floats of this array.
 *
 * @throws IllegalStateException if this is not an array of floats
 */
public fun Value.toDoubleArray(): DoubleArray = asArray().toDoubleArray()

/**
 * Returns the elements of this array, which are made as the sequence reaches them.
 *
 * @throws IllegalStateException if this is not an array
 */
public fun Value.asSequence(): Sequence<Value> {
    val array = asArray()
    return Sequence { array.iterator() }
}

/**
 * Returns the ints and records within this value at any depth, in row order: this value itself if
 * it is not an array.
 *
 * Dimensions have no bound, so the walk keeps its place in a list of open arrays instead of
 * recursing.
 */
public fun Value.leaves(): Sequence<Value> = sequence {
    val open = ArrayDeque(listOf(sequenceOf(this@leaves).iterator()))
    while (open.isNotEmpty()) {
        val elements = open.last()
        if (elements.hasNext()) {
            val element = elements.next()
            if (element is Value.ArrayValue) open.addLast(element.iterator()) else yield(element)
        } else {
            open.removeLast()
        }
    }
}

/**
 * Makes parameters from this map, in its iteration order, which for `mapOf(...)` is the order
 * written.
 *
 * @throws IllegalArgumentException if a name or value has an unpaired surrogate, which is not text
 */
public fun Map<String, String>.toParams(): Params = Params.of(this)
