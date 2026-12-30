package dev.gecode.iris;

import java.math.BigDecimal;
import java.math.MathContext;
import java.math.RoundingMode;
import org.jspecify.annotations.Nullable;

/** Writes the JSON spellings shared by data and error documents. */
final class Json {
  private Json() {}

  /** Appends {@code text} as a JSON string, or {@code null} for a null {@code text}. */
  static void string(StringBuilder out, @Nullable String text) {
    if (text == null) {
      out.append("null");
      return;
    }
    out.append('"');
    int plain = plain(text);
    out.append(text, 0, plain);
    for (int k = plain; k < text.length(); k++) {
      char c = text.charAt(k);
      switch (c) {
        case '"' -> out.append("\\\"");
        case '\\' -> out.append("\\\\");
        case '\n' -> out.append("\\n");
        case '\r' -> out.append("\\r");
        case '\t' -> out.append("\\t");
        default -> {
          if (c < 0x20 || (Character.isSurrogate(c) && !isPaired(text, k))) {
            out.append(String.format("\\u%04x", (int) c));
          } else {
            out.append(c);
          }
        }
      }
    }
    out.append('"');
  }

  /** Returns how many characters of {@code text} come before the first that can need an escape. */
  static int plain(String text) {
    int k = 0;
    while (k < text.length() && isPlain(text.charAt(k))) {
      k++;
    }
    return k;
  }

  private static boolean isPlain(char c) {
    return c >= 0x20 && c != '"' && c != '\\' && !Character.isSurrogate(c);
  }

  /**
   * Appends the shortest decimal number that rounds to the finite {@code value}: with a fraction
   * from 1e-4 up to 1e16, such as {@code 100.0}, and otherwise with an exponent, such as {@code
   * 1.5e-7}.
   */
  static void number(StringBuilder out, double value) {
    String text = Double.toString(value);
    if (text.indexOf('E') < 0) {
      out.append(text);
      return;
    }
    BigDecimal shortest = new BigDecimal(text);
    // Java writes two digits even if one tells the number from every other.
    BigDecimal digit = shortest.round(new MathContext(1, RoundingMode.HALF_EVEN));
    if (digit.doubleValue() == value) {
      shortest = digit;
    }
    shortest = shortest.stripTrailingZeros();
    double magnitude = Math.abs(value);
    if (magnitude >= 1e-4 && magnitude < 1e16) {
      out.append(shortest.toPlainString());
      if (shortest.scale() <= 0) {
        out.append(".0");
      }
      return;
    }
    String digits = shortest.unscaledValue().abs().toString();
    out.append(value < 0 ? "-" : "").append(digits.charAt(0));
    if (digits.length() > 1) {
      out.append('.').append(digits, 1, digits.length());
    }
    out.append('e').append(digits.length() - 1 - shortest.scale());
  }

  /** Appends the canonical JSON of {@code schema}. */
  static void schema(StringBuilder out, Schema schema) {
    switch (schema) {
      case Schema.IntSchema(var places) when places.isPresent() ->
          out.append("{\"type\":\"int\",\"places\":").append(places.getAsInt()).append('}');
      case Schema.IntSchema ints -> out.append("\"int\"");
      case Schema.BigIntSchema() -> out.append("\"bigint\"");
      case Schema.FloatSchema() -> out.append("\"float\"");
      case Schema.BoolSchema() -> out.append("\"bool\"");
      case Schema.StringSchema() -> out.append("\"string\"");
      case Schema.ArraySchema(Schema element) -> {
        out.append("{\"array\":");
        schema(out, element);
        out.append('}');
      }
      case Schema.MatrixSchema(Schema cell) -> {
        out.append("{\"matrix\":");
        schema(out, cell);
        out.append('}');
      }
      case Schema.OptionalSchema(Schema element) -> {
        out.append("{\"optional\":");
        schema(out, element);
        out.append('}');
      }
      case Schema.RecordSchema(var fields) -> {
        out.append("{\"record\":[");
        for (int k = 0; k < fields.size(); k++) {
          out.append(k == 0 ? "[" : ",[");
          string(out, fields.get(k).name());
          out.append(',');
          schema(out, fields.get(k).schema());
          out.append(']');
        }
        out.append("]}");
      }
      case Schema.VariantSchema(var arms) -> {
        out.append("{\"variant\":[");
        for (int k = 0; k < arms.size(); k++) {
          out.append(k == 0 ? "[" : ",[");
          string(out, arms.get(k).tag());
          out.append(',');
          schema(out, arms.get(k).record());
          out.append(']');
        }
        out.append("]}");
      }
    }
  }

  private static boolean isPaired(String text, int k) {
    char c = text.charAt(k);
    if (Character.isHighSurrogate(c)) {
      return k + 1 < text.length() && Character.isLowSurrogate(text.charAt(k + 1));
    }
    return k > 0 && Character.isHighSurrogate(text.charAt(k - 1));
  }
}
