package dev.gecode.iris;

import java.io.Serializable;
import java.util.List;

/**
 * One step of a result path: a field name or an array index.
 *
 * <p>The path {@code jobs[0].steps[1].machine} has the elements {@code jobs}, {@code 0}, {@code
 * steps}, {@code 1} and {@code machine}. An empty path selects the root record.
 */
public sealed interface PathElement extends Serializable {
  /**
   * The field of a record.
   *
   * @param name the field name
   */
  record Name(String name) implements PathElement {
    @Override
    public String toString() {
      return name;
    }
  }

  /**
   * The element of an array.
   *
   * @param index the zero-based index
   */
  record Index(long index) implements PathElement {
    /**
     * Checks the index.
     *
     * @throws IllegalArgumentException if the index is negative
     */
    public Index {
      if (index < 0) {
        throw new IllegalArgumentException("negative index " + index);
      }
    }

    @Override
    public String toString() {
      return "[" + index + "]";
    }
  }

  /**
   * Returns {@code path} as the Specification writes it, such as {@code jobs[0].steps}.
   *
   * @param path the path
   * @return the text, which is empty for the root
   */
  static String text(List<PathElement> path) {
    StringBuilder out = new StringBuilder();
    for (PathElement element : path) {
      if (element instanceof Name && !out.isEmpty()) {
        out.append('.');
      }
      out.append(element);
    }
    return out.toString();
  }
}
