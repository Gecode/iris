// A handle names a field of the result by its path from the root, as in
// `int2("jobs.steps.machine")`.
// The number is that of the arrays that the path crosses, and `intField("n")` is for one value.
// `optional(...)` is for a field that a read can leave absent as a whole. A factory such as
// `optionalInt2` is for a field that can be absent below an array, and its type is nullable at
// every level. `build()` checks each handle against its field.
@file:TrackCaller
@file:Suppress("TooManyFunctions") // One factory for each type of handle.

package dev.gecode.iris.kotlin.build

import dev.gecode.iris.Value.MatrixValue
import dev.gecode.iris.Value.RecordValue
import dev.gecode.iris.Value.VariantValue
import dev.gecode.iris.Values
import dev.gecode.iris.build.BigIntField
import dev.gecode.iris.build.BigIntMatrixField
import dev.gecode.iris.build.BoolField
import dev.gecode.iris.build.DynField
import dev.gecode.iris.build.FloatField
import dev.gecode.iris.build.FloatMatrixField
import dev.gecode.iris.build.IntField
import dev.gecode.iris.build.IntMatrixField
import dev.gecode.iris.build.Iris
import dev.gecode.iris.build.RecordField
import dev.gecode.iris.build.StringField
import dev.gecode.iris.build.TrackCaller
import dev.gecode.iris.build.Under
import java.math.BigInteger

// Ints

/** A handle for an int. */
public fun intField(path: String): IntField<Long> = Iris.intField(path)

/** A handle for ints below one array. */
public fun int1(path: String): IntField<LongArray> = Iris.int1(path)

/** A handle for ints below two arrays. */
public fun int2(path: String): IntField<List<LongArray>> = Iris.int2(path)

/** A handle for ints below three arrays. */
public fun int3(path: String): IntField<List<List<LongArray>>> = Iris.int3(path)

/** A handle for ints below one array that a read can leave absent. */
public fun optionalInt1(path: String): IntField<List<Long?>?> = Iris.optionalInt1(path)

/** A handle for ints below two arrays that a read can leave absent. */
public fun optionalInt2(path: String): IntField<List<List<Long?>?>?> = Iris.optionalInt2(path)

/** A handle for ints below three arrays that a read can leave absent. */
public fun optionalInt3(path: String): IntField<List<List<List<Long?>?>?>?> =
    Iris.optionalInt3(path)

/** A handle for ints below any number of arrays, [depth]. */
public fun intN(path: String, depth: Int): IntField<Values> = Iris.intN(path, depth)

// Bigints

/** A handle for a bigint. */
public fun bigintField(path: String): BigIntField<BigInteger> = Iris.bigintField(path)

/** A handle for bigints below one array. */
public fun bigint1(path: String): BigIntField<List<BigInteger>> = Iris.bigint1(path)

/** A handle for bigints below two arrays. */
public fun bigint2(path: String): BigIntField<List<List<BigInteger>>> = Iris.bigint2(path)

/** A handle for bigints below three arrays. */
public fun bigint3(path: String): BigIntField<List<List<List<BigInteger>>>> = Iris.bigint3(path)

/** A handle for bigints below one array that a read can leave absent. */
public fun optionalBigint1(path: String): BigIntField<List<BigInteger?>?> =
    Iris.optionalBigint1(path)

/** A handle for bigints below two arrays that a read can leave absent. */
public fun optionalBigint2(path: String): BigIntField<List<List<BigInteger?>?>?> =
    Iris.optionalBigint2(path)

/** A handle for bigints below three arrays that a read can leave absent. */
public fun optionalBigint3(path: String): BigIntField<List<List<List<BigInteger?>?>?>?> =
    Iris.optionalBigint3(path)

/** A handle for bigints below any number of arrays, [depth]. */
public fun bigintN(path: String, depth: Int): BigIntField<Values> = Iris.bigintN(path, depth)

// Floats

/** A handle for a float. */
public fun floatField(path: String): FloatField<Double> = Iris.floatField(path)

/** A handle for floats below one array. */
public fun float1(path: String): FloatField<DoubleArray> = Iris.float1(path)

/** A handle for floats below two arrays. */
public fun float2(path: String): FloatField<List<DoubleArray>> = Iris.float2(path)

/** A handle for floats below three arrays. */
public fun float3(path: String): FloatField<List<List<DoubleArray>>> = Iris.float3(path)

/** A handle for floats below one array that a read can leave absent. */
public fun optionalFloat1(path: String): FloatField<List<Double?>?> = Iris.optionalFloat1(path)

/** A handle for floats below two arrays that a read can leave absent. */
public fun optionalFloat2(path: String): FloatField<List<List<Double?>?>?> =
    Iris.optionalFloat2(path)

/** A handle for floats below three arrays that a read can leave absent. */
public fun optionalFloat3(path: String): FloatField<List<List<List<Double?>?>?>?> =
    Iris.optionalFloat3(path)

/** A handle for floats below any number of arrays, [depth]. */
public fun floatN(path: String, depth: Int): FloatField<Values> = Iris.floatN(path, depth)

// Booleans

/** A handle for a boolean. */
public fun boolField(path: String): BoolField<Boolean> = Iris.boolField(path)

/** A handle for booleans below one array. */
public fun bool1(path: String): BoolField<List<Boolean>> = Iris.bool1(path)

/** A handle for booleans below two arrays. */
public fun bool2(path: String): BoolField<List<List<Boolean>>> = Iris.bool2(path)

/** A handle for booleans below three arrays. */
public fun bool3(path: String): BoolField<List<List<List<Boolean>>>> = Iris.bool3(path)

/** A handle for booleans below one array that a read can leave absent. */
public fun optionalBool1(path: String): BoolField<List<Boolean?>?> = Iris.optionalBool1(path)

/** A handle for booleans below two arrays that a read can leave absent. */
public fun optionalBool2(path: String): BoolField<List<List<Boolean?>?>?> = Iris.optionalBool2(path)

/** A handle for booleans below three arrays that a read can leave absent. */
public fun optionalBool3(path: String): BoolField<List<List<List<Boolean?>?>?>?> =
    Iris.optionalBool3(path)

/** A handle for booleans below any number of arrays, [depth]. */
public fun boolN(path: String, depth: Int): BoolField<Values> = Iris.boolN(path, depth)

// Strings

/** A handle for a string. */
public fun stringField(path: String): StringField<String> = Iris.stringField(path)

/** A handle for strings below one array. */
public fun string1(path: String): StringField<List<String>> = Iris.string1(path)

/** A handle for strings below two arrays. */
public fun string2(path: String): StringField<List<List<String>>> = Iris.string2(path)

/** A handle for strings below three arrays. */
public fun string3(path: String): StringField<List<List<List<String>>>> = Iris.string3(path)

/** A handle for strings below one array that a read can leave absent. */
public fun optionalString1(path: String): StringField<List<String?>?> = Iris.optionalString1(path)

/** A handle for strings below two arrays that a read can leave absent. */
public fun optionalString2(path: String): StringField<List<List<String?>?>?> =
    Iris.optionalString2(path)

/** A handle for strings below three arrays that a read can leave absent. */
public fun optionalString3(path: String): StringField<List<List<List<String?>?>?>?> =
    Iris.optionalString3(path)

/** A handle for strings below any number of arrays, [depth]. */
public fun stringN(path: String, depth: Int): StringField<Values> = Iris.stringN(path, depth)

// Records

/** A handle for a record. */
public fun recordField(path: String): RecordField<RecordValue> = Iris.recordField(path)

/** A handle for records below one array. */
public fun record1(path: String): RecordField<List<RecordValue>> = Iris.record1(path)

/** A handle for records below two arrays. */
public fun record2(path: String): RecordField<List<List<RecordValue>>> = Iris.record2(path)

/** A handle for records below three arrays. */
public fun record3(path: String): RecordField<List<List<List<RecordValue>>>> = Iris.record3(path)

/** A handle for records below one array that a read can leave absent. */
public fun optionalRecord1(path: String): RecordField<List<RecordValue?>?> =
    Iris.optionalRecord1(path)

/** A handle for records below two arrays that a read can leave absent. */
public fun optionalRecord2(path: String): RecordField<List<List<RecordValue?>?>?> =
    Iris.optionalRecord2(path)

/** A handle for records below three arrays that a read can leave absent. */
public fun optionalRecord3(path: String): RecordField<List<List<List<RecordValue?>?>?>?> =
    Iris.optionalRecord3(path)

/** A handle for records below any number of arrays, [depth]. */
public fun recordN(path: String, depth: Int): RecordField<Values> = Iris.recordN(path, depth)

// Variants

/** A handle for a variant, which a choice reads. */
public fun variantField(path: String): RecordField<VariantValue> = Iris.variantField(path)

/** A handle for variants below one array. */
public fun variant1(path: String): RecordField<List<VariantValue>> = Iris.variant1(path)

/** A handle for variants below two arrays. */
public fun variant2(path: String): RecordField<List<List<VariantValue>>> = Iris.variant2(path)

/** A handle for variants below three arrays. */
public fun variant3(path: String): RecordField<List<List<List<VariantValue>>>> = Iris.variant3(path)

/** A handle for variants below one array that a read can leave absent. */
public fun optionalVariant1(path: String): RecordField<List<VariantValue?>?> =
    Iris.optionalVariant1(path)

/** A handle for variants below two arrays that a read can leave absent. */
public fun optionalVariant2(path: String): RecordField<List<List<VariantValue?>?>?> =
    Iris.optionalVariant2(path)

/** A handle for variants below three arrays that a read can leave absent. */
public fun optionalVariant3(path: String): RecordField<List<List<List<VariantValue?>?>?>?> =
    Iris.optionalVariant3(path)

/** A handle for variants below any number of arrays, [depth]. */
public fun variantN(path: String, depth: Int): RecordField<Values> = Iris.variantN(path, depth)

// Matrices of ints

/** A handle for a matrix of ints. */
public fun intMatrixField(path: String): IntMatrixField<MatrixValue> = Iris.intMatrixField(path)

/** A handle for matrices of ints below one array. */
public fun intMatrix1(path: String): IntMatrixField<List<MatrixValue>> = Iris.intMatrix1(path)

/** A handle for matrices of ints below two arrays. */
public fun intMatrix2(path: String): IntMatrixField<List<List<MatrixValue>>> = Iris.intMatrix2(path)

/** A handle for matrices of ints below three arrays. */
public fun intMatrix3(path: String): IntMatrixField<List<List<List<MatrixValue>>>> =
    Iris.intMatrix3(path)

/** A handle for matrices of ints below one array that a read can leave absent. */
public fun optionalIntMatrix1(path: String): IntMatrixField<List<MatrixValue?>?> =
    Iris.optionalIntMatrix1(path)

/** A handle for matrices of ints below two arrays that a read can leave absent. */
public fun optionalIntMatrix2(path: String): IntMatrixField<List<List<MatrixValue?>?>?> =
    Iris.optionalIntMatrix2(path)

/** A handle for matrices of ints below three arrays that a read can leave absent. */
public fun optionalIntMatrix3(path: String): IntMatrixField<List<List<List<MatrixValue?>?>?>?> =
    Iris.optionalIntMatrix3(path)

/** A handle for matrices of ints below any number of arrays, [depth]. */
public fun intMatrixN(path: String, depth: Int): IntMatrixField<Values> =
    Iris.intMatrixN(path, depth)

// Matrices of bigints

/** A handle for a matrix of bigints. */
public fun bigintMatrixField(path: String): BigIntMatrixField<MatrixValue> =
    Iris.bigintMatrixField(path)

/** A handle for matrices of bigints below one array. */
public fun bigintMatrix1(path: String): BigIntMatrixField<List<MatrixValue>> =
    Iris.bigintMatrix1(path)

/** A handle for matrices of bigints below two arrays. */
public fun bigintMatrix2(path: String): BigIntMatrixField<List<List<MatrixValue>>> =
    Iris.bigintMatrix2(path)

/** A handle for matrices of bigints below three arrays. */
public fun bigintMatrix3(path: String): BigIntMatrixField<List<List<List<MatrixValue>>>> =
    Iris.bigintMatrix3(path)

/** A handle for matrices of bigints below one array that a read can leave absent. */
public fun optionalBigintMatrix1(path: String): BigIntMatrixField<List<MatrixValue?>?> =
    Iris.optionalBigintMatrix1(path)

/** A handle for matrices of bigints below two arrays that a read can leave absent. */
public fun optionalBigintMatrix2(path: String): BigIntMatrixField<List<List<MatrixValue?>?>?> =
    Iris.optionalBigintMatrix2(path)

/** A handle for matrices of bigints below three arrays that a read can leave absent. */
public fun optionalBigintMatrix3(
    path: String
): BigIntMatrixField<List<List<List<MatrixValue?>?>?>?> = Iris.optionalBigintMatrix3(path)

/** A handle for matrices of bigints below any number of arrays, [depth]. */
public fun bigintMatrixN(path: String, depth: Int): BigIntMatrixField<Values> =
    Iris.bigintMatrixN(path, depth)

// Matrices of floats

/** A handle for a matrix of floats. */
public fun floatMatrixField(path: String): FloatMatrixField<MatrixValue> =
    Iris.floatMatrixField(path)

/** A handle for matrices of floats below one array. */
public fun floatMatrix1(path: String): FloatMatrixField<List<MatrixValue>> = Iris.floatMatrix1(path)

/** A handle for matrices of floats below two arrays. */
public fun floatMatrix2(path: String): FloatMatrixField<List<List<MatrixValue>>> =
    Iris.floatMatrix2(path)

/** A handle for matrices of floats below three arrays. */
public fun floatMatrix3(path: String): FloatMatrixField<List<List<List<MatrixValue>>>> =
    Iris.floatMatrix3(path)

/** A handle for matrices of floats below one array that a read can leave absent. */
public fun optionalFloatMatrix1(path: String): FloatMatrixField<List<MatrixValue?>?> =
    Iris.optionalFloatMatrix1(path)

/** A handle for matrices of floats below two arrays that a read can leave absent. */
public fun optionalFloatMatrix2(path: String): FloatMatrixField<List<List<MatrixValue?>?>?> =
    Iris.optionalFloatMatrix2(path)

/** A handle for matrices of floats below three arrays that a read can leave absent. */
public fun optionalFloatMatrix3(path: String): FloatMatrixField<List<List<List<MatrixValue?>?>?>?> =
    Iris.optionalFloatMatrix3(path)

/** A handle for matrices of floats below any number of arrays, [depth]. */
public fun floatMatrixN(path: String, depth: Int): FloatMatrixField<Values> =
    Iris.floatMatrixN(path, depth)

// Fields that are absent as a whole

/**
 * The handle of a field that is absent as a whole or not at all: `optional(intField("weight"))`
 * gives a `Long?` and `optional(int1("weights"))` a `LongArray?`. A field that can be absent below
 * an array needs a handle such as [optionalInt1].
 */
public fun <V : Any> optional(field: IntField<V>): IntField<V?> = Iris.optional(field)

/** The handle of a field that is absent as a whole or not at all. */
public fun <V : Any> optional(field: BigIntField<V>): BigIntField<V?> = Iris.optional(field)

/** The handle of a field that is absent as a whole or not at all. */
public fun <V : Any> optional(field: FloatField<V>): FloatField<V?> = Iris.optional(field)

/** The handle of a field that is absent as a whole or not at all. */
public fun <V : Any> optional(field: BoolField<V>): BoolField<V?> = Iris.optional(field)

/** The handle of a field that is absent as a whole or not at all. */
public fun <V : Any> optional(field: StringField<V>): StringField<V?> = Iris.optional(field)

/** The handle of a field that is absent as a whole or not at all. */
public fun <V : Any> optional(field: RecordField<V>): RecordField<V?> = Iris.optional(field)

/** The handle of a field that is absent as a whole or not at all. */
public fun <V : Any> optional(field: IntMatrixField<V>): IntMatrixField<V?> = Iris.optional(field)

/** The handle of a field that is absent as a whole or not at all. */
public fun <V : Any> optional(field: BigIntMatrixField<V>): BigIntMatrixField<V?> =
    Iris.optional(field)

/** The handle of a field that is absent as a whole or not at all. */
public fun <V : Any> optional(field: FloatMatrixField<V>): FloatMatrixField<V?> =
    Iris.optional(field)

/**
 * A handle for a field whose type or depth differs between the arms of a choice, or that is
 * optional in a way that only the data tells.
 */
public fun dynamic(path: String): DynField = Iris.dynamic(path)

/**
 * The factories of handles below [prefix], for a group of fields that occurs under several names:
 * `under("nodes").float1("x")` is `float1("nodes.x")`.
 */
public fun under(prefix: String): Under = Iris.under(prefix)

/**
 * The path of the field [name] of the open record, for a helper that several records use: a handle
 * `int1(path("size"))` is that of the field `size` of whichever record is open.
 */
public fun path(name: String): String = Iris.path(name)
