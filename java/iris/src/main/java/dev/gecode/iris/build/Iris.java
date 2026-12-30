package dev.gecode.iris.build;

import dev.gecode.iris.Library;
import dev.gecode.iris.Spec;
import dev.gecode.iris.Value;
import dev.gecode.iris.Values;
import dev.gecode.iris.build.Block.Place;
import dev.gecode.iris.build.Block.Takes;
import dev.gecode.iris.build.BuildException.Kind;
import dev.gecode.iris.build.Handle.Presence;
import dev.gecode.iris.build.State.Definition;
import dev.gecode.iris.build.State.Meaning;
import dev.gecode.iris.build.Token.Level;
import dev.gecode.iris.internal.access.Handles;
import java.math.BigInteger;
import java.util.List;
import java.util.function.Function;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import org.jspecify.annotations.Nullable;

/**
 * The vocabulary of spec builders, for a static import: handles, statements, readers and
 * expressions.
 *
 * <p>{@link #spec} runs a body whose statements make up a reader spec. A statement belongs to the
 * block that is open in the running thread. A reader is a value: {@code array(n, line(block(() ->
 * {...})))} is {@code [n] line { ... }}, and the body of a block runs when a statement uses the
 * reader. A handle names a field by its path in the result, such as {@code jobs.steps.machine}, and
 * fixes the type of its values. {@link #intField intField("n")} is for one integer, and a digit
 * counts the arrays on the path, those of the field itself included: {@link #int2
 * int2("jobs.steps.machine")} gives a {@code List<long[]>}. {@link dev.gecode.iris.Fields} has the
 * same factories for programs that only read data.
 *
 * {@snippet lang=java :
 * static final IntField<Long> JOBS = intField("job_count");
 * static final IntField<Long> MACHINES = intField("machine_count");
 * static final RecordField<List<List<Value.RecordValue>>> STEPS = record2("jobs");
 * static final IntField<List<long[]>> MACHINE = int2("jobs.machine");
 * static final IntField<List<long[]>> DURATION = int2("jobs.duration");
 *
 * static final Spec JOB_SHOP =
 *     spec(() -> {
 *       comment("#");
 *       readLine("{} {}", capture(JOBS, atLeast(1)), capture(MACHINES, atLeast(1)));
 *       read(
 *           STEPS,
 *           array(
 *               JOBS,
 *               line(array(MACHINES, () -> {
 *                 read(MACHINE, atLeast(0).below(MACHINES));
 *                 read(DURATION, atLeast(0));
 *               }))));
 *     });
 * }
 *
 * <p>After {@code Data data = JOB_SHOP.read(input)}, {@code data.get(MACHINE)} gives the machines.
 * The same handles work with the data of every reader spec that gives their fields these types.
 *
 * <p>A method of the importing class hides every imported method of its name, whatever its
 * parameters: beside a method {@code decimal(Data, IntField<Long>)} of the class, {@code
 * decimal(1)} is an error. Call {@code Iris.decimal(1)} there, or rename the method.
 *
 * <p>A statement that cannot stand where it is, or that names something out of reach, throws a
 * {@link BuildException} at once. The language checks the rest when the reader spec is built. Every
 * error names the line of the statement in the program, also an error of a read.
 */
public final class Iris {
  /** The block that is open in the running thread. */
  private static final ScopedValue<Block> OPEN = ScopedValue.newInstance();

  private Iris() {}

  // ---------------------------------------------------------------------------------------------
  // Handles
  // ---------------------------------------------------------------------------------------------

  private static Handle handle(Entry<?, ?, ?> field) {
    return Handles.require(field).handle;
  }

  private static Handle handle(String path, HandleType type, int depth, Presence presence) {
    return new Handle(Names.path(path), type, depth, presence, false);
  }

  private static Handle open(String path, HandleType type, int depth) {
    if (depth < 0) {
      throw new IllegalArgumentException("a depth of " + depth);
    }
    return new Handle(Names.path(path), type, depth, Presence.ANYWHERE, true);
  }

  /**
   * {@return the handle of an integer}
   *
   * @param path the path of the field in the result
   */
  public static IntField<Long> intField(String path) {
    return new IntField<>(handle(path, HandleType.INT, 0, Presence.ALWAYS));
  }

  /**
   * {@return the handle of integers below one array}
   *
   * @param path the path of the field in the result
   */
  public static IntField<long[]> int1(String path) {
    return new IntField<>(handle(path, HandleType.INT, 1, Presence.ALWAYS));
  }

  /**
   * {@return the handle of integers below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static IntField<List<long[]>> int2(String path) {
    return new IntField<>(handle(path, HandleType.INT, 2, Presence.ALWAYS));
  }

  /**
   * {@return the handle of integers below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static IntField<List<List<long[]>>> int3(String path) {
    return new IntField<>(handle(path, HandleType.INT, 3, Presence.ALWAYS));
  }

  /**
   * {@return the handle of integers below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static IntField<@Nullable List<@Nullable Long>> optionalInt1(String path) {
    return new IntField<>(handle(path, HandleType.INT, 1, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of integers below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static IntField<@Nullable List<@Nullable List<@Nullable Long>>> optionalInt2(String path) {
    return new IntField<>(handle(path, HandleType.INT, 2, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of integers below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static IntField<@Nullable List<@Nullable List<@Nullable List<@Nullable Long>>>>
      optionalInt3(String path) {
    return new IntField<>(handle(path, HandleType.INT, 3, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of integers below any number of arrays, read one array at a time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static IntField<Values> intN(String path, int depth) {
    return new IntField<>(open(path, HandleType.INT, depth));
  }

  /**
   * {@return the handle of an integer of any size}
   *
   * @param path the path of the field in the result
   */
  public static BigIntField<BigInteger> bigintField(String path) {
    return new BigIntField<>(handle(path, HandleType.BIGINT, 0, Presence.ALWAYS));
  }

  /**
   * {@return the handle of integers of any size below one array}
   *
   * @param path the path of the field in the result
   */
  public static BigIntField<List<BigInteger>> bigint1(String path) {
    return new BigIntField<>(handle(path, HandleType.BIGINT, 1, Presence.ALWAYS));
  }

  /**
   * {@return the handle of integers of any size below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static BigIntField<List<List<BigInteger>>> bigint2(String path) {
    return new BigIntField<>(handle(path, HandleType.BIGINT, 2, Presence.ALWAYS));
  }

  /**
   * {@return the handle of integers of any size below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static BigIntField<List<List<List<BigInteger>>>> bigint3(String path) {
    return new BigIntField<>(handle(path, HandleType.BIGINT, 3, Presence.ALWAYS));
  }

  /**
   * {@return the handle of integers of any size below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static BigIntField<@Nullable List<@Nullable BigInteger>> optionalBigint1(String path) {
    return new BigIntField<>(handle(path, HandleType.BIGINT, 1, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of integers of any size below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static BigIntField<@Nullable List<@Nullable List<@Nullable BigInteger>>> optionalBigint2(
      String path) {
    return new BigIntField<>(handle(path, HandleType.BIGINT, 2, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of integers of any size below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static BigIntField<@Nullable List<@Nullable List<@Nullable List<@Nullable BigInteger>>>>
      optionalBigint3(String path) {
    return new BigIntField<>(handle(path, HandleType.BIGINT, 3, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of integers of any size below any number of arrays, read one array at a
   * time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static BigIntField<Values> bigintN(String path, int depth) {
    return new BigIntField<>(open(path, HandleType.BIGINT, depth));
  }

  /**
   * {@return the handle of a float}
   *
   * @param path the path of the field in the result
   */
  public static FloatField<Double> floatField(String path) {
    return new FloatField<>(handle(path, HandleType.FLOAT, 0, Presence.ALWAYS));
  }

  /**
   * {@return the handle of floats below one array}
   *
   * @param path the path of the field in the result
   */
  public static FloatField<double[]> float1(String path) {
    return new FloatField<>(handle(path, HandleType.FLOAT, 1, Presence.ALWAYS));
  }

  /**
   * {@return the handle of floats below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static FloatField<List<double[]>> float2(String path) {
    return new FloatField<>(handle(path, HandleType.FLOAT, 2, Presence.ALWAYS));
  }

  /**
   * {@return the handle of floats below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static FloatField<List<List<double[]>>> float3(String path) {
    return new FloatField<>(handle(path, HandleType.FLOAT, 3, Presence.ALWAYS));
  }

  /**
   * {@return the handle of floats below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static FloatField<@Nullable List<@Nullable Double>> optionalFloat1(String path) {
    return new FloatField<>(handle(path, HandleType.FLOAT, 1, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of floats below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static FloatField<@Nullable List<@Nullable List<@Nullable Double>>> optionalFloat2(
      String path) {
    return new FloatField<>(handle(path, HandleType.FLOAT, 2, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of floats below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static FloatField<@Nullable List<@Nullable List<@Nullable List<@Nullable Double>>>>
      optionalFloat3(String path) {
    return new FloatField<>(handle(path, HandleType.FLOAT, 3, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of floats below any number of arrays, read one array at a time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static FloatField<Values> floatN(String path, int depth) {
    return new FloatField<>(open(path, HandleType.FLOAT, depth));
  }

  /**
   * {@return the handle of a boolean}
   *
   * @param path the path of the field in the result
   */
  public static BoolField<Boolean> boolField(String path) {
    return new BoolField<>(handle(path, HandleType.BOOL, 0, Presence.ALWAYS));
  }

  /**
   * {@return the handle of booleans below one array}
   *
   * @param path the path of the field in the result
   */
  public static BoolField<List<Boolean>> bool1(String path) {
    return new BoolField<>(handle(path, HandleType.BOOL, 1, Presence.ALWAYS));
  }

  /**
   * {@return the handle of booleans below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static BoolField<List<List<Boolean>>> bool2(String path) {
    return new BoolField<>(handle(path, HandleType.BOOL, 2, Presence.ALWAYS));
  }

  /**
   * {@return the handle of booleans below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static BoolField<List<List<List<Boolean>>>> bool3(String path) {
    return new BoolField<>(handle(path, HandleType.BOOL, 3, Presence.ALWAYS));
  }

  /**
   * {@return the handle of booleans below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static BoolField<@Nullable List<@Nullable Boolean>> optionalBool1(String path) {
    return new BoolField<>(handle(path, HandleType.BOOL, 1, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of booleans below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static BoolField<@Nullable List<@Nullable List<@Nullable Boolean>>> optionalBool2(
      String path) {
    return new BoolField<>(handle(path, HandleType.BOOL, 2, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of booleans below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static BoolField<@Nullable List<@Nullable List<@Nullable List<@Nullable Boolean>>>>
      optionalBool3(String path) {
    return new BoolField<>(handle(path, HandleType.BOOL, 3, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of booleans below any number of arrays, read one array at a time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static BoolField<Values> boolN(String path, int depth) {
    return new BoolField<>(open(path, HandleType.BOOL, depth));
  }

  /**
   * {@return the handle of a string}
   *
   * @param path the path of the field in the result
   */
  public static StringField<String> stringField(String path) {
    return new StringField<>(handle(path, HandleType.STRING, 0, Presence.ALWAYS));
  }

  /**
   * {@return the handle of strings below one array}
   *
   * @param path the path of the field in the result
   */
  public static StringField<List<String>> string1(String path) {
    return new StringField<>(handle(path, HandleType.STRING, 1, Presence.ALWAYS));
  }

  /**
   * {@return the handle of strings below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static StringField<List<List<String>>> string2(String path) {
    return new StringField<>(handle(path, HandleType.STRING, 2, Presence.ALWAYS));
  }

  /**
   * {@return the handle of strings below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static StringField<List<List<List<String>>>> string3(String path) {
    return new StringField<>(handle(path, HandleType.STRING, 3, Presence.ALWAYS));
  }

  /**
   * {@return the handle of strings below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static StringField<@Nullable List<@Nullable String>> optionalString1(String path) {
    return new StringField<>(handle(path, HandleType.STRING, 1, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of strings below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static StringField<@Nullable List<@Nullable List<@Nullable String>>> optionalString2(
      String path) {
    return new StringField<>(handle(path, HandleType.STRING, 2, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of strings below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static StringField<@Nullable List<@Nullable List<@Nullable List<@Nullable String>>>>
      optionalString3(String path) {
    return new StringField<>(handle(path, HandleType.STRING, 3, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of strings below any number of arrays, read one array at a time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static StringField<Values> stringN(String path, int depth) {
    return new StringField<>(open(path, HandleType.STRING, depth));
  }

  /**
   * {@return the handle of a record}
   *
   * @param path the path of the field in the result
   */
  public static RecordField<Value.RecordValue> recordField(String path) {
    return new RecordField<>(handle(path, HandleType.RECORD, 0, Presence.ALWAYS));
  }

  /**
   * {@return the handle of records below one array}
   *
   * @param path the path of the field in the result
   */
  public static RecordField<List<Value.RecordValue>> record1(String path) {
    return new RecordField<>(handle(path, HandleType.RECORD, 1, Presence.ALWAYS));
  }

  /**
   * {@return the handle of records below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static RecordField<List<List<Value.RecordValue>>> record2(String path) {
    return new RecordField<>(handle(path, HandleType.RECORD, 2, Presence.ALWAYS));
  }

  /**
   * {@return the handle of records below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static RecordField<List<List<List<Value.RecordValue>>>> record3(String path) {
    return new RecordField<>(handle(path, HandleType.RECORD, 3, Presence.ALWAYS));
  }

  /**
   * {@return the handle of records below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static RecordField<@Nullable List<Value.@Nullable RecordValue>> optionalRecord1(
      String path) {
    return new RecordField<>(handle(path, HandleType.RECORD, 1, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of records below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static RecordField<@Nullable List<@Nullable List<Value.@Nullable RecordValue>>>
      optionalRecord2(String path) {
    return new RecordField<>(handle(path, HandleType.RECORD, 2, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of records below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static RecordField<
          @Nullable List<@Nullable List<@Nullable List<Value.@Nullable RecordValue>>>>
      optionalRecord3(String path) {
    return new RecordField<>(handle(path, HandleType.RECORD, 3, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of records below any number of arrays, read one array at a time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static RecordField<Values> recordN(String path, int depth) {
    return new RecordField<>(open(path, HandleType.RECORD, depth));
  }

  /**
   * {@return the handle of the variant of a choice}
   *
   * @param path the path of the field in the result
   */
  public static RecordField<Value.VariantValue> variantField(String path) {
    return new RecordField<>(handle(path, HandleType.VARIANT, 0, Presence.ALWAYS));
  }

  /**
   * {@return the handle of the variants of a choice below one array}
   *
   * @param path the path of the field in the result
   */
  public static RecordField<List<Value.VariantValue>> variant1(String path) {
    return new RecordField<>(handle(path, HandleType.VARIANT, 1, Presence.ALWAYS));
  }

  /**
   * {@return the handle of the variants of a choice below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static RecordField<List<List<Value.VariantValue>>> variant2(String path) {
    return new RecordField<>(handle(path, HandleType.VARIANT, 2, Presence.ALWAYS));
  }

  /**
   * {@return the handle of the variants of a choice below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static RecordField<List<List<List<Value.VariantValue>>>> variant3(String path) {
    return new RecordField<>(handle(path, HandleType.VARIANT, 3, Presence.ALWAYS));
  }

  /**
   * {@return the handle of the variants of a choice below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static RecordField<@Nullable List<Value.@Nullable VariantValue>> optionalVariant1(
      String path) {
    return new RecordField<>(handle(path, HandleType.VARIANT, 1, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of the variants of a choice below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static RecordField<@Nullable List<@Nullable List<Value.@Nullable VariantValue>>>
      optionalVariant2(String path) {
    return new RecordField<>(handle(path, HandleType.VARIANT, 2, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of the variants of a choice below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static RecordField<
          @Nullable List<@Nullable List<@Nullable List<Value.@Nullable VariantValue>>>>
      optionalVariant3(String path) {
    return new RecordField<>(handle(path, HandleType.VARIANT, 3, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of the variants of a choice below any number of arrays, read one array at a
   * time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static RecordField<Values> variantN(String path, int depth) {
    return new RecordField<>(open(path, HandleType.VARIANT, depth));
  }

  /**
   * {@return the handle of a matrix of integers}
   *
   * @param path the path of the field in the result
   */
  public static IntMatrixField<Value.MatrixValue> intMatrixField(String path) {
    return new IntMatrixField<>(handle(path, HandleType.INT_MATRIX, 0, Presence.ALWAYS));
  }

  /**
   * {@return the handle of matrices of integers below one array}
   *
   * @param path the path of the field in the result
   */
  public static IntMatrixField<List<Value.MatrixValue>> intMatrix1(String path) {
    return new IntMatrixField<>(handle(path, HandleType.INT_MATRIX, 1, Presence.ALWAYS));
  }

  /**
   * {@return the handle of matrices of integers below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static IntMatrixField<List<List<Value.MatrixValue>>> intMatrix2(String path) {
    return new IntMatrixField<>(handle(path, HandleType.INT_MATRIX, 2, Presence.ALWAYS));
  }

  /**
   * {@return the handle of matrices of integers below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static IntMatrixField<List<List<List<Value.MatrixValue>>>> intMatrix3(String path) {
    return new IntMatrixField<>(handle(path, HandleType.INT_MATRIX, 3, Presence.ALWAYS));
  }

  /**
   * {@return the handle of matrices of integers below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static IntMatrixField<@Nullable List<Value.@Nullable MatrixValue>> optionalIntMatrix1(
      String path) {
    return new IntMatrixField<>(handle(path, HandleType.INT_MATRIX, 1, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of matrices of integers below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static IntMatrixField<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>
      optionalIntMatrix2(String path) {
    return new IntMatrixField<>(handle(path, HandleType.INT_MATRIX, 2, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of matrices of integers below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static IntMatrixField<
          @Nullable List<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>>
      optionalIntMatrix3(String path) {
    return new IntMatrixField<>(handle(path, HandleType.INT_MATRIX, 3, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of matrices of integers below any number of arrays, read one array at a
   * time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static IntMatrixField<Values> intMatrixN(String path, int depth) {
    return new IntMatrixField<>(open(path, HandleType.INT_MATRIX, depth));
  }

  /**
   * {@return the handle of a matrix of integers of any size}
   *
   * @param path the path of the field in the result
   */
  public static BigIntMatrixField<Value.MatrixValue> bigintMatrixField(String path) {
    return new BigIntMatrixField<>(handle(path, HandleType.BIGINT_MATRIX, 0, Presence.ALWAYS));
  }

  /**
   * {@return the handle of matrices of integers of any size below one array}
   *
   * @param path the path of the field in the result
   */
  public static BigIntMatrixField<List<Value.MatrixValue>> bigintMatrix1(String path) {
    return new BigIntMatrixField<>(handle(path, HandleType.BIGINT_MATRIX, 1, Presence.ALWAYS));
  }

  /**
   * {@return the handle of matrices of integers of any size below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static BigIntMatrixField<List<List<Value.MatrixValue>>> bigintMatrix2(String path) {
    return new BigIntMatrixField<>(handle(path, HandleType.BIGINT_MATRIX, 2, Presence.ALWAYS));
  }

  /**
   * {@return the handle of matrices of integers of any size below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static BigIntMatrixField<List<List<List<Value.MatrixValue>>>> bigintMatrix3(String path) {
    return new BigIntMatrixField<>(handle(path, HandleType.BIGINT_MATRIX, 3, Presence.ALWAYS));
  }

  /**
   * {@return the handle of matrices of integers of any size below one array, any of which can be
   * absent}
   *
   * @param path the path of the field in the result
   */
  public static BigIntMatrixField<@Nullable List<Value.@Nullable MatrixValue>>
      optionalBigintMatrix1(String path) {
    return new BigIntMatrixField<>(handle(path, HandleType.BIGINT_MATRIX, 1, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of matrices of integers of any size below two arrays, any of which can be
   * absent}
   *
   * @param path the path of the field in the result
   */
  public static BigIntMatrixField<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>
      optionalBigintMatrix2(String path) {
    return new BigIntMatrixField<>(handle(path, HandleType.BIGINT_MATRIX, 2, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of matrices of integers of any size below three arrays, any of which can be
   * absent}
   *
   * @param path the path of the field in the result
   */
  public static BigIntMatrixField<
          @Nullable List<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>>
      optionalBigintMatrix3(String path) {
    return new BigIntMatrixField<>(handle(path, HandleType.BIGINT_MATRIX, 3, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of matrices of integers of any size below any number of arrays, read one
   * array at a time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static BigIntMatrixField<Values> bigintMatrixN(String path, int depth) {
    return new BigIntMatrixField<>(open(path, HandleType.BIGINT_MATRIX, depth));
  }

  /**
   * {@return the handle of a matrix of floats}
   *
   * @param path the path of the field in the result
   */
  public static FloatMatrixField<Value.MatrixValue> floatMatrixField(String path) {
    return new FloatMatrixField<>(handle(path, HandleType.FLOAT_MATRIX, 0, Presence.ALWAYS));
  }

  /**
   * {@return the handle of matrices of floats below one array}
   *
   * @param path the path of the field in the result
   */
  public static FloatMatrixField<List<Value.MatrixValue>> floatMatrix1(String path) {
    return new FloatMatrixField<>(handle(path, HandleType.FLOAT_MATRIX, 1, Presence.ALWAYS));
  }

  /**
   * {@return the handle of matrices of floats below two arrays}
   *
   * @param path the path of the field in the result
   */
  public static FloatMatrixField<List<List<Value.MatrixValue>>> floatMatrix2(String path) {
    return new FloatMatrixField<>(handle(path, HandleType.FLOAT_MATRIX, 2, Presence.ALWAYS));
  }

  /**
   * {@return the handle of matrices of floats below three arrays}
   *
   * @param path the path of the field in the result
   */
  public static FloatMatrixField<List<List<List<Value.MatrixValue>>>> floatMatrix3(String path) {
    return new FloatMatrixField<>(handle(path, HandleType.FLOAT_MATRIX, 3, Presence.ALWAYS));
  }

  /**
   * {@return the handle of matrices of floats below one array, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static FloatMatrixField<@Nullable List<Value.@Nullable MatrixValue>> optionalFloatMatrix1(
      String path) {
    return new FloatMatrixField<>(handle(path, HandleType.FLOAT_MATRIX, 1, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of matrices of floats below two arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static FloatMatrixField<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>
      optionalFloatMatrix2(String path) {
    return new FloatMatrixField<>(handle(path, HandleType.FLOAT_MATRIX, 2, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of matrices of floats below three arrays, any of which can be absent}
   *
   * @param path the path of the field in the result
   */
  public static FloatMatrixField<
          @Nullable List<@Nullable List<@Nullable List<Value.@Nullable MatrixValue>>>>
      optionalFloatMatrix3(String path) {
    return new FloatMatrixField<>(handle(path, HandleType.FLOAT_MATRIX, 3, Presence.ANYWHERE));
  }

  /**
   * {@return the handle of matrices of floats below any number of arrays, read one array at a time}
   *
   * @param path the path of the field in the result
   * @param depth the number of arrays
   */
  public static FloatMatrixField<Values> floatMatrixN(String path, int depth) {
    return new FloatMatrixField<>(open(path, HandleType.FLOAT_MATRIX, depth));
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
  public static <V> IntField<@Nullable V> optional(IntField<V> field) {
    return new IntField<>(handle(field).whole());
  }

  /**
   * Makes the handle of a field that is absent as a whole or not at all, as {@link
   * #optional(IntField)} does.
   *
   * @param <V> the type of the values of {@code field}
   * @param field the handle of the field as it is when it is present
   * @return the handle
   * @throws IllegalArgumentException if {@code field} is optional or open already
   */
  public static <V> BigIntField<@Nullable V> optional(BigIntField<V> field) {
    return new BigIntField<>(handle(field).whole());
  }

  /**
   * Makes the handle of a field that is absent as a whole or not at all, as {@link
   * #optional(IntField)} does.
   *
   * @param <V> the type of the values of {@code field}
   * @param field the handle of the field as it is when it is present
   * @return the handle
   * @throws IllegalArgumentException if {@code field} is optional or open already
   */
  public static <V> FloatField<@Nullable V> optional(FloatField<V> field) {
    return new FloatField<>(handle(field).whole());
  }

  /**
   * Makes the handle of a field that is absent as a whole or not at all, as {@link
   * #optional(IntField)} does.
   *
   * @param <V> the type of the values of {@code field}
   * @param field the handle of the field as it is when it is present
   * @return the handle
   * @throws IllegalArgumentException if {@code field} is optional or open already
   */
  public static <V> BoolField<@Nullable V> optional(BoolField<V> field) {
    return new BoolField<>(handle(field).whole());
  }

  /**
   * Makes the handle of a field that is absent as a whole or not at all, as {@link
   * #optional(IntField)} does.
   *
   * @param <V> the type of the values of {@code field}
   * @param field the handle of the field as it is when it is present
   * @return the handle
   * @throws IllegalArgumentException if {@code field} is optional or open already
   */
  public static <V> StringField<@Nullable V> optional(StringField<V> field) {
    return new StringField<>(handle(field).whole());
  }

  /**
   * Makes the handle of a field that is absent as a whole or not at all, as {@link
   * #optional(IntField)} does.
   *
   * @param <V> the type of the values of {@code field}
   * @param field the handle of the field as it is when it is present
   * @return the handle
   * @throws IllegalArgumentException if {@code field} is optional or open already
   */
  public static <V> RecordField<@Nullable V> optional(RecordField<V> field) {
    return new RecordField<>(handle(field).whole());
  }

  /**
   * Makes the handle of a field that is absent as a whole or not at all, as {@link
   * #optional(IntField)} does.
   *
   * @param <V> the type of the values of {@code field}
   * @param field the handle of the field as it is when it is present
   * @return the handle
   * @throws IllegalArgumentException if {@code field} is optional or open already
   */
  public static <V> IntMatrixField<@Nullable V> optional(IntMatrixField<V> field) {
    return new IntMatrixField<>(handle(field).whole());
  }

  /**
   * Makes the handle of a field that is absent as a whole or not at all, as {@link
   * #optional(IntField)} does.
   *
   * @param <V> the type of the values of {@code field}
   * @param field the handle of the field as it is when it is present
   * @return the handle
   * @throws IllegalArgumentException if {@code field} is optional or open already
   */
  public static <V> BigIntMatrixField<@Nullable V> optional(BigIntMatrixField<V> field) {
    return new BigIntMatrixField<>(handle(field).whole());
  }

  /**
   * Makes the handle of a field that is absent as a whole or not at all, as {@link
   * #optional(IntField)} does.
   *
   * @param <V> the type of the values of {@code field}
   * @param field the handle of the field as it is when it is present
   * @return the handle
   * @throws IllegalArgumentException if {@code field} is optional or open already
   */
  public static <V> FloatMatrixField<@Nullable V> optional(FloatMatrixField<V> field) {
    return new FloatMatrixField<>(handle(field).whole());
  }

  /**
   * {@return the handle of values whose type and arrays are open, read one array at a time}
   *
   * <p>It is for a program that learns the type from data, and for a field that the branches of a
   * choice give different types.
   *
   * @param path the path of the field in the result
   */
  public static DynField dynamic(String path) {
    return new DynField(
        new Handle(Names.path(path), HandleType.DYNAMIC, null, Presence.ANYWHERE, true));
  }

  /**
   * {@return the factories of handles below {@code prefix}}
   *
   * <p>A group of fields that occurs under several names takes one argument: {@code
   * under("nodes").float1("x")} is {@code float1("nodes.x")}.
   *
   * @param prefix the path of the field that has the fields
   */
  public static Under under(String prefix) {
    return new Under(prefix);
  }

  // ---------------------------------------------------------------------------------------------
  // Parameters
  // ---------------------------------------------------------------------------------------------

  /**
   * Makes the handle of an integer parameter, which {@link #param} declares and {@link
   * dev.gecode.iris.Params#with(dev.gecode.iris.Param, Object) Params} gives a value.
   *
   * @param name the name
   * @return the handle
   */
  public static IntParam intParam(String name) {
    return new IntParam(Names.check(name));
  }

  /**
   * Makes the handle of a parameter that is an integer of any size.
   *
   * @param name the name
   * @return the handle
   */
  public static BigIntParam bigintParam(String name) {
    return new BigIntParam(Names.check(name));
  }

  /**
   * Makes the handle of a float parameter.
   *
   * @param name the name
   * @return the handle
   */
  public static FloatParam floatParam(String name) {
    return new FloatParam(Names.check(name));
  }

  /**
   * Makes the handle of a string parameter.
   *
   * @param name the name
   * @return the handle
   */
  public static StringParam stringParam(String name) {
    return new StringParam(Names.check(name));
  }

  /**
   * Returns the path of a field of the open block, for a helper that several blocks use: {@code
   * int1(path("size"))} is a handle of the field {@code size} of whichever record is open.
   *
   * @param name the name of the field
   * @return its path
   */
  public static String path(String name) {
    List<String> place = open().place().path();
    Names.check(name);
    return place.isEmpty() ? name : String.join(".", place) + "." + name;
  }

  // ---------------------------------------------------------------------------------------------
  // Reader specs
  // ---------------------------------------------------------------------------------------------

  /**
   * Builds a reader spec from the statements that {@code body} makes.
   *
   * @param body makes the statements
   * @return the prepared reader spec, whose errors name the call of their statement
   * @throws BuildException if a check fails or the language rejects the reader spec
   */
  public static Spec spec(Runnable body) {
    return builder(body).build();
  }

  /**
   * Builds a reader spec that uses the constants of libraries.
   *
   * @param libraries the libraries
   * @param body makes the statements
   * @return the prepared reader spec, whose errors name the call of their statement
   * @throws BuildException if a check fails or the language rejects the reader spec
   */
  public static Spec spec(List<Library> libraries, Runnable body) {
    return builder(body).build(libraries);
  }

  /**
   * Records the statements that {@code body} makes, to print them or to build them later.
   *
   * @param body makes the statements
   * @return the statements
   * @throws BuildException if a check of one statement fails
   */
  public static Builder builder(Runnable body) {
    State state = new State();
    within(Block.root(state), body);
    return new Builder(state);
  }

  private static void within(Block block, Runnable body) {
    ScopedValue.where(OPEN, block).run(body);
  }

  static Block open() {
    if (!OPEN.isBound()) {
      throw new IllegalStateException(
          "a statement of a reader spec outside spec(...) or builder(...)");
    }
    return OPEN.get();
  }

  /** The open block, which must take {@code what}. */
  private static Block open(Takes takes, String what, StackTraceElement site) {
    Block block = open();
    Takes taken = block.takes();
    if (taken != takes && !(takes == Takes.STATEMENTS && taken == Takes.SPEC)) {
      String wanted =
          switch (taken) {
            case SPEC, STATEMENTS -> "statements";
            case ARMS -> "the arms of `sections`";
            case BRANCHES -> "the branches of `choice`";
          };
      throw block
          .state()
          .fail(Kind.SCOPE, what + " cannot stand here; this block takes " + wanted, site);
    }
    return block;
  }

  /** Begins a statement of the open block. */
  @CanIgnoreReturnValue
  private static Block statement(String text, StackTraceElement site) {
    Block block = open(Takes.STATEMENTS, "a statement", site);
    block.statement(site);
    block.text(text);
    return block;
  }

  /** Writes a statement that only the top level takes. */
  private static void setting(String text) {
    StackTraceElement site = Site.caller();
    Block block = open();
    if (block.takes() != Takes.SPEC) {
      throw block.state().fail(Kind.SCOPE, "`" + text + "` can only stand at the top level", site);
    }
    block.statement(site);
    block.text(text);
  }

  // ---------------------------------------------------------------------------------------------
  // Settings
  // ---------------------------------------------------------------------------------------------

  /**
   * States {@code format "name"}, the name of the format.
   *
   * @param name the name
   */
  public static void format(String name) {
    setting("format " + Names.quoted(name));
  }

  /**
   * States {@code comment "prefix" ...}: the rest of a line after any of the prefixes is left out.
   *
   * @param prefixes the prefixes
   */
  public static void comment(String... prefixes) {
    setting("comment " + Stream.of(prefixes).map(Names::quoted).collect(Collectors.joining(" ")));
  }

  /**
   * States {@code stop "line"}: the input ends before a line of this text.
   *
   * @param line the text
   */
  public static void stop(String line) {
    setting("stop " + Names.quoted(line));
  }

  /** States {@code ignore blank lines}. */
  public static void ignoreBlankLines() {
    setting("ignore blank lines");
  }

  /**
   * States {@code separators "characters"}: these characters separate tokens as blanks do.
   *
   * @param characters the characters
   */
  public static void separators(String characters) {
    setting("separators " + Names.quoted(characters));
  }

  /**
   * Declares an integer parameter, {@code param name: reader}, or {@code param name: reader =
   * value} for a reader {@linkplain Scalar#withDefault(long) with a default}.
   *
   * @param parameter the handle
   * @param reader reads its value
   */
  public static void param(IntParam parameter, ScalarPayload<ValueKind.Int> reader) {
    parameter(Handles.require(parameter).name(), reader);
  }

  /**
   * Declares a parameter that is an integer of any size.
   *
   * @param parameter the handle
   * @param reader reads its value
   */
  public static void param(BigIntParam parameter, ScalarPayload<ValueKind.BigInt> reader) {
    parameter(Handles.require(parameter).name(), reader);
  }

  /**
   * Declares a float parameter.
   *
   * @param parameter the handle
   * @param reader reads its value
   */
  public static void param(FloatParam parameter, ScalarPayload<ValueKind.Float> reader) {
    parameter(Handles.require(parameter).name(), reader);
  }

  /**
   * Declares a string parameter.
   *
   * @param parameter the handle
   * @param reader reads its value
   */
  public static void param(StringParam parameter, ScalarPayload<ValueKind.Text> reader) {
    parameter(Handles.require(parameter).name(), reader);
  }

  private static void parameter(String name, ScalarPayload<?> reader) {
    StackTraceElement site = Site.caller();
    setting("param " + name + ": ");
    payload(open(), Place.DETACHED, reader, " = ", Level.ANY, site);
    open().define(name, Meaning.PARAMETER, site, null);
  }

  // ---------------------------------------------------------------------------------------------
  // Statements
  // ---------------------------------------------------------------------------------------------

  /**
   * Reads a field: {@code name: reader}.
   *
   * @param <K> the kind of its values
   * @param field the handle of the field, a field of the open block
   * @param reader reads it
   */
  public static <K extends ValueKind> void read(Entry<K, ?, ?> field, Reader<? extends K> reader) {
    StackTraceElement site = Site.caller();
    Block block = open(Takes.STATEMENTS, "a statement", site);
    Handle handle = handle(field);
    String name = block.fieldName(handle, site);
    block.statement(site);
    block.text(name + ": ");
    reader.body.write(block, block.place().field(handle), site);
    block.field(handle, site);
  }

  /**
   * Reads a record into a field: {@code name: { ... }}.
   *
   * @param field the handle of the field
   * @param body makes the statements of the block
   */
  public static void read(Entry<? super ValueKind.Record, ?, ?> field, Runnable body) {
    read(field, block(body));
  }

  /**
   * Reads something that the result does not keep: {@code _: reader}. The handles of the fields in
   * it have paths that start at the record that it reads.
   *
   * @param reader reads it
   */
  public static void discard(Reader<?> reader) {
    StackTraceElement site = Site.caller();
    Block block = statement("_: ", site);
    reader.body.write(block, Place.DETACHED, site);
  }

  /**
   * Reads a record and does not keep it: {@code _: { ... }}. The handles of the fields in it have
   * paths that start at the record.
   *
   * @param body makes the statements of the block
   */
  public static void discard(Runnable body) {
    discard(block(body));
  }

  /**
   * Computes a field: {@code name = value}.
   *
   * @param <S> the type of its expressions
   * @param field the handle of the field, a field of the open block
   * @param value its value
   */
  public static <S> void compute(Entry<?, ?, S> field, Expr<S> value) {
    StackTraceElement site = Site.caller();
    Block block = open(Takes.STATEMENTS, "a statement", site);
    Handle handle = handle(field);
    String name = block.fieldName(handle, site);
    block.statement(site);
    block.text(name + " = ");
    block.expression(Terms.ops(value), Level.ANY, site);
    block.field(handle, site);
  }

  /**
   * Names a value that the result does not keep: {@code let name = value}.
   *
   * @param <S> the type of the value
   * @param name the name
   * @param value the value
   * @return the value by its name, for later expressions of this block
   */
  @CanIgnoreReturnValue
  public static <S> S let(String name, Expr<S> value) {
    StackTraceElement site = Site.caller();
    Names.check(name);
    Block block = statement("let " + name + " = ", site);
    List<Op> ops = Terms.ops(value);
    block.expression(ops, Level.ANY, site);
    Definition definition = block.define(name, Meaning.LOCAL, site, Terms.field(ops));
    return Terms.typed(value, List.of(new Op.Local(definition)));
  }

  /**
   * Names a reader: {@code type name = reader}. The handles of the fields in it have paths that
   * start at the record that it reads.
   *
   * @param <K> the kind of value it reads
   * @param name the name
   * @param reader the reader
   * @return the reader by its name
   */
  @CanIgnoreReturnValue
  public static <K extends ValueKind> Reader<K> defineType(String name, Reader<K> reader) {
    return new Reader<>(type(name, reader));
  }

  /**
   * Names a reader of a record: {@code type name = { ... }}. The handles of the fields in it have
   * paths that start at the record.
   *
   * @param name the name
   * @param body makes the statements of the block
   * @return the reader by its name
   */
  @CanIgnoreReturnValue
  public static Reader<ValueKind.Record> defineType(String name, Runnable body) {
    return defineType(name, block(body));
  }

  /**
   * Names a scalar reader: {@code type name = reader}.
   *
   * @param <K> the kind of value it reads
   * @param name the name
   * @param reader the reader
   * @return the reader by its name
   */
  @CanIgnoreReturnValue
  public static <K extends ValueKind> Scalar<K> defineType(String name, Scalar<K> reader) {
    return new Scalar<>(reader.kind(), type(name, reader));
  }

  private static Reader.Body type(String name, Reader<?> reader) {
    StackTraceElement site = Site.caller();
    Names.check(name);
    Block block = statement("type " + name + " = ", site);
    reader.body.write(block, Place.DETACHED, site);
    Definition definition = block.define(name, Meaning.TYPE, site, null);
    return (user, place, use) -> {
      user.named(definition, use);
      user.text(name);
    };
  }

  /**
   * Checks the input: {@code check condition "message"}.
   *
   * @param condition what must hold
   * @param message the error if it does not
   */
  public static void check(BoolOperand condition, String message) {
    StackTraceElement site = Site.caller();
    String quoted = Names.quoted(message);
    Block block = statement("check ", site);
    block.expression(Terms.ops(condition), Level.ANY, site);
    block.text(" " + quoted);
  }

  /**
   * Checks the input and reports the error at a field: {@code check condition at field "message"}.
   *
   * @param condition what must hold
   * @param at the field
   * @param message the error if it does not
   */
  public static void checkAt(BoolOperand condition, Expr<?> at, String message) {
    StackTraceElement site = Site.caller();
    String quoted = Names.quoted(message);
    Block block = statement("check ", site);
    block.expression(Terms.ops(condition), Level.ANY, site);
    block.text(" at ");
    block.expression(Terms.ops(at), Level.ATOM, site);
    block.text(" " + quoted);
  }

  /**
   * Reads one token that must be {@code token}: {@code expect "token"}.
   *
   * @param token the token
   */
  public static void expect(String token) {
    statement("expect " + Names.quoted(token), Site.caller());
  }

  /** Reads lines as long as they are blank: {@code skip blank lines}. */
  public static void skipBlankLines() {
    statement("skip blank lines", Site.caller());
  }

  /**
   * Reads one line that matches a pattern: {@code line "pattern"}. Its captures are fields of the
   * open block.
   *
   * @param template the text of the pattern, with {@code {}} for each capture
   * @param captures the captures
   */
  public static void readLine(String template, Capture... captures) {
    readLine(Pattern.of(template, captures));
  }

  /**
   * Reads one line that matches a pattern: {@code line "pattern"}. Its captures are fields of the
   * open block.
   *
   * @param pattern the pattern
   */
  public static void readLine(Pattern pattern) {
    StackTraceElement site = Site.caller();
    pattern.write(statement("line ", site), site);
  }

  /**
   * Reads one line with statements: {@code line { ... }}. Its fields are fields of the open block.
   *
   * @param body makes the statements
   */
  public static void readLine(Runnable body) {
    StackTraceElement site = Site.caller();
    Block block = statement("line ", site);
    nested(block, block.more(Takes.STATEMENTS), body);
  }

  /**
   * Reads one line of copies of a text, such as a rule of dashes: {@code line of "text"}.
   *
   * @param text the text
   */
  public static void lineOf(String text) {
    statement("line of " + Names.quoted(text), Site.caller());
  }

  /** Writes the block {@code opened} of {@code block}. */
  private static void nested(Block block, Block opened, Runnable body) {
    block.open();
    within(opened, body);
    block.close();
  }

  // ---------------------------------------------------------------------------------------------
  // Sections
  // ---------------------------------------------------------------------------------------------

  /**
   * Reads sections that come in any order, each of which begins with a label: {@code sections until
   * end { ... }}. Their fields are fields of the open block.
   *
   * @param end where they end
   * @param arms makes the arms, with {@link #arm(Entry, String, Payload) arm}
   */
  public static void sections(Until end, Runnable arms) {
    sections(end, "", arms, Site.caller());
  }

  /**
   * Reads sections, and skips those with an unknown label: {@code sections until end skip other {
   * ... }}.
   *
   * @param end where they end
   * @param other {@link #skipOther}
   * @param arms makes the arms, with {@link #arm(Entry, String, Payload) arm}
   */
  public static void sections(Until end, SkipOther other, Runnable arms) {
    sections(end, " skip other", arms, Site.caller());
  }

  private static void sections(Until end, String option, Runnable arms, StackTraceElement site) {
    Block block = statement("sections until ", site);
    if (end.pattern == null) {
      block.text("eof");
    } else {
      end.pattern.write(block, site);
    }
    block.text(option);
    nested(block, block.more(Takes.ARMS), arms);
  }

  /**
   * {@return the end of sections at a line that matches a pattern}
   *
   * @param template the text of the pattern, with {@code {}} for each capture
   * @param captures the captures, which are fields of the block of the sections
   */
  public static Until until(String template, Capture... captures) {
    return new Until(Pattern.of(template, captures));
  }

  /**
   * {@return the end of sections at a line that matches a pattern}
   *
   * @param pattern the pattern
   */
  public static Until until(Pattern pattern) {
    return new Until(pattern);
  }

  /** {@return the end of sections at the end of the input} */
  public static Until untilEof() {
    return new Until(null);
  }

  /** {@return {@code skip other}, for sections whose label no arm has} */
  public static SkipOther skipOther() {
    return SkipOther.INSTANCE;
  }

  /**
   * Reads a section that occurs once into a field: {@code name: "label" payload}.
   *
   * @param <K> the kind of its values
   * @param field the handle of the field
   * @param label the label
   * @param payload reads what follows the label
   */
  public static <K extends ValueKind> void arm(
      Entry<K, ?, ?> field, String label, Payload<? extends K> payload) {
    section(handle(field), labels(label).text(), null, payload);
  }

  /**
   * Reads a section that occurs once into a field: {@code name: "label" | "alias" payload}.
   *
   * @param <K> the kind of its values
   * @param field the handle of the field
   * @param labels the labels
   * @param payload reads what follows the label
   */
  public static <K extends ValueKind> void arm(
      Entry<K, ?, ?> field, Labels labels, Payload<? extends K> payload) {
    section(handle(field), labels.text(), null, payload);
  }

  /**
   * Reads a section that occurs once into a field, from the line after its label on: {@code name:
   * after "label" reader}.
   *
   * @param <K> the kind of its values
   * @param field the handle of the field
   * @param labels the labels, as {@link #after after} makes them
   * @param reader reads the lines after the label's line
   */
  public static <K extends ValueKind> void arm(
      Entry<K, ?, ?> field, AfterLabels labels, Reader<? extends K> reader) {
    section(handle(field), labels.text(), null, reader);
  }

  /**
   * Reads a section into a field: {@code optional name: "label" payload}.
   *
   * @param <K> the kind of its values
   * @param field the handle of the field
   * @param label the label
   * @param occurs how often the section occurs
   * @param payload reads what follows the label
   */
  public static <K extends ValueKind> void arm(
      Entry<K, ?, ?> field, String label, Occurs occurs, Payload<? extends K> payload) {
    section(handle(field), labels(label).text(), occurs, payload);
  }

  /**
   * Reads a section into a field: {@code optional name: "label" | "alias" payload}.
   *
   * @param <K> the kind of its values
   * @param field the handle of the field
   * @param labels the labels
   * @param occurs how often the section occurs
   * @param payload reads what follows the label
   */
  public static <K extends ValueKind> void arm(
      Entry<K, ?, ?> field, Labels labels, Occurs occurs, Payload<? extends K> payload) {
    section(handle(field), labels.text(), occurs, payload);
  }

  /**
   * Reads a section into a field, from the line after its label on: {@code optional name: after
   * "label" reader}.
   *
   * @param <K> the kind of its values
   * @param field the handle of the field
   * @param labels the labels, as {@link #after after} makes them
   * @param occurs how often the section occurs
   * @param reader reads the lines after the label's line
   */
  public static <K extends ValueKind> void arm(
      Entry<K, ?, ?> field, AfterLabels labels, Occurs occurs, Reader<? extends K> reader) {
    section(handle(field), labels.text(), occurs, reader);
  }

  /**
   * Reads a section as a record: {@code name: "label" { ... }}.
   *
   * @param field the handle of the field
   * @param label the label
   * @param body makes the statements of the block
   */
  public static void arm(Entry<? super ValueKind.Record, ?, ?> field, String label, Runnable body) {
    arm(field, label, block(body));
  }

  /**
   * Reads a section as a record: {@code name: "label" | "alias" { ... }}.
   *
   * @param field the handle of the field
   * @param labels the labels
   * @param body makes the statements of the block
   */
  public static void arm(
      Entry<? super ValueKind.Record, ?, ?> field, Labels labels, Runnable body) {
    arm(field, labels, block(body));
  }

  /**
   * Reads the lines after a label as a record: {@code name: after "label" { ... }}.
   *
   * @param field the handle of the field
   * @param labels the labels, as {@link #after after} makes them
   * @param body makes the statements of the block
   */
  public static void arm(
      Entry<? super ValueKind.Record, ?, ?> field, AfterLabels labels, Runnable body) {
    arm(field, labels, block(body));
  }

  /**
   * Reads a section as a record: {@code optional name: "label" { ... }}.
   *
   * @param field the handle of the field
   * @param label the label
   * @param occurs how often the section occurs
   * @param body makes the statements of the block
   */
  public static void arm(
      Entry<? super ValueKind.Record, ?, ?> field, String label, Occurs occurs, Runnable body) {
    arm(field, label, occurs, block(body));
  }

  /**
   * Reads a section as a record: {@code optional name: "label" | "alias" { ... }}.
   *
   * @param field the handle of the field
   * @param labels the labels
   * @param occurs how often the section occurs
   * @param body makes the statements of the block
   */
  public static void arm(
      Entry<? super ValueKind.Record, ?, ?> field, Labels labels, Occurs occurs, Runnable body) {
    arm(field, labels, occurs, block(body));
  }

  /**
   * Reads the lines after a label as a record: {@code optional name: after "label" { ... }}.
   *
   * @param field the handle of the field
   * @param labels the labels, as {@link #after after} makes them
   * @param occurs how often the section occurs
   * @param body makes the statements of the block
   */
  public static void arm(
      Entry<? super ValueKind.Record, ?, ?> field,
      AfterLabels labels,
      Occurs occurs,
      Runnable body) {
    arm(field, labels, occurs, block(body));
  }

  /**
   * Reads a section that occurs once and that the result does not keep: {@code _: "label" payload}.
   *
   * @param label the label
   * @param payload reads what follows the label
   */
  public static void discardArm(String label, Payload<?> payload) {
    section(null, labels(label).text(), null, payload);
  }

  /**
   * Reads a section that occurs once and that the result does not keep.
   *
   * @param labels the labels
   * @param payload reads what follows the label
   */
  public static void discardArm(Labels labels, Payload<?> payload) {
    section(null, labels.text(), null, payload);
  }

  /**
   * Reads a section that occurs once and that the result does not keep, from the line after its
   * label on: {@code _: after "label" reader}.
   *
   * @param labels the labels, as {@link #after after} makes them
   * @param reader reads the lines after the label's line
   */
  public static void discardArm(AfterLabels labels, Reader<?> reader) {
    section(null, labels.text(), null, reader);
  }

  /**
   * Reads a section that the result does not keep: {@code optional _: "label" payload}.
   *
   * @param label the label
   * @param occurs how often the section occurs
   * @param payload reads what follows the label
   */
  public static void discardArm(String label, Occurs occurs, Payload<?> payload) {
    section(null, labels(label).text(), occurs, payload);
  }

  /**
   * Reads a section that the result does not keep.
   *
   * @param labels the labels
   * @param occurs how often the section occurs
   * @param payload reads what follows the label
   */
  public static void discardArm(Labels labels, Occurs occurs, Payload<?> payload) {
    section(null, labels.text(), occurs, payload);
  }

  /**
   * Reads a section that the result does not keep, from the line after its label on: {@code
   * optional _: after "label" reader}.
   *
   * @param labels the labels, as {@link #after after} makes them
   * @param occurs how often the section occurs
   * @param reader reads the lines after the label's line
   */
  public static void discardArm(AfterLabels labels, Occurs occurs, Reader<?> reader) {
    section(null, labels.text(), occurs, reader);
  }

  /**
   * Reads a section as a record and does not keep it: {@code _: "label" { ... }}.
   *
   * @param label the label
   * @param body makes the statements of the block
   */
  public static void discardArm(String label, Runnable body) {
    discardArm(label, block(body));
  }

  /**
   * Reads a section as a record and does not keep it: {@code _: "label" | "alias" { ... }}.
   *
   * @param labels the labels
   * @param body makes the statements of the block
   */
  public static void discardArm(Labels labels, Runnable body) {
    discardArm(labels, block(body));
  }

  /**
   * Reads the lines after a label as a record and does not keep it: {@code _: after "label" { ...
   * }}.
   *
   * @param labels the labels, as {@link #after after} makes them
   * @param body makes the statements of the block
   */
  public static void discardArm(AfterLabels labels, Runnable body) {
    discardArm(labels, block(body));
  }

  /**
   * Reads a section as a record and does not keep it: {@code optional _: "label" { ... }}.
   *
   * @param label the label
   * @param occurs how often the section occurs
   * @param body makes the statements of the block
   */
  public static void discardArm(String label, Occurs occurs, Runnable body) {
    discardArm(label, occurs, block(body));
  }

  /**
   * Reads a section as a record and does not keep it: {@code optional _: "label" | "alias" { ...
   * }}.
   *
   * @param labels the labels
   * @param occurs how often the section occurs
   * @param body makes the statements of the block
   */
  public static void discardArm(Labels labels, Occurs occurs, Runnable body) {
    discardArm(labels, occurs, block(body));
  }

  /**
   * Reads the lines after a label as a record and does not keep it: {@code optional _: after
   * "label" { ... }}.
   *
   * @param labels the labels, as {@link #after after} makes them
   * @param occurs how often the section occurs
   * @param body makes the statements of the block
   */
  public static void discardArm(AfterLabels labels, Occurs occurs, Runnable body) {
    discardArm(labels, occurs, block(body));
  }

  private static void section(
      @Nullable Handle field, String labels, @Nullable Occurs occurs, Payload<?> payload) {
    StackTraceElement site = Site.caller();
    Block block = open(Takes.ARMS, "an arm", site);
    String name = field == null ? "_" : block.fieldName(field, site);
    Place place = field == null ? Place.DETACHED : block.place().field(field);
    block.statement(site);
    if (occurs != null) {
      occurs.write(block, site);
    }
    block.text(name + ": " + labels + " ");
    payload(block, place, payload, " default ", Level.ATOM, site);
    if (field != null) {
      block.field(field, site);
    }
  }

  /** Writes {@code payload}, whose default, if it has one, follows {@code marker}. */
  private static void payload(
      Block block,
      Place place,
      Payload<?> payload,
      String marker,
      Level level,
      StackTraceElement site) {
    switch (payload) {
      case Reader<?> reader -> reader.body.write(block, place, site);
      case Defaulted<?> defaulted -> {
        defaulted.scalar.body.write(block, place, site);
        block.text(marker);
        block.expression(defaulted.value, level, site);
      }
      case Payload.Keyed<?>(IntRange keys, KeyedPayload<?> element) -> {
        block.text("keyed ");
        keys.body.write(block, place, site);
        block.text(" of ");
        payload(block, place, element, marker, level, site);
      }
    }
  }

  /**
   * {@return the labels of an arm or of {@code one of}, of which a file has any}
   *
   * @param labels the labels
   */
  public static Labels labels(String... labels) {
    return new Labels(List.of(labels));
  }

  /**
   * {@return the label or labels of an arm that reads from the line after the label's line on:
   * {@code after "label"}}
   *
   * @param labels the labels
   */
  public static AfterLabels after(String... labels) {
    return new AfterLabels(labels(labels));
  }

  /** {@return {@code optional}: a section that can be missing} */
  public static Occurs optional() {
    return Occurs.OPTIONAL;
  }

  /** {@return {@code many}: any number of sections, which make an array} */
  public static Occurs many() {
    return Occurs.MANY;
  }

  /**
   * {@return {@code required when condition}: a section that can only be missing if the condition
   * does not hold}
   *
   * @param condition the condition
   */
  public static Occurs requiredWhen(BoolOperand condition) {
    return Occurs.when(condition);
  }

  /**
   * {@return an array of what the sections of one label give, by the number after the label: {@code
   * keyed low..high of payload}}
   *
   * @param <K> the kind of value it reads
   * @param keys the numbers, with both bounds
   * @param payload reads what follows the number on the line of the label
   */
  public static <K extends ValueKind> Payload<K> keyed(IntRange keys, KeyedPayload<K> payload) {
    return new Payload.Keyed<>(keys, payload);
  }

  /**
   * {@return an array of the records that the sections of one label give, by the number after the
   * label: {@code keyed low..high of { ... }}}
   *
   * @param keys the numbers, with both bounds
   * @param body makes the statements of the block
   */
  public static Payload<ValueKind.Record> keyed(IntRange keys, Runnable body) {
    return new Payload.Keyed<>(keys, block(body));
  }

  // ---------------------------------------------------------------------------------------------
  // Choices
  // ---------------------------------------------------------------------------------------------

  /**
   * Reads one of several blocks, which the next token or line selects: {@code choice { ... }}. The
   * handles of the fields of every branch start at the field that the choice reads.
   *
   * @param branches makes the branches, with {@link #when(String, String, Runnable) when}, {@link
   *     #whenLine(String, String, Runnable) whenLine} and {@link #otherwise}
   * @return the reader
   */
  public static Reader<ValueKind.Record> choice(Runnable branches) {
    return new Reader<>((block, place, site) -> {
      block.text("choice ");
      nested(block, block.branches(place), branches);
    });
  }

  /**
   * Makes the branch for a token: {@code "token" => tag { ... }}.
   *
   * @param token the token, which can have no captures here
   * @param tag the tag of the branch
   * @param body makes the statements of the block
   */
  public static void when(String token, String tag, Runnable body) {
    branch("", Pattern.of(token), tag, body);
  }

  /**
   * Makes the branch for a token that matches a pattern: {@code "pattern" => tag { ... }}.
   *
   * @param token the pattern, whose captures are fields of the branch
   * @param tag the tag of the branch
   * @param body makes the statements of the block
   */
  public static void when(Pattern token, String tag, Runnable body) {
    branch("", token, tag, body);
  }

  /**
   * Makes the branch for a line: {@code line "text" => tag { ... }}.
   *
   * @param line the text of the line, which can have no captures here
   * @param tag the tag of the branch
   * @param body makes the statements of the block
   */
  public static void whenLine(String line, String tag, Runnable body) {
    branch("line ", Pattern.of(line), tag, body);
  }

  /**
   * Makes the branch for a line that matches a pattern: {@code line "pattern" => tag { ... }}.
   *
   * @param line the pattern, whose captures are fields of the branch
   * @param tag the tag of the branch
   * @param body makes the statements of the block
   */
  public static void whenLine(Pattern line, String tag, Runnable body) {
    branch("line ", line, tag, body);
  }

  /**
   * Makes the branch for anything else: {@code otherwise => tag { ... }}.
   *
   * @param tag the tag of the branch
   * @param body makes the statements of the block
   */
  public static void otherwise(String tag, Runnable body) {
    branch("otherwise", null, tag, body);
  }

  private static void branch(String prefix, @Nullable Pattern pattern, String tag, Runnable body) {
    StackTraceElement site = Site.caller();
    Names.check(tag);
    Block block = open(Takes.BRANCHES, "a branch", site);
    Block arm = block.arm(tag);
    block.statement(site);
    block.text(prefix);
    if (pattern != null) {
      pattern.write(arm, site);
    }
    block.text(" => " + tag + " ");
    nested(block, arm, body);
  }

  // ---------------------------------------------------------------------------------------------
  // Instances
  // ---------------------------------------------------------------------------------------------

  /**
   * Reads instances up to the end of the input: {@code instances { ... }}. The fields of an
   * instance and those before are the result of a read.
   *
   * @param body makes the statements of an instance
   */
  public static void instances(Runnable body) {
    instances(null, null, body);
  }

  /**
   * Reads a number of instances: {@code instances count { ... }}.
   *
   * @param count the number
   * @param body makes the statements of an instance
   */
  public static void instances(IntOperand count, Runnable body) {
    instances(count, null, body);
  }

  /**
   * Reads instances with a key up to the end of the input: {@code instances key field { ... }}.
   *
   * @param key the field that names an instance
   * @param body makes the statements of an instance
   */
  public static void instances(Key key, Runnable body) {
    instances(null, key, body);
  }

  /**
   * Reads a number of instances with a key: {@code instances count key field { ... }}.
   *
   * @param count the number, or null to read up to the end of the input
   * @param key the field that names an instance, or null for none
   * @param body makes the statements of an instance
   */
  public static void instances(@Nullable IntOperand count, @Nullable Key key, Runnable body) {
    StackTraceElement site = Site.caller();
    setting("instances ");
    Block block = open();
    if (count != null) {
      block.expression(Terms.ops(count), Level.COUNT, site);
      block.text(" ");
    }
    Block instance = block.inner();
    int before = block.mark();
    nested(block, instance, body);
    if (key != null) {
      // The path starts at the instance, whose fields hide the names outside.
      instance.insert(before, "key ", key.path, Level.ATOM, site);
    }
  }

  /**
   * {@return the field that names an instance, for {@code instances}}
   *
   * @param field a field of an instance
   */
  public static Key key(Expr<?> field) {
    return new Key(field);
  }

  // ---------------------------------------------------------------------------------------------
  // Scalar readers
  // ---------------------------------------------------------------------------------------------

  /** {@return {@code int}, a reader of an integer} */
  public static IntScalar intType() {
    return new IntScalar((block, place, site) -> block.text("int"));
  }

  /** {@return {@code bigint}, a reader of an integer of any size} */
  public static Scalar<ValueKind.BigInt> bigintType() {
    return Scalar.of(HandleType.BIGINT, "bigint");
  }

  /** {@return {@code float}, a reader of a floating point number} */
  public static Scalar<ValueKind.Float> floatType() {
    return Scalar.of(HandleType.FLOAT, "float");
  }

  /** {@return {@code word}, a reader of one token} */
  public static Scalar<ValueKind.Text> word() {
    return Scalar.of(HandleType.STRING, "word");
  }

  /** {@return {@code rest}, a reader of the rest of a line} */
  public static Scalar<ValueKind.Text> rest() {
    return Scalar.of(HandleType.STRING, "rest");
  }

  /**
   * {@return {@code decimal places n}, a reader of a decimal as an integer of its last place}
   *
   * @param places the number of digits after the point
   */
  public static Decimal decimal(int places) {
    return new Decimal(places);
  }

  /**
   * {@return {@code one of "label" | ...}, a reader of one of some words}
   *
   * @param labels the words
   */
  public static OneOf oneOf(String... labels) {
    return new OneOf(labels(labels));
  }

  /**
   * {@return {@code layouts { "word" => packing ... }}, a reader of a word that names the packing
   * of a matrix, for {@link MatrixReader#layout}}
   *
   * @param layouts the words with their packings
   */
  public static Scalar<ValueKind.Text> layouts(Layout... layouts) {
    List<Layout> table = List.of(layouts);
    return new Scalar<>(
        HandleType.STRING,
        (block, place, site) -> {
          block.text("layouts ");
          block.open();
          for (Layout layout : table) {
            block.statement(site);
            block.text(Text.quoted(layout.word()) + " => " + layout.packing().text);
          }
          block.close();
        });
  }

  /**
   * {@return a row of a {@code layouts} table}
   *
   * @param word the word in the file
   * @param packing the packing that it names
   */
  public static Layout layout(String word, Layout.Packing packing) {
    Names.text(word);
    return new Layout(word, packing);
  }

  /**
   * {@return a reader of the integers {@code low..}}
   *
   * @param low the least of them
   */
  public static IntRange atLeast(IntOperand low) {
    return new IntRange(Bounds.from(low));
  }

  /**
   * {@return a reader of the integers {@code low..}}
   *
   * @param low the least of them
   */
  public static IntRange atLeast(long low) {
    return new IntRange(Bounds.from(Terms.literal(low)));
  }

  /**
   * {@return a reader of the integers {@code ..high}}
   *
   * @param high the greatest of them
   */
  public static IntRange atMost(IntOperand high) {
    return new IntRange(Bounds.from(null).to(high));
  }

  /**
   * {@return a reader of the integers {@code ..high}}
   *
   * @param high the greatest of them
   */
  public static IntRange atMost(long high) {
    return new IntRange(Bounds.from(null).to(Terms.literal(high)));
  }

  /**
   * {@return a reader of the integers {@code ..<high}}
   *
   * @param high the least that is too great
   */
  public static IntRange below(IntOperand high) {
    return new IntRange(Bounds.from(null).below(high));
  }

  /**
   * {@return a reader of the integers {@code ..<high}}
   *
   * @param high the least that is too great
   */
  public static IntRange below(long high) {
    return new IntRange(Bounds.from(null).below(Terms.literal(high)));
  }

  /**
   * {@return a reader of the integers {@code low..high}}
   *
   * @param low the least of them
   * @param high the greatest of them
   */
  public static IntRange range(IntOperand low, IntOperand high) {
    return atLeast(low).atMost(high);
  }

  /**
   * {@return a reader of the integers {@code low..high}}
   *
   * @param low the least of them
   * @param high the greatest of them
   */
  public static IntRange range(IntOperand low, long high) {
    return atLeast(low).atMost(high);
  }

  /**
   * {@return a reader of the integers {@code low..high}}
   *
   * @param low the least of them
   * @param high the greatest of them
   */
  public static IntRange range(long low, IntOperand high) {
    return atLeast(low).atMost(high);
  }

  /**
   * {@return a reader of the integers {@code low..high}}
   *
   * @param low the least of them
   * @param high the greatest of them
   */
  public static IntRange range(long low, long high) {
    return atLeast(low).atMost(high);
  }

  /**
   * {@return a reader of the integers of any size {@code low..}}
   *
   * @param low the least of them
   */
  public static BigIntRange bigintAtLeast(BigIntOperand low) {
    return new BigIntRange(Bounds.from(low));
  }

  /**
   * {@return a reader of the integers of any size {@code low..}}
   *
   * @param low the least of them
   */
  public static BigIntRange bigintAtLeast(BigInteger low) {
    return new BigIntRange(Bounds.from(Terms.literal(low)));
  }

  /**
   * {@return a reader of the integers of any size {@code low..}}
   *
   * @param low the least of them
   */
  public static BigIntRange bigintAtLeast(long low) {
    return new BigIntRange(Bounds.from(Terms.literal(BigInteger.valueOf(low))));
  }

  /**
   * {@return a reader of the integers of any size {@code ..high}}
   *
   * @param high the greatest of them
   */
  public static BigIntRange bigintAtMost(BigIntOperand high) {
    return new BigIntRange(Bounds.from(null).to(high));
  }

  /**
   * {@return a reader of the integers of any size {@code ..high}}
   *
   * @param high the greatest of them
   */
  public static BigIntRange bigintAtMost(BigInteger high) {
    return new BigIntRange(Bounds.from(null).to(Terms.literal(high)));
  }

  /**
   * {@return a reader of the integers of any size {@code ..high}}
   *
   * @param high the greatest of them
   */
  public static BigIntRange bigintAtMost(long high) {
    return new BigIntRange(Bounds.from(null).to(Terms.literal(BigInteger.valueOf(high))));
  }

  /**
   * {@return a reader of the integers of any size {@code ..<high}}
   *
   * @param high the least that is too great
   */
  public static BigIntRange bigintBelow(BigIntOperand high) {
    return new BigIntRange(Bounds.from(null).below(high));
  }

  /**
   * {@return a reader of the integers of any size {@code ..<high}}
   *
   * @param high the least that is too great
   */
  public static BigIntRange bigintBelow(BigInteger high) {
    return new BigIntRange(Bounds.from(null).below(Terms.literal(high)));
  }

  /**
   * {@return a reader of the integers of any size {@code ..<high}}
   *
   * @param high the least that is too great
   */
  public static BigIntRange bigintBelow(long high) {
    return new BigIntRange(Bounds.from(null).below(Terms.literal(BigInteger.valueOf(high))));
  }

  /**
   * {@return a reader of the integers of any size {@code low..high}}
   *
   * @param low the least of them
   * @param high the greatest of them
   */
  public static BigIntRange bigintRange(BigIntOperand low, BigIntOperand high) {
    return bigintAtLeast(low).atMost(high);
  }

  /**
   * {@return a reader of the integers of any size {@code low..high}}
   *
   * @param low the least of them
   * @param high the greatest of them
   */
  public static BigIntRange bigintRange(BigIntOperand low, BigInteger high) {
    return bigintAtLeast(low).atMost(high);
  }

  /**
   * {@return a reader of the integers of any size {@code low..high}}
   *
   * @param low the least of them
   * @param high the greatest of them
   */
  public static BigIntRange bigintRange(BigIntOperand low, long high) {
    return bigintAtLeast(low).atMost(high);
  }

  /**
   * {@return a reader of the integers of any size {@code low..high}}
   *
   * @param low the least of them
   * @param high the greatest of them
   */
  public static BigIntRange bigintRange(BigInteger low, BigIntOperand high) {
    return bigintAtLeast(low).atMost(high);
  }

  /**
   * {@return a reader of the integers of any size {@code low..high}}
   *
   * @param low the least of them
   * @param high the greatest of them
   */
  public static BigIntRange bigintRange(BigInteger low, BigInteger high) {
    return bigintAtLeast(low).atMost(high);
  }

  /**
   * {@return a reader of the integers of any size {@code low..high}}
   *
   * @param low the least of them
   * @param high the greatest of them
   */
  public static BigIntRange bigintRange(long low, BigIntOperand high) {
    return bigintAtLeast(low).atMost(high);
  }

  /**
   * {@return a reader of the integers of any size {@code low..high}}
   *
   * @param low the least of them
   * @param high the greatest of them
   */
  public static BigIntRange bigintRange(long low, long high) {
    return bigintAtLeast(low).atMost(high);
  }

  /**
   * {@return a reader of the floats {@code low..}}
   *
   * @param low the least of them
   */
  public static FloatRange floatAtLeast(FloatOperand low) {
    return new FloatRange(Bounds.from(low));
  }

  /**
   * {@return a reader of the floats {@code low..}}
   *
   * @param low the least of them
   */
  public static FloatRange floatAtLeast(double low) {
    return new FloatRange(Bounds.from(Terms.literal(low)));
  }

  /**
   * {@return a reader of the floats {@code ..high}}
   *
   * @param high the greatest of them
   */
  public static FloatRange floatAtMost(FloatOperand high) {
    return new FloatRange(Bounds.from(null).to(high));
  }

  /**
   * {@return a reader of the floats {@code ..high}}
   *
   * @param high the greatest of them
   */
  public static FloatRange floatAtMost(double high) {
    return new FloatRange(Bounds.from(null).to(Terms.literal(high)));
  }

  /**
   * {@return a reader of the floats {@code ..<high}}
   *
   * @param high the least that is too great
   */
  public static FloatRange floatBelow(FloatOperand high) {
    return new FloatRange(Bounds.from(null).below(high));
  }

  /**
   * {@return a reader of the floats {@code ..<high}}
   *
   * @param high the least that is too great
   */
  public static FloatRange floatBelow(double high) {
    return new FloatRange(Bounds.from(null).below(Terms.literal(high)));
  }

  /**
   * {@return a reader of the floats {@code low..high}}
   *
   * @param low the least of them
   * @param high the greatest of them
   */
  public static FloatRange floatRange(FloatOperand low, FloatOperand high) {
    return floatAtLeast(low).atMost(high);
  }

  /**
   * {@return a reader of the floats {@code low..high}}
   *
   * @param low the least of them
   * @param high the greatest of them
   */
  public static FloatRange floatRange(FloatOperand low, double high) {
    return floatAtLeast(low).atMost(high);
  }

  /**
   * {@return a reader of the floats {@code low..high}}
   *
   * @param low the least of them
   * @param high the greatest of them
   */
  public static FloatRange floatRange(double low, FloatOperand high) {
    return floatAtLeast(low).atMost(high);
  }

  /**
   * {@return a reader of the floats {@code low..high}}
   *
   * @param low the least of them
   * @param high the greatest of them
   */
  public static FloatRange floatRange(double low, double high) {
    return floatAtLeast(low).atMost(high);
  }

  // ---------------------------------------------------------------------------------------------
  // Readers of text, lines and blocks
  // ---------------------------------------------------------------------------------------------

  /** {@return {@code raw}, a reader of a whole line with its blanks} */
  public static Reader<ValueKind.Text> raw() {
    return new Reader<>((block, place, site) -> block.text("raw"));
  }

  /** {@return {@code chars}, a reader of the characters of a line, an array of strings} */
  public static Reader<ValueKind.Text> chars() {
    return new Chars("chars");
  }

  /**
   * {@return {@code chars "alphabet"}, a reader of the characters of a line that are all from an
   * alphabet}
   *
   * @param alphabet the characters
   */
  public static Chars chars(String alphabet) {
    return new Chars("chars " + Names.quoted(alphabet));
  }

  /**
   * {@return {@code { ... }}, a reader of a record}
   *
   * <p>A statement, an arm, a line and an array take the body itself: {@code array(n, line(() -> {
   * ... }))}. This form is for the other places of a reader, as in {@code array(n, i -> block(() ->
   * { ... }))} and in the branches of {@link #ifThenElse ifThenElse}.
   *
   * @param body makes the statements of the block, which run when a statement uses the reader
   */
  public static Reader<ValueKind.Record> block(Runnable body) {
    return new Reader<>((block, place, site) -> nested(block, block.record(place), body));
  }

  /**
   * {@return {@code line reader}, a reader of one line}
   *
   * @param <K> the kind of value it reads
   * @param reader reads the line
   */
  public static <K extends ValueKind> Reader<K> line(Reader<K> reader) {
    return new Reader<>((block, place, site) -> {
      block.text("line ");
      reader.body.write(block, place, site);
    });
  }

  /**
   * {@return {@code line { ... }}, a reader of a record on one line}
   *
   * @param body makes the statements of the block, which run when a statement uses the reader
   */
  public static Reader<ValueKind.Record> line(Runnable body) {
    return line(block(body));
  }

  /**
   * {@return {@code line "pattern"}, a reader of a line that matches a pattern, as a record of its
   * captures}
   *
   * @param template the text of the pattern, with {@code {}} for each capture
   * @param captures the captures
   */
  public static Reader<ValueKind.Record> line(String template, Capture... captures) {
    return line(Pattern.of(template, captures));
  }

  /**
   * {@return {@code line "pattern"}, a reader of a line that matches a pattern, as a record of its
   * captures}
   *
   * @param pattern the pattern
   */
  public static Reader<ValueKind.Record> line(Pattern pattern) {
    return new Reader<>((block, place, site) -> {
      block.text("line ");
      pattern.write(block.record(place), site);
    });
  }

  /**
   * {@return a pattern, for a line, a branch or the end of sections}
   *
   * @param template its text, with {@code {}} for each capture and a brace of the text doubled
   * @param captures the captures
   */
  public static Pattern pattern(String template, Capture... captures) {
    return Pattern.of(template, captures);
  }

  /**
   * {@return a capture, <code>{name:reader}</code>, which reads a field where a pattern has {@code
   * {}}}
   *
   * @param <K> the kind of its value
   * @param field the handle of the field
   * @param reader reads it
   */
  public static <K extends ValueKind> Capture capture(
      Entry<K, ?, ?> field, Scalar<? extends K> reader) {
    return new Capture(handle(field), reader);
  }

  /**
   * {@return a capture that the result does not keep, <code>{_:reader}</code>}
   *
   * @param reader reads it
   */
  public static Capture ignored(Scalar<?> reader) {
    return new Capture(null, reader);
  }

  /**
   * {@return {@code if condition then reader else other}, a reader that depends on what was read}
   *
   * @param <K> the kind of value both read
   * @param condition the condition
   * @param then the reader if it holds
   * @param otherwise the reader if it does not
   */
  public static <K extends ValueKind> Reader<K> ifThenElse(
      BoolOperand condition, Reader<? extends K> then, Reader<? extends K> otherwise) {
    List<Op> ops = Terms.ops(condition);
    return new Reader<>((block, place, site) -> {
      block.text("if ");
      block.expression(ops, Level.ANY, site);
      block.text(" then ");
      then.body.write(block, place, site);
      block.text(" else ");
      otherwise.body.write(block, place, site);
    });
  }

  // ---------------------------------------------------------------------------------------------
  // Arrays and matrices
  // ---------------------------------------------------------------------------------------------

  /**
   * {@return {@code [count] reader}, a reader of an array}
   *
   * @param <K> the kind of its elements
   * @param count the number of elements
   * @param element reads one element
   */
  public static <K extends ValueKind> Reader<K> array(IntOperand count, Reader<K> element) {
    List<Op> ops = Terms.ops(count);
    return new Reader<>((block, place, site) -> {
      block.text("[");
      block.expression(ops, Level.ANY, site);
      block.text("] ");
      element.body.write(block, place, site);
    });
  }

  /**
   * {@return {@code [count] { ... }}, a reader of an array of records}
   *
   * @param count the number of records
   * @param body makes the statements of the block, which run when a statement uses the reader
   */
  public static Reader<ValueKind.Record> array(IntOperand count, Runnable body) {
    return array(count, block(body));
  }

  /**
   * {@return {@code [count] reader}, a reader of an array}
   *
   * @param <K> the kind of its elements
   * @param count the number of elements
   * @param element reads one element
   */
  public static <K extends ValueKind> Reader<K> array(long count, Reader<K> element) {
    return array(Terms.literal(count), element);
  }

  /**
   * {@return {@code [count] { ... }}, a reader of an array of records}
   *
   * @param count the number of records
   * @param body makes the statements of the block, which run when a statement uses the reader
   */
  public static Reader<ValueKind.Record> array(long count, Runnable body) {
    return array(count, block(body));
  }

  /**
   * {@return {@code [count as i] reader}, a reader of an array whose elements use their index}
   *
   * @param <K> the kind of its elements
   * @param count the number of elements
   * @param element makes the reader of an element from its index, which counts from 0
   */
  public static <K extends ValueKind> Reader<K> array(
      IntOperand count, Function<IntExpr, Reader<K>> element) {
    return counted(count, null, element);
  }

  /**
   * {@return {@code [count as i] reader}, a reader of an array whose elements use their index}
   *
   * @param <K> the kind of its elements
   * @param count the number of elements
   * @param element makes the reader of an element from its index, which counts from 0
   */
  public static <K extends ValueKind> Reader<K> array(
      long count, Function<IntExpr, Reader<K>> element) {
    return counted(Terms.literal(count), null, element);
  }

  /**
   * {@return {@code [count as index] reader}, a reader of an array whose elements use their index
   * by a chosen name}
   *
   * @param <K> the kind of its elements
   * @param count the number of elements
   * @param index the name of the index
   * @param element makes the reader of an element from its index, which counts from 0
   */
  public static <K extends ValueKind> Reader<K> array(
      IntOperand count, String index, Function<IntExpr, Reader<K>> element) {
    Names.check(index);
    return counted(count, index, element);
  }

  /** The reader of a counted array, whose index gets a name of its own if it has none. */
  private static <K extends ValueKind> Reader<K> counted(
      IntOperand count, @Nullable String name, Function<IntExpr, Reader<K>> element) {
    List<Op> ops = Terms.ops(count);
    return new Reader<>((block, place, site) -> {
      Block inner = block.inner();
      Definition definition = inner.define(name, Meaning.INDEX, site, null);
      List<Op> index = List.of(new Op.Local(definition));
      block.text("[");
      block.expression(ops, Level.ANY, site);
      block.text(" as ");
      inner.expression(index, Level.ANY, site);
      block.text("] ");
      element.apply(new Terms.IntTerm(index)).body.write(inner, place, site);
    });
  }

  /**
   * {@return {@code [range] reader}, a reader of an array up to the end of the line, whose length
   * is in a range}
   *
   * @param <K> the kind of its elements
   * @param length the range of its length
   * @param element reads one element
   */
  public static <K extends ValueKind> Reader<K> array(IntRange length, Reader<K> element) {
    return new Reader<>((block, place, site) -> {
      block.text("[");
      length.body.write(block, place, site);
      block.text("] ");
      element.body.write(block, place, site);
    });
  }

  /**
   * {@return {@code [range] { ... }}, a reader of an array of records up to the end of the line,
   * whose length is in a range}
   *
   * @param length the range of its length
   * @param body makes the statements of the block, which run when a statement uses the reader
   */
  public static Reader<ValueKind.Record> array(IntRange length, Runnable body) {
    return array(length, block(body));
  }

  /**
   * {@return {@code [] reader}, a reader of an array up to the end of the line or of the input}
   *
   * @param <K> the kind of its elements
   * @param element reads one element
   */
  public static <K extends ValueKind> Reader<K> openArray(Reader<K> element) {
    return prefixed("[] ", element);
  }

  /**
   * {@return {@code [] { ... }}, a reader of an array of records up to the end of the line or of
   * the input}
   *
   * @param body makes the statements of the block, which run when a statement uses the reader
   */
  public static Reader<ValueKind.Record> openArray(Runnable body) {
    return openArray(block(body));
  }

  /**
   * {@return {@code [until blank] reader}, a reader of an array up to a blank line}
   *
   * @param <K> the kind of its elements
   * @param element reads one element
   */
  public static <K extends ValueKind> Reader<K> arrayUntilBlank(Reader<K> element) {
    return prefixed("[until blank] ", element);
  }

  /**
   * {@return {@code [until blank] { ... }}, a reader of an array of records up to a blank line}
   *
   * @param body makes the statements of the block, which run when a statement uses the reader
   */
  public static Reader<ValueKind.Record> arrayUntilBlank(Runnable body) {
    return arrayUntilBlank(block(body));
  }

  /**
   * {@return {@code [until blank or eof] reader}, a reader of an array up to a blank line or the
   * end of the input}
   *
   * @param <K> the kind of its elements
   * @param element reads one element
   */
  public static <K extends ValueKind> Reader<K> arrayUntilBlankOrEof(Reader<K> element) {
    return prefixed("[until blank or eof] ", element);
  }

  /**
   * {@return {@code [until blank or eof] { ... }}, a reader of an array of records up to a blank
   * line or the end of the input}
   *
   * @param body makes the statements of the block, which run when a statement uses the reader
   */
  public static Reader<ValueKind.Record> arrayUntilBlankOrEof(Runnable body) {
    return arrayUntilBlankOrEof(block(body));
  }

  /**
   * {@return {@code [until end] reader}, a reader of an array up to a token, which it reads too}
   *
   * @param <K> the kind of its elements
   * @param end the token
   * @param element reads one element
   */
  public static <K extends ValueKind> Reader<K> arrayUntil(String end, Reader<K> element) {
    return prefixed("[until " + Names.quoted(end) + "] ", element);
  }

  /**
   * {@return {@code [until end] reader}, a reader of an array up to a number, which it reads too}
   *
   * @param <K> the kind of its elements
   * @param end the number
   * @param element reads one element
   */
  public static <K extends ValueKind> Reader<K> arrayUntil(long end, Reader<K> element) {
    return prefixed("[until " + end + "] ", element);
  }

  /**
   * {@return {@code [until end] reader}, a reader of an array up to a number, which it reads too}
   *
   * @param <K> the kind of its elements
   * @param end the number
   * @param element reads one element
   */
  public static <K extends ValueKind> Reader<K> arrayUntil(BigInteger end, Reader<K> element) {
    return prefixed("[until " + end + "n] ", element);
  }

  private static <K extends ValueKind> Reader<K> prefixed(String prefix, Reader<K> element) {
    return new Reader<>((block, place, site) -> {
      block.text(prefix);
      element.body.write(block, place, site);
    });
  }

  /**
   * {@return {@code keyed count by id from base line { ... }}, a reader of an array of records,
   * each on a line that gives its position}
   *
   * @param count the number of records
   * @param id the field of the record that gives its position
   * @param base the position of the first record
   * @param body makes the statements of the block
   */
  public static Reader<ValueKind.Record> keyed(
      IntOperand count, IntField<?> id, long base, Runnable body) {
    List<Op> ops = Terms.ops(count);
    Handle position = handle(id);
    return new Reader<>((block, place, site) -> {
      Block opened = block.record(place);
      block.text("keyed ");
      block.expression(ops, Level.ATOM, site);
      block.text(" by " + opened.fieldName(position, site) + " from " + base + " line ");
      nested(block, opened, body);
    });
  }

  /**
   * {@return {@code keyed count by id from base line { ... }}, a reader of a fixed number of
   * records, each on a line that gives its position}
   *
   * @param count the number of records
   * @param id the field of the record that gives its position
   * @param base the position of the first record
   * @param body makes the statements of the block
   */
  public static Reader<ValueKind.Record> keyed(
      long count, IntField<?> id, long base, Runnable body) {
    return keyed(Terms.literal(count), id, base, body);
  }

  /**
   * {@return {@code matrix[rows, columns] cell}, a reader of a matrix}
   *
   * @param <M> the kind of the matrix
   * @param <C> the kind of its cells
   * @param rows the number of rows
   * @param columns the number of columns
   * @param cell reads one cell
   */
  public static <M extends ValueKind, C extends ValueKind.Cell<M>> MatrixReader<M> matrix(
      IntOperand rows, IntOperand columns, Scalar<C> cell) {
    List<Op> height = Terms.ops(rows);
    List<Op> width = Terms.ops(columns);
    return new MatrixReader<>((block, place, site) -> {
      block.text("matrix[");
      block.expression(height, Level.ANY, site);
      block.text(", ");
      block.expression(width, Level.ANY, site);
      block.text("] ");
      cell.body.write(block, place, site);
    });
  }

  /**
   * {@return {@code matrix[rows, columns] cell}, a reader of a matrix of a fixed size}
   *
   * @param <M> the kind of the matrix
   * @param <C> the kind of its cells
   * @param rows the number of rows
   * @param columns the number of columns
   * @param cell reads one cell
   */
  public static <M extends ValueKind, C extends ValueKind.Cell<M>> MatrixReader<M> matrix(
      long rows, long columns, Scalar<C> cell) {
    return matrix(Terms.literal(rows), Terms.literal(columns), cell);
  }

  // ---------------------------------------------------------------------------------------------
  // Expressions
  // ---------------------------------------------------------------------------------------------

  /**
   * {@return a literal}
   *
   * @param value the value
   */
  public static IntExpr lit(long value) {
    return Terms.literal(value);
  }

  /**
   * {@return a literal of any size, such as {@code 5n}}
   *
   * @param value the value
   */
  public static BigIntExpr lit(BigInteger value) {
    return Terms.literal(value);
  }

  /**
   * {@return a literal}
   *
   * @param value the value, which must be finite
   */
  public static FloatExpr lit(double value) {
    return Terms.literal(value);
  }

  /**
   * {@return a literal}
   *
   * @param value the value
   */
  public static StringExpr lit(String value) {
    return Terms.literal(value);
  }

  /**
   * {@return a literal}
   *
   * @param value the value
   */
  public static BoolExpr lit(boolean value) {
    return Terms.literal(value);
  }

  /**
   * {@return a constant of a library, such as {@code Gecode.max_int}}
   *
   * @param library the name of the library
   * @param constant the name of the constant
   */
  public static DynExpr library(String library, String constant) {
    Names.check(library);
    Names.check(constant);
    return new Terms.DynTerm(List.of(new Op.Name(library + "." + constant)));
  }

  /**
   * {@return whatever a path names where it is used, which only the language checks}
   *
   * @param path a name, or several with points between them
   */
  public static DynExpr name(String path) {
    return new Terms.DynTerm(List.of(new Op.Name(String.join(".", Names.path(path)))));
  }

  /**
   * {@return {@code size(xs)}, the number of elements of an array}
   *
   * @param array the array
   */
  public static IntExpr size(Expr<?> array) {
    return new Terms.IntTerm(Terms.called("size", array));
  }

  /**
   * {@return {@code distinct(xs)}, whether no two elements of an array are equal}
   *
   * @param array the array
   */
  public static BoolExpr distinct(Expr<?> array) {
    return new Terms.BoolTerm(Terms.called("distinct", array));
  }

  /**
   * {@return {@code present(x)}, whether an optional value was read}
   *
   * @param value the value
   */
  public static BoolExpr present(Expr<?> value) {
    return new Terms.BoolTerm(Terms.called("present", value));
  }

  /**
   * {@return {@code sum(xs)}, the sum of an array}
   *
   * @param <S> the type of its elements
   * @param array the array
   */
  public static <S> S sum(NumericExpr<S> array) {
    return Terms.call("sum", array);
  }

  /**
   * {@return {@code min(xs)}, the least element of an array}
   *
   * @param <S> the type of its elements
   * @param array the array
   */
  public static <S> S min(NumericExpr<S> array) {
    return Terms.call("min", array);
  }

  /**
   * {@return {@code max(xs)}, the greatest element of an array}
   *
   * @param <S> the type of its elements
   * @param array the array
   */
  public static <S> S max(NumericExpr<S> array) {
    return Terms.call("max", array);
  }

  /**
   * {@return {@code flatten(xs)}, the elements of all arrays of an array}
   *
   * @param <S> the type of its elements
   * @param arrays the array of arrays, or a matrix
   */
  public static <S> S flatten(Expr<S> arrays) {
    return Terms.call("flatten", arrays);
  }

  /**
   * {@return {@code floor(x)}, the greatest integer that is at most a float}
   *
   * @param value the float
   */
  public static IntExpr floor(FloatOperand value) {
    return new Terms.IntTerm(Terms.called("floor", value));
  }

  /**
   * {@return {@code ceil(x)}, the least integer that is at least a float}
   *
   * @param value the float
   */
  public static IntExpr ceil(FloatOperand value) {
    return new Terms.IntTerm(Terms.called("ceil", value));
  }

  /**
   * {@return {@code round(x)}, the integer nearest to a float}
   *
   * @param value the float
   */
  public static IntExpr round(FloatOperand value) {
    return new Terms.IntTerm(Terms.called("round", value));
  }

  /**
   * Begins a comprehension: {@code over(xs).all(x -> x.gt(0))} is {@code all(x in xs: x > 0)}.
   *
   * @param <S> the type of the elements
   * @param array the array
   * @return the comprehension, which {@code all}, {@code any} or {@code sum} finishes
   */
  public static <S> Over<S> over(Expr<S> array) {
    return new Over<>(array, null, null);
  }
}
