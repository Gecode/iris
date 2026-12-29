package dev.gecode.iris.build;

import dev.gecode.iris.Param;
import java.math.BigInteger;

/**
 * A parameter that is a big integer: an expression of the reader spec, and the key of its argument.
 */
public final class BigIntParam extends Param<BigInteger> implements BigIntExpr {
  BigIntParam(String name) {
    super(name);
  }

  @Override
  protected String format(BigInteger value) {
    return value.toString();
  }
}
