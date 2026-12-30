package dev.gecode.iris.build;

import dev.gecode.iris.Data;
import dev.gecode.iris.Field;
import org.jspecify.annotations.Nullable;

/**
 * A handle: the path of a field in the result, with the type of its values.
 *
 * <p>The factories of {@link Iris}, such as {@link Iris#int2}, make handles. A handle belongs to no
 * reader spec: a builder reads into it, its expressions use it, and {@link Data#get} returns the
 * values of its field in the data of any reader spec that gives the field this type.
 *
 * @param <K> the kind of value that a reader of this field reads
 * @param <V> the type that {@link Data#get} returns
 * @param <S> the type of the expressions of the field
 */
public abstract sealed class Entry<K extends ValueKind, V extends @Nullable Object, S>
    extends Field<V> implements FieldExpr<S>
    permits IntField,
        BigIntField,
        FloatField,
        BoolField,
        StringField,
        RecordField,
        IntMatrixField,
        BigIntMatrixField,
        FloatMatrixField,
        DynField {
  final Handle handle;

  Entry(Handle handle) {
    super(handle.text());
    this.handle = handle;
  }

  @Override
  @SuppressWarnings({"unchecked", "NullAway"}) // The factory that made the handle fixed V.
  protected V readFrom(Data data) {
    return (V) Views.read(handle, data);
  }

  /** {@return the path and the type of the field} */
  @Override
  public String toString() {
    String presence =
        switch (handle.presence()) {
          case ALWAYS -> "";
          case WHOLE ->
              Integer.valueOf(0).equals(handle.depth()) ? ", optional" : ", optional as a whole";
          case ANYWHERE -> ", optional";
        };
    return path() + ": " + handle.describe() + presence;
  }
}
