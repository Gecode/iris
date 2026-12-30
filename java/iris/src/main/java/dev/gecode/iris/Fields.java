package dev.gecode.iris;

import dev.gecode.iris.build.BigIntField;
import dev.gecode.iris.build.BigIntMatrixField;
import dev.gecode.iris.build.BoolField;
import dev.gecode.iris.build.FloatField;
import dev.gecode.iris.build.FloatMatrixField;
import dev.gecode.iris.build.IntField;
import dev.gecode.iris.build.IntMatrixField;
import dev.gecode.iris.build.Iris;
import dev.gecode.iris.build.RecordField;
import dev.gecode.iris.build.StringField;
import dev.gecode.iris.internal.access.Handles;
import java.math.BigInteger;
import java.util.List;
import java.util.regex.Pattern;
import org.jspecify.annotations.Nullable;

/**
 * The factories of the handles that read data, for a static import.
 *
 * <p>A factory takes the path of a field in the result, and its name gives the type of the values.
 * {@link #intField intField("n")} is for one integer, and a digit counts the arrays that the path
 * crosses, those of the field itself included: {@link #int2 int2("jobs.steps.machine")} gives a
 * {@code List<long[]>}. {@link #optional optional(intField("best"))} is for a field that a read can
 * leave out as a whole, and {@link #optionalInt1} and its kin are for arrays whose elements can be
 * absent. {@link #intN} and its kin take any number of arrays and give {@link Values}, and {@link
 * #dynamic} leaves the type open too.
 *
 * {@snippet lang=java :
 * static final Field<Long> JOBS = intField("job_count");
 * static final Field<List<long[]>> MACHINE = int2("jobs.machine");
 *
 * long[] first = data.get(MACHINE).getFirst();
 * }
 *
 * <p>{@code iris gen --lang java} and the annotation {@code @IrisSpec} write such handles for every
 * field of a reader spec. {@link Data#get(Field)} checks a handle against the schema of the data.
 * The factories throw {@link IllegalArgumentException} for a path that no result can have.
 *
 * <p>The spec builder has factories of the same names in {@link Iris}, whose handles are also
 * expressions of a reader spec.
 */
public final class Fields {
  /** The names of a path, with points between them. */
  private static final Pattern PATH =
      Pattern.compile("(?!_(\\.|$))[A-Za-z_]\\w*(\\.(?!_(\\.|$))[A-Za-z_]\\w*)*");

  private Fields() {}

  /** Returns {@code path}, which must be names with points between them. */
  private static String named(String path) {
    if (!PATH.matcher(path).matches()) {
      throw new IllegalArgumentException(
          "'"
              + path
              + "' is not a path; a path is names with points between them, and names are"
              + " identifiers other than `_`");
    }
    return path;
  }

  /**
   * {@return the handle of an integer}
   *
   * @param path the path of the field in the result
   */
  public static Field<Long> intField(String path) {
    return Iris.intField(named(path));
  }

  /**
   * {@return the handle of integers below one array}
   *
   * @param path the path of the field in the result
   */
  public static Field<long[]> int1(String path) {
    return Iris.int1(named(path));
  }

  /**
   * {@return the handle of integers below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<long[]>> int2(String path) {
    return Iris.int2(named(path));
  }

  /**
   * {@return the handle of integers below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<long[]>>> int3(String path) {
    return Iris.int3(named(path));
  }

  /**
   * {@return the handle of integers below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable Long>> optionalInt1(String path) {
    return Iris.optionalInt1(named(path));
  }

  /**
   * {@return the handle of integers below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<@Nullable Long>>> optionalInt2(String path) {
    return Iris.optionalInt2(named(path));
  }

  /**
   * {@return the handle of integers below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<@Nullable List<@Nullable Long>>>> optionalInt3(
      String path) {
    return Iris.optionalInt3(named(path));
  }

  /**
   * {@return the handle of integers below any number of arrays, read one array at a time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static Field<Values> intN(String path, int depth) {
    return Iris.intN(named(path), depth);
  }

  /**
   * {@return the handle of an integer of any size}
   *
   * @param path the path of the field in the result
   */
  public static Field<BigInteger> bigintField(String path) {
    return Iris.bigintField(named(path));
  }

  /**
   * {@return the handle of integers of any size below one array}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<BigInteger>> bigint1(String path) {
    return Iris.bigint1(named(path));
  }

  /**
   * {@return the handle of integers of any size below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<BigInteger>>> bigint2(String path) {
    return Iris.bigint2(named(path));
  }

  /**
   * {@return the handle of integers of any size below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<List<BigInteger>>>> bigint3(String path) {
    return Iris.bigint3(named(path));
  }

  /**
   * {@return the handle of integers of any size below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable BigInteger>> optionalBigint1(String path) {
    return Iris.optionalBigint1(named(path));
  }

  /**
   * {@return the handle of integers of any size below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<@Nullable BigInteger>>> optionalBigint2(
      String path) {
    return Iris.optionalBigint2(named(path));
  }

  /**
   * {@return the handle of integers of any size below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<@Nullable List<@Nullable BigInteger>>>>
      optionalBigint3(String path) {
    return Iris.optionalBigint3(named(path));
  }

  /**
   * {@return the handle of integers of any size below any number of arrays, read one array at a
   * time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static Field<Values> bigintN(String path, int depth) {
    return Iris.bigintN(named(path), depth);
  }

  /**
   * {@return the handle of a float}
   *
   * @param path the path of the field in the result
   */
  public static Field<Double> floatField(String path) {
    return Iris.floatField(named(path));
  }

  /**
   * {@return the handle of floats below one array}
   *
   * @param path the path of the field in the result
   */
  public static Field<double[]> float1(String path) {
    return Iris.float1(named(path));
  }

  /**
   * {@return the handle of floats below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<double[]>> float2(String path) {
    return Iris.float2(named(path));
  }

  /**
   * {@return the handle of floats below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<double[]>>> float3(String path) {
    return Iris.float3(named(path));
  }

  /**
   * {@return the handle of floats below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable Double>> optionalFloat1(String path) {
    return Iris.optionalFloat1(named(path));
  }

  /**
   * {@return the handle of floats below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<@Nullable Double>>> optionalFloat2(
      String path) {
    return Iris.optionalFloat2(named(path));
  }

  /**
   * {@return the handle of floats below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<@Nullable List<@Nullable Double>>>>
      optionalFloat3(String path) {
    return Iris.optionalFloat3(named(path));
  }

  /**
   * {@return the handle of floats below any number of arrays, read one array at a time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static Field<Values> floatN(String path, int depth) {
    return Iris.floatN(named(path), depth);
  }

  /**
   * {@return the handle of a boolean}
   *
   * @param path the path of the field in the result
   */
  public static Field<Boolean> boolField(String path) {
    return Iris.boolField(named(path));
  }

  /**
   * {@return the handle of booleans below one array}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<Boolean>> bool1(String path) {
    return Iris.bool1(named(path));
  }

  /**
   * {@return the handle of booleans below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<Boolean>>> bool2(String path) {
    return Iris.bool2(named(path));
  }

  /**
   * {@return the handle of booleans below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<List<Boolean>>>> bool3(String path) {
    return Iris.bool3(named(path));
  }

  /**
   * {@return the handle of booleans below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable Boolean>> optionalBool1(String path) {
    return Iris.optionalBool1(named(path));
  }

  /**
   * {@return the handle of booleans below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<@Nullable Boolean>>> optionalBool2(
      String path) {
    return Iris.optionalBool2(named(path));
  }

  /**
   * {@return the handle of booleans below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<@Nullable List<@Nullable Boolean>>>>
      optionalBool3(String path) {
    return Iris.optionalBool3(named(path));
  }

  /**
   * {@return the handle of booleans below any number of arrays, read one array at a time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static Field<Values> boolN(String path, int depth) {
    return Iris.boolN(named(path), depth);
  }

  /**
   * {@return the handle of a string}
   *
   * @param path the path of the field in the result
   */
  public static Field<String> stringField(String path) {
    return Iris.stringField(named(path));
  }

  /**
   * {@return the handle of strings below one array}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<String>> string1(String path) {
    return Iris.string1(named(path));
  }

  /**
   * {@return the handle of strings below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<String>>> string2(String path) {
    return Iris.string2(named(path));
  }

  /**
   * {@return the handle of strings below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<List<String>>>> string3(String path) {
    return Iris.string3(named(path));
  }

  /**
   * {@return the handle of strings below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable String>> optionalString1(String path) {
    return Iris.optionalString1(named(path));
  }

  /**
   * {@return the handle of strings below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<@Nullable String>>> optionalString2(
      String path) {
    return Iris.optionalString2(named(path));
  }

  /**
   * {@return the handle of strings below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<@Nullable List<@Nullable String>>>>
      optionalString3(String path) {
    return Iris.optionalString3(named(path));
  }

  /**
   * {@return the handle of strings below any number of arrays, read one array at a time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static Field<Values> stringN(String path, int depth) {
    return Iris.stringN(named(path), depth);
  }

  /**
   * {@return the handle of a record}
   *
   * @param path the path of the field in the result
   */
  public static Field<Value.RecordValue> recordField(String path) {
    return Iris.recordField(named(path));
  }

  /**
   * {@return the handle of records below one array}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<Value.RecordValue>> record1(String path) {
    return Iris.record1(named(path));
  }

  /**
   * {@return the handle of records below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<Value.RecordValue>>> record2(String path) {
    return Iris.record2(named(path));
  }

  /**
   * {@return the handle of records below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<List<Value.RecordValue>>>> record3(String path) {
    return Iris.record3(named(path));
  }

  /**
   * {@return the handle of records below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<Value.@Nullable RecordValue>> optionalRecord1(String path) {
    return Iris.optionalRecord1(named(path));
  }

  /**
   * {@return the handle of records below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<Value.@Nullable RecordValue>>> optionalRecord2(
      String path) {
    return Iris.optionalRecord2(named(path));
  }

  /**
   * {@return the handle of records below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<@Nullable List<Value.@Nullable RecordValue>>>>
      optionalRecord3(String path) {
    return Iris.optionalRecord3(named(path));
  }

  /**
   * {@return the handle of records below any number of arrays, read one array at a time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static Field<Values> recordN(String path, int depth) {
    return Iris.recordN(named(path), depth);
  }

  /**
   * {@return the handle of the variant of a choice}
   *
   * @param path the path of the field in the result
   */
  public static Field<Value.VariantValue> variantField(String path) {
    return Iris.variantField(named(path));
  }

  /**
   * {@return the handle of the variants of a choice below one array}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<Value.VariantValue>> variant1(String path) {
    return Iris.variant1(named(path));
  }

  /**
   * {@return the handle of the variants of a choice below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<Value.VariantValue>>> variant2(String path) {
    return Iris.variant2(named(path));
  }

  /**
   * {@return the handle of the variants of a choice below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<List<Value.VariantValue>>>> variant3(String path) {
    return Iris.variant3(named(path));
  }

  /**
   * {@return the handle of the variants of a choice below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<Value.@Nullable VariantValue>> optionalVariant1(String path) {
    return Iris.optionalVariant1(named(path));
  }

  /**
   * {@return the handle of the variants of a choice below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<Value.@Nullable VariantValue>>>
      optionalVariant2(String path) {
    return Iris.optionalVariant2(named(path));
  }

  /**
   * {@return the handle of the variants of a choice below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<@Nullable List<Value.@Nullable VariantValue>>>>
      optionalVariant3(String path) {
    return Iris.optionalVariant3(named(path));
  }

  /**
   * {@return the handle of the variants of a choice below any number of arrays, read one array at a
   * time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static Field<Values> variantN(String path, int depth) {
    return Iris.variantN(named(path), depth);
  }

  /**
   * {@return the handle of a matrix of integers}
   *
   * @param path the path of the field in the result
   */
  public static Field<Value.MatrixValue> intMatrixField(String path) {
    return Iris.intMatrixField(named(path));
  }

  /**
   * {@return the handle of matrices of integers below one array}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<Value.MatrixValue>> intMatrix1(String path) {
    return Iris.intMatrix1(named(path));
  }

  /**
   * {@return the handle of matrices of integers below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<Value.MatrixValue>>> intMatrix2(String path) {
    return Iris.intMatrix2(named(path));
  }

  /**
   * {@return the handle of matrices of integers below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<List<Value.MatrixValue>>>> intMatrix3(String path) {
    return Iris.intMatrix3(named(path));
  }

  /**
   * {@return the handle of matrices of integers below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<Value.@Nullable MatrixValue>> optionalIntMatrix1(String path) {
    return Iris.optionalIntMatrix1(named(path));
  }

  /**
   * {@return the handle of matrices of integers below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>
      optionalIntMatrix2(String path) {
    return Iris.optionalIntMatrix2(named(path));
  }

  /**
   * {@return the handle of matrices of integers below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>>
      optionalIntMatrix3(String path) {
    return Iris.optionalIntMatrix3(named(path));
  }

  /**
   * {@return the handle of matrices of integers below any number of arrays, read one array at a
   * time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static Field<Values> intMatrixN(String path, int depth) {
    return Iris.intMatrixN(named(path), depth);
  }

  /**
   * {@return the handle of a matrix of integers of any size}
   *
   * @param path the path of the field in the result
   */
  public static Field<Value.MatrixValue> bigintMatrixField(String path) {
    return Iris.bigintMatrixField(named(path));
  }

  /**
   * {@return the handle of matrices of integers of any size below one array}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<Value.MatrixValue>> bigintMatrix1(String path) {
    return Iris.bigintMatrix1(named(path));
  }

  /**
   * {@return the handle of matrices of integers of any size below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<Value.MatrixValue>>> bigintMatrix2(String path) {
    return Iris.bigintMatrix2(named(path));
  }

  /**
   * {@return the handle of matrices of integers of any size below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<List<Value.MatrixValue>>>> bigintMatrix3(String path) {
    return Iris.bigintMatrix3(named(path));
  }

  /**
   * {@return the handle of matrices of integers of any size below one array, any of which can be
   * absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<Value.@Nullable MatrixValue>> optionalBigintMatrix1(
      String path) {
    return Iris.optionalBigintMatrix1(named(path));
  }

  /**
   * {@return the handle of matrices of integers of any size below two arrays, any of which can be
   * absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>
      optionalBigintMatrix2(String path) {
    return Iris.optionalBigintMatrix2(named(path));
  }

  /**
   * {@return the handle of matrices of integers of any size below three arrays, any of which can be
   * absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>>
      optionalBigintMatrix3(String path) {
    return Iris.optionalBigintMatrix3(named(path));
  }

  /**
   * {@return the handle of matrices of integers of any size below any number of arrays, read one
   * array at a time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static Field<Values> bigintMatrixN(String path, int depth) {
    return Iris.bigintMatrixN(named(path), depth);
  }

  /**
   * {@return the handle of a matrix of floats}
   *
   * @param path the path of the field in the result
   */
  public static Field<Value.MatrixValue> floatMatrixField(String path) {
    return Iris.floatMatrixField(named(path));
  }

  /**
   * {@return the handle of matrices of floats below one array}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<Value.MatrixValue>> floatMatrix1(String path) {
    return Iris.floatMatrix1(named(path));
  }

  /**
   * {@return the handle of matrices of floats below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<Value.MatrixValue>>> floatMatrix2(String path) {
    return Iris.floatMatrix2(named(path));
  }

  /**
   * {@return the handle of matrices of floats below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static Field<List<List<List<Value.MatrixValue>>>> floatMatrix3(String path) {
    return Iris.floatMatrix3(named(path));
  }

  /**
   * {@return the handle of matrices of floats below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<Value.@Nullable MatrixValue>> optionalFloatMatrix1(
      String path) {
    return Iris.optionalFloatMatrix1(named(path));
  }

  /**
   * {@return the handle of matrices of floats below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>
      optionalFloatMatrix2(String path) {
    return Iris.optionalFloatMatrix2(named(path));
  }

  /**
   * {@return the handle of matrices of floats below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static Field<@Nullable List<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>>
      optionalFloatMatrix3(String path) {
    return Iris.optionalFloatMatrix3(named(path));
  }

  /**
   * {@return the handle of matrices of floats below any number of arrays, read one array at a time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static Field<Values> floatMatrixN(String path, int depth) {
    return Iris.floatMatrixN(named(path), depth);
  }

  /**
   * Makes the handle of a field that is absent as a whole or not at all: {@code
   * optional(intField("weight"))} gives a {@code Long} or null, and {@code
   * optional(int1("weights"))} a {@code long[]} or null.
   *
   * <p>A field that can be absent below an array needs a handle such as {@link #optionalInt1},
   * whose type is nullable at every level.
   *
   * @param <V> the type of the values of {@code field}
   * @param field the handle of the field as it is when it is present
   * @return the handle
   * @throws IllegalArgumentException if {@code field} is optional or open already
   */
  public static <V> Field<@Nullable V> optional(Field<V> field) {
    return switch (Handles.require(field)) {
      case IntField<V> ints -> Iris.optional(ints);
      case BigIntField<V> ints -> Iris.optional(ints);
      case FloatField<V> floats -> Iris.optional(floats);
      case BoolField<V> bools -> Iris.optional(bools);
      case StringField<V> strings -> Iris.optional(strings);
      case RecordField<V> records -> Iris.optional(records);
      case IntMatrixField<V> matrices -> Iris.optional(matrices);
      case BigIntMatrixField<V> matrices -> Iris.optional(matrices);
      case FloatMatrixField<V> matrices -> Iris.optional(matrices);
      default ->
          throw new IllegalArgumentException(
              "the handle of '" + field.path() + "' is optional already");
    };
  }

  /**
   * {@return the handle of values whose type and arrays are open, read one array at a time}
   *
   * <p>It is for a program that learns the type from data, and for a field that the branches of a
   * choice give different types.
   *
   * @param path the path of the field in the result
   */
  public static Field<Values> dynamic(String path) {
    return Iris.dynamic(named(path));
  }
}
