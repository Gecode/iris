package dev.gecode.iris;

import dev.gecode.iris.internal.prepare.Shape;
import dev.gecode.iris.internal.read.Storage;
import java.math.BigInteger;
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

  Data(Storage storage, Shape.RecordShape shape) {
    this.storage = storage;
    this.shape = shape;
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
   * Reads the value of a typed handle from a spec builder.
   *
   * @param <V> the Java type of the value
   * @param field the handle
   * @return the value
   * @throws UnsupportedOperationException until typed handles read Iris 1.0 data
   */
  public <V extends @Nullable Object> V get(Field<V> field) {
    return field.readFrom(this);
  }

  /** {@return the canonical data document, on one line with its final newline} */
  public String toJson() {
    StringBuilder out = new StringBuilder("{\"iris\":\"1.0\",\"schema\":");
    Json.schema(out, shape.schema());
    out.append(",\"data\":");
    writeJson(out, root());
    return out.append("}\n").toString();
  }

  /** Appends the canonical JSON of {@code value}. */
  static void writeJson(StringBuilder out, Value value) {
    switch (value) {
      case Value.IntValue(long ints) -> out.append(ints);
      case Value.BigIntValue(BigInteger big) -> out.append('"').append(big).append('"');
      case Value.FloatValue(double number) -> Json.number(out, number);
      case Value.BoolValue(boolean bool) -> out.append(bool);
      case Value.StringValue(String text) -> Json.string(out, text);
      case Value.RecordValue record -> {
        out.append('{');
        writeFields(out, record, "");
        out.append('}');
      }
      case Value.VariantValue variant -> {
        out.append("{\"$tag\":");
        Json.string(out, variant.tag());
        writeFields(out, variant.record(), ",");
        out.append('}');
      }
      case Value.ArrayValue array -> writeElements(out, array);
      case Value.MatrixValue matrix -> {
        out.append("{\"shape\":[").append(matrix.rows()).append(',');
        out.append(matrix.columns()).append("],\"rows\":");
        writeElements(out, matrix);
        out.append('}');
      }
      case Value.AbsentValue absent -> out.append("null");
    }
  }

  /** Appends the present fields of {@code record}, the first after {@code separator}. */
  private static void writeFields(StringBuilder out, Value.RecordValue record, String separator) {
    String before = separator;
    for (String name : record.names()) {
      Value field = record.get(name);
      if (field instanceof Value.AbsentValue) {
        continue;
      }
      out.append(before);
      before = ",";
      Json.string(out, name);
      out.append(':');
      writeJson(out, field);
    }
  }

  private static void writeElements(StringBuilder out, Iterable<? extends Value> elements) {
    out.append('[');
    boolean first = true;
    for (Value element : elements) {
      if (!first) {
        out.append(',');
      }
      first = false;
      writeJson(out, element);
    }
    out.append(']');
  }
}
