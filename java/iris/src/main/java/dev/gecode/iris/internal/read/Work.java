package dev.gecode.iris.internal.read;

import dev.gecode.iris.ResourceStopException;
import dev.gecode.iris.internal.syntax.LargeStack;
import java.math.BigInteger;
import java.util.OptionalLong;

/**
 * The work that an operation may still do, from admitting its arguments to rendering its result. It
 * only shrinks: a discarded instance costs what a kept one does. The units are those that {@code
 * ReadOptions.withMaxWork} describes.
 */
public final class Work {
  private final long most;
  private long left;

  /** Allows {@code most} units, or any number if it is empty. */
  public Work(OptionalLong most) {
    this(most.orElse(Long.MAX_VALUE), most.orElse(Long.MAX_VALUE));
  }

  private Work(long most, long left) {
    this.most = most;
    this.left = left;
  }

  /** {@return work of its own that starts with what is left now} */
  public Work copy() {
    return new Work(most, left);
  }

  /**
   * Does one unit of work of the thread that reads, which stops here if it is interrupted.
   *
   * @throws ResourceStopException if no unit is left
   */
  void step() {
    LargeStack.stopIfInterrupted();
    charge(1);
  }

  /**
   * Does {@code units} units of work.
   *
   * @throws ResourceStopException if fewer are left
   */
  public void charge(long units) {
    if (units > left) {
      throw new ResourceStopException("the read exceeded its maximum of work, " + most + " units");
    }
    left -= units;
  }

  /** Does the work of adding or comparing {@code value}, beyond the first unit. */
  void charge(BigInteger value) {
    charge(words(value.bitLength()));
  }

  /** Does the work of converting {@code digits} decimal digits to a big integer. */
  void chargeConversion(int digits) {
    chargeWords(words(digits * 10L / 3));
  }

  /** Does the work of converting {@code value} to decimal. */
  public void chargeConversion(BigInteger value) {
    chargeWords(words(value.bitLength()));
  }

  private void chargeWords(long words) {
    charge(words * (long) Math.sqrt((double) words));
  }

  private static long words(long bits) {
    return bits >>> 6;
  }
}
