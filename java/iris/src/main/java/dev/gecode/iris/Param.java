package dev.gecode.iris;

/**
 * A parameter of a reader spec as a key: its name, and the Java type of its value.
 *
 * <p>The factories of {@code dev.gecode.iris.build.Iris}, such as {@code intParam}, make these keys
 * for a spec builder. {@link Params#with(Param, Object)} sets the parameter to a value of its type.
 *
 * @param <T> the type of the value
 */
public abstract class Param<T> {
  private final String name;

  /**
   * Creates a key. Only the parameter classes of {@code dev.gecode.iris.build} extend this class.
   *
   * @param name the name of the parameter
   */
  protected Param(String name) {
    this.name = name;
  }

  /** {@return the name of the parameter} */
  public final String name() {
    return name;
  }

  /**
   * Writes a value as the text that the parameter's reader reads.
   *
   * @param value the value
   * @return its text
   * @throws IllegalArgumentException if the value has no such text
   */
  protected abstract String format(T value);

  /** {@return the name} */
  @Override
  public String toString() {
    return name;
  }
}
