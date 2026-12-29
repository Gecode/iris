package dev.gecode.iris.processor;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * Java identifiers for the fields of a reader spec, as {@code iris gen --lang java} gives them.
 *
 * <p>This ports the handle names of {@code rust/iris-gen/src/java/names.rs}; the tests of {@code
 * java/iris-views} compare the two.
 */
final class Names {
  /** Java's keywords and literals. Contextual keywords, such as {@code record}, are free. */
  private static final Set<String> KEYWORDS =
      Set.of(
          "abstract",
          "assert",
          "boolean",
          "break",
          "byte",
          "case",
          "catch",
          "char",
          "class",
          "const",
          "continue",
          "default",
          "do",
          "double",
          "else",
          "enum",
          "extends",
          "false",
          "final",
          "finally",
          "float",
          "for",
          "goto",
          "if",
          "implements",
          "import",
          "instanceof",
          "int",
          "interface",
          "long",
          "native",
          "new",
          "null",
          "package",
          "private",
          "protected",
          "public",
          "return",
          "short",
          "static",
          "strictfp",
          "super",
          "switch",
          "synchronized",
          "this",
          "throw",
          "throws",
          "transient",
          "true",
          "try",
          "void",
          "volatile",
          "while");

  /**
   * The members that the handles class adds beside the handles, and {@code java}, which would hide
   * the package of the qualified names in that class's expressions.
   */
  private static final Set<String> HANDLE_NAMES = Set.of("java", "reader", "spec");

  /** The names that a record component may not have. */
  private static final Set<String> COMPONENT_NAMES =
      Set.of(
          "clone", "finalize", "getClass", "hashCode", "notify", "notifyAll", "toString", "wait");

  /** The suffix of a name that is reserved. */
  private static final String SUFFIX = "Field";

  private Names() {}

  /** {@return the identifier of the handle of a field, given its path joined with {@code _}} */
  static String handle(String name) {
    String identifier = lowerCamelCase(name, "field");
    return KEYWORDS.contains(identifier) || HANDLE_NAMES.contains(identifier)
        ? identifier + SUFFIX
        : identifier;
  }

  /**
   * {@return the identifier of the component of each field in {@code names}, the fields of one
   * record}
   *
   * <p>No two fields have one name in camel case, since their handles would too.
   */
  static List<String> components(List<String> names) {
    List<String> bases = names.stream().map(name -> lowerCamelCase(name, "field")).toList();
    List<String> identifiers = new ArrayList<>(names.size());
    for (String base : bases) {
      String identifier = base;
      while (KEYWORDS.contains(identifier)
          || COMPONENT_NAMES.contains(identifier)
          || (!identifier.equals(base)
              && (bases.contains(identifier) || identifiers.contains(identifier)))) {
        identifier += SUFFIX;
      }
      identifiers.add(identifier);
    }
    return identifiers;
  }

  /** {@return {@code name} in upper camel case} */
  static String upperCamelCase(String name) {
    return capitalized(lowerCamelCase(name, "field"));
  }

  /** {@return {@code word} with a capital first letter} */
  static String capitalized(String word) {
    return word.substring(0, 1).toUpperCase(Locale.ROOT) + word.substring(1);
  }

  /**
   * {@return {@code name} in lower camel case: other characters separate words, each word after the
   * first starts with a capital, and a name that starts with a digit gets {@code fallback} first}
   */
  static String lowerCamelCase(String name, String fallback) {
    var text = new StringBuilder();
    var word = new StringBuilder();
    for (int index = 0; index < name.length(); index++) {
      char character = name.charAt(index);
      if (!isLower(character) && !isUpper(character) && !isDigit(character)) {
        append(text, word);
        continue;
      }
      if (isUpper(character) && !word.isEmpty()) {
        char previous = name.charAt(index - 1);
        boolean nextIsLower = index + 1 < name.length() && isLower(name.charAt(index + 1));
        if (!isUpper(previous) || nextIsLower) {
          append(text, word);
        }
      }
      word.append(Character.toLowerCase(character));
    }
    append(text, word);
    if (text.isEmpty()) {
      return fallback;
    }
    return isDigit(text.charAt(0)) ? fallback + text : text.toString();
  }

  /** Moves {@code word}, if there is one, to the end of {@code text}. */
  private static void append(StringBuilder text, StringBuilder word) {
    if (!word.isEmpty()) {
      text.append(text.isEmpty() ? word : capitalized(word.toString()));
      word.setLength(0);
    }
  }

  private static boolean isLower(char character) {
    return character >= 'a' && character <= 'z';
  }

  private static boolean isUpper(char character) {
    return character >= 'A' && character <= 'Z';
  }

  private static boolean isDigit(char character) {
    return character >= '0' && character <= '9';
  }
}
