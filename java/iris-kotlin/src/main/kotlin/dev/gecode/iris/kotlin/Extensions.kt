package dev.gecode.iris.kotlin

import dev.gecode.iris.Data
import dev.gecode.iris.Value
import dev.gecode.iris.build.IntField
import java.math.BigInteger

/**
 * Returns a new array of the ints of this array, or of this matrix row by row.
 *
 * @throws IllegalStateException if this is not an array or matrix of ints
 */
public fun Value.toLongArray(): LongArray =
    bulk(Value.ArrayValue::toLongArray, Value.MatrixValue::toLongArray)

/**
 * Returns a new array of the ints of this array, or of this matrix row by row.
 *
 * @throws dev.gecode.iris.NarrowingException if an int does not fit an [Int], with the path of the
 *   first one that does not
 * @throws IllegalStateException if this is not an array or matrix of ints
 */
public fun Value.toIntArray(): IntArray =
    bulk(Value.ArrayValue::toIntArray, Value.MatrixValue::toIntArray)

/**
 * Returns a new array of the bigints of this array, or of this matrix row by row.
 *
 * @throws IllegalStateException if this is not an array or matrix of bigints
 */
public fun Value.toBigIntegerArray(): Array<BigInteger> =
    bulk(Value.ArrayValue::toBigIntegerArray, Value.MatrixValue::toBigIntegerArray)

/**
 * Returns a new array of the floats of this array, or of this matrix row by row. Ints are not
 * converted, since a double cannot hold every int.
 *
 * @throws IllegalStateException if this is not an array or matrix of floats
 */
public fun Value.toDoubleArray(): DoubleArray =
    bulk(Value.ArrayValue::toDoubleArray, Value.MatrixValue::toDoubleArray)

/**
 * Returns the int that a handle names as an [Int], where `data[field]` gives it as a [Long]. The
 * ints of an array narrow with [toIntArray], as in `data["xs"].toIntArray()`.
 *
 * @throws dev.gecode.iris.NarrowingException if the int does not fit an [Int]
 * @throws IllegalArgumentException if the handle does not fit the data
 */
public fun Data.getInt(field: IntField<Long>): Int {
    get(field) // Checks the handle.
    val names = field.path().split('.')
    val record = names.dropLast(1).fold<String, Value>(root()) { value, name -> value[name] }
    return record.fieldRecord().getInt(names.last())
}

/**
 * Returns the elements of this array, or the rows of this matrix, which are made as the sequence
 * reaches them.
 *
 * @throws IllegalStateException if this is neither an array nor a matrix
 */
public fun Value.asSequence(): Sequence<Value> {
    val elements = elements() ?: mismatch("an array or a matrix")
    return elements.asSequence()
}

/**
 * Returns what is within this value at any depth of arrays and matrices, in row order, such as ints
 * or records: this value itself if it is neither an array nor a matrix.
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
            val inner = element.elements()
            if (inner == null) yield(element) else open.addLast(inner.iterator())
        } else {
            open.removeLast()
        }
    }
}

/** Returns the elements of an array or the rows of a matrix, or null for any other value. */
private fun Value.elements(): Iterable<Value>? =
    when (this) {
        is Value.ArrayValue -> this
        is Value.MatrixValue -> this
        else -> null
    }

private inline fun <A> Value.bulk(
    array: (Value.ArrayValue) -> A,
    matrix: (Value.MatrixValue) -> A,
): A =
    when (this) {
        is Value.ArrayValue -> array(this)
        is Value.MatrixValue -> matrix(this)
        else -> mismatch("an array or a matrix")
    }
