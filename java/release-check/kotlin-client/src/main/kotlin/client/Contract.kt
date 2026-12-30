package client.kotlin

import client.kotlin.views.Jobshop
import client.kotlin.views.Qaplib
import client.kotlin.views.Suite
import client.kotlin.views.Wcnf
import dev.gecode.iris.CatalogEntry
import dev.gecode.iris.Data
import dev.gecode.iris.Field
import dev.gecode.iris.InstanceKey
import dev.gecode.iris.IrisError
import dev.gecode.iris.Library
import dev.gecode.iris.Params
import dev.gecode.iris.Schema
import dev.gecode.iris.Value
import dev.gecode.iris.Value.ArrayValue
import dev.gecode.iris.Value.MatrixValue
import dev.gecode.iris.Value.RecordValue
import dev.gecode.iris.Value.VariantValue
import dev.gecode.iris.build.BigIntField
import dev.gecode.iris.build.BoolField
import dev.gecode.iris.build.IntField
import dev.gecode.iris.build.IntMatrixField
import dev.gecode.iris.build.RecordField
import dev.gecode.iris.build.StringField
import dev.gecode.iris.kotlin.asArray
import dev.gecode.iris.kotlin.asBigInteger
import dev.gecode.iris.kotlin.asBoolean
import dev.gecode.iris.kotlin.asDouble
import dev.gecode.iris.kotlin.asLong
import dev.gecode.iris.kotlin.asMatrix
import dev.gecode.iris.kotlin.asRecord
import dev.gecode.iris.kotlin.asSequence
import dev.gecode.iris.kotlin.asString
import dev.gecode.iris.kotlin.asVariant
import dev.gecode.iris.kotlin.component1
import dev.gecode.iris.kotlin.component2
import dev.gecode.iris.kotlin.component3
import dev.gecode.iris.kotlin.decimalPlaces
import dev.gecode.iris.kotlin.fields
import dev.gecode.iris.kotlin.get
import dev.gecode.iris.kotlin.getInt
import dev.gecode.iris.kotlin.leaves
import dev.gecode.iris.kotlin.orNull
import dev.gecode.iris.kotlin.project
import dev.gecode.iris.kotlin.toBigIntegerArray
import dev.gecode.iris.kotlin.toDoubleArray
import dev.gecode.iris.kotlin.toIntArray
import dev.gecode.iris.kotlin.toLongArray
import dev.gecode.iris.kotlin.toParams
import dev.gecode.iris.kotlin.with
import java.lang.reflect.Modifier
import java.math.BigInteger
import kotlin.reflect.KProperty0

/** A handle of a view: the property that a program names, and its path in the data. */
class Handle(val property: KProperty0<Field<*>>, val path: String)

/**
 * A handle of exactly the type [F]. The classes of handles are final and invariant in the type of
 * their values, so another type or nullability at any level does not compile.
 */
private fun <F : Field<*>> handle(property: KProperty0<F>, path: String) = Handle(property, path)

val JOB_SHOP: List<Handle> =
    listOf(
        handle<IntField<Long>>(Jobshop::n, "n"),
        handle<RecordField<List<RecordValue>>>(Jobshop::jobs, "jobs"),
        handle<IntField<LongArray>>(Jobshop::jobsM, "jobs.m"),
        handle<RecordField<List<List<RecordValue>>>>(Jobshop::jobsSteps, "jobs.steps"),
        handle<IntField<List<LongArray>>>(Jobshop::jobsStepsMachine, "jobs.steps.machine"),
        handle<IntField<List<LongArray>>>(Jobshop::jobsStepsDuration, "jobs.steps.duration"),
    )

val SUITE: List<Handle> =
    listOf(
        handle<IntField<Long>>(Suite::count, "count"),
        handle<StringField<String>>(Suite::name, "name"),
        handle<IntField<Long>>(Suite::n, "n"),
        handle<RecordField<List<RecordValue>>>(Suite::jobs, "jobs"),
        handle<IntField<LongArray>>(Suite::jobsM, "jobs.m"),
        handle<RecordField<List<List<RecordValue>>>>(Suite::jobsSteps, "jobs.steps"),
        handle<IntField<List<LongArray>>>(Suite::jobsStepsMachine, "jobs.steps.machine"),
        handle<IntField<List<LongArray>>>(Suite::jobsStepsDuration, "jobs.steps.duration"),
    )

val QAPLIB: List<Handle> =
    listOf(
        handle<IntField<Long>>(Qaplib::n, "n"),
        handle<IntMatrixField<MatrixValue>>(Qaplib::a, "a"),
        handle<IntMatrixField<MatrixValue>>(Qaplib::b, "b"),
    )

val WCNF: List<Handle> =
    listOf(
        handle<RecordField<VariantValue>>(Wcnf::formula, "formula"),
        handle<IntField<Long?>>(Wcnf::formulaVars, "formula.vars"),
        handle<IntField<Long?>>(Wcnf::formulaN, "formula.n"),
        handle<BigIntField<BigInteger?>>(Wcnf::formulaTop, "formula.top"),
        handle<RecordField<List<RecordValue>>>(Wcnf::formulaClauses, "formula.clauses"),
        handle<BigIntField<List<BigInteger?>?>>(
            Wcnf::formulaClausesWeight,
            "formula.clauses.weight",
        ),
        handle<IntField<List<LongArray>>>(Wcnf::formulaClausesLiterals, "formula.clauses.literals"),
        handle<BoolField<List<Boolean?>?>>(Wcnf::formulaClausesHard, "formula.clauses.hard"),
        handle<RecordField<List<VariantValue?>?>>(
            Wcnf::formulaClausesCost,
            "formula.clauses.cost",
        ),
        handle<BigIntField<List<BigInteger?>?>>(
            Wcnf::formulaClausesCostWeight,
            "formula.clauses.cost.weight",
        ),
    )

/** Checks that each view has the handles listed for it, with their paths, and no others. */
fun checkViews() {
    for ((view, handles) in
        listOf(Jobshop to JOB_SHOP, Suite to SUITE, Qaplib to QAPLIB, Wcnf to WCNF)) {
        val name = view.javaClass.simpleName
        for (handle in handles) {
            equal(handle.path, handle.property.get().path(), "$name.${handle.property.name}")
        }
        val getters =
            view.javaClass.declaredMethods
                .filter { Modifier.isPublic(it.modifiers) }
                .map { it.name }
        val expected = handles.map { "get" + it.property.name.replaceFirstChar(Char::uppercase) }
        equal(expected.sorted(), getters.sorted(), "the public members of $name")
    }
}

/**
 * Requires each of [handles] to read from [data] what a walk along its path by name finds: the same
 * values, the same arrays and null where a field is absent.
 */
fun sameByName(data: Data, handles: List<Handle>) {
    for (handle in handles) {
        val byName = walk(data.root(), handle.path.split('.'))
        equal(byName, plain(data.get(handle.property.get())), handle.path)
    }
}

private fun walk(value: Value, path: List<String>): Any? =
    when {
        value is Value.AbsentValue -> null
        value is ArrayValue -> value.map { walk(it, path) }
        path.isEmpty() -> value.toString()
        // The record of an arm has no field that only another arm has, at any depth.
        else -> value.fields().toMap()[path.first()]?.let { walk(it, path.drop(1)) }
    }

/** What a handle reads, as lists of the text that a [Value] has. */
private fun plain(value: Any?): Any? =
    when (value) {
        null -> null
        is LongArray -> value.map { it.toString() }
        is List<*> -> value.map(::plain)
        else -> value.toString()
    }

/** The extensions by the class that a compiled program names for them. */
private val EXTENSIONS =
    mapOf(
        "AccessKt" to "asSequence fields get get get orNull project",
        "ExtensionsKt" to
            "asSequence getInt leaves toBigIntegerArray toDoubleArray toIntArray toLongArray",
        "KindsKt" to
            "asArray asBigInteger asBoolean asDouble asLong asMatrix asRecord asString asVariant",
        "OperationsKt" to "component1 component2 component3 toParams with",
        // `field` and `armOf` are not for programs, but the inline functions beside them call them.
        "PropertiesKt" to "field getDecimalPlaces getValue getValue",
        "VariantsKt" to "armOf component1 component2 tagAs",
    )

/** What is public to the JVM alone: internal in Kotlin, and called by no compiled program. */
private val INTERNAL = setOf("fieldRecord", "mismatch")

/**
 * Checks the extensions of iris-kotlin: each has the receiver, parameters and result that this
 * function declares, and there are no others. `getValue` and `tagAs` are inline, so the readers of
 * job shops and formulas use them instead.
 */
fun checkExtensions() {
    val byField: (Data, String) -> Value = Data::get
    val byName: (Value, String) -> Value = Value::get
    val byIndex: (Value, IntArray) -> Value = Value::get
    val orNull: (Value) -> Value? = Value::orNull
    val project: (Value, Array<out String>) -> Value = Value::project
    val fields: (Value) -> Sequence<Pair<String, Value>> = Value::fields
    val topFields: (Data) -> Sequence<Pair<String, Value>> = Data::asSequence
    val access = listOf(byField, byName, byIndex, orNull, project, fields, topFields)

    val elements: (Value) -> Sequence<Value> = Value::asSequence
    val leaves: (Value) -> Sequence<Value> = Value::leaves
    val ints: (Value) -> IntArray = Value::toIntArray
    val longs: (Value) -> LongArray = Value::toLongArray
    val doubles: (Value) -> DoubleArray = Value::toDoubleArray
    val bigints: (Value) -> Array<BigInteger> = Value::toBigIntegerArray
    val narrowed: (Data, IntField<Long>) -> Int = Data::getInt
    val bulk = listOf(elements, leaves, ints, longs, doubles, bigints, narrowed)

    val long: (Value) -> Long = Value::asLong
    val bigint: (Value) -> BigInteger = Value::asBigInteger
    val double: (Value) -> Double = Value::asDouble
    val boolean: (Value) -> Boolean = Value::asBoolean
    val string: (Value) -> String = Value::asString
    val record: (Value) -> RecordValue = Value::asRecord
    val variant: (Value) -> VariantValue = Value::asVariant
    val array: (Value) -> ArrayValue = Value::asArray
    val matrix: (Value) -> MatrixValue = Value::asMatrix
    val kinds = listOf(long, bigint, double, boolean, string, record, variant, array, matrix)

    val index: (CatalogEntry) -> Long = CatalogEntry::component1
    val key: (CatalogEntry) -> InstanceKey? = CatalogEntry::component2
    val rejection: (CatalogEntry) -> IrisError? = CatalogEntry::component3
    val params: (Map<String, String>) -> Params = Map<String, String>::toParams
    val with: (Library, String, Int) -> Library = Library::with
    val operations = listOf(index, key, rejection, params, with)

    val tag: (VariantValue) -> String = VariantValue::component1
    val arm: (VariantValue) -> RecordValue = VariantValue::component2
    val places: (Schema) -> Int? = Schema::decimalPlaces
    val others = listOf(tag, arm, places)

    val inlined = listOf("field", "getValue", "getValue", "armOf", "tagAs")
    val listed = EXTENSIONS.values.sumOf { it.split(' ').size }
    val declared = listOf(access, bulk, kinds, operations, others).sumOf { it.size }
    equal(listed, declared + inlined.size, "the extensions declared here")
    for ((facade, names) in EXTENSIONS) {
        val type = Class.forName("dev.gecode.iris.kotlin.$facade")
        val methods =
            type.declaredMethods
                .filter { Modifier.isPublic(it.modifiers) }
                .map { it.name }
                .filter {
                    it !in INTERNAL && '$' !in it
                } // An accessor that kotlinc adds for a private function.
                .sorted()
        equal(names, methods.joinToString(" "), "the functions of $facade")
    }
}
