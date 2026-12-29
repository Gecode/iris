package dev.gecode.iris;

import dev.gecode.iris.internal.prepare.Shape;
import dev.gecode.iris.internal.read.Storage;
import java.util.Iterator;
import java.util.List;
import java.util.NoSuchElementException;
import java.util.Objects;
import java.util.function.IntFunction;

/**
 * A value of read data: an int, a bool, a string, a record, an array, a matrix, or an absent value.
 *
 * <p>Records, arrays and matrices are views of the columns of the {@link Data} they come from. They
 * copy nothing and keep only that data alive, and like it they are immutable, so threads can share
 * them. {@link ArrayValue#project} and {@link RecordValue#project} select a field through arrays
 * without copying, as {@code jobs.steps.duration} does in a reader spec. A later step adds scalar
 * types, so a {@code switch} over the forms needs a default branch until the language is complete.
 */
public sealed interface Value
    permits Value.IntValue,
        Value.BoolValue,
        Value.StringValue,
        Value.RecordValue,
        Value.ArrayValue,
        Value.MatrixValue,
        Value.AbsentValue {
  /** {@return the schema of the value} */
  Schema schema();

  /**
   * A signed 64-bit integer.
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
      case Shape.ScalarShape(int column, var type) ->
          switch (type) {
            case INT -> new IntValue(storage.value(column, row));
            case BOOL -> new BoolValue(storage.value(column, row) != 0);
            case STRING -> new StringValue(storage.string(storage.value(column, row)));
          };
      case Shape.RecordShape record -> new RecordValue(storage, record, row);
      case Shape.ArrayShape array -> new ArrayValue(storage, array, row);
      case Shape.MatrixShape matrix -> new MatrixValue(storage, matrix, row);
      case Shape.IndexedShape indexed -> {
        long at = storage.value(indexed.index(), row);
        yield at < 0
            ? new AbsentValue((Schema.OptionalSchema) indexed.schema())
            : view(storage, indexed.element(), (int) at);
      }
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
      StringBuilder out = new StringBuilder();
      Data.writeJson(out, this);
      return out.toString();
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

    private int elementRow(int index) {
      if (index < 0 || index >= size()) {
        throw new IndexOutOfBoundsException("index " + index + " of an array of " + size());
      }
      return start() + index;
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
      return asInt(get(index), "[" + index + "]").value();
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
      return asBool(get(index), "[" + index + "]").value();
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
      return asString(get(index), "[" + index + "]").value();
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
      return asRecord(get(index), "[" + index + "]");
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
      return asArray(get(index), "[" + index + "]");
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
      return asMatrix(get(index), "[" + index + "]");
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
      StringBuilder out = new StringBuilder();
      Data.writeJson(out, this);
      return out.toString();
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
     * Copies the cells of a matrix of ints, row by row.
     *
     * @return the ints, {@code rows() * columns()} of them
     * @throws IllegalStateException if the cells are not ints
     */
    public long[] toLongArray() {
      int first = storage.offset(shape.element().offsets(), firstRow());
      int end = storage.offset(shape.element().offsets(), firstRow() + rows());
      return ints(storage, shape.element().element(), first, end - first);
    }

    @Override
    public Iterator<ArrayValue> iterator() {
      return elements(rows(), this::row);
    }

    @Override
    public String toString() {
      StringBuilder out = new StringBuilder();
      Data.writeJson(out, this);
      return out.toString();
    }
  }

  /** Copies {@code size} ints of {@code shape} from row {@code start}. */
  private static long[] ints(Storage storage, Shape shape, int start, int size) {
    if (shape.optional()
        || !(shape.content() instanceof Shape.ScalarShape(int column, var type))
        || type != dev.gecode.iris.internal.prepare.Type.Scalar.INT) {
      throw new IllegalStateException("the elements are " + shape.schema().toJson());
    }
    long[] ints = new long[size];
    for (int k = 0; k < size; k++) {
      int row = start + k;
      for (Shape at = shape; at instanceof Shape.IndexedShape indexed; at = indexed.element()) {
        row = (int) storage.value(indexed.index(), row);
      }
      ints[k] = storage.value(column, row);
    }
    return ints;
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
