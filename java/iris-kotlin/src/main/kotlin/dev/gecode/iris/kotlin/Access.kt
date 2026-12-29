package dev.gecode.iris.kotlin

import dev.gecode.iris.Data
import dev.gecode.iris.Value

/**
 * Returns the value of the top-level field [name], as in `data["jobs"][0]["steps"]`.
 *
 * @throws IllegalArgumentException if the result has no such field
 */
public operator fun Data.get(name: String): Value = root().get(name)

/** Returns the top-level fields with their names, in the order of the result. */
public fun Data.asSequence(): Sequence<Pair<String, Value>> = root().fields()

/**
 * Returns the value of field [name] of this record, or of the arm that was read if this is a
 * variant. A field that the reader spec declares and the input leaves out is a [Value.AbsentValue].
 *
 * @throws IllegalStateException if this is neither a record nor a variant
 * @throws IllegalArgumentException if the record has no such field
 */
public operator fun Value.get(name: String): Value = fieldRecord().get(name)

/**
 * Follows indices into nested arrays and matrices, as in `data["jobs"][0]` or `data["cost"][1, 2]`.
 *
 * @throws IllegalStateException if a level is neither an array nor a matrix
 * @throws IndexOutOfBoundsException if an index is out of range
 */
public operator fun Value.get(vararg indices: Int): Value =
    indices.fold(this) { value, index ->
        when (value) {
            is Value.ArrayValue -> value.get(index)
            is Value.MatrixValue -> value.row(index)
            else -> value.mismatch("an array or a matrix")
        }
    }

/** Returns this value, or null if it is absent, as in `data["best"].orNull()?.asLong()`. */
public fun Value.orNull(): Value? = takeUnless { it is Value.AbsentValue }

/**
 * Returns the fields of this record with their names, or those of the arm that was read if this is
 * a variant, in definition order.
 *
 * @throws IllegalStateException if this is neither a record nor a variant
 */
public fun Value.fields(): Sequence<Pair<String, Value>> {
    val record = fieldRecord()
    return record.names().asSequence().map { name -> name to record.get(name) }
}

/**
 * Selects a path of fields, projecting each through arrays, as `data["jobs"].project("steps",
 * "duration")` gives the durations of each job's steps, empty jobs included. In a variant the path
 * starts at the arm that was read. The result shares this value's columns.
 *
 * @throws IllegalStateException if this is not a record, a variant or an array
 * @throws IllegalArgumentException if a name selects no field
 */
public fun Value.project(vararg names: String): Value =
    when (this) {
        is Value.RecordValue -> project(*names)
        is Value.VariantValue -> record().project(*names)
        is Value.ArrayValue -> project(*names)
        else -> mismatch("a record, a variant or an array")
    }

/** Returns this record, or the record of the arm that was read. */
internal fun Value.fieldRecord(): Value.RecordValue =
    when (this) {
        is Value.RecordValue -> this
        is Value.VariantValue -> record()
        else -> mismatch("a record or a variant")
    }

internal fun Value.mismatch(kind: String): Nothing = error("${schema().toJson()} is not $kind")
