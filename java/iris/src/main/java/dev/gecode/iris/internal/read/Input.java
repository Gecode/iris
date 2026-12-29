package dev.gecode.iris.internal.read;

import static java.nio.charset.StandardCharsets.UTF_8;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisError;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.Span;
import dev.gecode.iris.internal.prepare.Settings;
import dev.gecode.iris.internal.syntax.Text;
import dev.gecode.iris.internal.syntax.Utf8;
import java.util.Arrays;
import java.util.List;

/**
 * The cursor over an input, by the rules of {@code spec/1.0/reading.md} and a reader spec's
 * settings.
 *
 * <p>One initial byte order mark is skipped. Lines end with LF or CRLF; a lone CR is data. A token
 * is a maximal run of bytes other than space, tab, line breaks and the additional separators, and
 * tokens may cross lines. At the start of each line outside a bounded line, after its padding, a
 * comment line is skipped and a stop line ends the logical input. Inside a bounded line the cursor
 * stops at the end of the line's content. Each physical line is checked for UTF-8 when the cursor
 * first reaches it; the lines after the logical end are checked when the read finishes.
 */
final class Input {
  static final int NONE = -1;

  private final Text text;
  private final Work work;
  private final byte[] bytes;
  private final int first;
  private final List<byte[]> comments;
  private final byte[] stop;
  private final boolean[] asciiSeparators = new boolean[128];
  private final int[] otherSeparators;
  private final boolean ignoreBlankLines;
  private int offset;

  /** The end of the logical input: the start of the stop line, or the end of the bytes. */
  private int end;

  /** The end of the content of the bounded line being read, or {@link #NONE}. */
  private int bound = NONE;

  /** The start of the bounded line being read. */
  private int boundStart;

  /** The start of the first line not yet checked for UTF-8. */
  private int checkedEnd;

  /** An offset whose line is known, so that the spans of many errors count each line once. */
  private int counted;

  /** The number of the line that holds {@link #counted}, and where it starts. */
  private int line = 1;

  private int lineStart;

  /** The start of the last line tested for a comment or stop prefix, or -1. */
  private int testedLine = -1;

  Input(Text text, Settings settings, Work work) {
    this.text = text;
    this.work = work;
    this.bytes = text.bytes();
    boolean bom =
        bytes.length >= 3
            && (bytes[0] & 0xff) == 0xef
            && (bytes[1] & 0xff) == 0xbb
            && (bytes[2] & 0xff) == 0xbf;
    this.first = bom ? 3 : 0;
    this.offset = first;
    this.end = bytes.length;
    this.comments = settings.comments().stream().map(prefix -> prefix.getBytes(UTF_8)).toList();
    String stopPrefix = settings.stop();
    this.stop = stopPrefix == null ? new byte[0] : stopPrefix.getBytes(UTF_8);
    asciiSeparators[' '] = true;
    asciiSeparators['\t'] = true;
    this.otherSeparators =
        settings.separators().stream()
            .mapToInt(Integer::intValue)
            .filter(scalar -> {
              if (scalar < 128) {
                asciiSeparators[scalar] = true;
                return false;
              }
              return true;
            })
            .toArray();
    this.ignoreBlankLines = settings.ignoreBlankLines();
  }

  Text text() {
    return text;
  }

  /** Returns the span of the bytes from {@code start} up to {@code spanEnd}. */
  Span span(int start, int spanEnd) {
    if (start < lineStart) {
      counted = 0;
      line = 1;
      lineStart = 0;
    }
    work.charge(Math.max(0, start - counted));
    for (; counted < start; counted++) {
      if (bytes[counted] == '\n') {
        line++;
        lineStart = counted + 1;
      }
    }
    return new Span(text.origin(), start, spanEnd, line, start - lineStart + 1);
  }

  /** {@return the cursor's offset} */
  int position() {
    return offset;
  }

  /** {@return where the cursor stops: the end of the bounded line, or the logical end} */
  int limit() {
    return bound == NONE ? end : bound;
  }

  /** {@return the start of the bounded line being read} */
  int lineStart() {
    return boundStart;
  }

  /** Returns the length of the separator at {@code at}, or 0 if there is none. */
  private int separator(int at) {
    int b = bytes[at] & 0xff;
    if (b < 128) {
      return asciiSeparators[b] ? 1 : 0;
    }
    if (otherSeparators.length == 0) {
      return 0;
    }
    int length = Utf8.sequenceLength(bytes, at, bytes.length);
    int scalar = new String(bytes, at, length, UTF_8).codePointAt(0);
    for (int other : otherSeparators) {
      if (other == scalar) {
        return length;
      }
    }
    return 0;
  }

  private boolean atLineStart(int at) {
    return at == first || bytes[at - 1] == '\n';
  }

  private boolean breakAt(int at) {
    return bytes[at] == '\n'
        || (bytes[at] == '\r' && at + 1 < bytes.length && bytes[at + 1] == '\n');
  }

  /**
   * Tests the line starting at {@code at}, outside a bounded line, for a comment or stop prefix
   * after its padding. A stop line ends the logical input there.
   *
   * @return whether it is a comment line
   */
  private boolean commentLine(int at) {
    if (comments.isEmpty() && stop.length == 0) {
      return false;
    }
    check(at);
    int content = at;
    while (content < end && (bytes[content] == ' ' || bytes[content] == '\t')) {
      content++;
    }
    if (stop.length > 0 && startsWith(content, stop)) {
      end = at;
      return false;
    }
    for (byte[] comment : comments) {
      if (startsWith(content, comment)) {
        return true;
      }
    }
    return false;
  }

  private boolean startsWith(int at, byte[] prefix) {
    return at + prefix.length <= end
        && Arrays.equals(bytes, at, at + prefix.length, prefix, 0, prefix.length);
  }

  /**
   * Skips separators and, outside a bounded line, line breaks and comment lines, and returns where
   * the next token starts, or {@link #NONE} if there is none before {@link #limit}.
   */
  int nextToken() {
    while (offset < limit()) {
      check(offset);
      if (bound == NONE && offset != testedLine && atLineStart(offset)) {
        testedLine = offset;
        if (commentLine(offset)) {
          skipBreak(contentEnd(offset));
          continue;
        }
        if (offset >= end) {
          break;
        }
      }
      int length = separator(offset);
      if (length > 0) {
        offset += length;
      } else if (bound == NONE && bytes[offset] == '\n') {
        offset++;
      } else if (bound == NONE && breakAt(offset)) {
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
    int at = start;
    while (at < limit && !breakAt(at) && separator(at) == 0) {
      at++;
    }
    return at;
  }

  /** Moves the cursor to {@code to}, after what a reader used. */
  void consume(int to) {
    offset = to;
  }

  /**
   * Finishes a line that a token reader used part of, before line mode starts: skips its remaining
   * separators and its line break. Returns the start of an extra token on it, or {@link #NONE}.
   */
  int finishLine() {
    if (offset >= bytes.length || atLineStart(offset)) {
      return NONE;
    }
    int contentEnd = contentEnd(offset);
    int at = offset;
    while (at < contentEnd && separator(at) > 0) {
      at += separator(at);
    }
    if (at < contentEnd) {
      offset = at;
      return at;
    }
    skipBreak(contentEnd);
    return NONE;
  }

  /**
   * Moves to the next line that line mode reads, at a line boundary: skips comment lines and, if
   * blank lines are ignored, blank lines.
   *
   * @return whether there is such a line before the logical end
   */
  boolean nextLine() {
    while (offset < end) {
      work.step();
      check(offset);
      if (offset != testedLine) {
        testedLine = offset;
        if (commentLine(offset)) {
          skipBreak(contentEnd(offset));
          continue;
        }
        if (offset >= end) {
          return false;
        }
      }
      if (ignoreBlankLines && blankLine()) {
        skipBreak(contentEnd(offset));
        continue;
      }
      return true;
    }
    return false;
  }

  /** Returns whether the line at the cursor, at a line boundary, holds only spaces and tabs. */
  boolean blankLine() {
    int contentEnd = contentEnd(offset);
    for (int at = offset; at < contentEnd; at++) {
      if (bytes[at] != ' ' && bytes[at] != '\t') {
        return false;
      }
    }
    return true;
  }

  /** Consumes the line at the cursor, at a line boundary, with its break. */
  void skipLine() {
    skipBreak(contentEnd(offset));
  }

  /** Consumes the blank lines at the cursor, at a line boundary, stopping before other lines. */
  void skipBlankLines() {
    while (nextLine() && blankLine()) {
      skipLine();
    }
  }

  /** Bounds the cursor to the line it is at the start of, which {@link #nextLine} found. */
  void startLine() {
    boundStart = offset;
    bound = contentEnd(offset);
  }

  /** Returns the start of a token left in the bounded line, or {@link #NONE}. */
  int extraInLine() {
    while (offset < bound && separator(offset) > 0) {
      offset += separator(offset);
    }
    return offset < bound ? offset : NONE;
  }

  /** Ends the bounded line, consuming its line break. */
  void endLine() {
    int contentEnd = bound;
    bound = NONE;
    skipBreak(contentEnd);
  }

  /** Moves back to the start of the bounded line, from which nothing counts as read. */
  void releaseLine() {
    offset = boundStart;
    bound = NONE;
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
  int contentEnd(int at) {
    int contentEnd = at;
    while (contentEnd < bytes.length && bytes[contentEnd] != '\n') {
      contentEnd++;
    }
    if (contentEnd < bytes.length && contentEnd > at && bytes[contentEnd - 1] == '\r') {
      contentEnd--;
    }
    return contentEnd;
  }

  /** Checks the physical lines after the cursor, including those after a stop line, for UTF-8. */
  void checkRest() {
    if (bytes.length > 0) {
      check(bytes.length - 1);
    }
  }

  /** Checks every line up to the one containing {@code at} for UTF-8, in order. */
  private void check(int at) {
    while (checkedEnd <= at && checkedEnd < bytes.length) {
      work.step();
      int lineEnd = checkedEnd;
      while (lineEnd < bytes.length && bytes[lineEnd] != '\n') {
        lineEnd++;
      }
      work.charge(lineEnd - checkedEnd);
      int invalid = Utf8.firstInvalid(bytes, checkedEnd, lineEnd);
      if (invalid >= 0) {
        int invalidEnd = invalid + Utf8.invalidLength(bytes, invalid, lineEnd);
        throw new IrisException(
            new IrisError(
                ErrorCode.E_INPUT_UTF8,
                "the input is not valid UTF-8",
                null,
                span(invalid, invalidEnd),
                null,
                null,
                List.of()));
      }
      checkedEnd = lineEnd + 1;
    }
  }
}
