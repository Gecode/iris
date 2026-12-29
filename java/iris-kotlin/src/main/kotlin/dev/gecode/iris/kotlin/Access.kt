package dev.gecode.iris.kotlin

import dev.gecode.iris.Data
import dev.gecode.iris.Value
import java.math.BigInteger

/**
 * Returns the value of the top-level field [name], as in `data["jobs"][0]["steps"]`.
 *
 * @throws IllegalArgumentException if the result has no such field
 */
public operator fun Data.get(name: String): Value = root().get(name)

/**
 * Returns the value of field [name] of this record.
 *
 * @throws IllegalStateException if this is not a record
 * @throws IllegalArgumentException if the record has no such field
 */
public operator fun Value.get(name: String): Value = asRecord().get(name)

/**
 * Follows indices into nested arrays, as in `data["jobs"][0]` or `data["grid"][1, 2]`.
 *
 * @throws IllegalStateException if a level is not an array
 * @throws IndexOutOfBoundsException if an index is out of range
 */
public operator fun Value.get(vararg indices: Int): Value =
    indices.fold(this) { value, index -> value.asArray().get(index) }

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
 * Selects a path of fields, projecting each through arrays, as `data["jobs"].project("steps",
 * "duration")` gives the durations of each job's steps, empty jobs included. The result shares this
 * value's columns.
 *
 * @throws IllegalStateException if this is neither a record nor an array
 * @throws IllegalArgumentException if a name selects no field
 */
public fun Value.project(vararg names: String): Value =
    when (this) {
        is Value.RecordValue -> project(*names)
        is Value.ArrayValue -> project(*names)
        is Value.IntValue,
        is Value.BigIntValue,
        is Value.FloatValue,
        is Value.BoolValue,
        is Value.StringValue,
        is Value.VariantValue,
        is Value.MatrixValue,
        is Value.AbsentValue -> mismatch("a record or an array")
    }

private fun Value.mismatch(kind: String): Nothing = error("${schema().toJson()} is not $kind")
