package dev.gecode.iris;

import java.util.HashSet;
import java.util.List;
import java.util.Objects;
import java.util.Optional;
import java.util.OptionalInt;

/**
 * The type of a value that a reader spec reads, as the Specification's data documents write it.
 *
 * <p>Two schemas are equal when they have the same form, field names, field order and element
 * schemas.
 */
public sealed interface Schema
    permits Schema.IntSchema,
        Schema.BigIntSchema,
        Schema.FloatSchema,
        Schema.BoolSchema,
        Schema.StringSchema,
        Schema.ArraySchema,
        Schema.MatrixSchema,
        Schema.OptionalSchema,
        Schema.RecordSchema,
        Schema.VariantSchema {
  /** {@return the schema in canonical JSON, such as {@code {"array":"int"}}} */
  default String toJson() {
    StringBuilder out = new StringBuilder();
    Json.schema(out, this);
    return out.toString();
  }

  /**
   * The schema of a signed 64-bit integer.
   *
   * @param places the number of decimal places of the text that an exact decimal reader reads as a
   *     number of units of its last place, or empty for another integer
   */
  record IntSchema(OptionalInt places) implements Schema {
    /** The schema of an integer that no decimal reader reads. */
    public static final IntSchema INSTANCE = new IntSchema(OptionalInt.empty());

    /** Checks the number of places. */
    public IntSchema {
      if (places.isPresent() && (places.getAsInt() < 0 || places.getAsInt() > 18)) {
        throw new IllegalArgumentException("a decimal has 0 to 18 places, not " + places);
      }
    }
  }

  /** The schema of an integer of any size. */
  record BigIntSchema() implements Schema {
    /** The one schema of this form. */
    public static final BigIntSchema INSTANCE = new BigIntSchema();
  }

  /** The schema of a finite binary64 number. */
  record FloatSchema() implements Schema {
    /** The one schema of this form. */
    public static final FloatSchema INSTANCE = new FloatSchema();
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

  /**
   * The schema of the record of one of several tagged arms, as a choice reads it.
   *
   * @param arms the arms in order, at least one; once a check has established the tag of a value,
   *     only its arm
   */
  record VariantSchema(List<ArmSchema> arms) implements Schema {
    /**
     * Copies the arms and checks their tags.
     *
     * @throws IllegalArgumentException if there is no arm or two arms have one tag
     */
    public VariantSchema {
      arms = List.copyOf(arms);
      if (arms.isEmpty()) {
        throw new IllegalArgumentException("a variant without arms");
      }
      var tags = new HashSet<String>();
      for (ArmSchema arm : arms) {
        if (!tags.add(arm.tag())) {
          throw new IllegalArgumentException("duplicate tag " + arm.tag());
        }
      }
    }

    /**
     * Returns the schema of the record of the arm {@code tag}.
     *
     * @param tag the tag
     * @return its schema, or empty if the variant has no such arm
     */
    public Optional<RecordSchema> arm(String tag) {
      for (ArmSchema arm : arms) {
        if (arm.tag().equals(tag)) {
          return Optional.of(arm.record());
        }
      }
      return Optional.empty();
    }
  }

  /**
   * An arm of a variant schema.
   *
   * @param tag the tag
   * @param record the schema of the arm's record
   */
  record ArmSchema(String tag, RecordSchema record) {
    /** Checks the parts. */
    public ArmSchema {
      Objects.requireNonNull(tag);
      Objects.requireNonNull(record);
    }
  }
}
