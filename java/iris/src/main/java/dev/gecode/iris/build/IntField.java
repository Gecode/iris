package dev.gecode.iris.build;

import org.jspecify.annotations.Nullable;

/**
 * A handle of integers.
 *
 * @param <V> the type that {@link dev.gecode.iris.Data#get} returns
 */
public final class IntField<V extends @Nullable Object> extends Entry<ValueKind.Int, V, IntExpr>
    implements IntExpr {
  IntField(Handle handle) {
    super(handle);
  }
}
