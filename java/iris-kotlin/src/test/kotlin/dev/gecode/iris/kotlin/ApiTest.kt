package dev.gecode.iris.kotlin

import dev.gecode.iris.Schema
import java.lang.reflect.Method
import java.lang.reflect.Modifier
import java.util.jar.JarFile
import kotlin.reflect.KCallable
import kotlin.reflect.KFunction
import kotlin.reflect.KParameter
import kotlin.reflect.KType
import kotlin.reflect.KVisibility
import kotlin.reflect.full.extensionReceiverParameter
import kotlin.reflect.full.valueParameters
import kotlin.reflect.jvm.javaGetter
import kotlin.reflect.jvm.kotlinFunction
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

/**
 * The signatures of the stable surface, with the class that a compiled program names for each: the
 * extensions of the data, and the factories of handles that the generated views call.
 *
 * A changed line here breaks programs, compiled or in source, so after publication it needs a new
 * major version. A new line needs only this text.
 */
class ApiTest {
    private val extensions =
        """
        AccessKt
          fun Data.asSequence(): Sequence<Pair<String, Value>>
          fun Value.fields(): Sequence<Pair<String, Value>>
          fun Value.orNull(): Value?
          fun Value.project(vararg names: Array<out String>): Value
          operator fun Data.get(name: String): Value
          operator fun Value.get(name: String): Value
          operator fun Value.get(vararg indices: IntArray): Value
        ExtensionsKt
          fun Data.getInt(field: Field<Long>): Int
          fun Value.asSequence(): Sequence<Value>
          fun Value.leaves(): Sequence<Value>
          fun Value.toBigIntegerArray(): Array<BigInteger>
          fun Value.toDoubleArray(): DoubleArray
          fun Value.toIntArray(): IntArray
          fun Value.toLongArray(): LongArray
        KindsKt
          fun Value.asArray(): Value.ArrayValue
          fun Value.asBigInteger(): BigInteger
          fun Value.asBoolean(): Boolean
          fun Value.asDouble(): Double
          fun Value.asLong(): Long
          fun Value.asMatrix(): Value.MatrixValue
          fun Value.asRecord(): Value.RecordValue
          fun Value.asString(): String
          fun Value.asVariant(): Value.VariantValue
        OperationsKt
          fun Library.with(constant: String, value: Int): Library
          fun Map<String, String>.toParams(): Params
          operator fun CatalogEntry.component1(): Long
          operator fun CatalogEntry.component2(): InstanceKey?
          operator fun CatalogEntry.component3(): IrisError?
        PropertiesKt
          inline operator fun <reified T : Any?> Data.getValue(thisRef: Any?, property: KProperty<*>): T
          inline operator fun <reified T : Any?> Value.getValue(thisRef: Any?, property: KProperty<*>): T
          internal fun Value.field(name: String, type: KType): Any?
          val Schema.decimalPlaces: Int?
        VariantsKt
          inline fun <reified E : Enum<E>> Value.VariantValue.tagAs(): E
          internal fun <E : Enum<E>> Value.VariantValue.armOf(constants: List<E>): E
          operator fun Value.VariantValue.component1(): String
          operator fun Value.VariantValue.component2(): Value.RecordValue
        """
            .trimIndent()

    /**
     * The internal functions that no compiled program calls. Their methods are public, like those
     * of `field` and `armOf`, which inline functions call from the program and are `@PublishedApi`.
     */
    private val unpublished = setOf("fieldRecord", "mismatch")

    @Test
    fun theExtensionsHaveTheirSignatures() {
        assertEquals(extensions, facades("").joinToString("\n") { signatures(it) })
    }

    /**
     * A generated program calls the factories by the rule that this test follows: the kind and the
     * number of arrays, up to which each depth has a type, or `Field` for none. `optional` around
     * the call is for a field that can be absent as a whole, and in its name for one that can be
     * absent below an array.
     */
    @Test
    fun theFactoriesOfHandlesFollowOneRule() {
        val kinds =
            listOf(
                Triple("int", "IntField", "Long"),
                Triple("bigint", "BigIntField", "BigInteger"),
                Triple("float", "FloatField", "Double"),
                Triple("bool", "BoolField", "Boolean"),
                Triple("string", "StringField", "String"),
                Triple("record", "RecordField", "Value.RecordValue"),
                Triple("variant", "RecordField", "Value.VariantValue"),
                Triple("intMatrix", "IntMatrixField", "Value.MatrixValue"),
                Triple("bigintMatrix", "BigIntMatrixField", "Value.MatrixValue"),
                Triple("floatMatrix", "FloatMatrixField", "Value.MatrixValue"),
            )
        val expected =
            kinds.flatMap { (name, field, value) ->
                val present =
                    if (value == "Long" || value == "Double") {
                        listOf(value) + arrays("${value}Array", "")
                    } else {
                        listOf(value) + arrays("List<$value>", "")
                    }
                val absent = arrays("List<$value?>?", "?")
                val optional = "optional" + name.replaceFirstChar(Char::uppercase)
                present.mapIndexed { depth, type ->
                    "$name${if (depth == 0) "Field" else depth}(path: String): $field<$type>"
                } +
                    absent.mapIndexed { index, type ->
                        "$optional${index + 1}(path: String): $field<$type>"
                    } +
                    "${name}N(path: String, depth: Int): $field<Values>"
            } +
                kinds
                    .map { (_, field) -> "<V : Any> optional(field: $field<V>): $field<V?>" }
                    .distinct() +
                "dynamic(path: String): DynField" +
                "under(prefix: String): Under"
        val factories = facades("build/").single { it.simpleName == "HandlesKt" }
        // `path` joins names for a helper of the builder and makes no handle.
        val actual = signatures(factories).lines().drop(1).filter { !it.startsWith("  fun path(") }
        assertEquals(expected.map { "  fun $it" }.sorted(), actual)
    }

    /** The types below one, two and three arrays, of which [one] is the first. */
    private fun arrays(one: String, mark: String): List<String> =
        generateSequence(one) { "List<$it>$mark" }.take(3).toList()

    /** The builder's package has no stability tier, so no extension of the data may need it. */
    @Test
    fun noExtensionNamesTheBuilder() {
        val named = facades("").flatMap { facade -> functions(facade).map { it.toGenericString() } }
        assertEquals(listOf<String>(), named.filter { "dev.gecode.iris.build" in it })
    }

    private fun facades(directory: String): List<Class<*>> {
        val path = "dev/gecode/iris/kotlin/$directory"
        return JarFile(System.getProperty("iris.kotlinJar")).use { jar ->
            jar.stream()
                .map { it.name }
                .filter { it.startsWith(path) && it.endsWith(".class") }
                .filter { '/' !in it.substring(path.length) }
                .map { Class.forName(it.removeSuffix(".class").replace('/', '.')) }
                .filter { Modifier.isPublic(it.modifiers) }
                .toList()
                .sortedBy { it.name }
        }
    }

    private fun signatures(facade: Class<*>): String =
        (listOf(facade.simpleName) +
                functions(facade)
                    .filter { it.name !in unpublished }
                    .map { "  " + signature(it) }
                    .sorted())
            .joinToString("\n")

    /** The public methods of [facade], without the accessors that kotlinc adds. */
    private fun functions(facade: Class<*>): List<Method> =
        facade.declaredMethods.filter { Modifier.isPublic(it.modifiers) && '$' !in it.name }

    /** Writes the declaration behind [method] as a program sees it, without packages. */
    private fun signature(method: Method): String {
        val function = method.kotlinFunction
        if (function != null) {
            return modifiers(function) +
                "fun " +
                typeParameters(function) +
                receiver(function) +
                function.name +
                function.valueParameters.joinToString(", ", "(", ")", transform = ::parameter) +
                ": " +
                text(function.returnType)
        }
        val property = Schema::decimalPlaces
        check(property.javaGetter == method) { "no declaration of $method" }
        return "val ${receiver(property)}${property.name}: ${text(property.returnType)}"
    }

    private fun modifiers(function: KFunction<*>): String =
        listOf(
                "internal" to (function.visibility == KVisibility.INTERNAL),
                "inline" to function.isInline,
                "operator" to function.isOperator,
                "infix" to function.isInfix,
            )
            .filter { it.second }
            .joinToString("") { it.first + " " }

    private fun typeParameters(function: KFunction<*>): String =
        function.typeParameters
            .joinToString { type ->
                (if (type.isReified) "reified " else "") +
                    "${type.name} : ${text(type.upperBounds.single())}"
            }
            .let { if (it.isEmpty()) it else "<$it> " }

    private fun receiver(callable: KCallable<*>): String =
        callable.extensionReceiverParameter?.let { text(it.type) + "." }.orEmpty()

    private fun parameter(parameter: KParameter): String =
        (if (parameter.isVararg) "vararg " else "") + "${parameter.name}: ${text(parameter.type)}"

    private fun text(type: KType): String =
        type.toString().replace(Regex("""\b([a-z]\w*\.)+"""), "")
}
