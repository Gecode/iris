package dev.gecode.iris.internal.syntax;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Span;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * A reader spec or an input: its bytes and the name it has in errors, which give the spans of its
 * byte ranges. The bytes are shared, not copied; their owner keeps them unchanged.
 */
public final class Text {
  private final byte[] bytes;
  private final @Nullable String origin;

  /**
   * Wraps {@code bytes}.
   *
   * @param bytes the original bytes
   * @param origin the name of the text, or null if the caller gave none
   */
  public Text(byte[] bytes, @Nullable String origin) {
    this.bytes = bytes;
    this.origin = origin;
  }

  /** {@return the name of the text in errors, or null} */
  public @Nullable String origin() {
    return origin;
  }

  /** {@return the original bytes, which callers do not change} */
  public byte[] bytes() {
    return bytes;
  }

  /** Returns the span of the bytes from {@code start} up to {@code end}. */
  public Span span(int start, int end) {
    return new Span(origin, start, end, Utf8.line(bytes, start), Utf8.column(bytes, start));
  }

  /** Returns the span of {@code region}. */
  public Span span(Region region) {
    return span(region.start(), region.end());
  }

  /** Returns an exception for a source error of this reader spec at {@code region}. */
  public IrisException sourceError(ErrorCode code, String message, Region region) {
    return new IrisException(
        new IrisError(code, message, span(region), null, null, null, List.of()));
  }
}
