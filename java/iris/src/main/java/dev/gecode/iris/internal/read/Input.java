package dev.gecode.iris.internal.read;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.internal.syntax.LargeStack;
import dev.gecode.iris.internal.syntax.Text;
import dev.gecode.iris.internal.syntax.Utf8;
import java.util.List;

/**
 * The cursor over an input, by the rules of {@code spec/1.0/reading.md}.
 *
 * <p>One initial byte order mark is skipped. Lines end with LF or CRLF; a lone CR is data. A token
 * is a maximal run of bytes other than space, tab and line breaks, and tokens may cross lines.
 * Inside a bounded line the cursor stops at the end of the line's content. Each physical line is
 * checked for UTF-8 when the cursor first reaches it.
 */
final class Input {
  private static final int NONE = -1;

  private final Text text;
  private final byte[] bytes;
  private final int first;
  private int offset;

  /** The end of the content of the bounded line being read, or {@link #NONE}. */
  private int bound = NONE;

  /** The start of the first line not yet checked for UTF-8. */
  private int checkedEnd;

  Input(Text text) {
    this.text = text;
    this.bytes = text.bytes();
    boolean bom =
        bytes.length >= 3
            && (bytes[0] & 0xff) == 0xef
            && (bytes[1] & 0xff) == 0xbb
            && (bytes[2] & 0xff) == 0xbf;
    this.first = bom ? 3 : 0;
    this.offset = first;
  }

  Text text() {
    return text;
  }

  /** {@return where the cursor stops: the end of the bounded line, or the end of the input} */
  int limit() {
    return bound == NONE ? bytes.length : bound;
  }

  /** {@return whether the cursor is at the end of the input} */
  boolean atEnd() {
    return offset >= bytes.length;
  }

  /**
   * Skips separators and, outside a bounded line, line breaks, and returns where the next token
   * starts, or -1 if there is none before {@link #limit}.
   */
  int nextToken() {
    int limit = limit();
    while (offset < limit) {
      check(offset);
      byte b = bytes[offset];
      if (b == ' ' || b == '\t' || b == '\n') {
        offset++;
      } else if (b == '\r' && offset + 1 < bytes.length && bytes[offset + 1] == '\n') {
        offset += 2;
      } else {
        return offset;
      }
    }
    return NONE;
  }

  /** Returns the end of the token that starts at {@code start}. */
  int tokenEnd(int start) {
    int limit = limit();
    int end = start;
    while (end < limit && !separates(end)) {
      end++;
    }
    return end;
  }

  /** Moves the cursor to {@code end}, after a token that a reader used. */
  void consume(int end) {
    offset = end;
  }

  private boolean separates(int at) {
    byte b = bytes[at];
    return b == ' '
        || b == '\t'
        || b == '\n'
        || (b == '\r' && at + 1 < bytes.length && bytes[at + 1] == '\n');
  }

  /**
   * Finishes a line that a token reader used part of, before line mode starts: skips its remaining
   * separators and its line break. Returns the start of an extra token on it, or -1.
   */
  int finishLine() {
    if (offset == first || bytes[offset - 1] == '\n') {
      return NONE;
    }
    int end = contentEnd(offset);
    while (offset < end && (bytes[offset] == ' ' || bytes[offset] == '\t')) {
      offset++;
    }
    if (offset < end) {
      return offset;
    }
    skipBreak(end);
    return NONE;
  }

  /** Bounds the cursor to the line it is at the start of, which exists. */
  void startLine() {
    check(offset);
    bound = contentEnd(offset);
  }

  /** Returns the start of a token left in the bounded line, or -1. */
  int extraInLine() {
    while (offset < bound && (bytes[offset] == ' ' || bytes[offset] == '\t')) {
      offset++;
    }
    return offset < bound ? offset : NONE;
  }

  /** Ends the bounded line, consuming its line break. */
  void endLine() {
    int end = bound;
    bound = NONE;
    skipBreak(end);
  }

  private void skipBreak(int contentEnd) {
    offset = contentEnd;
    if (offset < bytes.length && bytes[offset] == '\r') {
      offset++;
    }
    if (offset < bytes.length && bytes[offset] == '\n') {
      offset++;
    }
  }

  /** Returns the end of the content of the line containing {@code at}, before its line break. */
  private int contentEnd(int at) {
    int end = at;
    while (end < bytes.length && bytes[end] != '\n') {
      end++;
    }
    if (end < bytes.length && end > at && bytes[end - 1] == '\r') {
      end--;
    }
    return end;
  }

  /** Checks every line up to the one containing {@code at} for UTF-8, in order. */
  private void check(int at) {
    while (checkedEnd <= at) {
      LargeStack.stopIfInterrupted();
      int lineEnd = checkedEnd;
      while (lineEnd < bytes.length && bytes[lineEnd] != '\n') {
        lineEnd++;
      }
      int invalid = Utf8.firstInvalid(bytes, checkedEnd, lineEnd);
      if (invalid >= 0) {
        int end = invalid + Utf8.invalidLength(bytes, invalid, lineEnd);
        throw new IrisException(
            new IrisError(
                ErrorCode.E_INPUT_UTF8,
                "the input is not valid UTF-8",
                null,
                text.span(invalid, end),
                null,
                null,
                List.of()));
      }
      checkedEnd = lineEnd + 1;
    }
  }
}
