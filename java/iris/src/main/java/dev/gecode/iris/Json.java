package dev.gecode.iris;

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
    for (int k = 0; k < text.length(); k++) {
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

  /** Appends the canonical JSON of {@code schema}. */
  static void schema(StringBuilder out, Schema schema) {
    switch (schema) {
      case Schema.IntSchema() -> out.append("\"int\"");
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
