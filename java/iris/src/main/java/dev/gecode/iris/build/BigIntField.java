package dev.gecode.iris.build;

import org.jspecify.annotations.Nullable;

/**
 * A handle of integers of any size.
 *
 * @param <V> the type that {@link dev.gecode.iris.Data#get} returns
 */
public final class BigIntField<V extends @Nullable Object>
    extends Entry<ValueKind.BigInt, V, BigIntExpr> implements BigIntExpr {
  BigIntField(Handle handle) {
    super(handle);
  }
}
