package dev.gecode.iris.build;

/**
 * A reader of the integers in a range. {@link Iris#array(IntRange, Reader)} takes a range of
 * lengths.
 */
public final class IntRange extends IntScalar {
  final Bounds bounds;

  IntRange(Bounds bounds) {
    super(bounds);
    this.bounds = bounds;
  }

  /**
   * {@return the range with an upper bound, {@code low..bound}}
   *
   * @param bound the upper bound, which is included
   */
  public IntRange atMost(IntOperand bound) {
    return new IntRange(bounds.to(bound));
  }

  /**
   * {@return the range with an upper bound, {@code low..bound}}
   *
   * @param bound the upper bound, which is included
   */
  public IntRange atMost(long bound) {
    return new IntRange(bounds.to(Terms.literal(bound)));
  }

  /**
   * {@return the range with an upper bound, {@code low..<bound}}
   *
   * @param bound the upper bound, which is left out
   */
  public IntRange below(IntOperand bound) {
    return new IntRange(bounds.below(bound));
  }

  /**
   * {@return the range with an upper bound, {@code low..<bound}}
   *
   * @param bound the upper bound, which is left out
   */
  public IntRange below(long bound) {
    return new IntRange(bounds.below(Terms.literal(bound)));
  }
}
