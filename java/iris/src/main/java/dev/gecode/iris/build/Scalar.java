package dev.gecode.iris.build;

import java.math.BigInteger;

/**
 * A reader of one token, or of the rest of a line, such as {@code int} or {@code one of "a" | "b"}.
 *
 * @param <K> the kind of value it reads
 */
public sealed class Scalar<K extends ValueKind> extends Reader<K> implements ScalarPayload<K>
    permits IntScalar, BigIntRange, FloatRange, Decimal, OneOf {
  private final HandleType kind;

  Scalar(HandleType kind, Body body) {
    super(body);
    this.kind = kind;
  }

  static <K extends ValueKind> Scalar<K> of(HandleType kind, String text) {
    return new Scalar<>(kind, (block, place, site) -> block.text(text));
  }

  /** The value type of what it reads. */
  HandleType kind() {
    return kind;
  }

  /**
   * Gives this reader a default.
   *
   * @param value the value when none is given
   * @return the reader with its default
   */
  public Defaulted<K> withDefault(Expr<?> value) {
    return new Defaulted<>(this, Terms.ops(value));
  }

  /**
   * Gives this reader a default.
   *
   * @param value the value when none is given, which a reader of big integers or floats converts
   * @return the reader with its default
   */
  public Defaulted<K> withDefault(long value) {
    return withDefault(
        switch (kind) {
          case BIGINT -> Terms.literal(BigInteger.valueOf(value));
          case FLOAT -> Terms.literal((double) value);
          default -> Terms.literal(value);
        });
  }

  /**
   * Gives this reader a default.
   *
   * @param value the value when none is given
   * @return the reader with its default
   */
  public Defaulted<K> withDefault(double value) {
    return withDefault(Terms.literal(value));
  }

  /**
   * Gives this reader a default.
   *
   * @param value the value when none is given
   * @return the reader with its default
   */
  public Defaulted<K> withDefault(BigInteger value) {
    return withDefault(Terms.literal(value));
  }

  /**
   * Gives this reader a default.
   *
   * @param value the value when none is given
   * @return the reader with its default
   */
  public Defaulted<K> withDefault(String value) {
    return withDefault(Terms.literal(value));
  }
}
