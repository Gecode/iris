package dev.gecode.iris.build;

import dev.gecode.iris.Param;

/**
 * A parameter that is an integer: an expression of the reader spec, and the key of its argument.
 */
public final class IntParam extends Param<Long> implements IntExpr {
  IntParam(String name) {
    super(name);
  }

  @Override
  protected String format(Long value) {
    return value.toString();
  }
}
