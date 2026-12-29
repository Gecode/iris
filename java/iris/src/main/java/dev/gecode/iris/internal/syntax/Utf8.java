package dev.gecode.iris.internal.syntax;

/** Strict UTF-8 validation, and the line and column of a byte offset. */
public final class Utf8 {
  private Utf8() {}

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

  /**
   * Returns the length of the maximal ill-formed subpart at {@code offset}, where {@link
   * #firstInvalid} found one: the lead byte and the continuation bytes that could still have
   * completed it, and at least one byte.
   */
  public static int invalidLength(byte[] text, int offset, int to) {
    int first = text[offset] & 0xff;
    if (first < 0xc2 || first > 0xf4) {
      return 1;
    }
    int length = first < 0xe0 ? 2 : first < 0xf0 ? 3 : 4;
    int end = offset + 1;
    while (end < to && end < offset + length && continues(text, offset, end)) {
      end++;
    }
    return end - offset;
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
  public static int sequenceLength(byte[] text, int offset, int end) {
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
    for (int k = offset + 1; k < offset + length; k++) {
      if (!continues(text, offset, k)) {
        return 0;
      }
    }
    return length;
  }

  /**
   * Returns whether the byte at {@code at} is a continuation byte that the sequence starting at
   * {@code lead} accepts there. The second byte's range excludes overlong forms, surrogates and
   * values above U+10FFFF.
   */
  private static boolean continues(byte[] text, int lead, int at) {
    int value = text[at] & 0xff;
    if (at > lead + 1) {
      return (value & 0xc0) == 0x80;
    }
    int first = text[lead] & 0xff;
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
    return value >= lowest && value <= highest;
  }
}
