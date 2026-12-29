package dev.gecode.iris;

import java.util.HashSet;
import java.util.List;
import java.util.Objects;
import java.util.Optional;

/**
 * The type of a value that a reader spec reads, as the Specification's data documents write it.
 *
 * <p>Two schemas are equal when they have the same form, field names, field order and element
 * schemas. A later step adds scalar types, so a {@code switch} over the forms needs a default
 * branch until the language is complete.
 */
public sealed interface Schema
    permits Schema.IntSchema,
        Schema.BoolSchema,
        Schema.StringSchema,
        Schema.ArraySchema,
        Schema.MatrixSchema,
        Schema.OptionalSchema,
        Schema.RecordSchema {
  /** {@return the schema in canonical JSON, such as {@code {"array":"int"}}} */
  default String toJson() {
    StringBuilder out = new StringBuilder();
    Json.schema(out, this);
    return out.toString();
  }

  /** The schema of a signed 64-bit integer. */
  record IntSchema() implements Schema {
    /** The one schema of this form. */
    public static final IntSchema INSTANCE = new IntSchema();
  }

  /** The schema of a boolean. */
  record BoolSchema() implements Schema {
    /** The one schema of this form. */
    public static final BoolSchema INSTANCE = new BoolSchema();
  }

  /** The schema of a string of Unicode scalar values. */
  record StringSchema() implements Schema {
    /** The one schema of this form. */
    public static final StringSchema INSTANCE = new StringSchema();
  }

  /**
   * The schema of an array.
   *
   * @param element the schema of each element
   */
  record ArraySchema(Schema element) implements Schema {
    /** Checks the element. */
    public ArraySchema {
      Objects.requireNonNull(element);
    }
  }

  /**
   * The schema of a matrix.
   *
   * @param cell the schema of each cell, a numeric scalar
   */
  record MatrixSchema(Schema cell) implements Schema {
    /** Checks the cell. */
    public MatrixSchema {
      Objects.requireNonNull(cell);
    }
  }

  /**
   * The schema of a value that can be absent, such as a section that need not occur.
   *
   * @param element the schema of a present value, which is not optional itself
   */
  record OptionalSchema(Schema element) implements Schema {
    /** Checks the element. */
    public OptionalSchema {
      if (element instanceof OptionalSchema) {
        throw new IllegalArgumentException("an optional schema of an optional schema");
      }
      Objects.requireNonNull(element);
    }
  }

  /**
   * The schema of a record: its fields in order.
   *
   * @param fields the fields
   */
  record RecordSchema(List<FieldSchema> fields) implements Schema {
    /**
     * Copies the fields and checks their names.
     *
     * @throws IllegalArgumentException if two fields have one name
     */
    public RecordSchema {
      fields = List.copyOf(fields);
      var names = new HashSet<String>();
      for (FieldSchema field : fields) {
        if (!names.add(field.name())) {
          throw new IllegalArgumentException("duplicate field " + field.name());
        }
      }
    }

    /**
     * Returns the schema of the field {@code name}.
     *
     * @param name the field name
     * @return its schema, or empty if the record has no such field
     */
    public Optional<Schema> field(String name) {
      for (FieldSchema field : fields) {
        if (field.name().equals(name)) {
          return Optional.of(field.schema());
        }
      }
      return Optional.empty();
    }
  }

  /**
   * A named field of a record schema.
   *
   * @param name the field name
   * @param schema the schema of its value
   */
  record FieldSchema(String name, Schema schema) {
    /** Checks the parts. */
    public FieldSchema {
      Objects.requireNonNull(name);
      Objects.requireNonNull(schema);
    }
  }
}
