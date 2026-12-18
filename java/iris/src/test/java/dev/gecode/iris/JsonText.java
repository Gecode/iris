package dev.gecode.iris;

import java.math.BigDecimal;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * Parses the JSON of the repository's manifests and of canonical documents in tests: objects as
 * ordered maps, arrays as lists, strings, numbers as {@link BigDecimal}, booleans and null.
 */
final class JsonText {
  private final String text;
  private int at;

  private JsonText(String text) {
    this.text = text;
  }

  /**
   * Returns the value of {@code text}, which holds one JSON value and white space.
   *
   * @throws IllegalArgumentException if the text is not JSON
   */
  static @Nullable Object parse(String text) {
    var parser = new JsonText(text);
    Object value = parser.value();
    parser.space();
    if (parser.at != text.length()) {
      throw parser.failure("text after the value");
    }
    return value;
  }

  /** Returns the object of {@code text}. */
  @SuppressWarnings("unchecked")
  static Map<String, @Nullable Object> object(String text) {
    if (parse(text) instanceof Map<?, ?> map) {
      return (Map<String, @Nullable Object>) map;
    }
    throw new IllegalArgumentException("not an object: " + text);
  }

  private @Nullable Object value() {
    space();
    if (at == text.length()) {
      throw failure("missing value");
    }
    char next = text.charAt(at);
    return switch (next) {
      case '{' -> members();
      case '[' -> elements();
      case '"' -> string();
      case 't' -> word("true", true);
      case 'f' -> word("false", false);
      case 'n' -> word("null", null);
      default -> number();
    };
  }

  private Map<String, @Nullable Object> members() {
    Map<String, @Nullable Object> members = new LinkedHashMap<>();
    at++;
    space();
    if (take('}')) {
      return members;
    }
    do {
      space();
      if (at == text.length() || text.charAt(at) != '"') {
        throw failure("expected a member name");
      }
      String name = string();
      space();
      expect(':');
      if (members.containsKey(name)) {
        throw failure("repeated member " + name);
      }
      members.put(name, value());
      space();
    } while (take(','));
    expect('}');
    return members;
  }

  private List<@Nullable Object> elements() {
    List<@Nullable Object> elements = new ArrayList<>();
    at++;
    space();
    if (take(']')) {
      return elements;
    }
    do {
      elements.add(value());
      space();
    } while (take(','));
    expect(']');
    return elements;
  }

  private String string() {
    var out = new StringBuilder();
    at++;
    while (true) {
      if (at == text.length()) {
        throw failure("unclosed string");
      }
      char next = text.charAt(at++);
      if (next == '"') {
        return out.toString();
      }
      if (next != '\\') {
        out.append(next);
        continue;
      }
      if (at == text.length()) {
        throw failure("unclosed escape");
      }
      char escape = text.charAt(at++);
      switch (escape) {
        case '"', '\\', '/' -> out.append(escape);
        case 'b' -> out.append('\b');
        case 'f' -> out.append('\f');
        case 'n' -> out.append('\n');
        case 'r' -> out.append('\r');
        case 't' -> out.append('\t');
        case 'u' -> {
          if (at + 4 > text.length()) {
            throw failure("short unicode escape");
          }
          out.append((char) Integer.parseInt(text.substring(at, at + 4), 16));
          at += 4;
        }
        default -> throw failure("unknown escape");
      }
    }
  }

  private @Nullable Object word(String word, @Nullable Object value) {
    if (!text.startsWith(word, at)) {
      throw failure("expected " + word);
    }
    at += word.length();
    return value;
  }

  private BigDecimal number() {
    int start = at;
    while (at < text.length() && "+-0123456789.eE".indexOf(text.charAt(at)) >= 0) {
      at++;
    }
    try {
      return new BigDecimal(text.substring(start, at));
    } catch (NumberFormatException e) {
      throw failure("bad number");
    }
  }

  private void space() {
    while (at < text.length() && " \t\r\n".indexOf(text.charAt(at)) >= 0) {
      at++;
    }
  }

  private boolean take(char wanted) {
    if (at < text.length() && text.charAt(at) == wanted) {
      at++;
      return true;
    }
    return false;
  }

  private void expect(char wanted) {
    if (!take(wanted)) {
      throw failure("expected " + wanted);
    }
  }

  private IllegalArgumentException failure(String reason) {
    return new IllegalArgumentException(reason + " at offset " + at);
  }
}
