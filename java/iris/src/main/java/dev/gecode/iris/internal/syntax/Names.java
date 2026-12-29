package dev.gecode.iris.internal.syntax;

import java.util.Set;

/** The names of a reader spec and of a library. */
public final class Names {
  /**
   * The boolean literals, {@code until} and the words that start a statement, setting or reader.
   */
  private static final Set<String> RESERVED =
      Set.of(
          "true",
          "false",
          "until",
          "let",
          "type",
          "check",
          "expect",
          "skip",
          "line",
          "sections",
          "format",
          "comment",
          "stop",
          "ignore",
          "separators",
          "param",
          "instances",
          "if",
          "raw",
          "chars",
          "keyed",
          "matrix",
          "choice",
          "int",
          "float",
          "bigint",
          "decimal",
          "word",
          "rest",
          "one",
          "layouts");

  private Names() {}

  /** {@return whether {@code name} is reserved and names nothing that a reader spec declares} */
  public static boolean isReserved(String name) {
    return RESERVED.contains(name);
  }

  /** {@return whether {@code text} is spelled as a name: ASCII letters, digits and underscores} */
  public static boolean isName(String text) {
    if (text.isEmpty()) {
      return false;
    }
    for (int k = 0; k < text.length(); k++) {
      char c = text.charAt(k);
      boolean letter = (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '_';
      if (!letter && (k == 0 || c < '0' || c > '9')) {
        return false;
      }
    }
    return true;
  }
}
