package dev.gecode.iris.build;

/** The spelling of strings and names. */
final class Text {
  private Text() {}

  /** Whether {@code name} is an Iris name other than {@code _}. */
  static boolean isName(String name) {
    if (name.isEmpty() || name.equals("_")) {
      return false;
    }
    for (int k = 0; k < name.length(); k++) {
      char c = name.charAt(k);
      boolean letter = (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '_';
      if (!letter && (k == 0 || c < '0' || c > '9')) {
        return false;
      }
    }
    return true;
  }

  /** {@code text} as a string literal. */
  static String quoted(String text) {
    return '"' + escaped(text) + '"';
  }

  /** {@code text} as it is written between the quotes of a string literal. */
  static String escaped(String text) {
    StringBuilder out = new StringBuilder(text.length());
    for (int k = 0; k < text.length(); k++) {
      char c = text.charAt(k);
      switch (c) {
        case '"' -> out.append("\\\"");
        case '\\' -> out.append("\\\\");
        case '\n' -> out.append("\\n");
        case '\r' -> out.append("\\r");
        case '\t' -> out.append("\\t");
        default -> {
          if (c < 0x20) {
            out.append("\\u{").append(Integer.toHexString(c)).append('}');
          } else {
            out.append(c);
          }
        }
      }
    }
    return out.toString();
  }
}
