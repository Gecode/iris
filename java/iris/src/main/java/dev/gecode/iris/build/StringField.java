package dev.gecode.iris.build;

import org.jspecify.annotations.Nullable;

/**
 * A handle of strings.
 *
 * @param <V> the type that {@link dev.gecode.iris.Data#get} returns
 */
public final class StringField<V extends @Nullable Object>
    extends Entry<ValueKind.Text, V, StringExpr> implements StringExpr {
  StringField(Handle handle) {
    super(handle);
  }
}
