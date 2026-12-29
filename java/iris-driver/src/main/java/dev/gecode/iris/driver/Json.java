package dev.gecode.iris.driver;

import dev.gecode.iris.Selector;
import dev.gecode.iris.Spec;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.SequencedMap;
import java.util.function.Function;

/**
 * The JSON of the driver protocol: the documents of a parse and a stop, the parameters and the
 * selector. Also the lines that {@link Serve} reads and writes.
 */
final class Json {
  /** The document of a successful parse. */
  static final String PARSED = "{\"iris\":\"" + Spec.languageVersion() + "\",\"parsed\":true}\n";

  /** What the JSON is, for messages. */
  private final String what;

  private final String text;
  private int position = 0;

  private Json(String what, String text) {
    this.what = what;
    this.text = text;
  }

  /** Returns the document of a stop of {@code kind}, {@code resource} or {@code io}. */
  static String stop(String kind, String message) {
    var out =
        new StringBuilder("{\"iris\":\"" + Spec.languageVersion() + "\",\"stop\":{\"kind\":\"");
    out.append(kind).append("\",\"message\":");
    quote(out, message);
    return out.append("}}\n").toString();
  }

  /** Returns the line with which {@link Serve} answers one request. */
  static String answer(int status, String stdout, String stderr) {
    var out = new StringBuilder("{\"status\":").append(status).append(",\"stdout\":");
    quote(out, stdout);
    out.append(",\"stderr\":");
    quote(out, stderr);
    return out.append("}\n").toString();
  }

  private static void quote(StringBuilder out, String text) {
    out.append('"');
    for (int k = 0; k < text.length(); k++) {
      char next = text.charAt(k);
      if (next == '"' || next == '\\') {
        out.append('\\').append(next);
      } else if (next < ' ' || Character.isSurrogate(next)) {
        out.append(String.format("\\u%04x", (int) next));
      } else {
        out.append(next);
      }
    }
    out.append('"');
  }

  /**
   * Decodes {@code text}, a JSON array of strings.
   *
   * @throws IllegalArgumentException for anything else
   */
  static List<String> strings(String text) {
    Json json = new Json("request", text);
    List<String> strings = new ArrayList<>();
    json.expect('[');
    if (!json.accept(']')) {
      do {
        json.skipSpace();
        strings.add(json.string());
      } while (json.accept(','));
      json.expect(']');
    }
    json.end();
    return strings;
  }

  /**
   * Decodes {@code text}, a JSON object of strings, keeping its order.
   *
   * @throws IllegalArgumentException for anything else, such as a repeated key, a value that is not
   *     a string, or an unpaired surrogate
   */
  static SequencedMap<String, String> params(String text) {
    Json json = new Json("params", text);
    return json.object(name -> json.string());
  }

  /**
   * Decodes {@code text}, a JSON object with one member: {@code index} or {@code key_int}, an
   * integer, or {@code key_string}, a string.
   *
   * @throws IllegalArgumentException for anything else, such as an integer beyond 64 bits or a
   *     negative index
   */
  static Selector selector(String text) {
    Json json = new Json("selector", text);
    SequencedMap<String, Selector> selectors =
        json.object(name ->
            switch (name) {
              case "index" -> Selector.index(json.integer());
              case "key_int" -> Selector.key(json.integer());
              case "key_string" -> Selector.key(json.string());
              default -> throw json.invalid("unknown member \"" + name + "\"");
            });
    if (selectors.size() != 1) {
      throw json.invalid("expected one member");
    }
    return selectors.firstEntry().getValue();
  }

  private IllegalArgumentException invalid(String problem) {
    return new IllegalArgumentException(
        "invalid " + what + ": " + problem + " at index " + position);
  }

  private void skipSpace() {
    while (position < text.length() && " \t\r\n".indexOf(text.charAt(position)) >= 0) {
      position++;
    }
  }

  private boolean accept(char wanted) {
    skipSpace();
    if (position < text.length() && text.charAt(position) == wanted) {
      position++;
      return true;
    }
    return false;
  }

  private void expect(char wanted) {
    if (!accept(wanted)) {
      throw invalid("expected '" + wanted + "'");
    }
  }

  /** Reads the whole text, an object whose members {@code value} reads, given their names. */
  private <T> SequencedMap<String, T> object(Function<String, T> value) {
    SequencedMap<String, T> entries = new LinkedHashMap<>();
    expect('{');
    if (!accept('}')) {
      do {
        skipSpace();
        String name = string();
        expect(':');
        skipSpace();
        if (entries.putIfAbsent(name, value.apply(name)) != null) {
          throw invalid("repeated key");
        }
      } while (accept(','));
      expect('}');
    }
    end();
    return entries;
  }

  private void end() {
    skipSpace();
    if (position != text.length()) {
      throw invalid("content after the end");
    }
  }

  private long integer() {
    int start = position;
    if (position < text.length() && text.charAt(position) == '-') {
      position++;
    }
    int digits = position;
    while (position < text.length() && "0123456789".indexOf(text.charAt(position)) >= 0) {
      position++;
    }
    if (position - digits > 1 && text.charAt(digits) == '0') {
      throw invalid("an integer starts with 0");
    }
    try {
      return Long.parseLong(text.substring(start, position));
    } catch (NumberFormatException e) {
      throw invalid("expected an integer of 64 bits");
    }
  }

  private String string() {
    expect('"');
    StringBuilder decoded = new StringBuilder();
    while (true) {
      if (position == text.length()) {
        throw invalid("unterminated string");
      }
      char c = text.charAt(position++);
      if (c == '"') {
        requireText(decoded);
        return decoded.toString();
      }
      if (c < 0x20) {
        throw invalid("control character in a string");
      }
      decoded.append(c == '\\' ? escape() : c);
    }
  }

  private char escape() {
    if (position == text.length()) {
      throw invalid("unterminated escape");
    }
    char c = text.charAt(position++);
    return switch (c) {
      case '"', '\\', '/' -> c;
      case 'b' -> '\b';
      case 'f' -> '\f';
      case 'n' -> '\n';
      case 'r' -> '\r';
      case 't' -> '\t';
      case 'u' -> codeUnit();
      default -> throw invalid("unknown escape");
    };
  }

  private char codeUnit() {
    if (position + 4 > text.length()) {
      throw invalid("short unicode escape");
    }
    int unit = 0;
    for (int k = 0; k < 4; k++) {
      char digit = text.charAt(position++);
      // Character.digit alone also accepts digits outside ASCII, which JSON does not.
      if (digit >= 0x80 || Character.digit(digit, 16) < 0) {
        throw invalid("bad unicode escape");
      }
      unit = unit * 16 + Character.digit(digit, 16);
    }
    return (char) unit;
  }

  private void requireText(CharSequence decoded) {
    int index = 0;
    while (index < decoded.length()) {
      int codePoint = Character.codePointAt(decoded, index);
      if (codePoint >= Character.MIN_SURROGATE && codePoint <= Character.MAX_SURROGATE) {
        throw invalid("unpaired surrogate in a string");
      }
      index += Character.charCount(codePoint);
    }
  }
}
