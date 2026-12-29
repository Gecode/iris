package dev.gecode.iris.build;

import java.math.BigInteger;

/** A reader of the integers of any size in a range. */
public final class BigIntRange extends Scalar<ValueKind.BigInt> {
  final Bounds bounds;

  BigIntRange(Bounds bounds) {
    super(HandleType.BIGINT, bounds);
    this.bounds = bounds;
  }

  /**
   * {@return the range with an upper bound, {@code low..bound}}
   *
   * @param bound the upper bound, which is included
   */
  public BigIntRange atMost(BigIntOperand bound) {
    return new BigIntRange(bounds.to(bound));
  }

  /**
   * {@return the range with an upper bound, {@code low..bound}}
   *
   * @param bound the upper bound, which is included
   */
  public BigIntRange atMost(BigInteger bound) {
    return new BigIntRange(bounds.to(Terms.literal(bound)));
  }

  /**
   * {@return the range with an upper bound, {@code low..bound}}
   *
   * @param bound the upper bound, which is included
   */
  public BigIntRange atMost(long bound) {
    return new BigIntRange(bounds.to(Terms.literal(BigInteger.valueOf(bound))));
  }

  /**
   * {@return the range with an upper bound, {@code low..<bound}}
   *
   * @param bound the upper bound, which is left out
   */
  public BigIntRange below(BigIntOperand bound) {
    return new BigIntRange(bounds.below(bound));
  }

  /**
   * {@return the range with an upper bound, {@code low..<bound}}
   *
   * @param bound the upper bound, which is left out
   */
  public BigIntRange below(BigInteger bound) {
    return new BigIntRange(bounds.below(Terms.literal(bound)));
  }

  /**
   * {@return the range with an upper bound, {@code low..<bound}}
   *
   * @param bound the upper bound, which is left out
   */
  public BigIntRange below(long bound) {
    return new BigIntRange(bounds.below(Terms.literal(BigInteger.valueOf(bound))));
  }
}
