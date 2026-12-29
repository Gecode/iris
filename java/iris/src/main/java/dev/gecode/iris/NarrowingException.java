package dev.gecode.iris;

import java.util.List;

/**
 * Thrown for an int of the data that does not fit the Java {@code int} it is asked for.
 *
 * <p>The read stays successful and its data unchanged: only the conversion fails, at the first int
 * that does not fit. The message names the path, the int and the range of {@code int}.
 */
public final class NarrowingException extends ArithmeticException {
  private static final long serialVersionUID = 1L;

  /** The path, whose elements serialization carries. */
  @SuppressWarnings("serial") // An immutable list of List.copyOf, which is serializable.
  private final List<PathElement> path;

  /** The int. */
  private final long value;

  NarrowingException(List<PathElement> path, long value) {
    super(
        PathElement.text(path)
            + ": "
            + value
            + " does not fit int ("
            + Integer.MIN_VALUE
            + " to "
            + Integer.MAX_VALUE
            + ")");
    this.path = List.copyOf(path);
    this.value = value;
  }

  /**
   * Returns the result path of the int, which starts at the root record whatever value was
   * converted, so a projection's names the element in the array it was selected from.
   *
   * @return the path, such as {@code jobs[0].steps[1].duration}
   */
  public List<PathElement> path() {
    return path;
  }

  /** {@return the int} */
  public long value() {
    return value;
  }
}
