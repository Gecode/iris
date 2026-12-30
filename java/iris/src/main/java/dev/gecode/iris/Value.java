package dev.gecode.iris;

import dev.gecode.iris.internal.prepare.Shape;
import dev.gecode.iris.internal.prepare.Type;
import dev.gecode.iris.internal.read.Storage;
import dev.gecode.iris.internal.read.Work;
import java.math.BigInteger;
import java.util.Iterator;
import java.util.List;
import java.util.NoSuchElementException;
import java.util.Objects;
import java.util.function.IntFunction;

/**
 * A value of read data: an int, a big integer, a float, a bool, a string, a record, a variant, an
 * array, a matrix, or an absent value.
 *
 * <p>Records, variants, arrays and matrices are views of the columns of the {@link Data} they come
 * from. They copy nothing and keep only that data alive, and like it they are immutable, so threads
 * can share them. {@link ArrayValue#project} and {@link RecordValue#project} select a field through
 * arrays without copying, as {@code jobs.steps.duration} does in a reader spec.
 */
public sealed interface Value
    permits Value.IntValue,
        Value.BigIntValue,
        Value.FloatValue,
        Value.BoolValue,
        Value.StringValue,
        Value.RecordValue,
        Value.VariantValue,
        Value.ArrayValue,
        Value.MatrixValue,
        Value.AbsentValue {
  /** {@return the schema of the value} */
  Schema schema();

  /**
   * A signed 64-bit integer.
   *
   * <p>An exact decimal reader gives the number of units of the last decimal place: {@code decimal
   * places 1} reads 36.6 as 366. The schema of the field or element tells the number of places,
   * which the integer itself does not keep.
   *
   * @param value the integer
   */
  record IntValue(long value) implements Value {
    @Override
    public Schema schema() {
      return Schema.IntSchema.INSTANCE;
    }

    @Override
    public String toString() {
      return Long.toString(value);
    }
  }

  /**
   * An integer of any size.
   *
   * @param value the integer
   */
  record BigIntValue(BigInteger value) implements Value {
    /** Checks the integer. */
    public BigIntValue {
      Objects.requireNonNull(value);
    }

    @Override
    public Schema schema() {
      return Schema.BigIntSchema.INSTANCE;
    }

    @Override
    public String toString() {
      return value.toString();
    }
  }

  /**
   * A finite binary64 number.
   *
   * @param value the number
   */
  record FloatValue(double value) implements Value {
    /** Checks that the number is finite. */
    public FloatValue {
      if (!Double.isFinite(value)) {
        throw new IllegalArgumentException("not finite: " + value);
      }
    }

    @Override
    public Schema schema() {
      return Schema.FloatSchema.INSTANCE;
    }

    @Override
    public String toString() {
      StringBuilder out = new StringBuilder();
      Json.number(out, value);
      return out.toString();
    }
  }

  /**
   * A boolean.
   *
   * @param value the boolean
   */
  record BoolValue(boolean value) implements Value {
    @Override
    public Schema schema() {
      return Schema.BoolSchema.INSTANCE;
    }

    @Override
    public String toString() {
      return Boolean.toString(value);
    }
  }

  /**
   * A string of Unicode scalar values.
   *
   * @param value the string
   */
  record StringValue(String value) implements Value {
    /** Checks the string. */
    public StringValue {
      Objects.requireNonNull(value);
    }

    @Override
    public Schema schema() {
      return Schema.StringSchema.INSTANCE;
    }

    @Override
    public String toString() {
      return value;
    }
  }

  /**
   * The absence of an optional value, such as a section that does not occur.
   *
   * @param schema the optional schema
   */
  record AbsentValue(Schema.OptionalSchema schema) implements Value {
    /** Checks the schema. */
    public AbsentValue {
      Objects.requireNonNull(schema);
    }

    @Override
    public String toString() {
      return "null";
    }
  }

  /** Returns the view of the value of {@code shape} at {@code row}. */
  private static Value view(Storage storage, Shape shape, int row) {
    return switch (shape) {
      case Shape.ScalarShape scalar -> {
        long value = storage.value(scalar.column(), row);
        yield switch (scalar.type()) {
          case INT -> new IntValue(value);
          case BIGINT -> new BigIntValue(storage.big(value));
          case FLOAT -> new FloatValue(Double.longBitsToDouble(value));
          case BOOL -> new BoolValue(value != 0);
          case STRING -> new StringValue(storage.string(value));
        };
      }
      case Shape.RecordShape record -> new RecordValue(storage, record, row);
      case Shape.VariantShape variant -> new VariantValue(storage, variant, row);
      case Shape.ArrayShape array -> new ArrayValue(storage, array, row);
      case Shape.MatrixShape matrix -> new MatrixValue(storage, matrix, row);
      case Shape.IndexedShape indexed -> {
        long at = storage.value(indexed.index(), row);
        yield at < 0
            ? new AbsentValue((Schema.OptionalSchema) indexed.schema())
            : view(storage, indexed.element(), (int) at);
      }
      case Shape.ChosenShape chosen -> {
        long entry = storage.value(chosen.index(), row);
        Shape arm = chosen.arms().get(Shape.ChosenShape.arm(entry));
        yield arm instanceof Shape.MissingShape
            ? new AbsentValue((Schema.OptionalSchema) chosen.schema())
            : view(storage, arm, (int) entry);
      }
      case Shape.MissingShape missing -> throw new IllegalStateException("not stored: " + missing);
      case Shape.FlatShape flat -> throw new IllegalStateException("not stored: " + flat);
    };
  }

  /** Returns the shape of {@code names} selected in turn from {@code shape}. */
  private static Shape select(Shape shape, String... names) {
    Shape selected = shape;
    for (String name : names) {
      Shape next = selected.select(name);
      if (next == null) {
        throw new IllegalArgumentException(
            "no field '" + name + "' in " + selected.schema().toJson());
      }
      if (!Shape.agrees(next)) {
        throw new IllegalArgumentException(
            "the arms give '" + name + "' different types in " + selected.schema().toJson());
      }
      selected = next;
    }
    return selected;
  }

  /** A record: named fields in the order the reader spec declares them. */
  final class RecordValue implements Value {
    private final Storage storage;
    private final Shape.RecordShape shape;
    private final int row;

    RecordValue(Storage storage, Shape.RecordShape shape, int row) {
      this.storage = storage;
      this.shape = shape;
      this.row = row;
    }

    @Override
    public Schema.RecordSchema schema() {
      return shape.schema();
    }

    /** {@return the field names in order} */
    public List<String> names() {
      return shape.names();
    }

    /**
     * Returns the value of field {@code name}.
     *
     * @param name the field name
     * @return the value, an {@link AbsentValue} if it is absent
     * @throws IllegalArgumentException if the record has no such field
     */
    public Value get(String name) {
      return view(storage, select(shape, name), row);
    }

    /** Returns the value of field {@code index}, in the order of {@link #names}. */
    Value field(int index) {
      return view(storage, shape.fields().get(index), row);
    }

    /**
     * Returns whether field {@code name} has a value.
     *
     * @param name the field name
     * @return whether the value is present
     * @throws IllegalArgumentException if the record has no such field
     */
    public boolean isPresent(String name) {
      return !(get(name) instanceof AbsentValue);
    }

    /**
     * Returns the int of field {@code name}.
     *
     * @param name the field name
     * @return the int
     * @throws IllegalArgumentException if the record has no such field
     * @throws IllegalStateException if the field is not an int, or is absent
     */
    public long getLong(String name) {
      return asInt(get(name), name).value();
    }

    /**
     * Returns the int of field {@code name} as a Java {@code int}.
     *
     * @param name the field name
     * @return the int
     * @throws IllegalArgumentException if the record has no such field
     * @throws IllegalStateException if the field is not an int, or is absent
     * @throws NarrowingException if the int does not fit
     */
    public int getInt(String name) {
      long value = getLong(name);
      return (int) value == value ? (int) value : misfit(storage, select(shape, name), row);
    }

    /**
     * Returns the big integer of field {@code name}.
     *
     * @param name the field name
     * @return the integer
     * @throws IllegalArgumentException if the record has no such field
     * @throws IllegalStateException if the field is not a bigint, or is absent
     */
    public BigInteger getBigInteger(String name) {
      return asBigInt(get(name), name).value();
    }

    /**
     * Returns the float of field {@code name}.
     *
     * @param name the field name
     * @return the float
     * @throws IllegalArgumentException if the record has no such field
     * @throws IllegalStateException if the field is not a float, or is absent
     */
    public double getDouble(String name) {
      return asFloat(get(name), name).value();
    }

    /**
     * Returns the bool of field {@code name}.
     *
     * @param name the field name
     * @return the bool
     * @throws IllegalArgumentException if the record has no such field
     * @throws IllegalStateException if the field is not a bool, or is absent
     */
    public boolean getBoolean(String name) {
      return asBool(get(name), name).value();
    }

    /**
     * Returns the string of field {@code name}.
     *
     * @param name the field name
     * @return the string
     * @throws IllegalArgumentException if the record has no such field
     * @throws IllegalStateException if the field is not a string, or is absent
     */
    public String getString(String name) {
      return asString(get(name), name).value();
    }

    /**
     * Returns the record of field {@code name}.
     *
     * @param name the field name
     * @return the record
     * @throws IllegalArgumentException if the record has no such field
     * @throws IllegalStateException if the field is not a record, or is absent
     */
    public RecordValue getRecord(String name) {
      return asRecord(get(name), name);
    }

    /**
     * Returns the variant of field {@code name}.
     *
     * @param name the field name
     * @return the variant
     * @throws IllegalArgumentException if the record has no such field
     * @throws IllegalStateException if the field is not a variant, or is absent
     */
    public VariantValue getVariant(String name) {
      return asVariant(get(name), name);
    }

    /**
     * Returns the array of field {@code name}.
     *
     * @param name the field name
     * @return the array
     * @throws IllegalArgumentException if the record has no such field
     * @throws IllegalStateException if the field is not an array, or is absent
     */
    public ArrayValue getArray(String name) {
      return asArray(get(name), name);
    }

    /**
     * Returns the matrix of field {@code name}.
     *
     * @param name the field name
     * @return the matrix
     * @throws IllegalArgumentException if the record has no such field
     * @throws IllegalStateException if the field is not a matrix, or is absent
     */
    public MatrixValue getMatrix(String name) {
      return asMatrix(get(name), name);
    }

    /**
     * Selects a path of fields from this record, projecting each through arrays, as {@code
     * project("jobs", "steps", "duration")} gives the durations of each job's steps.
     *
     * @param names the field names, in order
     * @return the selected value, which shares this record's columns
     * @throws IllegalArgumentException if a name selects no field
     */
    public Value project(String... names) {
      return view(storage, select(shape, names), row);
    }

    @Override
    public String toString() {
      return Data.json(this);
    }
  }

  /**
   * The record of one of several tagged arms, as a choice reads it.
   *
   * <p>A program tells the arms apart by {@link #tag()}, whose value is one of the tags of {@link
   * #schema()}, and reads the fields of that arm from {@link #record()}.
   */
  final class VariantValue implements Value {
    private final Storage storage;
    private final Shape.VariantShape shape;
    private final int row;

    VariantValue(Storage storage, Shape.VariantShape shape, int row) {
      this.storage = storage;
      this.shape = shape;
      this.row = row;
    }

    @Override
    public Schema.VariantSchema schema() {
      return shape.schema();
    }

    private long entry() {
      return storage.value(shape.index(), row);
    }

    private Shape.ArmShape arm() {
      return shape.arms().get(Shape.ChosenShape.arm(entry()));
    }

    /** {@return the tag of the arm} */
    public String tag() {
      return arm().tag();
    }

    /** {@return the record of the arm} */
    public RecordValue record() {
      return new RecordValue(storage, arm().record(), (int) entry());
    }

    @Override
    public String toString() {
      return Data.json(this);
    }
  }

  /** An array of values of one schema. */
  final class ArrayValue implements Value, Iterable<Value> {
    private final Storage storage;
    private final Shape.ArrayShape shape;
    private final int row;

    ArrayValue(Storage storage, Shape.ArrayShape shape, int row) {
      this.storage = storage;
      this.shape = shape;
      this.row = row;
    }

    @Override
    public Schema.ArraySchema schema() {
      return (Schema.ArraySchema) shape.schema();
    }

    private int start() {
      return storage.offset(shape.offsets(), row);
    }

    /** {@return the number of elements} */
    public int size() {
      return storage.offset(shape.offsets(), row + 1) - start();
    }

    /** {@return whether each element is an int that is present} */
    boolean hasInts() {
      return shape.element() instanceof Shape.ScalarShape scalar
          && scalar.type() == Type.Scalar.INT;
    }

    /**
     * Appends the ints of an array that {@linkplain #hasInts() has them}, with {@code separator}
     * between them, each for {@code units} of {@code work}.
     */
    void join(StringBuilder out, String separator, int units, Work work) {
      int column = ((Shape.ScalarShape) shape.element()).column();
      int start = start();
      int end = start + size();
      for (int at = start; at < end; at++) {
        work.charge(units);
        if (at > start) {
          out.append(separator);
        }
        out.append(storage.value(column, at));
      }
    }

    private int elementRow(int index) {
      if (index < 0 || index >= size()) {
        throw new IndexOutOfBoundsException("index " + index + " of an array of " + size());
      }
      return start() + index;
    }

    /** Returns element {@code index}, which must be of {@code kind}, described as {@code what}. */
    private <V extends Value> V element(Class<V> kind, int index, String what) {
      Value value = get(index);
      if (kind.isInstance(value)) {
        return kind.cast(value);
      }
      throw mismatch(value, "[" + index + "]", what);
    }

    /**
     * Returns element {@code index}.
     *
     * @param index the zero-based index
     * @return the element, an {@link AbsentValue} if it is absent
     * @throws IndexOutOfBoundsException if there is no such element
     */
    public Value get(int index) {
      return view(storage, shape.element(), elementRow(index));
    }

    /**
     * Returns whether element {@code index} has a value.
     *
     * @param index the zero-based index
     * @return whether the element is present
     * @throws IndexOutOfBoundsException if there is no such element
     */
    public boolean isPresent(int index) {
      return !(get(index) instanceof AbsentValue);
    }

    /**
     * Returns int element {@code index}.
     *
     * @param index the zero-based index
     * @return the int
     * @throws IndexOutOfBoundsException if there is no such element
     * @throws IllegalStateException if the elements are not ints, or one is absent
     */
    public long getLong(int index) {
      return element(IntValue.class, index, "an int").value();
    }

    /**
     * Returns int element {@code index} as a Java {@code int}.
     *
     * @param index the zero-based index
     * @return the int
     * @throws IndexOutOfBoundsException if there is no such element
     * @throws IllegalStateException if the elements are not ints, or one is absent
     * @throws NarrowingException if the int does not fit
     */
    public int getInt(int index) {
      long value = getLong(index);
      return (int) value == value
          ? (int) value
          : misfit(storage, shape.element(), elementRow(index));
    }

    /**
     * Returns big integer element {@code index}.
     *
     * @param index the zero-based index
     * @return the integer
     * @throws IndexOutOfBoundsException if there is no such element
     * @throws IllegalStateException if the elements are not bigints, or one is absent
     */
    public BigInteger getBigInteger(int index) {
      return element(BigIntValue.class, index, "a bigint").value();
    }

    /**
     * Returns float element {@code index}.
     *
     * @param index the zero-based index
     * @return the float
     * @throws IndexOutOfBoundsException if there is no such element
     * @throws IllegalStateException if the elements are not floats, or one is absent
     */
    public double getDouble(int index) {
      return element(FloatValue.class, index, "a float").value();
    }

    /**
     * Returns the bool element at {@code index}.
     *
     * @param index the zero-based index
     * @return the bool
     * @throws IndexOutOfBoundsException if the index is outside the array
     * @throws IllegalStateException if the elements are not bools, or one is absent
     */
    public boolean getBoolean(int index) {
      return element(BoolValue.class, index, "a bool").value();
    }

    /**
     * Returns the string element at {@code index}.
     *
     * @param index the zero-based index
     * @return the string
     * @throws IndexOutOfBoundsException if the index is outside the array
     * @throws IllegalStateException if the elements are not strings, or one is absent
     */
    public String getString(int index) {
      return element(StringValue.class, index, "a string").value();
    }

    /**
     * Returns record element {@code index}.
     *
     * @param index the zero-based index
     * @return the record
     * @throws IndexOutOfBoundsException if there is no such element
     * @throws IllegalStateException if the elements are not records, or one is absent
     */
    public RecordValue getRecord(int index) {
      return element(RecordValue.class, index, "a record");
    }

    /**
     * Returns variant element {@code index}.
     *
     * @param index the zero-based index
     * @return the variant
     * @throws IndexOutOfBoundsException if there is no such element
     * @throws IllegalStateException if the elements are not variants, or one is absent
     */
    public VariantValue getVariant(int index) {
      return element(VariantValue.class, index, "a variant");
    }

    /**
     * Returns array element {@code index}.
     *
     * @param index the zero-based index
     * @return the array
     * @throws IndexOutOfBoundsException if there is no such element
     * @throws IllegalStateException if the elements are not arrays, or one is absent
     */
    public ArrayValue getArray(int index) {
      return element(ArrayValue.class, index, "an array");
    }

    /**
     * Returns matrix element {@code index}.
     *
     * @param index the zero-based index
     * @return the matrix
     * @throws IndexOutOfBoundsException if there is no such element
     * @throws IllegalStateException if the elements are not matrices, or one is absent
     */
    public MatrixValue getMatrix(int index) {
      return element(MatrixValue.class, index, "a matrix");
    }

    /**
     * Copies the elements of an array of ints.
     *
     * @return the ints in order
     * @throws IllegalStateException if the elements are not ints, or one is absent
     */
    public long[] toLongArray() {
      return ints(storage, shape.element(), start(), size());
    }

    /**
     * Copies the elements of an array of ints, each as a Java {@code int}.
     *
     * @return the ints in order
     * @throws IllegalStateException if the elements are not ints, or one is absent
     * @throws NarrowingException for the first int that does not fit
     */
    public int[] toIntArray() {
      return narrowInts(storage, shape.element(), start(), size());
    }

    /**
     * Copies the elements of an array of big integers.
     *
     * @return the integers in order
     * @throws IllegalStateException if the elements are not bigints, or one is absent
     */
    public BigInteger[] toBigIntegerArray() {
      return bigs(storage, shape.element(), start(), size());
    }

    /**
     * Copies the elements of an array of floats.
     *
     * @return the floats in order
     * @throws IllegalStateException if the elements are not floats, or one is absent
     */
    public double[] toDoubleArray() {
      return floats(storage, shape.element(), start(), size());
    }

    /**
     * Selects a path of fields from each element, projecting through nested arrays, as {@code
     * jobs.project("steps", "duration")} gives the durations of each job's steps. The result keeps
     * this array's elements and their order, empty ones included.
     *
     * @param names the field names, in order
     * @return the projection, which shares this array's columns
     * @throws IllegalArgumentException if a name selects no field
     */
    public ArrayValue project(String... names) {
      return new ArrayValue(storage, (Shape.ArrayShape) select(shape, names), row);
    }

    @Override
    public Iterator<Value> iterator() {
      return elements(size(), this::get);
    }

    @Override
    public String toString() {
      return Data.json(this);
    }
  }

  /**
   * A matrix of numbers. It keeps its number of columns even without rows, and is no array of
   * arrays: its rows have one length and its cells follow each other row by row.
   */
  final class MatrixValue implements Value, Iterable<ArrayValue> {
    private final Storage storage;
    private final Shape.MatrixShape shape;
    private final int row;

    MatrixValue(Storage storage, Shape.MatrixShape shape, int row) {
      this.storage = storage;
      this.shape = shape;
      this.row = row;
    }

    @Override
    public Schema.MatrixSchema schema() {
      return shape.schema();
    }

    private int firstRow() {
      return storage.offset(shape.offsets(), row);
    }

    private int firstCell() {
      return storage.offset(shape.element().offsets(), firstRow());
    }

    private int cells() {
      return storage.offset(shape.element().offsets(), firstRow() + rows()) - firstCell();
    }

    /** {@return the number of rows} */
    public int rows() {
      return storage.offset(shape.offsets(), row + 1) - firstRow();
    }

    /**
     * Returns the number of columns.
     *
     * @return the number of columns, which exceeds an int only in a matrix without rows
     */
    public long columns() {
      return storage.value(shape.columns(), row);
    }

    /**
     * Returns row {@code index}, a view of this matrix.
     *
     * @param index the zero-based index
     * @return the row
     * @throws IndexOutOfBoundsException if there is no such row
     */
    public ArrayValue row(int index) {
      return new ArrayValue(
          storage, shape.element(), firstRow() + Objects.checkIndex(index, rows()));
    }

    /**
     * Returns the int cell in row {@code row} and column {@code column}.
     *
     * @param row the zero-based row
     * @param column the zero-based column
     * @return the int
     * @throws IndexOutOfBoundsException if there is no such cell
     * @throws IllegalStateException if the cells are not ints
     */
    public long getLong(int row, int column) {
      return row(row).getLong(column);
    }

    /**
     * Returns the int cell in row {@code row} and column {@code column} as a Java {@code int}.
     *
     * @param row the zero-based row
     * @param column the zero-based column
     * @return the int
     * @throws IndexOutOfBoundsException if there is no such cell
     * @throws IllegalStateException if the cells are not ints
     * @throws NarrowingException if the int does not fit
     */
    public int getInt(int row, int column) {
      return row(row).getInt(column);
    }

    /**
     * Returns the big integer cell in row {@code row} and column {@code column}.
     *
     * @param row the zero-based row
     * @param column the zero-based column
     * @return the integer
     * @throws IndexOutOfBoundsException if there is no such cell
     * @throws IllegalStateException if the cells are not bigints
     */
    public BigInteger getBigInteger(int row, int column) {
      return row(row).getBigInteger(column);
    }

    /**
     * Returns the float cell in row {@code row} and column {@code column}.
     *
     * @param row the zero-based row
     * @param column the zero-based column
     * @return the float
     * @throws IndexOutOfBoundsException if there is no such cell
     * @throws IllegalStateException if the cells are not floats
     */
    public double getDouble(int row, int column) {
      return row(row).getDouble(column);
    }

    /**
     * Copies the cells of a matrix of ints, row by row.
     *
     * @return the ints, {@code rows() * columns()} of them
     * @throws IllegalStateException if the cells are not ints
     */
    public long[] toLongArray() {
      return ints(storage, shape.element().element(), firstCell(), cells());
    }

    /**
     * Copies the cells of a matrix of ints, row by row, each as a Java {@code int}.
     *
     * @return the ints, {@code rows() * columns()} of them
     * @throws IllegalStateException if the cells are not ints
     * @throws NarrowingException for the first int that does not fit
     */
    public int[] toIntArray() {
      return narrowInts(storage, shape.element().element(), firstCell(), cells());
    }

    /**
     * Copies the cells of a matrix of big integers, row by row.
     *
     * @return the integers, {@code rows() * columns()} of them
     * @throws IllegalStateException if the cells are not bigints
     */
    public BigInteger[] toBigIntegerArray() {
      return bigs(storage, shape.element().element(), firstCell(), cells());
    }

    /**
     * Copies the cells of a matrix of floats, row by row.
     *
     * @return the floats, {@code rows() * columns()} of them
     * @throws IllegalStateException if the cells are not floats
     */
    public double[] toDoubleArray() {
      return floats(storage, shape.element().element(), firstCell(), cells());
    }

    @Override
    public Iterator<ArrayValue> iterator() {
      return elements(rows(), this::row);
    }

    @Override
    public String toString() {
      return Data.json(this);
    }
  }

  /** Copies {@code size} ints of {@code shape} from row {@code start}. */
  private static long[] ints(Storage storage, Shape shape, int start, int size) {
    requireElements(shape, Type.Scalar.INT);
    long[] ints = new long[size];
    for (int k = 0; k < size; k++) {
      ints[k] = scalar(storage, shape, start + k);
    }
    return ints;
  }

  /** Copies {@code size} ints of {@code shape} from row {@code start}, each as an {@code int}. */
  private static int[] narrowInts(Storage storage, Shape shape, int start, int size) {
    requireElements(shape, Type.Scalar.INT);
    int[] ints = new int[size];
    for (int k = 0; k < size; k++) {
      long value = scalar(storage, shape, start + k);
      ints[k] = (int) value == value ? (int) value : misfit(storage, shape, start + k);
    }
    return ints;
  }

  /** Throws for the int of {@code shape} at {@code row}, which does not fit an {@code int}. */
  private static int misfit(Storage storage, Shape shape, int row) {
    return switch (shape) {
      case Shape.ScalarShape scalar ->
          throw new NarrowingException(
              Locator.path(storage, scalar.column(), row), storage.value(scalar.column(), row));
      case Shape.IndexedShape indexed ->
          misfit(storage, indexed.element(), (int) storage.value(indexed.index(), row));
      case Shape.ChosenShape chosen -> {
        long entry = storage.value(chosen.index(), row);
        yield misfit(storage, chosen.arms().get(Shape.ChosenShape.arm(entry)), (int) entry);
      }
      default -> throw new IllegalStateException("no scalar: " + shape);
    };
  }

  /** Copies {@code size} big integers of {@code shape} from row {@code start}. */
  private static BigInteger[] bigs(Storage storage, Shape shape, int start, int size) {
    requireElements(shape, Type.Scalar.BIGINT);
    BigInteger[] bigs = new BigInteger[size];
    for (int k = 0; k < size; k++) {
      bigs[k] = storage.big(scalar(storage, shape, start + k));
    }
    return bigs;
  }

  /** Copies {@code size} floats of {@code shape} from row {@code start}. */
  private static double[] floats(Storage storage, Shape shape, int start, int size) {
    requireElements(shape, Type.Scalar.FLOAT);
    double[] floats = new double[size];
    for (int k = 0; k < size; k++) {
      floats[k] = Double.longBitsToDouble(scalar(storage, shape, start + k));
    }
    return floats;
  }

  private static void requireElements(Shape shape, Type.Scalar type) {
    if (shape.optional() || shape.scalar() != type) {
      throw new IllegalStateException("the elements are " + shape.schema().toJson());
    }
  }

  /** Returns the stored form of the present scalar of {@code shape} at {@code row}. */
  private static long scalar(Storage storage, Shape shape, int row) {
    return switch (shape) {
      case Shape.ScalarShape scalar -> storage.value(scalar.column(), row);
      case Shape.IndexedShape indexed ->
          scalar(storage, indexed.element(), (int) storage.value(indexed.index(), row));
      case Shape.ChosenShape chosen -> {
        long entry = storage.value(chosen.index(), row);
        yield scalar(storage, chosen.arms().get(Shape.ChosenShape.arm(entry)), (int) entry);
      }
      default -> throw new IllegalStateException("no scalar: " + shape);
    };
  }

  private static <V> Iterator<V> elements(int size, IntFunction<V> get) {
    return new Iterator<>() {
      private int next;

      @Override
      public boolean hasNext() {
        return next < size;
      }

      @Override
      public V next() {
        if (!hasNext()) {
          throw new NoSuchElementException();
        }
        return get.apply(next++);
      }
    };
  }

  private static IllegalStateException mismatch(Value value, String what, String expected) {
    return new IllegalStateException(
        value instanceof AbsentValue
            ? what + " is absent"
            : what + " is " + value.schema().toJson() + ", not " + expected);
  }

  private static BoolValue asBool(Value value, String what) {
    if (value instanceof BoolValue bool) {
      return bool;
    }
    throw mismatch(value, what, "a bool");
  }

  private static StringValue asString(Value value, String what) {
    if (value instanceof StringValue string) {
      return string;
    }
    throw mismatch(value, what, "a string");
  }

  private static IntValue asInt(Value value, String what) {
    if (value instanceof IntValue ints) {
      return ints;
    }
    throw mismatch(value, what, "an int");
  }

  private static BigIntValue asBigInt(Value value, String what) {
    if (value instanceof BigIntValue big) {
      return big;
    }
    throw mismatch(value, what, "a bigint");
  }

  private static VariantValue asVariant(Value value, String what) {
    if (value instanceof VariantValue variant) {
      return variant;
    }
    throw mismatch(value, what, "a variant");
  }

  private static FloatValue asFloat(Value value, String what) {
    if (value instanceof FloatValue floats) {
      return floats;
    }
    throw mismatch(value, what, "a float");
  }

  private static RecordValue asRecord(Value value, String what) {
    if (value instanceof RecordValue record) {
      return record;
    }
    throw mismatch(value, what, "a record");
  }

  private static ArrayValue asArray(Value value, String what) {
    if (value instanceof ArrayValue array) {
      return array;
    }
    throw mismatch(value, what, "an array");
  }

  private static MatrixValue asMatrix(Value value, String what) {
    if (value instanceof MatrixValue matrix) {
      return matrix;
    }
    throw mismatch(value, what, "a matrix");
  }
}
