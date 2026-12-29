package dev.gecode.iris.build;

import dev.gecode.iris.Param;

/** A parameter that is a string: an expression of the reader spec, and the key of its argument. */
public final class StringParam extends Param<String> implements StringExpr {
  StringParam(String name) {
    super(name);
  }

  @Override
  protected String format(String value) {
    return value;
  }
}
