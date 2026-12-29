package dev.gecode.iris.build;

import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * What a handle names and promises.
 *
 * @param path the names from the root of the result to the field
 * @param type the value type
 * @param depth the number of arrays on the way, those of the field itself included, or null if open
 * @param optional whether a successful read can leave a position absent
 * @param open whether the handle reads {@link Values} rather than plain Java values
 */
record Handle(
    List<String> path, HandleType type, @Nullable Integer depth, boolean optional, boolean open) {

  /** The path as the text writes it. */
  String text() {
    return String.join(".", path);
  }

  /** The value type and the depth, as messages describe them. */
  String describe() {
    return depth == null ? type.text() + " at any depth" : describe(type, depth);
  }

  static String describe(HandleType type, int depth) {
    return type.text()
        + (depth == 0 ? "" : depth == 1 ? " below 1 array" : " below " + depth + " arrays");
  }
}
