package dev.gecode.iris.kotlin

import dev.gecode.iris.Data
import dev.gecode.iris.Schema
import dev.gecode.iris.Value
import java.math.BigDecimal
import java.math.BigInteger
import kotlin.reflect.KClassifier
import kotlin.reflect.KProperty
import kotlin.reflect.KType
import kotlin.reflect.typeOf

/**
 * Reads the top-level field that a delegated property names, as in `val n: Int by data`.
 *
 * [T] is `Int`, `Long`, [BigInteger], [BigDecimal], `Double`, `Boolean`, `String`, [Value] or one
 * of the views [Value.RecordValue], [Value.VariantValue], [Value.ArrayValue] and
 * [Value.MatrixValue]. A nullable type gives null for an absent value, and [Value] itself gives
 * [Value.AbsentValue]. Each use of the property reads the field again.
 *
 * A property `by data` needs `import dev.gecode.iris.kotlin.getValue`, or that of the whole
 * package.
 *
 * @throws IllegalArgumentException if there is no such field, or no conversion to [T]
 * @throws IllegalStateException if the field is of another kind, or is absent and [T] is neither
 *   nullable nor [Value]
 * @throws dev.gecode.iris.NarrowingException if [T] is `Int` and the int does not fit
 */
public inline operator fun <reified T> Data.getValue(thisRef: Any?, property: KProperty<*>): T =
    root().field(property.name, typeOf<T>()) as T

/**
 * Reads the field of this record, or of the arm of this variant, that a delegated property names,
 * as in `val duration: Int by step`. It converts as a property of [Data] does, and needs the same
 * import, `dev.gecode.iris.kotlin.getValue`.
 *
 * @throws IllegalArgumentException if there is no such field, or no conversion to [T]
 * @throws IllegalStateException if this is neither a record nor a variant, or if the field is of
 *   another kind, or is absent and [T] is neither nullable nor [Value]
 * @throws dev.gecode.iris.NarrowingException if [T] is `Int` and the int does not fit
 */
public inline operator fun <reified T> Value.getValue(thisRef: Any?, property: KProperty<*>): T =
    field(property.name, typeOf<T>()) as T

/**
 * The number of decimal places of the numbers that an exact decimal reader gave, or null for any
 * other schema. It looks through optional values, arrays and matrices.
 *
 * The ints of such a reader are units of the last place, so `BigDecimal.valueOf(value, places)` is
 * the number that was read.
 */
public val Schema.decimalPlaces: Int?
    get() {
        var schema = this
        while (true) {
            schema =
                when (schema) {
                    is Schema.OptionalSchema -> schema.element
                    is Schema.ArraySchema -> schema.element
                    is Schema.MatrixSchema -> schema.cell
                    is Schema.IntSchema ->
                        return schema.places.run { if (isPresent) asInt else null }
                    else -> return null
                }
        }
    }

@PublishedApi
internal fun Value.field(name: String, type: KType): Any? {
    val read = requireNotNull(FIELDS[type.classifier]) { "no conversion of '$name' to $type" }
    val record = fieldRecord()
    return if (type.isMarkedNullable && !record.isPresent(name)) null else record.read(name)
}

private val FIELDS: Map<KClassifier, Value.RecordValue.(String) -> Any> =
    mapOf(
        Int::class to { getInt(it) },
        Long::class to { getLong(it) },
        BigInteger::class to { getBigInteger(it) },
        BigDecimal::class to { decimal(it) },
        Double::class to { getDouble(it) },
        Boolean::class to { getBoolean(it) },
        String::class to { getString(it) },
        Value::class to { get(it) },
        Value.RecordValue::class to { getRecord(it) },
        Value.VariantValue::class to { getVariant(it) },
        Value.ArrayValue::class to { getArray(it) },
        Value.MatrixValue::class to { getMatrix(it) },
    )

private fun Value.RecordValue.decimal(name: String): BigDecimal {
    val units = getLong(name)
    val places = schema().field(name).get().decimalPlaces ?: error("$name is \"int\", not decimal")
    return BigDecimal.valueOf(units, places)
}
