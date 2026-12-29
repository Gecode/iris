package dev.gecode.iris.build;

import org.jspecify.annotations.Nullable;

/**
 * A handle of booleans.
 *
 * @param <V> the type that {@link dev.gecode.iris.Data#get} returns
 */
public final class BoolField<V extends @Nullable Object> extends Entry<ValueKind.Bool, V, BoolExpr>
    implements BoolExpr {
  BoolField(Handle handle) {
    super(handle);
  }
}
