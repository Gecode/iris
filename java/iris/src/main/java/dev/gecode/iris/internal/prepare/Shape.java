package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.Schema;
import java.util.ArrayList;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * Where the values of a result are stored: in columns, one per scalar field path, with one column
 * of offsets per array level.
 *
 * <p>A shape is read at a row. A scalar's value is its column's entry at the row. A record's fields
 * are at the record's own row. The elements of an array at row {@code r} are the rows from entry
 * {@code r} up to entry {@code r + 1} of its offsets column, which starts with 0. Projecting a
 * field through an array keeps the array's offsets and replaces its element by the field's shape,
 * so a projection reads the same columns without copying.
 */
public sealed interface Shape {
  /** {@return the schema of the values} */
  Schema schema();

  /**
   * Returns the shape of field {@code name}, projected through every array level.
   *
   * @return the shape, or null if the values have no such field
   */
  @Nullable Shape select(String name);

  /**
   * An int scalar.
   *
   * @param column the column of its values
   */
  record ScalarShape(int column) implements Shape {
    @Override
    public Schema schema() {
      return Schema.IntSchema.INSTANCE;
    }

    @Override
    public @Nullable Shape select(String name) {
      return null;
    }
  }

  /**
   * An array.
   *
   * @param offsets the column of its offsets
   * @param element the shape of its elements
   */
  record ArrayShape(int offsets, Shape element) implements Shape {
    @Override
    public Schema schema() {
      return new Schema.ArraySchema(element.schema());
    }

    @Override
    public @Nullable Shape select(String name) {
      Shape selected = element.select(name);
      return selected == null ? null : new ArrayShape(offsets, selected);
    }
  }

  /**
   * A record.
   *
   * @param names the field names in order
   * @param fields the shape of each field
   */
  record RecordShape(List<String> names, List<Shape> fields) implements Shape {
    /** Copies the lists. */
    public RecordShape {
      names = List.copyOf(names);
      fields = List.copyOf(fields);
    }

    @Override
    public Schema.RecordSchema schema() {
      List<Schema.FieldSchema> schemas = new ArrayList<>(names.size());
      for (int k = 0; k < names.size(); k++) {
        schemas.add(new Schema.FieldSchema(names.get(k), fields.get(k).schema()));
      }
      return new Schema.RecordSchema(schemas);
    }

    @Override
    public @Nullable Shape select(String name) {
      int index = names.indexOf(name);
      return index < 0 ? null : fields.get(index);
    }
  }
}
