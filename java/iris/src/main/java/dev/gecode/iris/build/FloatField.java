package dev.gecode.iris.build;

import org.jspecify.annotations.Nullable;

/**
 * A handle of floats.
 *
 * @param <V> the type that {@link dev.gecode.iris.Data#get} returns
 */
public final class FloatField<V extends @Nullable Object>
    extends Entry<ValueKind.Float, V, FloatExpr> implements FloatExpr {
  FloatField(Handle handle) {
    super(handle);
  }
}
