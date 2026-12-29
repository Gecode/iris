package dev.gecode.iris.build;

import dev.gecode.iris.Schema;

/** The value type of a handle. */
enum HandleType {
  INT("an int"),
  BIGINT("a bigint"),
  FLOAT("a float"),
  BOOL("a bool"),
  STRING("a string"),
  RECORD("a record"),
  VARIANT("a variant"),
  INT_MATRIX("a matrix of ints"),
  BIGINT_MATRIX("a matrix of bigints"),
  FLOAT_MATRIX("a matrix of floats"),
  DYNAMIC("any value");

  private final String text;

  HandleType(String text) {
    this.text = text;
  }

  /** How messages name one value of this type. */
  String text() {
    return text;
  }

  /** The type of a value with {@code schema}, which is no array and not optional. */
  static HandleType of(Schema schema) {
    return switch (schema) {
      case Schema.IntSchema ints -> INT;
      case Schema.BigIntSchema bigs -> BIGINT;
      case Schema.FloatSchema floats -> FLOAT;
      case Schema.BoolSchema bools -> BOOL;
      case Schema.StringSchema strings -> STRING;
      case Schema.RecordSchema record -> RECORD;
      case Schema.VariantSchema variant -> VARIANT;
      case Schema.MatrixSchema(Schema cell) ->
          switch (cell) {
            case Schema.IntSchema ints -> INT_MATRIX;
            case Schema.BigIntSchema bigs -> BIGINT_MATRIX;
            default -> FLOAT_MATRIX;
          };
      case Schema.ArraySchema array -> throw new IllegalArgumentException("an array");
      case Schema.OptionalSchema optional -> throw new IllegalArgumentException("optional");
    };
  }
}
