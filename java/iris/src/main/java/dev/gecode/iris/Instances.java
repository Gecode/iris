package dev.gecode.iris;

import dev.gecode.iris.internal.prepare.Shape;
import dev.gecode.iris.internal.read.Work;
import java.util.Iterator;
import java.util.List;

/**
 * Every instance of a file, in the order of the file, as {@link Spec#readAll(byte[])} returns them.
 *
 * <p>Each is a complete record with the fields that the instances share, and stays valid by itself.
 * The whole is immutable, so threads can share it.
 */
public final class Instances implements Iterable<Data> {
  private final Shape.RecordShape shape;
  private final List<Data> records;

  /** What the read left of its work. Nothing changes it, so a rendering uses up a copy. */
  private final Work left;

  /** Keeps {@code left}, which nothing may change afterwards. */
  Instances(Shape.RecordShape shape, List<Data> records, Work left) {
    this.shape = shape;
    this.left = left;
    this.records = List.copyOf(records);
  }

  /** {@return the schema of each instance, which a file without instances has too} */
  public Schema.RecordSchema schema() {
    return shape.schema();
  }

  /** {@return the number of instances} */
  public int size() {
    return records.size();
  }

  /**
   * Returns an instance.
   *
   * @param index its zero-based index
   * @return the instance
   * @throws IndexOutOfBoundsException if there is none at that index
   */
  public Data get(int index) {
    return records.get(index);
  }

  /** {@return the instances as an unmodifiable list} */
  public List<Data> asList() {
    return records;
  }

  @Override
  public Iterator<Data> iterator() {
    return records.iterator();
  }

  /**
   * {@return the canonical document of all instances, on one line with its final newline}
   *
   * @throws ResourceStopException if it needs more than the read left of its {@linkplain
   *     ReadOptions#withMaxWork maximum work}
   */
  public String toJson() {
    StringBuilder out = new StringBuilder("{\"iris\":\"1.0\",\"schema\":{\"array\":");
    Json.schema(out, shape.schema());
    out.append("},\"data\":[");
    Work work = left.copy();
    String separator = "";
    for (Data instance : records) {
      out.append(separator);
      separator = ",";
      Data.writeJson(out, instance.root(), work);
    }
    return out.append("]}\n").toString();
  }
}
