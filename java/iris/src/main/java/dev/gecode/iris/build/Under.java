package dev.gecode.iris.build;

import dev.gecode.iris.Value;
import dev.gecode.iris.Values;
import java.math.BigInteger;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * The factories of handles below one path, as {@link Iris#under} gives them.
 *
 * <p>The methods are those of {@link Iris}, and take a path that starts at the prefix. A digit
 * counts the arrays of the whole path: {@code under("nodes").float1("x")} is {@code
 * float1("nodes.x")}. For a field that is absent only as a whole, write {@code
 * optional(under("nodes").float1("x"))}.
 */
public final class Under {
  private final String prefix;

  Under(String prefix) {
    this.prefix = String.join(".", Names.path(prefix));
  }

  private String below(String path) {
    return prefix + "." + path;
  }

  /**
   * {@return the factories of handles below {@code path}}
   *
   * @param path the path below the prefix
   */
  public Under under(String path) {
    return new Under(below(path));
  }

  /**
   * {@return the handle of an integer}
   *
   * @param path the path of the field below the prefix
   */
  public IntField<Long> intField(String path) {
    return Iris.intField(below(path));
  }

  /**
   * {@return the handle of integers below one array}
   *
   * @param path the path of the field below the prefix
   */
  public IntField<long[]> int1(String path) {
    return Iris.int1(below(path));
  }

  /**
   * {@return the handle of integers below two arrays}
   *
   * @param path the path of the field below the prefix
   */
  public IntField<List<long[]>> int2(String path) {
    return Iris.int2(below(path));
  }

  /**
   * {@return the handle of integers below three arrays}
   *
   * @param path the path of the field below the prefix
   */
  public IntField<List<List<long[]>>> int3(String path) {
    return Iris.int3(below(path));
  }

  /**
   * {@return the handle of integers below one array, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public IntField<@Nullable List<@Nullable Long>> optionalInt1(String path) {
    return Iris.optionalInt1(below(path));
  }

  /**
   * {@return the handle of integers below two arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public IntField<@Nullable List<@Nullable List<@Nullable Long>>> optionalInt2(String path) {
    return Iris.optionalInt2(below(path));
  }

  /**
   * {@return the handle of integers below three arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public IntField<@Nullable List<@Nullable List<@Nullable List<@Nullable Long>>>> optionalInt3(
      String path) {
    return Iris.optionalInt3(below(path));
  }

  /**
   * {@return the handle of integers below any number of arrays, read one array at a time}
   *
   * @param path the path of the field below the prefix
   * @param depth the number of arrays
   */
  public IntField<Values> intN(String path, int depth) {
    return Iris.intN(below(path), depth);
  }

  /**
   * {@return the handle of an integer of any size}
   *
   * @param path the path of the field below the prefix
   */
  public BigIntField<BigInteger> bigintField(String path) {
    return Iris.bigintField(below(path));
  }

  /**
   * {@return the handle of integers of any size below one array}
   *
   * @param path the path of the field below the prefix
   */
  public BigIntField<List<BigInteger>> bigint1(String path) {
    return Iris.bigint1(below(path));
  }

  /**
   * {@return the handle of integers of any size below two arrays}
   *
   * @param path the path of the field below the prefix
   */
  public BigIntField<List<List<BigInteger>>> bigint2(String path) {
    return Iris.bigint2(below(path));
  }

  /**
   * {@return the handle of integers of any size below three arrays}
   *
   * @param path the path of the field below the prefix
   */
  public BigIntField<List<List<List<BigInteger>>>> bigint3(String path) {
    return Iris.bigint3(below(path));
  }

  /**
   * {@return the handle of integers of any size below one array, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public BigIntField<@Nullable List<@Nullable BigInteger>> optionalBigint1(String path) {
    return Iris.optionalBigint1(below(path));
  }

  /**
   * {@return the handle of integers of any size below two arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public BigIntField<@Nullable List<@Nullable List<@Nullable BigInteger>>> optionalBigint2(
      String path) {
    return Iris.optionalBigint2(below(path));
  }

  /**
   * {@return the handle of integers of any size below three arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public BigIntField<@Nullable List<@Nullable List<@Nullable List<@Nullable BigInteger>>>>
      optionalBigint3(String path) {
    return Iris.optionalBigint3(below(path));
  }

  /**
   * {@return the handle of integers of any size below any number of arrays, read one array at a
   * time}
   *
   * @param path the path of the field below the prefix
   * @param depth the number of arrays
   */
  public BigIntField<Values> bigintN(String path, int depth) {
    return Iris.bigintN(below(path), depth);
  }

  /**
   * {@return the handle of a float}
   *
   * @param path the path of the field below the prefix
   */
  public FloatField<Double> floatField(String path) {
    return Iris.floatField(below(path));
  }

  /**
   * {@return the handle of floats below one array}
   *
   * @param path the path of the field below the prefix
   */
  public FloatField<double[]> float1(String path) {
    return Iris.float1(below(path));
  }

  /**
   * {@return the handle of floats below two arrays}
   *
   * @param path the path of the field below the prefix
   */
  public FloatField<List<double[]>> float2(String path) {
    return Iris.float2(below(path));
  }

  /**
   * {@return the handle of floats below three arrays}
   *
   * @param path the path of the field below the prefix
   */
  public FloatField<List<List<double[]>>> float3(String path) {
    return Iris.float3(below(path));
  }

  /**
   * {@return the handle of floats below one array, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public FloatField<@Nullable List<@Nullable Double>> optionalFloat1(String path) {
    return Iris.optionalFloat1(below(path));
  }

  /**
   * {@return the handle of floats below two arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public FloatField<@Nullable List<@Nullable List<@Nullable Double>>> optionalFloat2(String path) {
    return Iris.optionalFloat2(below(path));
  }

  /**
   * {@return the handle of floats below three arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public FloatField<@Nullable List<@Nullable List<@Nullable List<@Nullable Double>>>>
      optionalFloat3(String path) {
    return Iris.optionalFloat3(below(path));
  }

  /**
   * {@return the handle of floats below any number of arrays, read one array at a time}
   *
   * @param path the path of the field below the prefix
   * @param depth the number of arrays
   */
  public FloatField<Values> floatN(String path, int depth) {
    return Iris.floatN(below(path), depth);
  }

  /**
   * {@return the handle of a boolean}
   *
   * @param path the path of the field below the prefix
   */
  public BoolField<Boolean> boolField(String path) {
    return Iris.boolField(below(path));
  }

  /**
   * {@return the handle of booleans below one array}
   *
   * @param path the path of the field below the prefix
   */
  public BoolField<List<Boolean>> bool1(String path) {
    return Iris.bool1(below(path));
  }

  /**
   * {@return the handle of booleans below two arrays}
   *
   * @param path the path of the field below the prefix
   */
  public BoolField<List<List<Boolean>>> bool2(String path) {
    return Iris.bool2(below(path));
  }

  /**
   * {@return the handle of booleans below three arrays}
   *
   * @param path the path of the field below the prefix
   */
  public BoolField<List<List<List<Boolean>>>> bool3(String path) {
    return Iris.bool3(below(path));
  }

  /**
   * {@return the handle of booleans below one array, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public BoolField<@Nullable List<@Nullable Boolean>> optionalBool1(String path) {
    return Iris.optionalBool1(below(path));
  }

  /**
   * {@return the handle of booleans below two arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public BoolField<@Nullable List<@Nullable List<@Nullable Boolean>>> optionalBool2(String path) {
    return Iris.optionalBool2(below(path));
  }

  /**
   * {@return the handle of booleans below three arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public BoolField<@Nullable List<@Nullable List<@Nullable List<@Nullable Boolean>>>> optionalBool3(
      String path) {
    return Iris.optionalBool3(below(path));
  }

  /**
   * {@return the handle of booleans below any number of arrays, read one array at a time}
   *
   * @param path the path of the field below the prefix
   * @param depth the number of arrays
   */
  public BoolField<Values> boolN(String path, int depth) {
    return Iris.boolN(below(path), depth);
  }

  /**
   * {@return the handle of a string}
   *
   * @param path the path of the field below the prefix
   */
  public StringField<String> stringField(String path) {
    return Iris.stringField(below(path));
  }

  /**
   * {@return the handle of strings below one array}
   *
   * @param path the path of the field below the prefix
   */
  public StringField<List<String>> string1(String path) {
    return Iris.string1(below(path));
  }

  /**
   * {@return the handle of strings below two arrays}
   *
   * @param path the path of the field below the prefix
   */
  public StringField<List<List<String>>> string2(String path) {
    return Iris.string2(below(path));
  }

  /**
   * {@return the handle of strings below three arrays}
   *
   * @param path the path of the field below the prefix
   */
  public StringField<List<List<List<String>>>> string3(String path) {
    return Iris.string3(below(path));
  }

  /**
   * {@return the handle of strings below one array, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public StringField<@Nullable List<@Nullable String>> optionalString1(String path) {
    return Iris.optionalString1(below(path));
  }

  /**
   * {@return the handle of strings below two arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public StringField<@Nullable List<@Nullable List<@Nullable String>>> optionalString2(
      String path) {
    return Iris.optionalString2(below(path));
  }

  /**
   * {@return the handle of strings below three arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public StringField<@Nullable List<@Nullable List<@Nullable List<@Nullable String>>>>
      optionalString3(String path) {
    return Iris.optionalString3(below(path));
  }

  /**
   * {@return the handle of strings below any number of arrays, read one array at a time}
   *
   * @param path the path of the field below the prefix
   * @param depth the number of arrays
   */
  public StringField<Values> stringN(String path, int depth) {
    return Iris.stringN(below(path), depth);
  }

  /**
   * {@return the handle of a record}
   *
   * @param path the path of the field below the prefix
   */
  public RecordField<Value.RecordValue> recordField(String path) {
    return Iris.recordField(below(path));
  }

  /**
   * {@return the handle of records below one array}
   *
   * @param path the path of the field below the prefix
   */
  public RecordField<List<Value.RecordValue>> record1(String path) {
    return Iris.record1(below(path));
  }

  /**
   * {@return the handle of records below two arrays}
   *
   * @param path the path of the field below the prefix
   */
  public RecordField<List<List<Value.RecordValue>>> record2(String path) {
    return Iris.record2(below(path));
  }

  /**
   * {@return the handle of records below three arrays}
   *
   * @param path the path of the field below the prefix
   */
  public RecordField<List<List<List<Value.RecordValue>>>> record3(String path) {
    return Iris.record3(below(path));
  }

  /**
   * {@return the handle of records below one array, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public RecordField<@Nullable List<Value.@Nullable RecordValue>> optionalRecord1(String path) {
    return Iris.optionalRecord1(below(path));
  }

  /**
   * {@return the handle of records below two arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public RecordField<@Nullable List<@Nullable List<Value.@Nullable RecordValue>>> optionalRecord2(
      String path) {
    return Iris.optionalRecord2(below(path));
  }

  /**
   * {@return the handle of records below three arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public RecordField<@Nullable List<@Nullable List<@Nullable List<Value.@Nullable RecordValue>>>>
      optionalRecord3(String path) {
    return Iris.optionalRecord3(below(path));
  }

  /**
   * {@return the handle of records below any number of arrays, read one array at a time}
   *
   * @param path the path of the field below the prefix
   * @param depth the number of arrays
   */
  public RecordField<Values> recordN(String path, int depth) {
    return Iris.recordN(below(path), depth);
  }

  /**
   * {@return the handle of the variant of a choice}
   *
   * @param path the path of the field below the prefix
   */
  public RecordField<Value.VariantValue> variantField(String path) {
    return Iris.variantField(below(path));
  }

  /**
   * {@return the handle of the variants of a choice below one array}
   *
   * @param path the path of the field below the prefix
   */
  public RecordField<List<Value.VariantValue>> variant1(String path) {
    return Iris.variant1(below(path));
  }

  /**
   * {@return the handle of the variants of a choice below two arrays}
   *
   * @param path the path of the field below the prefix
   */
  public RecordField<List<List<Value.VariantValue>>> variant2(String path) {
    return Iris.variant2(below(path));
  }

  /**
   * {@return the handle of the variants of a choice below three arrays}
   *
   * @param path the path of the field below the prefix
   */
  public RecordField<List<List<List<Value.VariantValue>>>> variant3(String path) {
    return Iris.variant3(below(path));
  }

  /**
   * {@return the handle of the variants of a choice below one array, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public RecordField<@Nullable List<Value.@Nullable VariantValue>> optionalVariant1(String path) {
    return Iris.optionalVariant1(below(path));
  }

  /**
   * {@return the handle of the variants of a choice below two arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public RecordField<@Nullable List<@Nullable List<Value.@Nullable VariantValue>>> optionalVariant2(
      String path) {
    return Iris.optionalVariant2(below(path));
  }

  /**
   * {@return the handle of the variants of a choice below three arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public RecordField<@Nullable List<@Nullable List<@Nullable List<Value.@Nullable VariantValue>>>>
      optionalVariant3(String path) {
    return Iris.optionalVariant3(below(path));
  }

  /**
   * {@return the handle of the variants of a choice below any number of arrays, read one array at a
   * time}
   *
   * @param path the path of the field below the prefix
   * @param depth the number of arrays
   */
  public RecordField<Values> variantN(String path, int depth) {
    return Iris.variantN(below(path), depth);
  }

  /**
   * {@return the handle of a matrix of integers}
   *
   * @param path the path of the field below the prefix
   */
  public IntMatrixField<Value.MatrixValue> intMatrixField(String path) {
    return Iris.intMatrixField(below(path));
  }

  /**
   * {@return the handle of matrices of integers below one array}
   *
   * @param path the path of the field below the prefix
   */
  public IntMatrixField<List<Value.MatrixValue>> intMatrix1(String path) {
    return Iris.intMatrix1(below(path));
  }

  /**
   * {@return the handle of matrices of integers below two arrays}
   *
   * @param path the path of the field below the prefix
   */
  public IntMatrixField<List<List<Value.MatrixValue>>> intMatrix2(String path) {
    return Iris.intMatrix2(below(path));
  }

  /**
   * {@return the handle of matrices of integers below three arrays}
   *
   * @param path the path of the field below the prefix
   */
  public IntMatrixField<List<List<List<Value.MatrixValue>>>> intMatrix3(String path) {
    return Iris.intMatrix3(below(path));
  }

  /**
   * {@return the handle of matrices of integers below one array, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public IntMatrixField<@Nullable List<Value.@Nullable MatrixValue>> optionalIntMatrix1(
      String path) {
    return Iris.optionalIntMatrix1(below(path));
  }

  /**
   * {@return the handle of matrices of integers below two arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public IntMatrixField<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>
      optionalIntMatrix2(String path) {
    return Iris.optionalIntMatrix2(below(path));
  }

  /**
   * {@return the handle of matrices of integers below three arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public IntMatrixField<@Nullable List<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>>
      optionalIntMatrix3(String path) {
    return Iris.optionalIntMatrix3(below(path));
  }

  /**
   * {@return the handle of matrices of integers below any number of arrays, read one array at a
   * time}
   *
   * @param path the path of the field below the prefix
   * @param depth the number of arrays
   */
  public IntMatrixField<Values> intMatrixN(String path, int depth) {
    return Iris.intMatrixN(below(path), depth);
  }

  /**
   * {@return the handle of a matrix of integers of any size}
   *
   * @param path the path of the field below the prefix
   */
  public BigIntMatrixField<Value.MatrixValue> bigintMatrixField(String path) {
    return Iris.bigintMatrixField(below(path));
  }

  /**
   * {@return the handle of matrices of integers of any size below one array}
   *
   * @param path the path of the field below the prefix
   */
  public BigIntMatrixField<List<Value.MatrixValue>> bigintMatrix1(String path) {
    return Iris.bigintMatrix1(below(path));
  }

  /**
   * {@return the handle of matrices of integers of any size below two arrays}
   *
   * @param path the path of the field below the prefix
   */
  public BigIntMatrixField<List<List<Value.MatrixValue>>> bigintMatrix2(String path) {
    return Iris.bigintMatrix2(below(path));
  }

  /**
   * {@return the handle of matrices of integers of any size below three arrays}
   *
   * @param path the path of the field below the prefix
   */
  public BigIntMatrixField<List<List<List<Value.MatrixValue>>>> bigintMatrix3(String path) {
    return Iris.bigintMatrix3(below(path));
  }

  /**
   * {@return the handle of matrices of integers of any size below one array, any of which can be
   * absent}
   *
   * @param path the path of the field below the prefix
   */
  public BigIntMatrixField<@Nullable List<Value.@Nullable MatrixValue>> optionalBigintMatrix1(
      String path) {
    return Iris.optionalBigintMatrix1(below(path));
  }

  /**
   * {@return the handle of matrices of integers of any size below two arrays, any of which can be
   * absent}
   *
   * @param path the path of the field below the prefix
   */
  public BigIntMatrixField<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>
      optionalBigintMatrix2(String path) {
    return Iris.optionalBigintMatrix2(below(path));
  }

  /**
   * {@return the handle of matrices of integers of any size below three arrays, any of which can be
   * absent}
   *
   * @param path the path of the field below the prefix
   */
  public BigIntMatrixField<
          @Nullable List<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>>
      optionalBigintMatrix3(String path) {
    return Iris.optionalBigintMatrix3(below(path));
  }

  /**
   * {@return the handle of matrices of integers of any size below any number of arrays, read one
   * array at a time}
   *
   * @param path the path of the field below the prefix
   * @param depth the number of arrays
   */
  public BigIntMatrixField<Values> bigintMatrixN(String path, int depth) {
    return Iris.bigintMatrixN(below(path), depth);
  }

  /**
   * {@return the handle of a matrix of floats}
   *
   * @param path the path of the field below the prefix
   */
  public FloatMatrixField<Value.MatrixValue> floatMatrixField(String path) {
    return Iris.floatMatrixField(below(path));
  }

  /**
   * {@return the handle of matrices of floats below one array}
   *
   * @param path the path of the field below the prefix
   */
  public FloatMatrixField<List<Value.MatrixValue>> floatMatrix1(String path) {
    return Iris.floatMatrix1(below(path));
  }

  /**
   * {@return the handle of matrices of floats below two arrays}
   *
   * @param path the path of the field below the prefix
   */
  public FloatMatrixField<List<List<Value.MatrixValue>>> floatMatrix2(String path) {
    return Iris.floatMatrix2(below(path));
  }

  /**
   * {@return the handle of matrices of floats below three arrays}
   *
   * @param path the path of the field below the prefix
   */
  public FloatMatrixField<List<List<List<Value.MatrixValue>>>> floatMatrix3(String path) {
    return Iris.floatMatrix3(below(path));
  }

  /**
   * {@return the handle of matrices of floats below one array, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public FloatMatrixField<@Nullable List<Value.@Nullable MatrixValue>> optionalFloatMatrix1(
      String path) {
    return Iris.optionalFloatMatrix1(below(path));
  }

  /**
   * {@return the handle of matrices of floats below two arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public FloatMatrixField<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>
      optionalFloatMatrix2(String path) {
    return Iris.optionalFloatMatrix2(below(path));
  }

  /**
   * {@return the handle of matrices of floats below three arrays, any of which can be absent}
   *
   * @param path the path of the field below the prefix
   */
  public FloatMatrixField<
          @Nullable List<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>>
      optionalFloatMatrix3(String path) {
    return Iris.optionalFloatMatrix3(below(path));
  }

  /**
   * {@return the handle of matrices of floats below any number of arrays, read one array at a time}
   *
   * @param path the path of the field below the prefix
   * @param depth the number of arrays
   */
  public FloatMatrixField<Values> floatMatrixN(String path, int depth) {
    return Iris.floatMatrixN(below(path), depth);
  }

  /**
   * {@return the handle of values whose type and arrays are open, read one array at a time}
   *
   * <p>It is for a program that learns the type from data, and for a field that the branches of a
   * choice give different types.
   *
   * @param path the path of the field below the prefix
   */
  public DynField dynamic(String path) {
    return Iris.dynamic(below(path));
  }
}
