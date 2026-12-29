package dev.gecode.iris.build;

import org.jspecify.annotations.Nullable;

/**
 * A handle of records or variants.
 *
 * @param <V> the type that {@link dev.gecode.iris.Data#get} returns
 */
public final class RecordField<V extends @Nullable Object>
    extends Entry<ValueKind.Record, V, RecordExpr> implements RecordExpr {
  RecordField(Handle handle) {
    super(handle);
  }
}
