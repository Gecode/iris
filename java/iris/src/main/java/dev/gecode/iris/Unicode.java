package dev.gecode.iris;

import dev.gecode.iris.internal.syntax.Text;
import java.nio.charset.StandardCharsets;
import java.util.List;
import org.jspecify.annotations.Nullable;

/** The checks that a Java string, which can hold unpaired surrogates, is text. */
final class Unicode {
  private Unicode() {}

  /** Returns the index of the first surrogate in {@code text} without its pair, or -1. */
  static int firstUnpairedSurrogate(String text) {
    int index = 0;
    while (index < text.length()) {
      int codePoint = text.codePointAt(index);
      if (codePoint >= Character.MIN_SURROGATE && codePoint <= Character.MAX_SURROGATE) {
        return index;
      }
      index += Character.charCount(codePoint);
    }
    return -1;
  }

  /**
   * Requires that {@code text} has no unpaired surrogate.
   *
   * @throws IllegalArgumentException if it has one
   */
  static void requireText(String text) {
    int surrogate = firstUnpairedSurrogate(text);
    if (surrogate >= 0) {
      throw new IllegalArgumentException("unpaired surrogate at index " + surrogate);
    }
  }

  /**
   * Returns the UTF-8 bytes of {@code source}, a reader spec or library declaration.
   *
   * @throws IrisException for the first unpaired surrogate, at its UTF-8 offset
   */
  static byte[] encodeSource(String source, @Nullable String origin) {
    int surrogate = firstUnpairedSurrogate(source);
    if (surrogate >= 0) {
      byte[] prefix = source.substring(0, surrogate).getBytes(StandardCharsets.UTF_8);
      throw invalidSource(new Text(prefix, origin), prefix.length, prefix.length + 1);
    }
    return source.getBytes(StandardCharsets.UTF_8);
  }

  /** Returns the error of the ill-formed bytes from {@code start} up to {@code end}. */
  static IrisException invalidSource(Text source, int start, int end) {
    return new IrisException(
        new IrisError(
            ErrorCode.E_SPEC_UTF8,
            "the text is not valid UTF-8",
            source.span(start, end),
            null,
            null,
            null,
            List.of()));
  }
}
