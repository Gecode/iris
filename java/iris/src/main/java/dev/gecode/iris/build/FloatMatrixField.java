package dev.gecode.iris.build;

import org.jspecify.annotations.Nullable;

/**
 * A handle of matrices of floats. In an expression it is an array of its rows, each an array of
 * cells.
 *
 * @param <V> the type that {@link dev.gecode.iris.Data#get} returns
 */
public final class FloatMatrixField<V extends @Nullable Object>
    extends Entry<ValueKind.FloatMatrix, V, FloatExpr> implements FloatExpr {
  FloatMatrixField(Handle handle) {
    super(handle);
  }
}
