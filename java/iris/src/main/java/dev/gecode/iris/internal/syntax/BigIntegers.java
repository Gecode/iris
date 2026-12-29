package dev.gecode.iris.internal.syntax;

import java.math.BigInteger;

/** The conversion of long integers. */
public final class BigIntegers {
  /** The digits that the constructor of {@link BigInteger} converts, as its time is quadratic. */
  private static final int DIRECT = 2000;

  private BigIntegers() {}

  /** Returns the integer that {@code text}, an optional sign and ASCII digits, spells. */
  public static BigInteger parse(String text) {
    if (text.length() <= DIRECT) {
      return new BigInteger(text);
    }
    if (text.charAt(0) == '-') {
      return parse(text.substring(1)).negate();
    }
    int low = text.length() / 2;
    int split = text.length() - low;
    return parse(text.substring(0, split))
        .multiply(BigInteger.TEN.pow(low))
        .add(parse(text.substring(split)));
  }
}
