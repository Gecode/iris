package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.Schema;
import org.jspecify.annotations.Nullable;

/**
 * The type of an expression: a scalar type, or the shape of a record or array value, which says
 * where the value is stored.
 */
public sealed interface Type permits Type.Scalar, Shape {
  /** {@return the scalar type of the present values, or null for a record or array} */
  Type.@Nullable Scalar scalar();

  /**
   * Returns whether a slot holds a value of this type itself. A slot holds the place of any other
   * value: a record, an array, or a scalar that is absent or stored elsewhere.
   */
  default boolean direct() {
    return this instanceof Scalar || this instanceof Shape.ScalarShape;
  }

  /**
   * A scalar type, whose values are stored as longs: a boolean as 0 or 1, a float as its bits, and
   * a string or a big integer as its index in a pool of the read.
   */
  enum Scalar implements Type {
    /** A signed 64-bit integer. */
    INT,
    /** An integer of any size. */
    BIGINT,
    /** A finite binary64 number. */
    FLOAT,
    /** A boolean. */
    BOOL,
    /** A string of Unicode scalar values. */
    STRING;

    @Override
    public Scalar scalar() {
      return this;
    }

    /** {@return the schema of values of this type} */
    public Schema schema() {
      return switch (this) {
        case INT -> Schema.IntSchema.INSTANCE;
        case BIGINT -> Schema.BigIntSchema.INSTANCE;
        case FLOAT -> Schema.FloatSchema.INSTANCE;
        case BOOL -> Schema.BoolSchema.INSTANCE;
        case STRING -> Schema.StringSchema.INSTANCE;
      };
    }

    /** {@return the name of the type in messages} */
    public String spelling() {
      return switch (this) {
        case INT -> "an int";
        case BIGINT -> "a bigint";
        case FLOAT -> "a float";
        case BOOL -> "a bool";
        case STRING -> "a string";
      };
    }
  }
}
