package dev.gecode.iris;

import java.io.Serializable;
import org.jspecify.annotations.Nullable;

/**
 * A half-open range of bytes in a reader spec or an input, with the line and column of its start.
 *
 * <p>Offsets count bytes of the original text from zero, before a byte order mark is removed or
 * line breaks are handled. The line is one plus the number of line feeds before {@code start}, and
 * the column is one plus the number of bytes since the last of them. A missing token has a span of
 * width zero at the end of its line or at the end of the input.
 *
 * @param origin the name of the text, such as a file path, or null if the caller gave none
 * @param start the offset of the first byte
 * @param end the offset after the last byte, at least {@code start}
 * @param line the line of {@code start}, from one
 * @param column the byte column of {@code start}, from one
 */
public record Span(@Nullable String origin, long start, long end, long line, long column)
    implements Serializable {
  /**
   * Checks the coordinates.
   *
   * @throws IllegalArgumentException if the offsets are negative or out of order, or the line or
   *     column is less than one
   */
  public Span {
    if (start < 0 || end < start || line < 1 || column < 1) {
      throw new IllegalArgumentException(
          "invalid span " + start + ".." + end + " at " + line + ":" + column);
    }
  }

  void writeJson(StringBuilder out) {
    out.append("{\"origin\":");
    Json.string(out, origin);
    out.append(",\"start\":")
        .append(start)
        .append(",\"end\":")
        .append(end)
        .append(",\"line\":")
        .append(line)
        .append(",\"column\":")
        .append(column)
        .append('}');
  }
}
