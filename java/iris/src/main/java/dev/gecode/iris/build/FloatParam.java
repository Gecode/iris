package dev.gecode.iris.build;

import dev.gecode.iris.Param;

/** A parameter that is a float: an expression of the reader spec, and the key of its argument. */
public final class FloatParam extends Param<Double> implements FloatExpr {
  FloatParam(String name) {
    super(name);
  }

  @Override
  protected String format(Double value) {
    if (!Double.isFinite(value)) {
      throw new IllegalArgumentException("a float parameter is finite, not " + value);
    }
    return FloatText.of(value);
  }
}
