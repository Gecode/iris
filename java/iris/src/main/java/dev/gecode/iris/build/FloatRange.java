package dev.gecode.iris.build;

/** A reader of the floats in a range. */
public final class FloatRange extends Scalar<ValueKind.Float> {
  final Bounds bounds;

  FloatRange(Bounds bounds) {
    super(HandleType.FLOAT, bounds);
    this.bounds = bounds;
  }

  /**
   * {@return the range with an upper bound, {@code low..bound}}
   *
   * @param bound the upper bound, which is included
   */
  public FloatRange atMost(FloatOperand bound) {
    return new FloatRange(bounds.to(bound));
  }

  /**
   * {@return the range with an upper bound, {@code low..bound}}
   *
   * @param bound the upper bound, which is included
   */
  public FloatRange atMost(double bound) {
    return new FloatRange(bounds.to(Terms.literal(bound)));
  }

  /**
   * {@return the range with an upper bound, {@code low..<bound}}
   *
   * @param bound the upper bound, which is left out
   */
  public FloatRange below(FloatOperand bound) {
    return new FloatRange(bounds.below(bound));
  }

  /**
   * {@return the range with an upper bound, {@code low..<bound}}
   *
   * @param bound the upper bound, which is left out
   */
  public FloatRange below(double bound) {
    return new FloatRange(bounds.below(Terms.literal(bound)));
  }
}
