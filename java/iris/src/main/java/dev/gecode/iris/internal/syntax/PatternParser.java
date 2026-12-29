package dev.gecode.iris.internal.syntax;

import dev.gecode.iris.ErrorCode;
import dev.gecode.iris.IrisException;
import dev.gecode.iris.internal.syntax.Token.Kind;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.function.Consumer;

/**
 * Parses the string of a line pattern into literal text, blank runs and captures.
 *
 * <p>The pattern is decoded from its source bytes with a map from each decoded byte back to the
 * source, so that a capture's reader is parsed with regions inside the quoted string. Doubled
 * braces are literal braces. A malformed pattern, including a capture whose reader is not one
 * scalar reader, fails as {@link ErrorCode#E_SOURCE_PATTERN} on the whole quoted string. A
 * capture's unrepresentable number keeps its own error, which the caller receives.
 */
final class PatternParser {
  private final Text spec;
  private final Region source;
  private final byte[] decoded;

  /** The decoded pattern, which messages quote. */
  private final String pattern;

  /** The source offset of each decoded byte, and of the closing quote after the last one. */
  private final int[] map;

  /** The nesting of the reader or statement that holds the pattern. */
  private final int depth;

  private final Consumer<Ast.Deferred> failures;

  private PatternParser(
      Text spec,
      Token string,
      byte[] decoded,
      int[] map,
      int depth,
      Consumer<Ast.Deferred> failures) {
    this.depth = depth;
    this.failures = failures;
    this.spec = spec;
    this.source = string.region();
    this.pattern = string.value();
    this.decoded = decoded;
    this.map = map;
  }

  /**
   * Parses the pattern of the string token {@code string}, nested {@code depth} deep.
   *
   * @param failures receives the number errors of the captures
   * @throws IrisException if the pattern is malformed
   */
  static Ast.Pattern parse(Text spec, Token string, int depth, Consumer<Ast.Deferred> failures) {
    byte[] bytes = spec.bytes();
    ByteArrayOutputStream out = new ByteArrayOutputStream();
    List<Integer> offsets = new ArrayList<>();
    int at = string.start() + 1;
    int end = string.end() - 1;
    while (at < end) {
      int escapeEnd;
      byte[] scalar;
      if (bytes[at] == '\\') {
        byte next = bytes[at + 1];
        if (next == 'u') {
          int close = at + 3;
          while (bytes[close] != '}') {
            close++;
          }
          int code =
              Integer.parseInt(
                  new String(bytes, at + 3, close - at - 3, StandardCharsets.US_ASCII), 16);
          scalar = Character.toString(code).getBytes(StandardCharsets.UTF_8);
          escapeEnd = close + 1;
        } else {
          char c =
              switch (next) {
                case 'n' -> '\n';
                case 'r' -> '\r';
                case 't' -> '\t';
                default -> (char) next;
              };
          scalar = new byte[] {(byte) c};
          escapeEnd = at + 2;
        }
      } else {
        int length = Utf8.sequenceLength(bytes, at, end);
        scalar = Arrays.copyOfRange(bytes, at, at + length);
        escapeEnd = at + length;
      }
      for (int k = 0; k < scalar.length; k++) {
        offsets.add(at);
      }
      out.writeBytes(scalar);
      at = escapeEnd;
    }
    offsets.add(end);
    int[] map = offsets.stream().mapToInt(Integer::intValue).toArray();
    return new PatternParser(spec, string, out.toByteArray(), map, depth, failures)
        .run(new Ast.Literal(string.value(), string.region()));
  }

  private IrisException malformed(String reason) {
    return spec.sourceError(
        ErrorCode.E_SOURCE_PATTERN, "malformed pattern \"" + pattern + "\": " + reason, source);
  }

  private Ast.Pattern run(Ast.Literal literal) {
    List<Ast.Part> parts = new ArrayList<>();
    ByteArrayOutputStream fixed = new ByteArrayOutputStream();
    int at = 0;
    while (at < decoded.length) {
      LargeStack.stopIfInterrupted();
      byte b = decoded[at];
      if (b == ' ' || b == '\t') {
        flush(fixed, parts);
        while (at < decoded.length && (decoded[at] == ' ' || decoded[at] == '\t')) {
          at++;
        }
        parts.add(new Ast.Blank());
      } else if (b == '{' && at + 1 < decoded.length && decoded[at + 1] == '{') {
        fixed.write('{');
        at += 2;
      } else if (b == '}' && at + 1 < decoded.length && decoded[at + 1] == '}') {
        fixed.write('}');
        at += 2;
      } else if (b == '}') {
        throw malformed("a closing brace must be doubled as }}");
      } else if (b == '{') {
        flush(fixed, parts);
        if (!parts.isEmpty() && parts.getLast() instanceof Ast.Capture) {
          throw malformed("two captures need literal text between them");
        }
        int close = at + 1;
        while (close < decoded.length && decoded[close] != '}') {
          close++;
        }
        if (close == decoded.length) {
          throw malformed("a capture is not closed");
        }
        parts.add(capture(at + 1, close));
        at = close + 1;
      } else {
        fixed.write(b);
        at++;
      }
    }
    flush(fixed, parts);
    while (!parts.isEmpty() && parts.getFirst() instanceof Ast.Blank) {
      parts.removeFirst();
    }
    while (!parts.isEmpty() && parts.getLast() instanceof Ast.Blank) {
      parts.removeLast();
    }
    for (int k = 0; k + 1 < parts.size(); k++) {
      if (parts.get(k) instanceof Ast.Capture(var name, Ast.TextReader reader)
          && reader.form() == Ast.TextForm.REST) {
        throw malformed("only the last capture can read the rest of the line");
      }
    }
    return new Ast.Pattern(literal, List.copyOf(parts));
  }

  private static void flush(ByteArrayOutputStream fixed, List<Ast.Part> parts) {
    if (fixed.size() > 0) {
      parts.add(new Ast.Fixed(fixed.toString(StandardCharsets.UTF_8)));
      fixed.reset();
    }
  }

  /** Parses the capture between the braces, from {@code start} up to {@code end}. */
  private Ast.Capture capture(int start, int end) {
    int colon = start;
    while (colon < end && decoded[colon] != ':') {
      colon++;
    }
    if (colon == end) {
      throw malformed("a capture needs a name and a reader, as {name:int}");
    }
    if (!isName(start, colon)) {
      throw malformed("a capture needs a name before its colon");
    }
    Ast.Name name =
        new Ast.Name(
            new String(decoded, start, colon - start, StandardCharsets.US_ASCII),
            new Region(map[start], map[colon]));
    int readerStart = colon + 1;
    List<Token> lexed;
    try {
      lexed = Lexer.lex(new Text(Arrays.copyOfRange(decoded, readerStart, end), spec.origin()));
    } catch (IrisException e) {
      throw malformed("a capture's reader is not one scalar reader");
    }
    List<Token> tokens = new ArrayList<>(lexed.size());
    for (Token token : lexed) {
      if (token.kind() == Kind.NEWLINE) {
        throw malformed("a capture's reader is not one scalar reader");
      }
      tokens.add(
          new Token(
              token.kind(),
              map[readerStart + token.start()],
              map[readerStart + token.end()],
              token.text()));
    }
    Ast.Reader reader;
    try {
      reader = Parser.captureReader(spec, List.copyOf(tokens), depth, failures);
    } catch (IrisException e) {
      throw malformed("a capture's reader is not one scalar reader");
    }
    return new Ast.Capture(name, reader);
  }

  private boolean isName(int start, int end) {
    if (start == end) {
      return false;
    }
    for (int k = start; k < end; k++) {
      int c = decoded[k];
      boolean letter = (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '_';
      if (!letter && !(k > start && c >= '0' && c <= '9')) {
        return false;
      }
    }
    return true;
  }
}
