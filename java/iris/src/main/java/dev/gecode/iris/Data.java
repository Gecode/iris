package dev.gecode.iris;

import dev.gecode.iris.internal.access.Handles;
import dev.gecode.iris.internal.prepare.Shape;
import dev.gecode.iris.internal.read.Storage;
import dev.gecode.iris.internal.read.Work;
import java.math.BigInteger;
import java.util.OptionalLong;
import org.jspecify.annotations.Nullable;

/**
 * The result of one read: a record of the fields the reader spec declares, stored in columns.
 *
 * <p>Each read makes its own data, which later reads leave alone. Data is immutable, so threads can
 * share it, and so are the {@link Value} views it gives.
 */
public final class Data {
  private final Storage storage;
  private final Shape.RecordShape shape;

  /** What the read left of its work. Nothing changes it, so a rendering uses up a copy. */
  private final Work left;

  /** Keeps {@code left}, which nothing may change afterwards. */
  Data(Storage storage, Shape.RecordShape shape, Work left) {
    this.storage = storage;
    this.shape = shape;
    this.left = left;
  }

  /** {@return the schema of the result record} */
  public Schema.RecordSchema schema() {
    return shape.schema();
  }

  /** {@return the result record} */
  public Value.RecordValue root() {
    return new Value.RecordValue(storage, shape, 0);
  }

  /**
   * Returns the values of a typed handle, from a spec builder or a generated view.
   *
   * <p>An array comes as an unmodifiable list, or as a new array of longs or doubles. Each call
   * makes them anew, so a program that reads them often keeps them.
   *
   * @param <V> the type of the values
   * @param field the handle
   * @return the values, or null if the field is absent
   * @throws IllegalArgumentException if the data has no such field, or one of another type, number
   *     of arrays or presence than the handle
   */
  public <V extends @Nullable Object> V get(Field<V> field) {
    return Handles.require(field).readFrom(this);
  }

  /**
   * {@return the canonical data document, on one line with its final newline}
   *
   * @throws ResourceStopException if it needs more than the read left of its {@linkplain
   *     ReadOptions#withMaxWork maximum work}
   */
  public String toJson() {
    StringBuilder out = new StringBuilder("{\"iris\":\"1.0\",\"schema\":");
    Json.schema(out, shape.schema());
    out.append(",\"data\":");
    writeJson(out, root(), left.copy());
    return out.append("}\n").toString();
  }

  /**
   * Returns the data as dzn, which a MiniZinc model reads.
   *
   * <p>Each field of the result record is assigned to a name of its own. Scalars, records of
   * scalars, matrices and arrays of scalars or such records keep their form, and so does a choice
   * whose arms have only scalars, as a record with the field {@code tag}. An absent value is {@code
   * <>}, and a big integer is a string of its digits. A record with arrays that is itself repeated
   * becomes an array for each of its fields, such as {@code jobs_steps_machine}, and an array such
   * as {@code jobs_steps_offsets} of the number of elements before each inner array.
   *
   * @return the assignments, one on each line
   * @throws IrisException with {@link ErrorCode#E_EXPORT_SCHEMA} if the schema has a value without
   *     such a form, such as an optional array, with {@link ErrorCode#E_EXPORT_NAME} if a name is
   *     no MiniZinc identifier or occurs twice, and otherwise with {@link ErrorCode#E_EXPORT_VALUE}
   *     if a string has a NUL
   * @throws ResourceStopException if it needs more than the read left of its {@linkplain
   *     ReadOptions#withMaxWork maximum work}
   */
  public String toDzn() {
    return Dzn.write(root(), left.copy());
  }

  /**
   * {@return the canonical JSON of the {@linkplain #root() result record}, as {@link
   * Value.RecordValue#toString} gives it}
   *
   * <p>It has no schema and no limit of work, unlike {@link #toJson()}, which writes the document.
   */
  @Override
  public String toString() {
    return json(root());
  }

  /** {@return the canonical JSON of {@code value}, whatever work it is} */
  static String json(Value value) {
    StringBuilder out = new StringBuilder();
    writeJson(out, value, new Work(OptionalLong.empty()));
    return out.toString();
  }

  /** Appends the canonical JSON of {@code value}, for {@code work}. */
  static void writeJson(StringBuilder out, Value value, Work work) {
    work.charge(1);
    switch (value) {
      case Value.IntValue(long ints) -> out.append(ints);
      case Value.BigIntValue(BigInteger big) -> {
        work.chargeConversion(big);
        out.append('"').append(big).append('"');
      }
      case Value.FloatValue(double number) -> Json.number(out, number);
      case Value.BoolValue(boolean bool) -> out.append(bool);
      case Value.StringValue(String text) -> {
        work.charge(text.length());
        Json.string(out, text);
      }
      case Value.RecordValue record -> {
        out.append('{');
        writeFields(out, record, "", work);
        out.append('}');
      }
      case Value.VariantValue variant -> {
        out.append("{\"$tag\":");
        Json.string(out, variant.tag());
        writeFields(out, variant.record(), ",", work);
        out.append('}');
      }
      case Value.ArrayValue array -> writeElements(out, array, work);
      case Value.MatrixValue matrix -> {
        out.append("{\"shape\":[").append(matrix.rows()).append(',');
        out.append(matrix.columns()).append("],\"rows\":");
        writeElements(out, matrix, work);
        out.append('}');
      }
      case Value.AbsentValue absent -> out.append("null");
    }
  }

  /** Appends the present fields of {@code record}, the first after {@code separator}. */
  private static void writeFields(
      StringBuilder out, Value.RecordValue record, String separator, Work work) {
    work.charge(record.names().size());
    String before = separator;
    for (int k = 0; k < record.names().size(); k++) {
      Value field = record.field(k);
      if (field instanceof Value.AbsentValue) {
        continue;
      }
      out.append(before);
      before = ",";
      Json.string(out, record.names().get(k));
      out.append(':');
      writeJson(out, field, work);
    }
  }

  private static void writeElements(
      StringBuilder out, Iterable<? extends Value> elements, Work work) {
    if (elements instanceof Value.ArrayValue array && array.hasInts()) {
      out.append('[');
      array.join(out, ",", 1, work);
      out.append(']');
      return;
    }
    out.append('[');
    boolean first = true;
    for (Value element : elements) {
      if (!first) {
        out.append(',');
      }
      first = false;
      writeJson(out, element, work);
    }
    out.append(']');
  }
}
