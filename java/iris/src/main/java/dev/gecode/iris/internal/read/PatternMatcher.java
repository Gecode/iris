package dev.gecode.iris.internal.read;

import dev.gecode.iris.internal.prepare.Numbers;
import dev.gecode.iris.internal.prepare.Plan;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * Matches the structure of a line pattern against one line's content, before any capture is
 * converted.
 *
 * <p>The line is trimmed of outer spaces and tabs. A blank run in the pattern matches one or more
 * horizontal blanks, or none beside a literal colon and before an empty final {@code rest}. Literal
 * text matches exactly. A token capture ends at the next blank, at the end of the line, or at the
 * first occurrence of its delimiter; a {@code rest} capture takes what remains.
 */
final class PatternMatcher {
  private PatternMatcher() {}

  /**
   * Matches {@code parts} against {@code bytes} from {@code start} up to {@code end}, which are
   * trimmed.
   *
   * @return the start and end of each capture's slice, in order, or null if the line does not match
   */
  static int @Nullable [] match(byte[] bytes, int start, int end, List<Plan.Part> parts) {
    int[] slices = new int[2 * parts.size()];
    int captures = 0;
    int at = start;
    for (Plan.Part part : parts) {
      switch (part) {
        case Plan.Fixed(byte[] text) -> {
          if (at + text.length > end
              || !Arrays.equals(bytes, at, at + text.length, text, 0, text.length)) {
            return null;
          }
          at += text.length;
        }
        case Plan.Blank(boolean optional, boolean beforeRest) -> {
          int from = at;
          while (at < end && blank(bytes[at])) {
            at++;
          }
          if (at == from && !optional && !(beforeRest && at == end)) {
            return null;
          }
        }
        case Plan.Capture(String name, Plan.Scalar reader, byte[] delimiter) -> {
          int from = at;
          if (reader.kind() == Plan.ScalarKind.REST) {
            from = trimStart(bytes, at, end);
            at = end;
          } else {
            while (at < end && !blank(bytes[at]) && !delimits(bytes, at, end, delimiter)) {
              at++;
            }
            if (at == from) {
              return null;
            }
          }
          slices[captures++] = from;
          slices[captures++] = at;
        }
      }
    }
    return at == end ? Arrays.copyOf(slices, captures) : null;
  }

  /**
   * Returns whether each of the {@code slices} that {@link #match} found has the spelling that its
   * capture reads, whatever its range, number of places and size.
   */
  static boolean spells(byte[] bytes, int[] slices, List<Plan.Part> parts) {
    int capture = 0;
    for (Plan.Part part : parts) {
      if (part instanceof Plan.Capture(String name, Plan.Scalar reader, byte[] delimiter)
          && !spells(bytes, slices[capture++], slices[capture++], reader)) {
        return false;
      }
    }
    return true;
  }

  private static boolean spells(byte[] bytes, int start, int end, Plan.Scalar reader) {
    return switch (reader.kind()) {
      case INT, BIGINT -> Numbers.isInteger(bytes, start, end);
      case DECIMAL -> Numbers.isNumber(bytes, start, end, /* exponent= */ false);
      case FLOAT -> Numbers.isNumber(bytes, start, end, /* exponent= */ true);
      case CHOICE, INDEX -> {
        Map<String, Long> words = reader.words();
        yield words != null
            && words.containsKey(new String(bytes, start, end - start, StandardCharsets.UTF_8));
      }
      case WORD, REST, RAW -> true;
    };
  }

  private static boolean blank(byte b) {
    return b == ' ' || b == '\t';
  }

  private static boolean delimits(byte[] bytes, int at, int end, byte @Nullable [] delimiter) {
    return delimiter != null
        && at + delimiter.length <= end
        && Arrays.equals(bytes, at, at + delimiter.length, delimiter, 0, delimiter.length);
  }

  /** Returns where the content from {@code start} up to {@code end} starts after its blanks. */
  static int trimStart(byte[] bytes, int start, int end) {
    int at = start;
    while (at < end && blank(bytes[at])) {
      at++;
    }
    return at;
  }

  /** Returns where the content from {@code start} up to {@code end} ends before its blanks. */
  static int trimEnd(byte[] bytes, int start, int end) {
    int at = end;
    while (at > start && blank(bytes[at - 1])) {
      at--;
    }
    return at;
  }
}
