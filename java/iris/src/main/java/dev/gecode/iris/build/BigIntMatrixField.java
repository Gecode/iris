package dev.gecode.iris.build;

import org.jspecify.annotations.Nullable;

/**
 * A handle of matrices of big integers. In an expression it is an array of its rows, each an array
 * of cells.
 *
 * @param <V> the type that {@link dev.gecode.iris.Data#get} returns
 */
public final class BigIntMatrixField<V extends @Nullable Object>
    extends Entry<ValueKind.BigIntMatrix, V, BigIntExpr> implements BigIntExpr {
  BigIntMatrixField(Handle handle) {
    super(handle);
  }
}
