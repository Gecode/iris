package dev.gecode.iris.internal.syntax;

import org.jspecify.annotations.Nullable;

/** Strict UTF-8 validation and the byte positions it reports (§5.1). */
public final class Utf8 {
  /**
   * The most bytes of a name, literal or input text that an error message quotes, as in the Rust
   * implementation's {@code SHOWN_BYTES}.
   */
  public static final int SHOWN_BYTES = 100;

  private Utf8() {}

  /**
   * Returns {@code text} as an error message quotes it: whole if its UTF-8 encoding has at most
   * {@link #SHOWN_BYTES} bytes, and otherwise cut after its first 100 bytes, at a character
   * boundary, and followed by {@code ...}. The work is bounded whatever the length of {@code text}.
   * A null {@code text} is shown as string concatenation shows it.
   */
  public static String shown(@Nullable String text) {
    if (text == null) {
      return "null";
    }
    int bytes = 0;
    int k = 0;
    while (k < text.length()) {
      int point = text.codePointAt(k);
      int width = point < 0x80 ? 1 : point < 0x800 ? 2 : point < 0x10000 ? 3 : 4;
      if (bytes + width > SHOWN_BYTES) {
        return text.substring(0, k) + "...";
      }
      bytes += width;
      k += Character.charCount(point);
    }
    return text;
  }

  /**
   * Returns the offset of the first byte of the first ill-formed subsequence of {@code text}, or -1
   * if it is valid.
   *
   * <p>A truncated sequence is ill-formed at its initial byte. Overlong forms, surrogates and
   * values above U+10FFFF are ill-formed.
   */
  public static int firstInvalid(byte[] text) {
    return firstInvalid(text, 0, text.length);
  }

  /**
   * Returns the offset in {@code text} of the first ill-formed subsequence of the bytes from {@code
   * from} up to {@code to}, or -1 if they are valid. A sequence cut off at {@code to} is
   * ill-formed.
   */
  public static int firstInvalid(byte[] text, int from, int to) {
    int offset = from;
    while (offset < to) {
      int length = sequenceLength(text, offset, to);
      if (length == 0) {
        return offset;
      }
      offset += length;
    }
    return -1;
  }

  /** Returns the line of {@code offset}: one plus the number of LF bytes before it. */
  public static int line(byte[] text, int offset) {
    int line = 1;
    for (int k = 0; k < offset; k++) {
      if (text[k] == '\n') {
        line++;
      }
    }
    return line;
  }

  /** Returns the column of {@code offset}: one plus the number of bytes since the last LF. */
  public static int column(byte[] text, int offset) {
    int lineStart = offset;
    while (lineStart > 0 && text[lineStart - 1] != '\n') {
      lineStart--;
    }
    return offset - lineStart + 1;
  }

  /** Returns the length of the well-formed sequence at {@code offset}, or 0 if there is none. */
  static int sequenceLength(byte[] text, int offset) {
    return sequenceLength(text, offset, text.length);
  }

  private static int sequenceLength(byte[] text, int offset, int end) {
    int first = text[offset] & 0xff;
    if (first < 0x80) {
      return 1;
    }
    if (first < 0xc2 || first > 0xf4) {
      return 0;
    }
    int length = first < 0xe0 ? 2 : first < 0xf0 ? 3 : 4;
    if (offset + length > end) {
      return 0;
    }
    // The second byte's range excludes overlong forms, surrogates and values above U+10FFFF.
    int lowest =
        switch (first) {
          case 0xe0 -> 0xa0;
          case 0xf0 -> 0x90;
          default -> 0x80;
        };
    int highest =
        switch (first) {
          case 0xed -> 0x9f;
          case 0xf4 -> 0x8f;
          default -> 0xbf;
        };
    int second = text[offset + 1] & 0xff;
    if (second < lowest || second > highest) {
      return 0;
    }
    for (int k = 2; k < length; k++) {
      if ((text[offset + k] & 0xc0) != 0x80) {
        return 0;
      }
    }
    return length;
  }
}
