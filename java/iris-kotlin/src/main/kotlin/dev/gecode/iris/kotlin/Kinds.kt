package dev.gecode.iris.kotlin

import dev.gecode.iris.Value
import java.math.BigInteger

/**
 * Returns this int.
 *
 * @throws IllegalStateException if this is not an int
 */
public fun Value.asLong(): Long = (this as? Value.IntValue ?: mismatch("an int")).value

/**
 * Returns this bigint.
 *
 * @throws IllegalStateException if this is not a bigint
 */
public fun Value.asBigInteger(): BigInteger =
    (this as? Value.BigIntValue ?: mismatch("a bigint")).value

/**
 * Returns this float.
 *
 * @throws IllegalStateException if this is not a float
 */
public fun Value.asDouble(): Double = (this as? Value.FloatValue ?: mismatch("a float")).value

/**
 * Returns this bool.
 *
 * @throws IllegalStateException if this is not a bool
 */
public fun Value.asBoolean(): Boolean = (this as? Value.BoolValue ?: mismatch("a bool")).value

/**
 * Returns this string.
 *
 * @throws IllegalStateException if this is not a string
 */
public fun Value.asString(): String = (this as? Value.StringValue ?: mismatch("a string")).value

/**
 * Returns this value as a record, whose [Value.RecordValue.names] lists its fields.
 *
 * @throws IllegalStateException if this is not a record
 */
public fun Value.asRecord(): Value.RecordValue = this as? Value.RecordValue ?: mismatch("a record")

/**
 * Returns this value as a variant, whose [Value.VariantValue.tag] names the arm that was read and
 * whose [Value.VariantValue.record] holds the arm's fields.
 *
 * @throws IllegalStateException if this is not a variant
 */
public fun Value.asVariant(): Value.VariantValue =
    this as? Value.VariantValue ?: mismatch("a variant")

/**
 * Returns this value as an array, whose [Value.ArrayValue.size] counts its elements.
 *
 * @throws IllegalStateException if this is not an array
 */
public fun Value.asArray(): Value.ArrayValue = this as? Value.ArrayValue ?: mismatch("an array")

/**
 * Returns this value as a matrix, whose [Value.MatrixValue.rows] and [Value.MatrixValue.columns]
 * give both dimensions, also when one of them is zero.
 *
 * @throws IllegalStateException if this is not a matrix
 */
public fun Value.asMatrix(): Value.MatrixValue = this as? Value.MatrixValue ?: mismatch("a matrix")
