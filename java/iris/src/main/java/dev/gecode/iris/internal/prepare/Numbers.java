package dev.gecode.iris.internal.prepare;

import java.util.OptionalLong;

/** The spelling and exact conversion of the decimal numbers of a reader spec and its input. */
public final class Numbers {
  private Numbers() {}

  /**
   * Returns whether the ASCII text from {@code start} up to {@code end} is an optional sign, digits
   * and an optional fraction with digits on both sides of the point, followed by an exponent only
   * if {@code exponent} allows one.
   */
  public static boolean isNumber(byte[] text, int start, int end, boolean exponent) {
    int at = digits(text, afterSign(text, start, end), end);
    if (at > 0 && at < end && text[at] == '.') {
      at = digits(text, at + 1, end);
    }
    if (exponent && at > 0 && at < end && (text[at] == 'e' || text[at] == 'E')) {
      at = digits(text, afterSign(text, at + 1, end), end);
    }
    return at == end;
  }

  /** Returns whether the ASCII text is an optional sign and digits. */
  public static boolean isInteger(byte[] text, int start, int end) {
    return digits(text, afterSign(text, start, end), end) == end;
  }

  private static int afterSign(byte[] text, int at, int end) {
    return at < end && (text[at] == '+' || text[at] == '-') ? at + 1 : at;
  }

  /** Returns the end of the digits at {@code at}, or -1 if there is none. */
  private static int digits(byte[] text, int at, int end) {
    int digit = at;
    while (digit < end && text[digit] >= '0' && text[digit] <= '9') {
      digit++;
    }
    return digit == at ? -1 : digit;
  }

  /**
   * Converts the decimal number from {@code start} up to {@code end}, which has no exponent, to
   * units of its decimal place {@code places}.
   *
   * @return the units, or nothing if a nonzero digit follows that place or the units are not a
   *     signed 64-bit integer
   */
  public static OptionalLong units(byte[] text, int start, int end, int places) {
    // The negative of the units, whose range holds the least long as well, or 1 after an overflow.
    long value = 0;
    int missing = places;
    boolean fraction = false;
    for (int k = afterSign(text, start, end); k < end; k++) {
      if (text[k] == '.') {
        fraction = true;
      } else if (!fraction) {
        value = append(value, text[k] - '0');
      } else if (missing > 0) {
        value = append(value, text[k] - '0');
        missing--;
      } else if (text[k] != '0') {
        return OptionalLong.empty();
      }
    }
    for (; missing > 0; missing--) {
      value = append(value, 0);
    }
    boolean negative = text[start] == '-';
    if (value > 0 || (!negative && value == Long.MIN_VALUE)) {
      return OptionalLong.empty();
    }
    return OptionalLong.of(negative ? value : -value);
  }

  /** Appends a digit to a number that is not positive, or returns 1 if it overflows. */
  private static long append(long value, int digit) {
    if (value > 0 || value < Long.MIN_VALUE / 10 || value * 10 < Long.MIN_VALUE + digit) {
      return 1;
    }
    return value * 10 - digit;
  }
}
