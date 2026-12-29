package dev.gecode.iris.build;

/**
 * The kinds of value that a {@link Reader} reads and a handle names, as types. They have no
 * instances: {@code Reader<ValueKind.Int>} reads integers, or arrays of them, and fits a handle of
 * integers.
 */
@SuppressWarnings("AvoidCommonTypeNames") // The kinds are written with their enclosing type.
public sealed interface ValueKind {
  /**
   * The kind of a matrix cell.
   *
   * @param <M> the kind of the matrix
   */
  sealed interface Cell<M extends ValueKind> extends ValueKind permits Int, BigInt, Float {}

  /** Signed 64-bit integers. */
  non-sealed interface Int extends Cell<IntMatrix> {}

  /** Integers of any size. */
  non-sealed interface BigInt extends Cell<BigIntMatrix> {}

  /** Finite binary64 numbers. */
  non-sealed interface Float extends Cell<FloatMatrix> {}

  /** Booleans, which only a computed field has. */
  non-sealed interface Bool extends ValueKind {}

  /** Strings. */
  non-sealed interface Text extends ValueKind {}

  /** Records, and the variants that a choice reads. */
  non-sealed interface Record extends ValueKind {}

  /** Matrices of integers. */
  non-sealed interface IntMatrix extends ValueKind {}

  /** Matrices of integers of any size. */
  non-sealed interface BigIntMatrix extends ValueKind {}

  /** Matrices of floats. */
  non-sealed interface FloatMatrix extends ValueKind {}
}
