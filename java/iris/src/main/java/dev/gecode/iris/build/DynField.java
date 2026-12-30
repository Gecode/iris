package dev.gecode.iris.build;

import dev.gecode.iris.Values;

/**
 * A handle whose value type and depth are open. {@link dev.gecode.iris.Data#get} returns the {@link
 * Values} at its path.
 */
public final class DynField extends Entry<ValueKind, Values, DynExpr> implements DynExpr {
  DynField(Handle handle) {
    super(handle);
  }
}
