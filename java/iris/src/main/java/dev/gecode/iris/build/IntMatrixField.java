package dev.gecode.iris.build;

import org.jspecify.annotations.Nullable;

/**
 * A handle of matrices of integers. In an expression it is an array of its rows, each an array of
 * cells.
 *
 * @param <V> the type that {@link dev.gecode.iris.Data#get} returns
 */
public final class IntMatrixField<V extends @Nullable Object>
    extends Entry<ValueKind.IntMatrix, V, IntExpr> implements IntExpr {
  IntMatrixField(Handle handle) {
    super(handle);
  }
}
