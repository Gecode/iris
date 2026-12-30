package dev.gecode.iris.roundtrip.kotlin

import dev.gecode.iris.Field
import dev.gecode.iris.roundtrip.Handles
import kotlin.reflect.KClass
import kotlin.reflect.KType
import kotlin.reflect.KTypeProjection
import kotlin.reflect.jvm.kotlinProperty

/** The handles in the properties of an object or a file, private ones too, in order. */
fun handlesOf(type: Class<*>): List<Handles.Handle> =
    type.declaredFields.mapNotNull { field ->
        field.isAccessible = true
        (field[null] as? Field<*>)?.let { handle ->
            val property = requireNotNull(field.kotlinProperty) { "$field is no property" }
            Handles.Handle(field.name, KotlinType(property.returnType), handle)
        }
    }

/** The Kotlin type of a handle, which says where its values are nullable. */
private data class KotlinType(val type: KType) : Handles.HandleType {
    override fun check(value: Any?) {
        // A dynamic handle has no argument.
        type.arguments.firstOrNull()?.let { conforms(it, value) }
    }

    override fun toString() = type.toString()

    private fun conforms(argument: KTypeProjection, value: Any?) {
        val type = requireNotNull(argument.type)
        if (value == null) {
            check(type.isMarkedNullable) { "null is no $type" }
        } else {
            check((type.classifier as KClass<*>).isInstance(value)) {
                "${value.javaClass} is no $type"
            }
            if (value is List<*>) {
                value.forEach { conforms(type.arguments.single(), it) }
            }
        }
    }
}
