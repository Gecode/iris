package dev.gecode.iris;

import org.jspecify.annotations.Nullable;

/**
 * A typed handle: the path of a field in the result, and the Java type {@code V} that {@link
 * Data#get(Field)} returns for it.
 *
 * <p>The factories of {@code dev.gecode.iris.build.Iris} make handles, and so do the views that
 * {@code iris gen --lang java} generates. {@code int2("jobs.steps.machine")} is for the integers in
 * the field {@code machine} of the records in {@code jobs.steps}, two arrays deep, and gives a
 * {@code List<long[]>}. A handle of a field that a successful read can leave absent has a nullable
 * {@code V}.
 *
 * @param <V> the type of the values
 */
public abstract class Field<V extends @Nullable Object> {
  private final String path;

  /**
   * Creates a handle. Only the handle classes of {@code dev.gecode.iris.build} extend this class.
   *
   * @param path the path of the field, with points between its names
   */
  protected Field(String path) {
    this.path = path;
  }

  /** {@return the path of the field, with points between its names} */
  public final String path() {
    return path;
  }

  /**
   * Returns the values of this handle in {@code data}.
   *
   * @param data the data that a read produced
   * @return the values, or null if the field is absent
   * @throws IllegalArgumentException if the data has no such field, or one of another type
   */
  protected abstract V readFrom(Data data);
}
